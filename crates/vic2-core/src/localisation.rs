//! Country names from localisation CSV files and governments from the save.
//!
//! Port of VickyWarAnalyzer's `Localisation` and `GovernmentReader`.
//! Mod files are read before the base game and in reverse alphabetical order,
//! because the game itself lets the last file win. A mod name for the current
//! government (`TAG_government`) always wins over the plain `TAG` name.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::lexer::decode_scalar;

/// Reads the government of every country from raw save bytes.
/// Mirrors `GovernmentReader`: country blocks start at column 0 with `TAG=`,
/// their fields are tab indented, and a lone `}` closes the block.
pub fn read_governments(save_bytes: &[u8]) -> HashMap<String, String> {
    let mut governments = HashMap::new();
    let mut tag: Option<String> = None;

    for raw_line in save_bytes.split(|&b| b == b'\n') {
        let line = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
        if line.is_empty() {
            continue;
        }
        if line[0] == b'\t' {
            if let Some(current) = &tag {
                if let Some(rest) = line.strip_prefix(b"\tgovernment=") {
                    let value = unquote(rest);
                    governments.insert(current.clone(), value);
                }
            }
            continue;
        }
        if line == b"}" {
            tag = None;
            continue;
        }
        if let Some(eq) = line.iter().position(|&b| b == b'=') {
            let candidate = &line[..eq];
            if is_country_block_tag(candidate) {
                tag = Some(String::from_utf8_lossy(candidate).to_string());
            }
        }
    }
    governments
}

fn is_country_block_tag(bytes: &[u8]) -> bool {
    if !(2..=4).contains(&bytes.len()) {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

fn unquote(bytes: &[u8]) -> String {
    let text = decode_scalar(bytes).trim().to_string();
    if text.len() > 1 && text.starts_with('"') && text.ends_with('"') {
        text[1..text.len() - 1].to_string()
    } else {
        text
    }
}

/// Loads localised names for the wanted countries.
///
/// `countries` is a slice of `(tag, government)` pairs. Returns tag -> name.
/// Countries without a localised name are simply absent (callers fall back to
/// the tag).
pub fn load_country_names(
    mods: &[std::path::PathBuf],
    game_dir: Option<&Path>,
    countries: &[(String, String)],
) -> HashMap<String, String> {
    let mut names = Names::new(countries);
    for (tag, government) in countries {
        names.add_government(tag, government);
    }
    for m in mods {
        names.read_folder(&m.join("localisation"), true);
    }
    if let Some(game) = game_dir {
        names.read_folder(&game.join("localisation"), false);
    }
    names.official
}

/// Loads arbitrary localisation keys (for example goods names) following the
/// same precedence as country names: mods first, base game last, only the
/// first match for each key is kept.
pub fn load_localisation_values(
    mods: &[PathBuf],
    game_dir: Option<&Path>,
    keys: &[String],
) -> HashMap<String, String> {
    let mut wanted: HashSet<String> = keys.iter().cloned().collect();
    let mut found = HashMap::new();
    for m in mods {
        read_folder_values(&m.join("localisation"), true, &mut wanted, &mut found);
    }
    if let Some(game) = game_dir {
        read_folder_values(&game.join("localisation"), false, &mut wanted, &mut found);
    }
    found
}

fn read_folder_values(
    folder: &Path,
    newest_file_first: bool,
    wanted: &mut HashSet<String>,
    found: &mut HashMap<String, String>,
) {
    if wanted.is_empty() {
        return;
    }
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    let mut files: Vec<_> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .map(|e| e.to_string_lossy().eq_ignore_ascii_case("csv"))
                    .unwrap_or(false)
        })
        .collect();
    files.sort_by(|a, b| {
        let an = a.file_name().unwrap_or_default().to_string_lossy();
        let bn = b.file_name().unwrap_or_default().to_string_lossy();
        if newest_file_first {
            bn.cmp(&an)
        } else {
            an.cmp(&bn)
        }
    });
    for file in files {
        if wanted.is_empty() {
            break;
        }
        let Ok(bytes) = fs::read(&file) else {
            continue;
        };
        for raw_line in bytes.split(|&b| b == b'\n') {
            let mut line = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
            if let Some(stripped) = line.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
                line = stripped;
            }
            let Some(first_semicolon) = line.iter().position(|&b| b == b';') else {
                continue;
            };
            if first_semicolon < 1 {
                continue;
            }
            let key = decode_scalar(&line[..first_semicolon]);
            if !wanted.contains(&key) {
                continue;
            }
            let value_start = first_semicolon + 1;
            let value_end = line[value_start..]
                .iter()
                .position(|&b| b == b';')
                .map(|p| value_start + p)
                .unwrap_or(line.len());
            let name = decode_scalar(&line[value_start..value_end])
                .trim()
                .to_string();
            wanted.remove(&key);
            found.insert(key, name);
        }
    }
}

struct Names {
    wanted: HashMap<String, String>,
    by_government: HashMap<String, String>,
    official: HashMap<String, String>,
}

impl Names {
    fn new(countries: &[(String, String)]) -> Self {
        let mut wanted = HashMap::new();
        for (tag, _) in countries {
            wanted.insert(tag.clone(), tag.clone());
        }
        Self {
            wanted,
            by_government: HashMap::new(),
            official: HashMap::new(),
        }
    }

    fn add_government(&mut self, tag: &str, government: &str) {
        if !government.is_empty() {
            self.by_government
                .insert(format!("{tag}_{government}"), tag.to_string());
        }
    }

    fn read_folder(&mut self, folder: &Path, newest_file_first: bool) {
        let Ok(entries) = fs::read_dir(folder) else {
            return;
        };
        let mut files: Vec<_> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .map(|e| e.to_string_lossy().eq_ignore_ascii_case("csv"))
                        .unwrap_or(false)
            })
            .collect();
        if newest_file_first {
            files.sort_by(|a, b| {
                b.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .cmp(&a.file_name().unwrap_or_default().to_string_lossy())
            });
        } else {
            files.sort();
        }
        for file in files {
            self.read_file(&file);
        }
    }

    fn read_file(&mut self, path: &Path) {
        let Ok(bytes) = fs::read(path) else {
            return;
        };
        for raw_line in bytes.split(|&b| b == b'\n') {
            let mut line = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
            if let Some(stripped) = line.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
                line = stripped;
            }
            let Some(first_semicolon) = line.iter().position(|&b| b == b';') else {
                continue;
            };
            if first_semicolon < 1 {
                continue;
            }
            let key = decode_scalar(&line[..first_semicolon]);
            let value_start = first_semicolon + 1;
            let value_end = line[value_start..]
                .iter()
                .position(|&b| b == b';')
                .map(|p| value_start + p)
                .unwrap_or(line.len());
            let name = decode_scalar(&line[value_start..value_end]).trim().to_string();

            if let Some(tag) = self.by_government.remove(&key) {
                // Government-specific name wins over the plain tag name.
                self.official.insert(tag, name);
                continue;
            }
            if let Some(tag) = self.wanted.remove(&key) {
                if !self.official.contains_key(&tag) {
                    self.official.insert(tag, name);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn government_specific_name_wins_and_is_case_order_independent() {
        let dir = std::env::temp_dir().join(format!(
            "vic2_loc_test_{}",
            std::process::id()
        ));
        let loc = dir.join("localisation");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&loc).unwrap();
        fs::write(
            loc.join("a_countries.csv"),
            "USA;United States;;;;;;;;\nUSA_monarchy;Monarchy of America;;;;;;;;\n",
        )
        .unwrap();
        let countries = vec![("USA".to_string(), "monarchy".to_string())];
        let names = load_country_names(&[dir.clone()], None, &countries);
        assert_eq!(names.get("USA").map(String::as_str), Some("Monarchy of America"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_governments_from_tab_indented_blocks() {
        let save = b"date=\"1841.9.1\"\nHUN=\n{\n\tgovernment=\"absolute_monarchy\"\n}\nRUS=\n{\n\tgovernment=monarchy\n}\n";
        let govs = read_governments(save);
        assert_eq!(govs.get("HUN").map(String::as_str), Some("absolute_monarchy"));
        assert_eq!(govs.get("RUS").map(String::as_str), Some("monarchy"));
    }
}
