mod config;
mod game_dir;
mod game_update;
mod import_bat;
mod launch;
mod launcher_update;
mod manifest;
mod servers;

use config::{Account, AppConfig};
use game_dir::OfficialLauncherInfo;
use launch::{LaunchRequest, LaunchResult, ProcessTracker};
use serde::Serialize;
use servers::BuiltinServer;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow, WindowEvent};
use tauri_plugin_dialog::{DialogExt, FilePath};

const MAIN_WINDOW_LABEL: &str = "main";
const TRAY_MENU_SHOW: &str = "show";
const TRAY_MENU_QUIT: &str = "quit";
const TRAY_ICON_PNG: &[u8] = include_bytes!("../icons/tray.png");
const PROCESS_EVENT_NAME: &str = "account-process-changed";

struct AppState {
    config: Mutex<AppConfig>,
    official: Mutex<OfficialLauncherInfo>,
    tracker: Arc<ProcessTracker>,
    game_files: Arc<AtomicU8>,
}

const GAME_FILES_IDLE: u8 = 0;
const GAME_FILES_CHECKING: u8 = 1;
/// Files are being replaced: launching the game now would read half-updated files.
const GAME_FILES_UPDATING: u8 = 2;

/// Marks one check or update run; only one may run at a time.
struct GameFilesGuard(Arc<AtomicU8>);

impl GameFilesGuard {
    fn acquire(flag: &Arc<AtomicU8>, mode: u8) -> Result<Self, String> {
        flag.compare_exchange(GAME_FILES_IDLE, mode, Ordering::SeqCst, Ordering::SeqCst)
            .map_err(|_| "Проверка файлов игры уже идёт".to_owned())?;
        Ok(Self(Arc::clone(flag)))
    }
}

impl Drop for GameFilesGuard {
    fn drop(&mut self) {
        self.0.store(GAME_FILES_IDLE, Ordering::SeqCst);
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BootstrapState {
    config: AppConfig,
    resolved_game_dir: Option<String>,
    servers: Vec<BuiltinServer>,
    running: HashMap<String, u32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SaveAccountResponse {
    account: Account,
    accounts: Vec<Account>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportBatReport {
    imported: usize,
    skipped: usize,
    errors: Vec<String>,
    accounts: Vec<Account>,
    resolved_game_dir: Option<String>,
}

fn lock_config<'a>(
    state: &'a State<'_, AppState>,
) -> Result<std::sync::MutexGuard<'a, AppConfig>, String> {
    state
        .config
        .lock()
        .map_err(|_| "Внутренняя ошибка блокировки конфига".to_owned())
}

fn lock_official<'a>(
    state: &'a State<'_, AppState>,
) -> Result<std::sync::MutexGuard<'a, OfficialLauncherInfo>, String> {
    state
        .official
        .lock()
        .map_err(|_| "Внутренняя ошибка блокировки настроек официального лаунчера".to_owned())
}

fn resolve_picked_game_dir(raw: PathBuf) -> Option<PathBuf> {
    if game_dir::is_valid_game_dir(&raw) {
        return Some(raw);
    }
    let nested = raw.join("arizona");
    if game_dir::is_valid_game_dir(&nested) {
        return Some(nested);
    }
    let nested_bin = raw.join("bin").join("arizona");
    if game_dir::is_valid_game_dir(&nested_bin) {
        return Some(nested_bin);
    }
    None
}

fn file_path_to_pathbuf(fp: FilePath) -> Option<PathBuf> {
    fp.into_path().ok()
}

#[tauri::command]
fn get_bootstrap_state(state: State<'_, AppState>) -> Result<BootstrapState, String> {
    let cfg = lock_config(&state)?.clone();
    let official = lock_official(&state)?.clone();
    let resolved = game_dir::resolve_game_dir(cfg.game_dir.as_deref(), &official)
        .map(|p| p.to_string_lossy().into_owned());

    Ok(BootstrapState {
        config: cfg,
        resolved_game_dir: resolved,
        servers: servers::BUILTIN_SERVERS.to_vec(),
        running: state.tracker.running_map(),
    })
}

#[tauri::command]
fn set_close_on_launch(enabled: bool, state: State<'_, AppState>) -> Result<(), String> {
    let mut cfg = lock_config(&state)?;
    let updated = AppConfig {
        close_on_launch: enabled,
        ..cfg.clone()
    };
    config::save_config(&updated)?;
    *cfg = updated;
    Ok(())
}

#[tauri::command]
fn set_window_transparency(
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let mut cfg = lock_config(&state)?;
    let updated = AppConfig {
        transparent_window: enabled,
        ..cfg.clone()
    };
    config::save_config(&updated)?;
    *cfg = updated;

    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        apply_window_backdrop(&window, enabled);
    }
    Ok(())
}

#[tauri::command]
fn set_game_dir(path: String, state: State<'_, AppState>) -> Result<String, String> {
    let candidate = PathBuf::from(path.trim());
    let resolved = resolve_picked_game_dir(candidate).ok_or_else(|| {
        "В выбранной папке не найдена игра (gta_sa.exe). Укажи папку bin\\arizona".to_owned()
    })?;
    let resolved_str = resolved.to_string_lossy().into_owned();

    let mut cfg = lock_config(&state)?;
    let updated = AppConfig {
        game_dir: Some(resolved_str.clone()),
        ..cfg.clone()
    };
    config::save_config(&updated)?;
    *cfg = updated;
    Ok(resolved_str)
}

#[tauri::command]
async fn pick_game_dir(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    let app_for_dialog = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app_for_dialog
            .dialog()
            .file()
            .set_title("Выбери папку игры Arizona (bin\\arizona)")
            .blocking_pick_folder()
    })
    .await
    .map_err(|e| format!("Ошибка диалога выбора папки: {e}"))?;

    let Some(file_path) = picked else {
        return Ok(None);
    };
    let Some(path) = file_path_to_pathbuf(file_path) else {
        return Err("Не удалось получить путь выбранной папки".to_owned());
    };

    set_game_dir(path.to_string_lossy().into_owned(), state).map(Some)
}

#[tauri::command]
fn save_account(
    account: Account,
    state: State<'_, AppState>,
) -> Result<SaveAccountResponse, String> {
    let mut cfg = lock_config(&state)?;
    let saved = cfg.upsert_account(account)?;
    config::save_config(&cfg)?;
    Ok(SaveAccountResponse {
        account: saved,
        accounts: cfg.accounts.clone(),
    })
}

#[tauri::command]
fn delete_account(id: String, state: State<'_, AppState>) -> Result<Vec<Account>, String> {
    let mut cfg = lock_config(&state)?;
    cfg.delete_account(&id);
    config::save_config(&cfg)?;
    Ok(cfg.accounts.clone())
}

#[tauri::command]
fn reorder_accounts(
    ordered_ids: Vec<String>,
    state: State<'_, AppState>,
) -> Result<Vec<Account>, String> {
    let mut cfg = lock_config(&state)?;
    cfg.reorder_accounts(&ordered_ids);
    config::save_config(&cfg)?;
    Ok(cfg.accounts.clone())
}

#[tauri::command]
fn set_account_rpc(
    id: String,
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<Vec<Account>, String> {
    let mut cfg = lock_config(&state)?;
    if cfg.set_rpc(&id, enabled).is_none() {
        return Err("Аккаунт не найден".to_owned());
    }
    config::save_config(&cfg)?;
    Ok(cfg.accounts.clone())
}

fn is_bat_extension(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("bat") || ext.eq_ignore_ascii_case("cmd"))
}

fn expand_bat_paths(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut expanded = Vec::new();
    for path in paths {
        if path.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&path) {
                for entry in entries.flatten() {
                    let child = entry.path();
                    if child.is_file() && is_bat_extension(&child) {
                        expanded.push(child);
                    }
                }
            }
        } else if path.is_file() && is_bat_extension(&path) {
            expanded.push(path);
        }
    }
    expanded
}

fn import_bat_path_list(
    raw_paths: Vec<PathBuf>,
    state: &State<'_, AppState>,
) -> Result<ImportBatReport, String> {
    let paths = expand_bat_paths(raw_paths);
    if paths.is_empty() {
        return Err("Перетащи один или несколько .bat-файлов запуска".to_owned());
    }

    let mut cfg = lock_config(state)?;
    let official = lock_official(state)?.clone();
    let mut imported = 0usize;
    let mut skipped = 0usize;
    let mut errors = Vec::new();

    for path in paths {
        let file_label = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());

        match import_bat::parse_bat_file(&path) {
            Ok(parsed) => {
                if cfg.game_dir.is_none() {
                    if let Some(dir) = parsed.detected_game_dir.and_then(resolve_picked_game_dir) {
                        cfg.game_dir = Some(dir.to_string_lossy().into_owned());
                    }
                }

                let is_dup = cfg.accounts.iter().any(|existing| {
                    existing.nick.eq_ignore_ascii_case(&parsed.account.nick)
                        && existing.server == parsed.account.server
                        && existing.host == parsed.account.host
                });

                if is_dup {
                    skipped += 1;
                } else {
                    cfg.upsert_account(parsed.account)?;
                    imported += 1;
                }
            }
            Err(err) => errors.push(format!("{file_label}: {err}")),
        }
    }

    if imported > 0 || cfg.game_dir.is_some() {
        config::save_config(&cfg)?;
    }

    let resolved_game_dir = game_dir::resolve_game_dir(cfg.game_dir.as_deref(), &official)
        .map(|p| p.to_string_lossy().into_owned());

    Ok(ImportBatReport {
        imported,
        skipped,
        errors,
        accounts: cfg.accounts.clone(),
        resolved_game_dir,
    })
}

#[tauri::command]
async fn import_bat_files(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<ImportBatReport>, String> {
    let app_for_dialog = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app_for_dialog
            .dialog()
            .file()
            .set_title("Выбери .bat-файлы для импорта аккаунтов")
            .add_filter("Скрипты запуска (.bat)", &["bat", "cmd"])
            .blocking_pick_files()
    })
    .await
    .map_err(|e| format!("Ошибка диалога выбора файлов: {e}"))?;

    let Some(files) = picked else {
        return Ok(None);
    };

    let paths: Vec<PathBuf> = files.into_iter().filter_map(file_path_to_pathbuf).collect();
    import_bat_path_list(paths, &state).map(Some)
}

#[tauri::command]
fn import_bat_paths(
    paths: Vec<String>,
    state: State<'_, AppState>,
) -> Result<ImportBatReport, String> {
    let path_bufs = paths.into_iter().map(PathBuf::from).collect();
    import_bat_path_list(path_bufs, &state)
}

/// Game folder and graphics variant for a manifest check.
fn game_update_context(state: &State<'_, AppState>) -> Result<(PathBuf, bool), String> {
    let cfg = lock_config(state)?.clone();
    let official = lock_official(state)?.clone();
    let dir = game_dir::resolve_game_dir(cfg.game_dir.as_deref(), &official)
        .ok_or_else(|| "Папка игры не найдена. Укажи путь к bin\\arizona".to_owned())?;
    // The official launcher may change this setting while we run, so re-read it.
    let new_graphics = game_dir::read_official_launcher_info()
        .new_graphics
        .unwrap_or_else(|| {
            cfg.accounts.is_empty() || cfg.accounts.iter().any(|a| a.flags.new_graphics)
        });
    Ok((dir, new_graphics))
}

fn progress_emitter(app: AppHandle) -> impl Fn(game_update::Progress) {
    move |progress| {
        let _ = app.emit(game_update::PROGRESS_EVENT, progress);
    }
}

#[tauri::command]
async fn check_game_files(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<game_update::Report, String> {
    let (dir, new_graphics) = game_update_context(&state)?;
    let guard = GameFilesGuard::acquire(&state.game_files, GAME_FILES_CHECKING)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = guard;
        let client = game_update::http_client()?;
        let progress = progress_emitter(app);
        game_update::check(&client, &dir, new_graphics, &progress).map(|plan| plan.report())
    })
    .await
    .map_err(|e| format!("Проверка файлов игры прервалась: {e}"))?
}

#[tauri::command]
async fn update_game_files(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<game_update::Report, String> {
    let (dir, new_graphics) = game_update_context(&state)?;
    if !state.tracker.running_map().is_empty() {
        return Err(
            "Закрой окна игры перед обновлением: запущенная игра держит свои файлы".to_owned(),
        );
    }
    let guard = GameFilesGuard::acquire(&state.game_files, GAME_FILES_UPDATING)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = guard;
        let client = game_update::http_client()?;
        let progress = progress_emitter(app);
        let plan = game_update::check(&client, &dir, new_graphics, &progress)?;
        game_update::apply(&client, plan, &progress)
    })
    .await
    .map_err(|e| format!("Обновление игры прервалось: {e}"))?
}

#[tauri::command]
fn launch_account(
    app: AppHandle,
    request: LaunchRequest,
    state: State<'_, AppState>,
) -> Result<LaunchResult, String> {
    if state.game_files.load(Ordering::SeqCst) == GAME_FILES_UPDATING {
        return Err("Дождись окончания обновления игры".to_owned());
    }
    let cfg = lock_config(&state)?.clone();
    let official = lock_official(&state)?.clone();

    let resolved_dir = game_dir::resolve_game_dir(cfg.game_dir.as_deref(), &official)
        .ok_or_else(|| "Папка игры не найдена. Укажи путь к bin\\arizona".to_owned())?;

    let fallback_uid = cfg
        .default_user_id
        .as_deref()
        .or(official.fprint.as_deref());

    let app_handle = app.clone();
    let result = launch::spawn_game(
        &resolved_dir,
        &request,
        fallback_uid,
        &state.tracker,
        move |payload| {
            let _ = app_handle.emit(PROCESS_EVENT_NAME, payload);
        },
    )?;
    if cfg.close_on_launch {
        if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
            let _ = window.hide();
        }
    }
    Ok(result)
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn toggle_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        let visible = window.is_visible().unwrap_or(false);
        let minimized = window.is_minimized().unwrap_or(false);
        if visible && !minimized {
            let _ = window.hide();
        } else {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
        }
    }
}

#[cfg(target_os = "windows")]
fn apply_window_backdrop(window: &WebviewWindow, transparent: bool) {
    use window_vibrancy::{apply_acrylic, apply_mica, clear_acrylic, clear_mica};
    use windows_sys::Win32::Graphics::Dwm::{
        DwmEnableBlurBehindWindow, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
        DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DWM_BB_ENABLE,
        DWM_BLURBEHIND,
    };
    use windows_sys::Win32::UI::Controls::MARGINS;

    let _ = window.set_theme(Some(tauri::Theme::Dark));

    if let Ok(hwnd) = window.hwnd() {
        let raw_hwnd = hwnd.0;
        unsafe {
            // Clear tao's legacy empty blur-behind region so Win11 DWM backdrop renders.
            let bb = DWM_BLURBEHIND {
                dwFlags: DWM_BB_ENABLE,
                fEnable: 0,
                hRgnBlur: std::ptr::null_mut(),
                fTransitionOnMaximized: 0,
            };
            let _ = DwmEnableBlurBehindWindow(raw_hwnd, &bb);

            // Negative margins extend the glass across the entire client area.
            let margin = if transparent { -1 } else { 0 };
            let margins = MARGINS {
                cxLeftWidth: margin,
                cxRightWidth: margin,
                cyTopHeight: margin,
                cyBottomHeight: margin,
            };
            let _ = DwmExtendFrameIntoClientArea(raw_hwnd, &margins);

            let dark: u32 = 1;
            let _ = DwmSetWindowAttribute(
                raw_hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                &dark as *const _ as *const _,
                std::mem::size_of::<u32>() as u32,
            );

            let corner = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                raw_hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                &corner as *const _ as *const _,
                std::mem::size_of_val(&corner) as u32,
            );
        }
    }

    if transparent {
        if apply_acrylic(window, Some((22, 21, 19, 140))).is_err() {
            let _ = apply_mica(window, Some(true));
        }
    } else {
        let _ = clear_acrylic(window);
        let _ = clear_mica(window);
    }
}

#[cfg(not(target_os = "windows"))]
fn apply_window_backdrop(_window: &WebviewWindow, _transparent: bool) {}

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, TRAY_MENU_SHOW, "Открыть", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, TRAY_MENU_QUIT, "Выход", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show_item, &quit_item])?;
    let icon = Image::from_bytes(TRAY_ICON_PNG)?;

    TrayIconBuilder::new()
        .icon(icon)
        .tooltip("SB Launcher")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            TRAY_MENU_SHOW => show_main_window(app),
            TRAY_MENU_QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_main_window(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_config = config::load_config().unwrap_or_default();
    let transparent_window = initial_config.transparent_window;
    let check_launcher_updates = initial_config.check_updates_on_start;
    let official_info = game_dir::read_official_launcher_info();

    let state = AppState {
        config: Mutex::new(initial_config),
        official: Mutex::new(official_info),
        tracker: Arc::new(ProcessTracker::default()),
        game_files: Arc::new(AtomicU8::new(GAME_FILES_IDLE)),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .manage(state)
        .manage(launcher_update::LauncherUpdateState::default())
        .invoke_handler(tauri::generate_handler![
            get_bootstrap_state,
            set_close_on_launch,
            set_window_transparency,
            set_game_dir,
            pick_game_dir,
            save_account,
            delete_account,
            reorder_accounts,
            set_account_rpc,
            import_bat_files,
            import_bat_paths,
            launch_account,
            check_game_files,
            update_game_files,
            launcher_update::check_launcher_update,
            launcher_update::install_launcher_update,
        ])
        .setup(move |app| {
            if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
                apply_window_backdrop(&window, transparent_window);
            }
            setup_tray(app.handle())?;
            if cfg!(all(windows, not(debug_assertions))) && check_launcher_updates {
                launcher_update::start(app.handle().clone());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == MAIN_WINDOW_LABEL {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("failed to run SB Launcher");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_icon_decodes_at_expected_size() {
        let icon = Image::from_bytes(TRAY_ICON_PNG).expect("tray PNG must decode");
        assert_eq!(icon.width(), 32);
        assert_eq!(icon.height(), 32);
    }

    #[test]
    fn expands_dropped_bat_files_and_folders() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("sb-launcher-drop-{stamp}"));
        std::fs::create_dir_all(&dir).unwrap();
        let bat = dir.join("acc1.bat");
        let cmd = dir.join("acc2.cmd");
        let txt = dir.join("notes.txt");
        std::fs::write(&bat, b"").unwrap();
        std::fs::write(&cmd, b"").unwrap();
        std::fs::write(&txt, b"").unwrap();

        let expanded = expand_bat_paths(vec![dir.clone()]);
        assert_eq!(expanded.len(), 2);
        assert!(expanded.contains(&bat));
        assert!(expanded.contains(&cmd));
        assert!(!expanded.contains(&txt));

        let single = expand_bat_paths(vec![bat.clone(), txt.clone()]);
        assert_eq!(single, vec![bat]);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
