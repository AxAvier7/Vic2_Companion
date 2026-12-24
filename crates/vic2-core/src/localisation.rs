//! Country names from localisation CSV files and governments from the save.
//!
//! Port of VickyWarAnalyzer's `Localisation` and `GovernmentReader`.
//! Mod files are read before the base game, and inside each folder CSV files
//! are read in alphabetical order: Victoria II keeps the first key found, so
//! `00_HPM_countries.csv` overrides `02_NNM_countries.csv`. A mod name for the
//! current government (`TAG_government`) always wins over the plain `TAG` name,
//! and any mod name wins over the base game.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::lexer::{decode_scalar, Lexer, Token};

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

/// Reads the government of every country directly from a save file on disk.
/// Useful for the Tauri backend, which needs the complete tag -> government
/// map to resolve the right flag variant for every country shown in the UI.
pub fn read_governments_from_path(path: &Path) -> std::io::Result<HashMap<String, String>> {
    let bytes = fs::read(path)?;
    Ok(read_governments(&bytes))
}

/// Loads `government name -> flagType` from every mod and the base game
/// (`common/governments.txt`). The first mod defining a government wins; the
/// game fills the remaining names. Governments without `flagType` map to
/// `None`, which means the plain `TAG` flag is used.
pub fn load_government_flag_types(
    mods: &[PathBuf],
    game_dir: Option<&Path>,
) -> HashMap<String, Option<String>> {
    let mut result = HashMap::new();
    for m in mods {
        merge_government_file(&m.join("common").join("governments.txt"), &mut result);
    }
    if let Some(game) = game_dir {
        merge_government_file(&game.join("common").join("governments.txt"), &mut result);
    }
    result
}

fn merge_government_file(path: &Path, result: &mut HashMap<String, Option<String>>) {
    let Ok(bytes) = fs::read(path) else {
        return;
    };
    for (name, flag_type) in parse_government_flag_types(&bytes) {
        result.entry(name).or_insert(flag_type);
    }
}

fn parse_government_flag_types(data: &[u8]) -> Vec<(String, Option<String>)> {
    let mut lexer = Lexer::new(data);
    let mut tokens = Vec::new();
    loop {
        let token = lexer.next_token();
        let is_eof = token == Token::Eof;
        tokens.push(token);
        if is_eof {
            break;
        }
    }

    let mut result = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let Token::Word(name) = tokens[i] else {
            i += 1;
            continue;
        };
        if tokens.get(i + 1) != Some(&Token::Eq) || tokens.get(i + 2) != Some(&Token::LBrace) {
            i += 1;
            continue;
        }
        let name = decode_scalar(name).trim().to_ascii_lowercase();
        i += 3;
        let mut depth = 1usize;
        let mut flag_type = None;
        while i < tokens.len() && depth > 0 {
            match tokens[i] {
                Token::LBrace => {
                    depth += 1;
                    i += 1;
                }
                Token::RBrace => {
                    depth -= 1;
                    i += 1;
                }
                Token::Word(word) if depth == 1 && word.eq_ignore_ascii_case(b"flagType") => {
                    if tokens.get(i + 1) == Some(&Token::Eq) {
                        if let Some(Token::Word(value)) = tokens.get(i + 2) {
                            flag_type = Some(decode_scalar(value).trim().to_ascii_lowercase());
                            i += 3;
                            continue;
                        }
                    }
                    i += 1;
                }
                _ => i += 1,
            }
        }
        if !name.is_empty() {
            result.push((name, flag_type));
        }
    }
    result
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
        names.read_folder(&m.join("localisation"));
    }
    if let Some(game) = game_dir {
        names.read_folder(&game.join("localisation"));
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
        read_folder_values(&m.join("localisation"), &mut wanted, &mut found);
    }
    if let Some(game) = game_dir {
        read_folder_values(&game.join("localisation"), &mut wanted, &mut found);
    }
    found
}

fn read_folder_values(
    folder: &Path,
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
        an.cmp(&bn)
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
    wanted: HashSet<String>,
    by_government: HashMap<String, String>,
    official: HashMap<String, String>,
}

impl Names {
    fn new(countries: &[(String, String)]) -> Self {
        let mut wanted = HashSet::new();
        for (tag, _) in countries {
            wanted.insert(tag.clone());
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

    fn read_folder(&mut self, folder: &Path) {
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
        // Victoria II resolves duplicate keys by alphabetical file order: the
        // first file wins (`00_...` overrides `02_...`).
        files.sort();

        // Names are resolved per folder before merging, so a lower priority
        // mod can never replace a name already supplied by a higher priority
        // mod. Inside one folder the government-specific `TAG_government`
        // name still wins over the plain `TAG` name.
        let mut by_government: HashMap<String, String> = HashMap::new();
        let mut plain: HashMap<String, String> = HashMap::new();
        for file in files {
            self.read_file(&file, &mut by_government, &mut plain);
        }
        for (tag, name) in by_government {
            self.official.entry(tag).or_insert(name);
        }
        for (tag, name) in plain {
            self.official.entry(tag).or_insert(name);
        }
    }

    fn read_file(
        &self,
        path: &Path,
        by_government: &mut HashMap<String, String>,
        plain: &mut HashMap<String, String>,
    ) {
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
            let name = decode_scalar(&line[value_start..value_end])
                .trim()
                .to_string();

            if let Some(tag) = self.by_government.get(&key) {
                // Government-specific name wins over the plain tag name.
                by_government.entry(tag.clone()).or_insert(name);
            } else if self.wanted.contains(&key) {
                plain.entry(key).or_insert(name);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn government_specific_name_wins_and_is_case_order_independent() {
        let dir = std::env::temp_dir().join(format!("vic2_loc_test_{}", std::process::id()));
        let loc = dir.join("localisation");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&loc).unwrap();
        fs::write(
            loc.join("a_countries.csv"),
            "USA;United States;;;;;;;;\nUSA_monarchy;Monarchy of America;;;;;;;;\n",
        )
        .unwrap();
        let countries = vec![("USA".to_string(), "monarchy".to_string())];
        let names = load_country_names(std::slice::from_ref(&dir), None, &countries);
        assert_eq!(
            names.get("USA").map(String::as_str),
            Some("Monarchy of America")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reads_governments_from_tab_indented_blocks() {
        let save = b"date=\"1841.9.1\"\nHUN=\n{\n\tgovernment=\"absolute_monarchy\"\n}\nRUS=\n{\n\tgovernment=monarchy\n}\n";
        let govs = read_governments(save);
        assert_eq!(
            govs.get("HUN").map(String::as_str),
            Some("absolute_monarchy")
        );
        assert_eq!(govs.get("RUS").map(String::as_str), Some("monarchy"));
    }

    #[test]
    fn multiple_mods_keep_priority_and_gain_missing_countries() {
        let tmp = std::env::temp_dir().join(format!("vic2_loc_multimod_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let mod_a = tmp.join("ModA");
        let mod_b = tmp.join("ModB");
        let game = tmp.join("Game");
        for dir in [
            mod_a.join("localisation"),
            mod_b.join("localisation"),
            game.join("localisation"),
        ] {
            fs::create_dir_all(dir).unwrap();
        }
        // Mod A (higher priority) only has the plain tag.
        fs::write(
            mod_a.join("localisation").join("0_countries.csv"),
            "TAG;Mod A Name;;;;;;;;\n",
        )
        .unwrap();
        // Mod B has both a plain and a government-specific variant for TAG,
        // plus a country only it knows about.
        fs::write(
            mod_b.join("localisation").join("0_countries.csv"),
            "TAG;Mod B Name;;;;;;;;\nTAG_monarchy;Mod B Monarchy;;;;;;;;\nOTHER;Other B;;;;;;;;\n",
        )
        .unwrap();
        // The base game is only a fallback for tags missing from every mod.
        fs::write(
            game.join("localisation").join("0_countries.csv"),
            "TAG;Base Name;;;;;;;;\nOTHER;Base Other;;;;;;;;\nBASE;Base Only;;;;;;;;\nBASE_monarchy;Base Monarchy;;;;;;;;\n",
        )
        .unwrap();

        let countries = vec![
            ("TAG".to_string(), "monarchy".to_string()),
            ("OTHER".to_string(), "republic".to_string()),
            ("BASE".to_string(), "monarchy".to_string()),
            ("MISSING".to_string(), "monarchy".to_string()),
        ];
        let names = load_country_names(&[mod_a, mod_b], Some(&game), &countries);
        assert_eq!(names.get("TAG").map(String::as_str), Some("Mod A Name"));
        assert_eq!(names.get("OTHER").map(String::as_str), Some("Other B"));
        assert_eq!(names.get("BASE").map(String::as_str), Some("Base Monarchy"));
        assert!(!names.contains_key("MISSING"));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn government_variant_wins_inside_one_folder_even_from_a_later_file() {
        let dir = std::env::temp_dir().join(format!("vic2_loc_gov_order_{}", std::process::id()));
        let loc = dir.join("localisation");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&loc).unwrap();
        // Within one folder the government-specific key wins regardless of
        // which file defines the plain tag.
        fs::write(
            loc.join("a_countries.csv"),
            "TAG_republic;Republic Name;;;;;;;;\n",
        )
        .unwrap();
        fs::write(loc.join("b_countries.csv"), "TAG;Plain Name;;;;;;;;\n").unwrap();
        let countries = vec![("TAG".to_string(), "republic".to_string())];
        let names = load_country_names(std::slice::from_ref(&dir), None, &countries);
        assert_eq!(names.get("TAG").map(String::as_str), Some("Republic Name"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn localisation_values_prefer_first_mod_then_base_game() {
        let tmp = std::env::temp_dir().join(format!("vic2_loc_values_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let mod_a = tmp.join("ModA");
        let mod_b = tmp.join("ModB");
        let game = tmp.join("Game");
        for dir in [
            mod_a.join("localisation"),
            mod_b.join("localisation"),
            game.join("localisation"),
        ] {
            fs::create_dir_all(dir).unwrap();
        }
        fs::write(
            mod_a.join("localisation").join("goods.csv"),
            "grain;Grain Mod A;;;;;;;;\nnew_a;New Good A;;;;;;;;\n",
        )
        .unwrap();
        fs::write(
            mod_b.join("localisation").join("goods.csv"),
            "grain;Grain Mod B;;;;;;;;\nnew_b;New Good B;;;;;;;;\n",
        )
        .unwrap();
        fs::write(
            game.join("localisation").join("goods.csv"),
            "grain;Grain Base;;;;;;;;\nnew_b;New Good Base;;;;;;;;\nbase;Base Only;;;;;;;;\n",
        )
        .unwrap();
        let keys = vec![
            "grain".to_string(),
            "new_a".to_string(),
            "new_b".to_string(),
            "base".to_string(),
            "missing".to_string(),
        ];
        let names = load_localisation_values(&[mod_a, mod_b], Some(&game), &keys);
        assert_eq!(names.get("grain").map(String::as_str), Some("Grain Mod A"));
        assert_eq!(names.get("new_a").map(String::as_str), Some("New Good A"));
        assert_eq!(names.get("new_b").map(String::as_str), Some("New Good B"));
        assert_eq!(names.get("base").map(String::as_str), Some("Base Only"));
        assert!(!names.contains_key("missing"));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn earlier_alphabetical_mod_file_wins_like_the_game() {
        let dir = std::env::temp_dir().join(format!("vic2_loc_ara_order_{}", std::process::id()));
        let loc = dir.join("localisation");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&loc).unwrap();
        // Divergences of Darkness ships merged HPM and NNM files: ARA is
        // Aragon in 00_HPM_countries.csv and Arabia in 02_NNM_countries.csv.
        // The game keeps the first alphabetical file, so Aragon must win.
        fs::write(loc.join("00_HPM_countries.csv"), "ARA;Aragon;;;;;;;;\n").unwrap();
        fs::write(loc.join("02_NNM_countries.csv"), "ARA;Arabia;;;;;;;;\n").unwrap();
        let countries = vec![("ARA".to_string(), "absolute_monarchy".to_string())];
        let names = load_country_names(std::slice::from_ref(&dir), None, &countries);
        assert_eq!(names.get("ARA").map(String::as_str), Some("Aragon"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn mod_localisation_overrides_base_game_even_with_official_variant() {
        let tmp =
            std::env::temp_dir().join(format!("vic2_loc_mod_priority_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let mod_dir = tmp.join("Mod");
        let game = tmp.join("Game");
        fs::create_dir_all(mod_dir.join("localisation")).unwrap();
        fs::create_dir_all(game.join("localisation")).unwrap();
        fs::write(
            mod_dir.join("localisation").join("00_mod_countries.csv"),
            "ARA;Aragon;;;;;;;;\n",
        )
        .unwrap();
        fs::write(
            game.join("localisation").join("aaa_base_countries.csv"),
            "ARA;Arabia;;;;;;;;\nARA_monarchy;Kingdom of Arabia;;;;;;;;\n",
        )
        .unwrap();
        let countries = vec![("ARA".to_string(), "monarchy".to_string())];
        let names = load_country_names(&[mod_dir], Some(&game), &countries);
        assert_eq!(names.get("ARA").map(String::as_str), Some("Aragon"));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn earlier_alphabetical_file_wins_for_other_localisation_values() {
        let dir =
            std::env::temp_dir().join(format!("vic2_loc_values_order_{}", std::process::id()));
        let loc = dir.join("localisation");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&loc).unwrap();
        fs::write(loc.join("00_goods.csv"), "grain;Grain First;;;;;;;;\n").unwrap();
        fs::write(loc.join("02_goods.csv"), "grain;Grain Second;;;;;;;;\n").unwrap();
        let keys = vec!["grain".to_string()];
        let names = load_localisation_values(std::slice::from_ref(&dir), None, &keys);
        assert_eq!(names.get("grain").map(String::as_str), Some("Grain First"));
        let _ = fs::remove_dir_all(&dir);
    }
}
