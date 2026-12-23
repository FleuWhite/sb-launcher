//! Arizona game manifest (`game.json`): parsing and flattening into a list of files.

use serde::Deserialize;
use std::path::PathBuf;

/// Manifest hosts in the order the official launcher tries them.
pub const MANIFEST_BASES: &[&str] = &[
    "https://pc.az-ins.com/release",
    "https://arz-pc.react-group.tech/release",
];

pub const VARIANT_NEW_GRAPHICS: &str = "future";
pub const VARIANT_DEFAULT: &str = "default";

#[derive(Debug, Deserialize)]
pub struct Manifest {
    #[serde(default)]
    pub data: Vec<Node>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Node {
    #[serde(rename = "type", default)]
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub hash: Option<String>,
    #[serde(default)]
    pub date_change: Option<i64>,
    #[serde(default)]
    pub install_as: Option<String>,
    #[serde(default)]
    pub variant_tag: Option<String>,
    #[serde(default)]
    pub data: Vec<Node>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    /// Regular file: size, then `mtime`, then md5.
    File,
    /// Downloaded only when missing (user-editable configs).
    Res,
    /// Same checks as `File`; the official launcher hashes these more eagerly.
    Check,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameFile {
    pub kind: FileKind,
    /// Path segments on the CDN relative to `<base>/game/`.
    pub remote: Vec<String>,
    /// Path inside the game folder (`install_as` replaces the file name).
    pub local: PathBuf,
    pub size: u64,
    /// Lowercase md5.
    pub hash: String,
    pub date_change: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaleFile {
    pub local: PathBuf,
    pub date_change: i64,
}

#[derive(Debug, Default)]
pub struct FileList {
    pub files: Vec<GameFile>,
    /// `delete` nodes: remove the local file if it is older than `date_change`.
    pub stale: Vec<StaleFile>,
}

pub fn graphics_variant(new_graphics: bool) -> &'static str {
    if new_graphics {
        VARIANT_NEW_GRAPHICS
    } else {
        VARIANT_DEFAULT
    }
}

pub fn parse(raw: &[u8]) -> Result<Manifest, String> {
    let manifest: Manifest =
        serde_json::from_slice(raw).map_err(|e| format!("Манифест игры не разобран: {e}"))?;
    if manifest.data.is_empty() {
        return Err("Манифест игры пустой".to_owned());
    }
    Ok(manifest)
}

/// Flattens the manifest tree, keeping only nodes of the selected graphics `variant`.
pub fn flatten(manifest: &Manifest, variant: &str) -> Result<FileList, String> {
    let mut list = FileList::default();
    walk(&manifest.data, &[], variant, &mut list)?;
    Ok(list)
}

fn walk(
    nodes: &[Node],
    parent: &[String],
    variant: &str,
    list: &mut FileList,
) -> Result<(), String> {
    for node in nodes {
        if node
            .variant_tag
            .as_deref()
            .is_some_and(|tag| tag != variant)
        {
            continue;
        }

        let name = safe_segment(&node.name)?;
        let local_name = match node.install_as.as_deref() {
            Some(alias) => safe_segment(alias)?,
            None => name,
        };

        let mut remote = parent.to_vec();
        remote.push(name.to_owned());
        let mut local: PathBuf = parent.iter().collect();
        local.push(local_name);

        match node.kind.as_str() {
            "dir" | "" => {
                let mut child_parent = parent.to_vec();
                child_parent.push(local_name.to_owned());
                walk(&node.data, &child_parent, variant, list)?;
            }
            "delete" => {
                // The December 2026 manifest puts the time into `date`, not `date_change`.
                // The official launcher reads only `date_change` and keeps such files,
                // so we do the same.
                if let Some(date_change) = node.date_change {
                    list.stale.push(StaleFile { local, date_change });
                }
            }
            "file" | "res" | "check" => {
                let Some(hash) = node.hash.as_deref().filter(|h| !h.is_empty()) else {
                    continue;
                };
                let kind = match node.kind.as_str() {
                    "res" => FileKind::Res,
                    "check" => FileKind::Check,
                    _ => FileKind::File,
                };
                list.files.push(GameFile {
                    kind,
                    remote,
                    local,
                    size: node.size,
                    hash: hash.to_ascii_lowercase(),
                    date_change: node.date_change,
                });
            }
            _ => {}
        }
    }
    Ok(())
}

/// Rejects names that could escape the game folder.
fn safe_segment(name: &str) -> Result<&str, String> {
    let bad = name.is_empty()
        || name == "."
        || name == ".."
        || name.contains(['/', '\\', ':'])
        || name.chars().any(char::is_control);
    if bad {
        Err(format!("Недопустимое имя в манифесте игры: {name:?}"))
    } else {
        Ok(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn sample() -> Manifest {
        parse(
            br#"{"data": [
                {"type": "dir", "name": "models", "size": 0, "data": [
                    {"type": "file", "name": "trees.img_default", "install_as": "trees.img",
                     "variant_tag": "default", "size": 10, "hash": "AAA", "date_change": 100},
                    {"type": "file", "name": "trees.img_future", "install_as": "trees.img",
                     "variant_tag": "future", "size": 20, "hash": "bbb", "date_change": 200},
                    {"type": "check", "name": "hud.txd", "size": 5, "hash": "ccc", "date_change": 1}
                ]},
                {"type": "res", "name": "mouse.png", "size": 3, "hash": "ddd", "date_change": 1},
                {"type": "delete", "name": "old.ipl", "date": 500},
                {"type": "delete", "name": "older.ipl", "date_change": 400},
                {"type": "file", "name": "no_hash.bin", "size": 1}
            ]}"#,
        )
        .unwrap()
    }

    #[test]
    fn picks_graphics_variant_and_install_name() {
        let list = flatten(&sample(), VARIANT_NEW_GRAPHICS).unwrap();
        let trees: Vec<_> = list
            .files
            .iter()
            .filter(|f| f.local == Path::new("models").join("trees.img"))
            .collect();
        assert_eq!(trees.len(), 1);
        assert_eq!(trees[0].remote, vec!["models", "trees.img_future"]);
        assert_eq!(trees[0].size, 20);

        let list = flatten(&sample(), VARIANT_DEFAULT).unwrap();
        let tree = list
            .files
            .iter()
            .find(|f| f.local == Path::new("models").join("trees.img"))
            .unwrap();
        assert_eq!(tree.remote, vec!["models", "trees.img_default"]);
        assert_eq!(tree.hash, "aaa");
    }

    #[test]
    fn keeps_kinds_and_skips_nodes_without_hash() {
        let list = flatten(&sample(), VARIANT_DEFAULT).unwrap();
        let kinds: Vec<_> = list
            .files
            .iter()
            .map(|f| (f.local.clone(), f.kind))
            .collect();
        assert!(kinds.contains(&(Path::new("models").join("hud.txd"), FileKind::Check)));
        assert!(kinds.contains(&(PathBuf::from("mouse.png"), FileKind::Res)));
        assert!(!kinds.iter().any(|(p, _)| p == Path::new("no_hash.bin")));
    }

    #[test]
    fn delete_nodes_use_only_date_change() {
        let list = flatten(&sample(), VARIANT_DEFAULT).unwrap();
        assert_eq!(
            list.stale,
            vec![StaleFile {
                local: PathBuf::from("older.ipl"),
                date_change: 400
            }]
        );
    }

    #[test]
    fn rejects_paths_outside_game_folder() {
        for name in ["..", "../evil.dll", "a\\b", "C:evil", ""] {
            let raw = format!(
                r#"{{"data": [{{"type": "file", "name": {}, "size": 1, "hash": "x"}}]}}"#,
                serde_json::to_string(name).unwrap()
            );
            let manifest = parse(raw.as_bytes()).unwrap();
            assert!(flatten(&manifest, VARIANT_DEFAULT).is_err(), "{name}");
        }
    }

    #[test]
    fn rejects_empty_manifest() {
        assert!(parse(br#"{"data": []}"#).is_err());
        assert!(parse(b"not json").is_err());
    }
}
