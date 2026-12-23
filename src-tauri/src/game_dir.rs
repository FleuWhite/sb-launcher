use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

/// Executable lookup order matching the official Arizona Games Launcher.
pub const GAME_EXECUTABLES: &[&str] = &["enb.exe", "gta-sa.exe", "gtasa.exe", "gta_sa.exe"];

#[derive(Debug, Default, Clone)]
pub struct OfficialLauncherInfo {
    pub fprint: Option<String>,
    pub game_dir: Option<PathBuf>,
    /// `arizona.options[newGraphics]`: picks the `future` file variants in the manifest.
    pub new_graphics: Option<bool>,
}

/// Returns the path to the official launcher's settings.json (read-only).
pub fn official_settings_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("arizona-launcher").join("settings.json"))
}

/// Returns the default installation folder of Arizona RP inside the official launcher.
pub fn default_official_game_dir() -> Option<PathBuf> {
    dirs::data_local_dir().map(|dir| {
        dir.join("Programs")
            .join("Arizona Games Launcher")
            .join("bin")
            .join("arizona")
    })
}

/// Finds the first existing game executable inside `dir` in official priority order.
pub fn find_game_executable(dir: &Path) -> Option<PathBuf> {
    for exe in GAME_EXECUTABLES {
        let candidate = dir.join(exe);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

/// Checks whether `dir` looks like a valid Arizona game folder.
pub fn is_valid_game_dir(dir: &Path) -> bool {
    dir.is_dir() && find_game_executable(dir).is_some()
}

/// Reads `fprint` and any configured Arizona game directory from the official launcher's
/// `settings.json` without modifying it.
pub fn read_official_launcher_info() -> OfficialLauncherInfo {
    let Some(path) = official_settings_path() else {
        return OfficialLauncherInfo::default();
    };
    read_official_launcher_info_from(&path)
}

pub fn read_official_launcher_info_from(path: &Path) -> OfficialLauncherInfo {
    let Ok(raw) = fs::read_to_string(path) else {
        return OfficialLauncherInfo::default();
    };
    let Ok(json) = serde_json::from_str::<Value>(&raw) else {
        return OfficialLauncherInfo::default();
    };

    let fprint = json
        .get("fprint")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    let game_dir = extract_game_dir_from_settings(&json);

    let new_graphics = json
        .pointer("/arizona/options")
        .and_then(Value::as_array)
        .and_then(|options| {
            options
                .iter()
                .find(|o| o.get("id").and_then(Value::as_str) == Some("newGraphics"))
        })
        .and_then(|o| o.get("value"))
        .and_then(Value::as_bool);

    OfficialLauncherInfo {
        fprint,
        game_dir,
        new_graphics,
    }
}

fn extract_game_dir_from_settings(json: &Value) -> Option<PathBuf> {
    let candidates = [
        json.pointer("/arizona/gamePath"),
        json.pointer("/arizona/path"),
        json.pointer("/arizona/installPath"),
        json.pointer("/arizona/binPath"),
        json.get("gamePath"),
        json.get("binPath"),
    ];

    for candidate in candidates.into_iter().flatten() {
        if let Some(raw_path) = candidate.as_str() {
            let trimmed = raw_path.trim();
            if trimmed.is_empty() {
                continue;
            }
            let path = PathBuf::from(trimmed);
            if is_valid_game_dir(&path) {
                return Some(path);
            }
            let nested = path.join("arizona");
            if is_valid_game_dir(&nested) {
                return Some(nested);
            }
            let nested_bin = path.join("bin").join("arizona");
            if is_valid_game_dir(&nested_bin) {
                return Some(nested_bin);
            }
        }
    }

    None
}

/// Resolves the best available game directory:
/// 1. User-configured directory (if valid),
/// 2. Path recorded in the official launcher's `settings.json` (if valid),
/// 3. Default `%LOCALAPPDATA%\Programs\Arizona Games Launcher\bin\arizona` (if valid).
pub fn resolve_game_dir(
    configured: Option<&str>,
    official: &OfficialLauncherInfo,
) -> Option<PathBuf> {
    if let Some(raw) = configured {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            let path = PathBuf::from(trimmed);
            if is_valid_game_dir(&path) {
                return Some(path);
            }
        }
    }

    if let Some(path) = &official.game_dir {
        if is_valid_game_dir(path) {
            return Some(path.clone());
        }
    }

    if let Some(default_dir) = default_official_game_dir() {
        if is_valid_game_dir(&default_dir) {
            return Some(default_dir);
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(label: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("sb-launcher-test-{label}-{stamp}"));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    #[test]
    fn picks_executable_in_official_priority_order() {
        let dir = make_temp_dir("exe-order");
        fs::write(dir.join("gta_sa.exe"), b"").unwrap();
        assert_eq!(
            find_game_executable(&dir).unwrap().file_name().unwrap(),
            "gta_sa.exe"
        );

        fs::write(dir.join("gtasa.exe"), b"").unwrap();
        assert_eq!(
            find_game_executable(&dir).unwrap().file_name().unwrap(),
            "gtasa.exe"
        );

        fs::write(dir.join("enb.exe"), b"").unwrap();
        assert_eq!(
            find_game_executable(&dir).unwrap().file_name().unwrap(),
            "enb.exe"
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_fprint_and_game_dir_from_official_settings() {
        let dir = make_temp_dir("official-settings");
        let game = dir.join("bin").join("arizona");
        fs::create_dir_all(&game).unwrap();
        fs::write(game.join("gta_sa.exe"), b"").unwrap();

        let settings = dir.join("settings.json");
        let payload = serde_json::json!({
            "fprint": "dummy-fprint-1234",
            "arizona": {
                "gamePath": dir.to_string_lossy(),
                "options": [
                    {"id": "autoLogin", "value": true},
                    {"id": "newGraphics", "value": false}
                ]
            }
        });
        fs::write(&settings, payload.to_string()).unwrap();

        let info = read_official_launcher_info_from(&settings);
        assert_eq!(info.fprint.as_deref(), Some("dummy-fprint-1234"));
        assert_eq!(info.game_dir.as_deref(), Some(game.as_path()));
        assert_eq!(info.new_graphics, Some(false));

        let _ = fs::remove_dir_all(&dir);
    }
}
