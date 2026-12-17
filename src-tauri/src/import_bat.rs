use crate::config::{new_account_id, validate_nick, Account, LaunchFlags};
use crate::game_dir::GAME_EXECUTABLES;
use crate::servers;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedBat {
    pub account: Account,
    pub detected_game_dir: Option<PathBuf>,
}

/// Joins `^`-continued batch lines into logical lines.
fn join_continued_lines(content: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();

    for raw_line in content.lines() {
        let trimmed_end = raw_line.trim_end_matches('\r');
        if let Some(without_caret) = trimmed_end.strip_suffix('^') {
            current.push_str(without_caret);
            current.push(' ');
        } else {
            current.push_str(trimmed_end);
            lines.push(std::mem::take(&mut current));
        }
    }

    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// Splits a Windows batch command line into tokens, respecting double quotes.
pub fn split_cmd_tokens(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut has_token = false;

    for ch in line.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
                has_token = true;
            }
            c if c.is_whitespace() && !in_quotes => {
                if has_token {
                    tokens.push(std::mem::take(&mut current));
                    has_token = false;
                }
            }
            _ => {
                current.push(ch);
                has_token = true;
            }
        }
    }

    if has_token {
        tokens.push(current);
    }
    tokens
}

fn is_game_exe_token(token: &str) -> bool {
    let lower = token.to_ascii_lowercase();
    GAME_EXECUTABLES.iter().any(|exe| {
        lower == *exe || lower.ends_with(&format!("\\{exe}")) || lower.ends_with(&format!("/{exe}"))
    })
}

fn extract_dir_from_cd(tokens: &[String]) -> Option<PathBuf> {
    let first = tokens.first()?.to_ascii_lowercase();
    if first != "cd" && first != "chdir" && first != "pushd" {
        return None;
    }
    for token in &tokens[1..] {
        if token.eq_ignore_ascii_case("/d") {
            continue;
        }
        if !token.is_empty() {
            return Some(PathBuf::from(token));
        }
    }
    None
}

fn extract_dir_from_exe(exe_token: &str) -> Option<PathBuf> {
    let path = Path::new(exe_token);
    let parent = path.parent()?;
    if parent.as_os_str().is_empty() {
        None
    } else {
        Some(parent.to_path_buf())
    }
}

fn line_disables_discord_rpc(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    lower.contains("discord_game_sdk.dll")
        && (lower.contains("del ")
            || lower.contains("erase ")
            || lower.contains("ren ")
            || lower.contains("rename ")
            || lower.contains("move "))
}

pub fn parse_bat_content(content: &str) -> Result<ParsedBat, String> {
    let lines = join_continued_lines(content);
    let mut detected_game_dir: Option<PathBuf> = None;
    let mut disables_rpc = false;
    let mut launch_args: Option<Vec<String>> = None;

    for raw_line in &lines {
        let trimmed = raw_line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("::")
            || trimmed.to_ascii_lowercase().starts_with("rem ")
        {
            continue;
        }

        if line_disables_discord_rpc(trimmed) {
            disables_rpc = true;
        }

        let tokens = split_cmd_tokens(trimmed);
        if tokens.is_empty() {
            continue;
        }

        if let Some(cd_dir) = extract_dir_from_cd(&tokens) {
            detected_game_dir = Some(cd_dir);
            continue;
        }

        if let Some(exe_idx) = tokens.iter().position(|t| is_game_exe_token(t)) {
            if let Some(parent) = extract_dir_from_exe(&tokens[exe_idx]) {
                detected_game_dir = Some(parent);
            } else {
                // Check for `start "" /D "C:\path" gta_sa.exe ...`
                for pair in tokens[..exe_idx].windows(2) {
                    if pair[0].eq_ignore_ascii_case("/d") && !pair[1].is_empty() {
                        detected_game_dir = Some(PathBuf::from(&pair[1]));
                    }
                }
            }
            launch_args = Some(tokens[exe_idx + 1..].to_vec());
        }
    }

    let args = launch_args
        .ok_or_else(|| "В .bat-файле не найдена команда запуска gta_sa.exe".to_owned())?;

    let mut nick: Option<String> = None;
    let mut host: Option<String> = None;
    let mut port: Option<u16> = None;
    let mut memory: u32 = 4096;
    let mut cdn = "0,0,0".to_owned();
    let mut user_id: Option<String> = None;
    let mut windowed = true;
    let mut flags = LaunchFlags {
        widescreen: false,
        autologin: false,
        new_graphics: false,
        new_grass: false,
        preload: false,
        low_pc: false,
        cef_dirty_rects: false,
        auth_cef: false,
        grass: false,
        old_resolution: false,
        hdr: false,
        graphics: false,
    };
    let mut extra: Vec<String> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        match arg.as_str() {
            "-c" | "-arizona" => {}
            "-window" => {
                // Always passed by Arizona launcher; fullscreen is controlled by -modern_scale.
            }
            "-modern_scale" => windowed = false,
            "-widescreen" => flags.widescreen = true,
            "-x" => flags.autologin = true,
            "-trees_new" => flags.new_graphics = true,
            "-enable_new_grass" => flags.new_grass = true,
            "-graphics" => flags.graphics = true,
            "-ldo" => flags.preload = true,
            "-t" => flags.low_pc = true,
            "-cef_dirty_rects" => flags.cef_dirty_rects = true,
            "-auth_cef_enable" => flags.auth_cef = true,
            "-enable_grass" => flags.grass = true,
            "-16bpp" => flags.old_resolution = true,
            "-allow_hdr" => flags.hdr = true,
            "-n" if i + 1 < args.len() => {
                nick = Some(args[i + 1].clone());
                i += 1;
            }
            "-h" if i + 1 < args.len() => {
                host = Some(args[i + 1].clone());
                i += 1;
            }
            "-p" if i + 1 < args.len() => {
                if let Ok(parsed_port) = args[i + 1].parse::<u16>() {
                    port = Some(parsed_port);
                }
                i += 1;
            }
            "-mem" if i + 1 < args.len() => {
                if let Ok(parsed_mem) = args[i + 1].parse::<u32>() {
                    memory = parsed_mem;
                }
                i += 1;
            }
            "-cdn" if i + 1 < args.len() => {
                cdn = args[i + 1].clone();
                i += 1;
            }
            "-userId" if i + 1 < args.len() => {
                let value = args[i + 1].trim();
                if !value.is_empty() {
                    user_id = Some(value.to_owned());
                }
                i += 1;
            }
            other => {
                if other.contains(' ') {
                    extra.push(format!("\"{other}\""));
                } else {
                    extra.push(other.to_owned());
                }
            }
        }
        i += 1;
    }

    let raw_nick = nick.ok_or_else(|| "В .bat-файле не указан ник (-n)".to_owned())?;
    let valid_nick = validate_nick(&raw_nick)?;

    let (server_num, custom_host, custom_port) = match host {
        Some(h) => {
            if let Some(srv) = servers::find_by_host(&h) {
                let overridden_port = port.filter(|p| *p != srv.port);
                (Some(srv.number), None, overridden_port)
            } else {
                (None, Some(h), port.or(Some(7777)))
            }
        }
        None => (Some(32), None, None),
    };

    let account = Account {
        id: new_account_id(),
        nick: valid_nick,
        server: server_num,
        host: custom_host,
        port: custom_port,
        memory,
        discord_rpc: !disables_rpc,
        windowed,
        flags,
        cdn,
        user_id,
        extra_args: extra.join(" "),
        note: String::new(),
    };

    Ok(ParsedBat {
        account,
        detected_game_dir,
    })
}

pub fn parse_bat_file(path: &Path) -> Result<ParsedBat, String> {
    let bytes =
        fs::read(path).map_err(|e| format!("Не удалось прочитать {}: {e}", path.display()))?;
    let content = String::from_utf8_lossy(&bytes);
    parse_bat_content(&content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_typical_arizona_bat_with_discord_del_and_extra_args() {
        let bat = r#"@echo off
cd /d "C:\Games\Arizona Games Launcher\bin\arizona"
if exist discord_game_sdk.dll del /f /q discord_game_sdk.dll
start "" "gta_sa.exe" -c -h space.arizona-rp.com -p 7777 -n Alex_Mercer -mem 4096 -window -x -widescreen -trees_new -graphics -enable_new_grass -arizona -userId dummy-id-001 -cdn 0,0,0 --remote-debugging-port=9222 --remote-allow-origins=*
"#;
        let parsed = parse_bat_content(bat).expect("valid bat");
        assert_eq!(
            parsed.detected_game_dir.as_deref(),
            Some(Path::new(r"C:\Games\Arizona Games Launcher\bin\arizona"))
        );
        let acc = parsed.account;
        assert_eq!(acc.nick, "Alex_Mercer");
        assert_eq!(acc.server, Some(32));
        assert_eq!(acc.host, None);
        assert_eq!(acc.port, None);
        assert_eq!(acc.memory, 4096);
        assert!(!acc.discord_rpc);
        assert!(acc.windowed);
        assert!(acc.flags.autologin);
        assert!(acc.flags.widescreen);
        assert!(acc.flags.new_graphics);
        assert!(acc.flags.graphics);
        assert!(acc.flags.new_grass);
        assert!(!acc.flags.low_pc);
        assert_eq!(acc.user_id.as_deref(), Some("dummy-id-001"));
        assert_eq!(acc.cdn, "0,0,0");
        assert_eq!(
            acc.extra_args,
            "--remote-debugging-port=9222 --remote-allow-origins=*"
        );
    }

    #[test]
    fn parses_direct_path_custom_host_and_fullscreen() {
        let bat = r#"
"D:\Arizona\bin\arizona\gtasa.exe" -c -h 80.66.82.100 -p 7778 -n Elena_Vance -mem 2048 -window -modern_scale -t -ldo -arizona -cdn 1,0,0
"#;
        let parsed = parse_bat_content(bat).expect("valid bat");
        assert_eq!(
            parsed.detected_game_dir.as_deref(),
            Some(Path::new(r"D:\Arizona\bin\arizona"))
        );
        let acc = parsed.account;
        assert_eq!(acc.nick, "Elena_Vance");
        assert_eq!(acc.server, None);
        assert_eq!(acc.host.as_deref(), Some("80.66.82.100"));
        assert_eq!(acc.port, Some(7778));
        assert_eq!(acc.memory, 2048);
        assert!(acc.discord_rpc);
        assert!(!acc.windowed);
        assert!(acc.flags.low_pc);
        assert!(acc.flags.preload);
        assert_eq!(acc.cdn, "1,0,0");
    }

    #[test]
    fn rejects_bat_without_game_command() {
        assert!(parse_bat_content("@echo off\necho hello\n").is_err());
    }
}
