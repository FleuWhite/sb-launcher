use crate::config::{validate_nick, LaunchFlags};
use crate::game_dir;
use crate::import_bat::split_cmd_tokens;
use crate::servers;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::process::{Child, Command};
use std::sync::{Arc, Mutex};

pub const DISCORD_DLL: &str = "discord_game_sdk.dll";
pub const DISCORD_DLL_OFF: &str = "discord_game_sdk.dll.off";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchRequest {
    pub account_id: String,
    pub nick: String,
    #[serde(default)]
    pub server: Option<u16>,
    #[serde(default)]
    pub host: Option<String>,
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default = "default_memory")]
    pub memory: u32,
    #[serde(default)]
    pub discord_rpc: bool,
    #[serde(default = "default_true")]
    pub windowed: bool,
    #[serde(default)]
    pub flags: LaunchFlags,
    #[serde(default = "default_cdn")]
    pub cdn: String,
    #[serde(default)]
    pub user_id: Option<String>,
    #[serde(default)]
    pub extra_args: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessEventPayload {
    pub account_id: String,
    pub running: bool,
    pub pid: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchResult {
    pub pid: u32,
    pub exe: String,
    pub args: Vec<String>,
}

#[derive(Default)]
pub struct ProcessTracker {
    running: Mutex<HashMap<String, u32>>,
    launch_lock: Mutex<()>,
}

impl ProcessTracker {
    pub fn running_map(&self) -> HashMap<String, u32> {
        self.running
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    pub fn is_running(&self, account_id: &str) -> bool {
        self.running
            .lock()
            .map(|guard| guard.contains_key(account_id))
            .unwrap_or(false)
    }

    pub fn mark_running(&self, account_id: String, pid: u32) {
        if let Ok(mut guard) = self.running.lock() {
            guard.insert(account_id, pid);
        }
    }

    pub fn mark_stopped(&self, account_id: &str, pid: u32) {
        if let Ok(mut guard) = self.running.lock() {
            if guard.get(account_id) == Some(&pid) {
                guard.remove(account_id);
            }
        }
    }

    pub fn lock_launch(&self) -> std::sync::MutexGuard<'_, ()> {
        self.launch_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn default_memory() -> u32 {
    4096
}

fn default_true() -> bool {
    true
}

fn default_cdn() -> String {
    "0,0,0".to_owned()
}

pub fn resolve_endpoint(request: &LaunchRequest) -> Result<(String, u16), String> {
    if let Some(host) = request
        .host
        .as_deref()
        .map(str::trim)
        .filter(|h| !h.is_empty())
    {
        return Ok((host.to_owned(), request.port.unwrap_or(7777)));
    }

    if let Some(number) = request.server {
        if let Some(srv) = servers::find_by_number(number) {
            return Ok((srv.host.to_owned(), request.port.unwrap_or(srv.port)));
        }
        return Err(format!("Неизвестный номер сервера: {number}"));
    }

    Err("Не указан сервер для запуска".to_owned())
}

pub fn build_launch_args(
    request: &LaunchRequest,
    resolved_user_id: Option<&str>,
) -> Result<Vec<String>, String> {
    let nick = validate_nick(&request.nick)?;
    let (host, port) = resolve_endpoint(request)?;
    let memory = if request.memory == 0 {
        4096
    } else {
        request.memory
    };
    let cdn = if request.cdn.trim().is_empty() {
        "0,0,0"
    } else {
        request.cdn.trim()
    };

    let mut args = vec![
        "-c".to_owned(),
        "-h".to_owned(),
        host,
        "-p".to_owned(),
        port.to_string(),
        "-n".to_owned(),
        nick,
        "-mem".to_owned(),
        memory.to_string(),
        "-window".to_owned(),
    ];

    if !request.windowed {
        args.push("-modern_scale".to_owned());
    }

    let f = &request.flags;
    if f.autologin {
        args.push("-x".to_owned());
    }
    if f.widescreen {
        args.push("-widescreen".to_owned());
    }
    if f.preload {
        args.push("-ldo".to_owned());
    }
    if f.new_graphics {
        args.push("-trees_new".to_owned());
    }
    if f.graphics {
        args.push("-graphics".to_owned());
    }
    if f.low_pc {
        args.push("-t".to_owned());
    }
    if f.cef_dirty_rects {
        args.push("-cef_dirty_rects".to_owned());
    }
    if f.auth_cef {
        args.push("-auth_cef_enable".to_owned());
    }
    if f.grass {
        args.push("-enable_grass".to_owned());
    }
    if f.new_grass {
        args.push("-enable_new_grass".to_owned());
    }
    if f.old_resolution {
        args.push("-16bpp".to_owned());
    }
    if f.hdr {
        args.push("-allow_hdr".to_owned());
    }

    args.push("-arizona".to_owned());

    let effective_uid = request
        .user_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or(resolved_user_id.map(str::trim).filter(|s| !s.is_empty()));

    if let Some(uid) = effective_uid {
        args.push("-userId".to_owned());
        args.push(uid.to_owned());
    }

    args.push("-cdn".to_owned());
    args.push(cdn.to_owned());

    if !request.extra_args.trim().is_empty() {
        args.extend(split_cmd_tokens(&request.extra_args));
    }

    Ok(args)
}

/// Toggles `discord_game_sdk.dll` <-> `discord_game_sdk.dll.off` in `game_dir`.
pub fn prepare_discord_rpc(game_dir: &Path, enabled: bool) -> Result<(), String> {
    let dll = game_dir.join(DISCORD_DLL);
    let off = game_dir.join(DISCORD_DLL_OFF);

    if enabled {
        if !dll.exists() && off.exists() {
            fs::rename(&off, &dll).map_err(|e| {
                format!("Не удалось вернуть {DISCORD_DLL} для включения Discord RPC: {e}")
            })?;
        }
    } else if dll.exists() {
        if off.exists() {
            let _ = fs::remove_file(&off);
        }
        fs::rename(&dll, &off).map_err(|e| {
            format!(
                "Не удалось отключить Discord RPC (переименовать {DISCORD_DLL}; возможно, файл занят другим окном): {e}"
            )
        })?;
    }

    Ok(())
}

/// Applies the known GameUX registry tweak on Windows so GTA SA does not hang on launch.
#[cfg(target_os = "windows")]
fn apply_gameux_fix() {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok((key, _)) = hkcu.create_subkey(
        r"Software\Classes\Local Settings\Software\Microsoft\Windows\GameUX\ServiceLocation",
    ) {
        let _ = key.set_value("Games", &"");
    }
}

#[cfg(not(target_os = "windows"))]
fn apply_gameux_fix() {}

/// Spawns the game process without terminating any existing GTA windows.
pub fn spawn_game<F>(
    game_dir: &Path,
    request: &LaunchRequest,
    fallback_user_id: Option<&str>,
    tracker: &Arc<ProcessTracker>,
    on_state_change: F,
) -> Result<LaunchResult, String>
where
    F: Fn(ProcessEventPayload) + Send + Sync + 'static,
{
    if tracker.is_running(&request.account_id) {
        return Err("Этот аккаунт уже запущен".to_owned());
    }

    let exe = game_dir::find_game_executable(game_dir).ok_or_else(|| {
        format!(
            "В папке {} не найден исполняемый файл игры (gta_sa.exe)",
            game_dir.display()
        )
    })?;

    let args = build_launch_args(request, fallback_user_id)?;

    let mut child: Child = {
        let _guard = tracker.lock_launch();
        prepare_discord_rpc(game_dir, request.discord_rpc)?;
        apply_gameux_fix();

        Command::new(&exe)
            .args(&args)
            .current_dir(game_dir)
            .spawn()
            .map_err(|e| format!("Не удалось запустить {}: {e}", exe.display()))?
    };

    let pid = child.id();
    let account_id = request.account_id.clone();
    tracker.mark_running(account_id.clone(), pid);
    on_state_change(ProcessEventPayload {
        account_id: account_id.clone(),
        running: true,
        pid: Some(pid),
    });

    let tracker_clone = Arc::clone(tracker);
    std::thread::spawn(move || {
        let _ = child.wait();
        tracker_clone.mark_stopped(&account_id, pid);
        on_state_change(ProcessEventPayload {
            account_id,
            running: false,
            pid: None,
        });
    });

    Ok(LaunchResult {
        pid,
        exe: exe.to_string_lossy().into_owned(),
        args,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(label: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("sb-launcher-launch-{label}-{stamp}"));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn builds_official_launch_arguments() {
        let req = LaunchRequest {
            account_id: "a1".to_owned(),
            nick: "Alex_Mercer".to_owned(),
            server: Some(32),
            host: None,
            port: None,
            memory: 4096,
            discord_rpc: false,
            windowed: true,
            flags: LaunchFlags {
                widescreen: true,
                autologin: true,
                new_graphics: true,
                new_grass: true,
                graphics: true,
                ..LaunchFlags::default()
            },
            cdn: "0,0,0".to_owned(),
            user_id: None,
            extra_args: "--remote-debugging-port=9222".to_owned(),
        };

        let args = build_launch_args(&req, Some("dummy-fprint")).unwrap();
        assert_eq!(
            args,
            vec![
                "-c",
                "-h",
                "space.arizona-rp.com",
                "-p",
                "7777",
                "-n",
                "Alex_Mercer",
                "-mem",
                "4096",
                "-window",
                "-x",
                "-widescreen",
                "-trees_new",
                "-graphics",
                "-enable_new_grass",
                "-arizona",
                "-userId",
                "dummy-fprint",
                "-cdn",
                "0,0,0",
                "--remote-debugging-port=9222",
            ]
        );
    }

    #[test]
    fn adds_modern_scale_when_not_windowed() {
        let req = LaunchRequest {
            account_id: "a2".to_owned(),
            nick: "Elena_Vance".to_owned(),
            server: Some(33),
            host: None,
            port: None,
            memory: 2048,
            discord_rpc: true,
            windowed: false,
            flags: LaunchFlags {
                widescreen: false,
                autologin: false,
                new_graphics: false,
                new_grass: false,
                ..LaunchFlags::default()
            },
            cdn: "0,0,0".to_owned(),
            user_id: Some("override-uid".to_owned()),
            extra_args: String::new(),
        };

        let args = build_launch_args(&req, Some("fallback-uid")).unwrap();
        assert!(args.contains(&"-window".to_owned()));
        assert!(args.contains(&"-modern_scale".to_owned()));
        assert!(args.contains(&"override-uid".to_owned()));
        assert!(!args.contains(&"fallback-uid".to_owned()));
    }

    #[test]
    fn toggles_discord_dll_back_and_forth() {
        let dir = make_temp_dir("discord-rpc");
        let dll = dir.join(DISCORD_DLL);
        let off = dir.join(DISCORD_DLL_OFF);
        fs::write(&dll, b"dummy-dll").unwrap();

        prepare_discord_rpc(&dir, false).unwrap();
        assert!(!dll.exists());
        assert!(off.exists());

        prepare_discord_rpc(&dir, true).unwrap();
        assert!(dll.exists());
        assert!(!off.exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
