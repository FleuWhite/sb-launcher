//! Checks the game folder against the Arizona manifest and downloads changed files.

use crate::launch::{DISCORD_DLL, DISCORD_DLL_OFF};
use crate::manifest::{self, FileKind, GameFile, MANIFEST_BASES};
use md5::{Digest, Md5};
use reqwest::blocking::Client;
use reqwest::Url;
use serde::Serialize;
use std::fs::{self, File, FileTimes, OpenOptions};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const PROGRESS_EVENT: &str = "game-update-progress";

const DOWNLOAD_WORKERS: usize = 4;
const DOWNLOAD_ATTEMPTS: usize = 3;
const TEMP_SUFFIX: &str = ".sbdownload";
const PROGRESS_INTERVAL: Duration = Duration::from_millis(150);
const BUFFER_SIZE: usize = 1 << 20;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Manifest,
    Checking,
    Downloading,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub phase: Phase,
    pub done: u64,
    pub total: u64,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// Files that still differ from the manifest.
    pub pending_files: usize,
    pub pending_bytes: u64,
    /// Files downloaded during this run.
    pub updated_files: usize,
    pub removed_files: usize,
}

struct Download {
    file: GameFile,
    target: PathBuf,
}

pub struct Plan {
    base: String,
    downloads: Vec<Download>,
    stale: Vec<PathBuf>,
}

impl Plan {
    pub fn report(&self) -> Report {
        Report {
            pending_files: self.downloads.len() + self.stale.len(),
            pending_bytes: self.downloads.iter().map(|d| d.file.size).sum(),
            updated_files: 0,
            removed_files: 0,
        }
    }
}

pub fn http_client() -> Result<Client, String> {
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        // Same provider as tauri-plugin-updater: ring builds without cmake/nasm,
        // unlike aws-lc-rs. Post-quantum key exchange is not needed for game files.
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let _ = provider.install_default();
    }
    Client::builder()
        .user_agent(concat!("SB-Launcher/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        // Blocking reqwest applies this to every read, so large files are fine.
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| format!("Не удалось подготовить сетевой клиент: {e}"))
}

/// Reads the manifest and compares it with `game_dir`. Read-only, except that files whose
/// md5 matches get `mtime = date_change` so the next check skips hashing.
pub fn check(
    client: &Client,
    game_dir: &Path,
    new_graphics: bool,
    progress: &dyn Fn(Progress),
) -> Result<Plan, String> {
    progress(Progress {
        phase: Phase::Manifest,
        done: 0,
        total: 0,
    });
    let (base, manifest) = fetch_manifest(client)?;
    let list = manifest::flatten(&manifest, manifest::graphics_variant(new_graphics))?;

    let total = list.files.len() as u64;
    let mut throttle = Throttle::new();
    let mut downloads = Vec::new();
    for (index, file) in list.files.into_iter().enumerate() {
        let target = resolve_target(game_dir, &file);
        let outdated = needs_download(&target, &file)
            .map_err(|e| format!("Не удалось проверить {}: {e}", file.local.display()))?;
        if outdated {
            downloads.push(Download { file, target });
        }
        let done = index as u64 + 1;
        if throttle.ready() || done == total {
            progress(Progress {
                phase: Phase::Checking,
                done,
                total,
            });
        }
    }

    let stale = list
        .stale
        .iter()
        .map(|s| (game_dir.join(&s.local), s.date_change))
        .filter(|(path, date_change)| modified_secs(path).is_some_and(|mtime| mtime < *date_change))
        .map(|(path, _)| path)
        .collect();

    Ok(Plan {
        base,
        downloads,
        stale,
    })
}

/// Downloads every outdated file, verifies md5 and replaces the local copy atomically.
pub fn apply(client: &Client, plan: Plan, progress: &dyn Fn(Progress)) -> Result<Report, String> {
    let total: u64 = plan.downloads.iter().map(|d| d.file.size).sum();
    let bases = ordered_bases(&plan.base);
    let next = AtomicUsize::new(0);
    let downloaded = AtomicU64::new(0);
    let updated = AtomicUsize::new(0);
    let abort = AtomicBool::new(false);
    let failure: Mutex<Option<String>> = Mutex::new(None);
    let frontend_changed = plan.downloads.iter().any(|d| is_frontend_file(&d.file));

    progress(Progress {
        phase: Phase::Downloading,
        done: 0,
        total,
    });

    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..DOWNLOAD_WORKERS.min(plan.downloads.len()))
            .map(|_| {
                scope.spawn(|| loop {
                    if abort.load(Ordering::Relaxed) {
                        break;
                    }
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(item) = plan.downloads.get(index) else {
                        break;
                    };
                    match download_with_retries(client, &bases, item, &downloaded, &abort) {
                        Ok(()) => {
                            updated.fetch_add(1, Ordering::Relaxed);
                        }
                        Err(err) => {
                            if !abort.swap(true, Ordering::Relaxed) {
                                if let Ok(mut slot) = failure.lock() {
                                    *slot = Some(err);
                                }
                            }
                            break;
                        }
                    }
                })
            })
            .collect();

        while !workers.iter().all(|w| w.is_finished()) {
            std::thread::sleep(PROGRESS_INTERVAL);
            progress(Progress {
                phase: Phase::Downloading,
                done: downloaded.load(Ordering::Relaxed).min(total),
                total,
            });
        }
    });

    let updated_files = updated.load(Ordering::Relaxed);
    if let Some(err) = failure.into_inner().ok().flatten() {
        let left = plan.downloads.len().saturating_sub(updated_files);
        return Err(format!(
            "Обновление прервано, осталось файлов: {left}. {err}"
        ));
    }

    let mut removed_files = 0;
    for path in &plan.stale {
        if fs::remove_file(path).is_ok() {
            removed_files += 1;
        }
    }

    if frontend_changed {
        clear_cef_cache();
    }

    Ok(Report {
        pending_files: 0,
        pending_bytes: 0,
        updated_files,
        removed_files,
    })
}

fn fetch_manifest(client: &Client) -> Result<(String, manifest::Manifest), String> {
    let mut errors = Vec::new();
    for base in MANIFEST_BASES {
        let url = format!("{base}/game.json");
        let result = client
            .get(&url)
            .send()
            .and_then(|r| r.error_for_status())
            .and_then(|r| r.bytes())
            .map_err(|e| e.to_string())
            .and_then(|bytes| manifest::parse(&bytes));
        match result {
            Ok(manifest) => return Ok(((*base).to_owned(), manifest)),
            Err(err) => errors.push(format!("{base}: {err}")),
        }
    }
    Err(format!(
        "Сервер обновлений Arizona недоступен ({})",
        errors.join("; ")
    ))
}

fn ordered_bases(primary: &str) -> Vec<String> {
    let mut bases = vec![primary.to_owned()];
    bases.extend(
        MANIFEST_BASES
            .iter()
            .filter(|b| **b != primary)
            .map(|b| (*b).to_owned()),
    );
    bases
}

/// `discord_game_sdk.dll` lives as `.dll.off` while Discord RPC is off (see `launch`).
/// Keep updating whichever copy exists and restore a missing one as `.off`.
fn resolve_target(game_dir: &Path, file: &GameFile) -> PathBuf {
    let target = game_dir.join(&file.local);
    if file.local == Path::new(DISCORD_DLL) && !target.exists() {
        return game_dir.join(DISCORD_DLL_OFF);
    }
    target
}

fn needs_download(target: &Path, file: &GameFile) -> io::Result<bool> {
    let meta = match fs::metadata(target) {
        Ok(meta) => meta,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(true),
        Err(err) => return Err(err),
    };
    if meta.is_dir() {
        return Err(io::Error::other("на месте файла лежит папка"));
    }
    if file.kind == FileKind::Res {
        return Ok(false);
    }
    if meta.len() != file.size {
        return Ok(true);
    }
    let mtime = meta.modified().ok().and_then(system_time_secs);
    if file.date_change.is_some() && mtime == file.date_change {
        return Ok(false);
    }
    if md5_file(target)? != file.hash {
        return Ok(true);
    }
    if let Some(date_change) = file.date_change {
        let _ = set_mtime(target, date_change);
    }
    Ok(false)
}

fn download_with_retries(
    client: &Client,
    bases: &[String],
    item: &Download,
    downloaded: &AtomicU64,
    abort: &AtomicBool,
) -> Result<(), String> {
    let mut last_error = String::new();
    for attempt in 0..DOWNLOAD_ATTEMPTS {
        if abort.load(Ordering::Relaxed) {
            return Err("отменено".to_owned());
        }
        let base = &bases[attempt % bases.len()];
        let mut counted = 0u64;
        match download_once(client, base, item, downloaded, &mut counted, abort) {
            Ok(()) => return Ok(()),
            Err(DownloadError::Fatal(err)) => return Err(err),
            Err(DownloadError::Retry(err)) => {
                downloaded.fetch_sub(counted, Ordering::Relaxed);
                last_error = err;
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    }
    Err(format!(
        "Не удалось скачать {}: {last_error}",
        item.file.local.display()
    ))
}

enum DownloadError {
    Retry(String),
    Fatal(String),
}

fn download_once(
    client: &Client,
    base: &str,
    item: &Download,
    downloaded: &AtomicU64,
    counted: &mut u64,
    abort: &AtomicBool,
) -> Result<(), DownloadError> {
    let file = &item.file;
    let url = file_url(base, &file.remote).map_err(DownloadError::Fatal)?;
    let temp = temp_path(&item.target);
    if let Some(parent) = item.target.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            DownloadError::Fatal(format!(
                "Не удалось создать папку {}: {e}",
                parent.display()
            ))
        })?;
    }

    let result = (|| {
        let mut response = client
            .get(url)
            .send()
            .and_then(|r| r.error_for_status())
            .map_err(|e| DownloadError::Retry(e.to_string()))?;

        let out = File::create(&temp).map_err(|e| {
            DownloadError::Fatal(format!("Не удалось записать {}: {e}", temp.display()))
        })?;
        let mut writer = BufWriter::with_capacity(BUFFER_SIZE, out);
        let mut hasher = Md5::new();
        let mut buf = vec![0u8; 256 * 1024];
        let mut written = 0u64;
        loop {
            if abort.load(Ordering::Relaxed) {
                return Err(DownloadError::Fatal("отменено".to_owned()));
            }
            let n = response
                .read(&mut buf)
                .map_err(|e| DownloadError::Retry(e.to_string()))?;
            if n == 0 {
                break;
            }
            writer
                .write_all(&buf[..n])
                .map_err(|e| DownloadError::Fatal(format!("Ошибка записи на диск: {e}")))?;
            hasher.update(&buf[..n]);
            written += n as u64;
            *counted += n as u64;
            downloaded.fetch_add(n as u64, Ordering::Relaxed);
        }
        let out = writer
            .into_inner()
            .map_err(|e| DownloadError::Fatal(format!("Ошибка записи на диск: {e}")))?;

        if written != file.size || hex(&hasher.finalize()) != file.hash {
            return Err(DownloadError::Retry(
                "файл пришёл повреждённым (не совпал размер или md5)".to_owned(),
            ));
        }
        if let Some(date_change) = file.date_change {
            let time = secs_to_system_time(date_change);
            let _ = out.set_times(FileTimes::new().set_accessed(time).set_modified(time));
        }
        drop(out);

        fs::rename(&temp, &item.target).map_err(|e| {
            DownloadError::Fatal(format!(
                "Не удалось заменить {}: {e}. Если игра запущена, закрой её и повтори обновление",
                file.local.display()
            ))
        })
    })();

    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

fn file_url(base: &str, remote: &[String]) -> Result<Url, String> {
    let mut url = Url::parse(base).map_err(|e| format!("Неверный адрес сервера {base}: {e}"))?;
    url.path_segments_mut()
        .map_err(|_| format!("Неверный адрес сервера {base}"))?
        .pop_if_empty()
        .push("game")
        .extend(remote);
    Ok(url)
}

fn temp_path(target: &Path) -> PathBuf {
    let mut name = target.file_name().unwrap_or_default().to_os_string();
    name.push(TEMP_SUFFIX);
    target.with_file_name(name)
}

fn is_frontend_file(file: &GameFile) -> bool {
    file.local == Path::new("frontend.zip")
        || file
            .local
            .components()
            .next()
            .is_some_and(|c| c.as_os_str().eq_ignore_ascii_case("frontend"))
}

/// The official launcher drops the game's CEF cache whenever the in-game UI changes.
fn clear_cef_cache() {
    if let Some(local) = dirs::data_local_dir() {
        let cache = local.join("Arizona Games").join("NG").join("cef");
        if cache.is_dir() {
            let _ = fs::remove_dir_all(cache);
        }
    }
}

fn md5_file(path: &Path) -> io::Result<String> {
    let mut reader = BufReader::with_capacity(BUFFER_SIZE, File::open(path)?);
    let mut hasher = Md5::new();
    let mut buf = vec![0u8; BUFFER_SIZE];
    loop {
        let n = reader.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn set_mtime(path: &Path, secs: i64) -> io::Result<()> {
    let time = secs_to_system_time(secs);
    OpenOptions::new()
        .write(true)
        .open(path)?
        .set_times(FileTimes::new().set_accessed(time).set_modified(time))
}

fn modified_secs(path: &Path) -> Option<i64> {
    fs::metadata(path)
        .ok()?
        .modified()
        .ok()
        .and_then(system_time_secs)
}

fn system_time_secs(time: SystemTime) -> Option<i64> {
    let secs = time.duration_since(UNIX_EPOCH).ok()?.as_secs();
    i64::try_from(secs).ok()
}

fn secs_to_system_time(secs: i64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(u64::try_from(secs).unwrap_or(0))
}

struct Throttle {
    last: Instant,
}

impl Throttle {
    fn new() -> Self {
        Self {
            last: Instant::now(),
        }
    }

    fn ready(&mut self) -> bool {
        if self.last.elapsed() >= PROGRESS_INTERVAL {
            self.last = Instant::now();
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_temp_dir(label: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("sb-launcher-test-{label}-{stamp}"));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn game_file(kind: FileKind, local: &str, content: &[u8], date_change: i64) -> GameFile {
        let mut hasher = Md5::new();
        hasher.update(content);
        GameFile {
            kind,
            remote: vec![local.to_owned()],
            local: PathBuf::from(local),
            size: content.len() as u64,
            hash: hex(&hasher.finalize()),
            date_change: Some(date_change),
        }
    }

    #[test]
    fn detects_missing_and_resized_files() {
        let dir = make_temp_dir("update-size");
        let file = game_file(FileKind::File, "a.bin", b"hello", 1_600_000_000);
        let path = dir.join("a.bin");
        assert!(needs_download(&path, &file).unwrap());

        fs::write(&path, b"hello world").unwrap();
        assert!(needs_download(&path, &file).unwrap());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn hashes_on_mtime_mismatch_and_fixes_mtime() {
        let dir = make_temp_dir("update-hash");
        let file = game_file(FileKind::Check, "a.bin", b"hello", 1_600_000_000);
        let path = dir.join("a.bin");

        fs::write(&path, b"hellO").unwrap();
        assert!(needs_download(&path, &file).unwrap());

        fs::write(&path, b"hello").unwrap();
        assert!(!needs_download(&path, &file).unwrap());
        assert_eq!(modified_secs(&path), Some(1_600_000_000));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn res_files_are_downloaded_only_when_missing() {
        let dir = make_temp_dir("update-res");
        let file = game_file(FileKind::Res, "user.ini", b"defaults", 1_600_000_000);
        let path = dir.join("user.ini");
        assert!(needs_download(&path, &file).unwrap());

        fs::write(&path, b"my own settings").unwrap();
        assert!(!needs_download(&path, &file).unwrap());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn keeps_discord_dll_disabled() {
        let dir = make_temp_dir("update-discord");
        let file = game_file(FileKind::File, DISCORD_DLL, b"dll", 1);
        assert_eq!(resolve_target(&dir, &file), dir.join(DISCORD_DLL_OFF));

        fs::write(dir.join(DISCORD_DLL), b"dll").unwrap();
        assert_eq!(resolve_target(&dir, &file), dir.join(DISCORD_DLL));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn builds_escaped_file_urls() {
        let url = file_url(
            "https://pc.az-ins.com/release",
            &["fonts".to_owned(), "Font Awesome 5.ttf".to_owned()],
        )
        .unwrap();
        assert_eq!(
            url.as_str(),
            "https://pc.az-ins.com/release/game/fonts/Font%20Awesome%205.ttf"
        );
    }

    #[test]
    fn detects_frontend_files() {
        let zip = game_file(FileKind::File, "frontend.zip", b"", 1);
        assert!(is_frontend_file(&zip));
        let mut nested = game_file(FileKind::File, "x", b"", 1);
        nested.local = Path::new("frontend").join("index.html");
        assert!(is_frontend_file(&nested));
        let other = game_file(FileKind::File, "arizona.asi", b"", 1);
        assert!(!is_frontend_file(&other));
    }

    #[test]
    fn primary_base_goes_first() {
        let bases = ordered_bases(MANIFEST_BASES[1]);
        assert_eq!(bases[0], MANIFEST_BASES[1]);
        assert_eq!(bases[1], MANIFEST_BASES[0]);
    }
}
