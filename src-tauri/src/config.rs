use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LaunchFlags {
    #[serde(default = "default_true")]
    pub widescreen: bool,
    #[serde(default = "default_true")]
    pub autologin: bool,
    #[serde(default = "default_true")]
    pub new_graphics: bool,
    #[serde(default = "default_true")]
    pub new_grass: bool,
    #[serde(default)]
    pub preload: bool,
    #[serde(default)]
    pub low_pc: bool,
    #[serde(default)]
    pub cef_dirty_rects: bool,
    #[serde(default)]
    pub auth_cef: bool,
    #[serde(default)]
    pub grass: bool,
    #[serde(default)]
    pub old_resolution: bool,
    #[serde(default)]
    pub hdr: bool,
    #[serde(default)]
    pub graphics: bool,
}

impl Default for LaunchFlags {
    fn default() -> Self {
        Self {
            widescreen: true,
            autologin: true,
            new_graphics: true,
            new_grass: true,
            preload: false,
            low_pc: false,
            cef_dirty_rects: false,
            auth_cef: false,
            grass: false,
            old_resolution: false,
            hdr: false,
            graphics: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    #[serde(default = "new_account_id")]
    pub id: String,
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
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    #[serde(default)]
    pub game_dir: Option<String>,
    #[serde(default)]
    pub default_user_id: Option<String>,
    #[serde(default)]
    pub close_on_launch: bool,
    #[serde(default = "default_true")]
    pub transparent_window: bool,
    #[serde(default = "default_true")]
    pub check_updates_on_start: bool,
    #[serde(default)]
    pub accounts: Vec<Account>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            game_dir: None,
            default_user_id: None,
            close_on_launch: false,
            transparent_window: true,
            check_updates_on_start: true,
            accounts: Vec::new(),
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_memory() -> u32 {
    4096
}

fn default_cdn() -> String {
    "0,0,0".to_owned()
}

pub fn new_account_id() -> String {
    Uuid::new_v4().to_string()
}

/// Returns `%APPDATA%\arz-sb-launcher\config.json`.
pub fn config_path() -> Result<PathBuf, String> {
    let base = dirs::config_dir()
        .ok_or_else(|| "Не удалось определить папку %APPDATA% для конфига".to_owned())?;
    Ok(base.join("arz-sb-launcher").join("config.json"))
}

pub fn load_config() -> Result<AppConfig, String> {
    let path = config_path()?;
    load_config_from(&path)
}

pub fn load_config_from(path: &Path) -> Result<AppConfig, String> {
    if !path.exists() {
        return Ok(AppConfig::default());
    }
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("Не удалось прочитать конфиг {}: {e}", path.display()))?;
    serde_json::from_str::<AppConfig>(&raw)
        .map_err(|e| format!("Ошибка формата конфига {}: {e}", path.display()))
}

pub fn save_config(config: &AppConfig) -> Result<(), String> {
    let path = config_path()?;
    save_config_to(&path, config)
}

pub fn save_config_to(path: &Path, config: &AppConfig) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Не удалось создать папку конфига: {e}"))?;
    }
    let serialized = serde_json::to_string_pretty(config)
        .map_err(|e| format!("Не удалось сериализовать конфиг: {e}"))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serialized)
        .map_err(|e| format!("Не удалось записать временный конфиг: {e}"))?;
    fs::rename(&tmp, path).map_err(|e| format!("Не удалось сохранить конфиг: {e}"))
}

/// Validates a SA:MP nickname (letters/digits/brackets/dots/underscores, 3..=24 chars,
/// or standard RP Name_Surname).
pub fn validate_nick(nick: &str) -> Result<String, String> {
    let trimmed = nick.trim();
    if trimmed.len() < 3 || trimmed.len() > 24 {
        return Err("Ник должен быть от 3 до 24 символов".to_owned());
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '[' | ']' | '.' | '$' | '=' | '@'))
    {
        return Err("В нике допустимы только латиница, цифры и _ [ ] .".to_owned());
    }
    Ok(trimmed.to_owned())
}

impl AppConfig {
    pub fn upsert_account(&mut self, mut account: Account) -> Result<Account, String> {
        account.nick = validate_nick(&account.nick)?;
        if account.id.trim().is_empty() {
            account.id = new_account_id();
        }
        if account.cdn.trim().is_empty() {
            account.cdn = default_cdn();
        }
        if account.memory == 0 {
            account.memory = default_memory();
        }

        if let Some(existing) = self.accounts.iter_mut().find(|a| a.id == account.id) {
            *existing = account.clone();
        } else {
            self.accounts.push(account.clone());
        }
        Ok(account)
    }

    pub fn delete_account(&mut self, id: &str) -> bool {
        let before = self.accounts.len();
        self.accounts.retain(|a| a.id != id);
        self.accounts.len() != before
    }

    pub fn set_rpc(&mut self, id: &str, enabled: bool) -> Option<bool> {
        let target = self.accounts.iter_mut().find(|a| a.id == id)?;
        target.discord_rpc = enabled;
        Some(target.discord_rpc)
    }

    /// Reorders accounts according to `ordered_ids`, preserving any unlisted accounts at the end.
    pub fn reorder_accounts(&mut self, ordered_ids: &[String]) {
        let mut remaining = std::mem::take(&mut self.accounts);
        let mut reordered = Vec::with_capacity(remaining.len());

        for id in ordered_ids {
            if let Some(pos) = remaining.iter().position(|a| &a.id == id) {
                reordered.push(remaining.remove(pos));
            }
        }
        reordered.extend(remaining);
        self.accounts = reordered;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn sample_account(id: &str, nick: &str, server: u16) -> Account {
        Account {
            id: id.to_owned(),
            nick: nick.to_owned(),
            server: Some(server),
            host: None,
            port: None,
            memory: 4096,
            discord_rpc: false,
            windowed: true,
            flags: LaunchFlags::default(),
            cdn: "0,0,0".to_owned(),
            user_id: None,
            extra_args: String::new(),
            note: String::new(),
        }
    }

    #[test]
    fn saves_and_loads_config_roundtrip() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let path = std::env::temp_dir()
            .join(format!("sb-launcher-cfg-{stamp}"))
            .join("config.json");

        let mut cfg = AppConfig {
            game_dir: Some("C:\\Games\\Arizona".to_owned()),
            ..AppConfig::default()
        };
        cfg.upsert_account(sample_account("a1", "Alex_Mercer", 32))
            .unwrap();

        save_config_to(&path, &cfg).unwrap();
        cfg.close_on_launch = true;
        cfg.transparent_window = false;
        save_config_to(&path, &cfg).unwrap();
        let loaded = load_config_from(&path).unwrap();
        assert_eq!(loaded, cfg);

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn keeps_transparency_enabled_for_legacy_configs() {
        let config: AppConfig = serde_json::from_str("{}").unwrap();
        assert!(config.transparent_window);
    }

    #[test]
    fn reorder_preserves_exact_requested_order() {
        let mut cfg = AppConfig::default();
        cfg.upsert_account(sample_account("a1", "First_One", 32))
            .unwrap();
        cfg.upsert_account(sample_account("a2", "Second_One", 32))
            .unwrap();
        cfg.upsert_account(sample_account("a3", "Third_One", 33))
            .unwrap();

        cfg.reorder_accounts(&["a3".to_owned(), "a1".to_owned(), "a2".to_owned()]);
        let ids: Vec<&str> = cfg.accounts.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, vec!["a3", "a1", "a2"]);
    }

    #[test]
    fn validates_nicks() {
        assert!(validate_nick("Alex_Mercer").is_ok());
        assert!(validate_nick("Player_123").is_ok());
        assert!(validate_nick("ab").is_err());
        assert!(validate_nick("Bad Nick").is_err());
        assert!(validate_nick("Ник_Кириллицей").is_err());
    }
}
