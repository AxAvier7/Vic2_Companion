//! Mod discovery, ported from VickyWarAnalyzer's `ModFinder`.
//!
//! Mods pointed at by the user come first. Then the mod matching the save
//! game folder name (usually the one the save belongs to) is added, or every
//! discovered mod when none matches. The game itself is always the last
//! fallback for names and flags.

use std::path::{Path, PathBuf};

const MAX_DEPTH: usize = 3;
const MOD_FOLDERS: &[&str] = &["localisation", "common", "gfx"];

#[derive(Debug, Clone, Default)]
pub struct ModResolution {
    pub mods: Vec<PathBuf>,
    pub game_dir: Option<PathBuf>,
    pub save_mod_name: Option<String>,
}

impl ModResolution {
    pub fn mod_names(&self) -> Vec<String> {
        self.mods
            .iter()
            .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
            .collect()
    }
}

pub fn resolve_mods(
    game_dir: Option<&Path>,
    user_mod_paths: &[PathBuf],
    save_path: &Path,
) -> ModResolution {
    // Infer the game folder from a mod path like `<game>/mod/<mod>` when the
    // user has not configured it explicitly.
    let inferred_game_dir = game_dir
        .filter(|p| p.is_dir())
        .map(normalize)
        .or_else(|| infer_game_dir(user_mod_paths));
    let game_dir = inferred_game_dir;

    let save_folder = save_path
        .parent()
        .and_then(|saves| saves.parent())
        .map(normalize);
    let save_is_game_dir = match (&save_folder, &game_dir) {
        (Some(folder), Some(game)) => same_path(folder, game),
        _ => false,
    };
    let save_mod_name = if save_is_game_dir {
        None
    } else {
        save_game_mod_name(save_path)
    };

    let mut result = Vec::new();

    // 1. Mods the user pointed at directly (or roots containing mods).
    let mut user_mods = Vec::new();
    for root in user_mod_paths {
        if root.is_dir() {
            let before = user_mods.len();
            collect_mods(root, MAX_DEPTH, &mut user_mods);
            // If the path itself is not a mod and no mod was found inside,
            // still keep it if it looks like a game/mod data folder.
            if user_mods.len() == before && has_mod_content(root) {
                user_mods.push(normalize(root));
            }
        }
    }
    for m in user_mods {
        add_if_new(&mut result, m);
    }

    // 2. Automatically discovered mods.
    let mut automatic = Vec::new();
    for root in automatic_roots(game_dir.as_deref()) {
        collect_mods(&root, MAX_DEPTH, &mut automatic);
    }

    if let Some(name) = &save_mod_name {
        if find_by_name(&automatic, name).is_none() {
            // Save belongs to a mod that is not installed: add all found mods.
            for m in automatic {
                add_if_new(&mut result, m);
            }
        } else if let Some(m) = find_by_name(&automatic, name) {
            add_if_new(&mut result, m);
        }
    } else {
        // Vanilla or unknown save: automatic mods are not applied so vanilla
        // saves are not renamed by unrelated installed mods.
    }

    ModResolution {
        mods: result,
        game_dir,
        save_mod_name,
    }
}

fn automatic_roots(game_dir: Option<&Path>) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(dir) = game_dir {
        add_if_dir(&mut roots, dir.join("mod"));
    }
    if let Ok(home) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
        let home = PathBuf::from(home);
        add_if_dir(
            &mut roots,
            home.join("Documents")
                .join("Paradox Interactive")
                .join("Victoria II")
                .join("mod"),
        );
        add_if_dir(
            &mut roots,
            home.join("OneDrive")
                .join("Documents")
                .join("Paradox Interactive")
                .join("Victoria II")
                .join("mod"),
        );
    }
    roots
}

fn add_if_dir(list: &mut Vec<PathBuf>, path: PathBuf) {
    if path.is_dir() {
        let norm = normalize(&path);
        if !contains_path(list, &norm) {
            list.push(norm);
        }
    }
}

pub fn has_mod_content(folder: &Path) -> bool {
    MOD_FOLDERS.iter().any(|name| folder.join(name).is_dir())
}

pub fn is_mod_folder(folder: &Path) -> bool {
    has_mod_content(folder)
}

fn collect_mods(folder: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if !folder.is_dir() {
        return;
    }
    if is_mod_folder(folder) {
        let norm = normalize(folder);
        if !contains_path(out, &norm) {
            out.push(norm);
        }
        return;
    }
    if depth == 0 {
        return;
    }
    let mut children: Vec<PathBuf> = match std::fs::read_dir(folder) {
        Ok(rd) => rd
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.is_dir()
                    && !p
                        .file_name()
                        .map(|n| n.to_string_lossy().starts_with('.'))
                        .unwrap_or(false)
            })
            .collect(),
        Err(_) => return,
    };
    children.sort_by(|a, b| a.file_name().unwrap_or_default().cmp(&b.file_name().unwrap_or_default()));
    for child in children {
        collect_mods(&child, depth - 1, out);
    }
}

/// Folder name of the mod the savegame belongs to. Saves of a mod live in
/// `.../Victoria II/<MOD>/save games/file.v2`, so the folder above
/// `save games` is used.
pub fn save_game_mod_name(save_path: &Path) -> Option<String> {
    let save_games = save_path.parent()?;
    let folder = save_games.parent()?;
    let name = folder.file_name()?.to_string_lossy().to_string();
    if name.eq_ignore_ascii_case("save games")
        || name.eq_ignore_ascii_case("Victoria II")
        || name.eq_ignore_ascii_case("saves")
    {
        return None;
    }
    Some(name)
}

/// Infers the game folder from paths like `<game>/mod/<mod>` or
/// `<game>/mod`.
fn infer_game_dir(user_mod_paths: &[PathBuf]) -> Option<PathBuf> {
    for raw in user_mod_paths {
        if !raw.is_dir() {
            continue;
        }
        let norm = normalize(raw);
        // `<game>/mod/<mod>`: the component named `mod` has the game above it.
        for ancestor in norm.ancestors() {
            if ancestor
                .file_name()
                .map(|n| n.to_string_lossy().eq_ignore_ascii_case("mod"))
                .unwrap_or(false)
            {
                if let Some(game) = ancestor.parent() {
                    if has_game_content(game) {
                        return Some(normalize(game));
                    }
                }
            }
        }
    }
    None
}

fn has_game_content(folder: &Path) -> bool {
    (folder.join("common").is_dir() && folder.join("localisation").is_dir())
        || folder.join("v2game.exe").is_file()
        || folder.join("victoria2.exe").is_file()
}

fn find_by_name(folders: &[PathBuf], name: &str) -> Option<PathBuf> {
    for folder in folders {
        if folder
            .file_name()
            .map(|n| n.to_string_lossy().eq_ignore_ascii_case(name))
            .unwrap_or(false)
        {
            return Some(folder.clone());
        }
    }
    // Saves of a mod are kept in a folder named after it, but that folder
    // does not always have the same name as the mod itself (`Divergences of
    // Darkness` is saved under `DoD`).
    for folder in folders {
        if let Some(fname) = folder.file_name() {
            let fname = fname.to_string_lossy();
            if initials(&fname).eq_ignore_ascii_case(name) {
                return Some(folder.clone());
            }
        }
    }
    None
}

fn initials(name: &str) -> String {
    let mut out = String::new();
    let mut start = true;
    for ch in name.chars() {
        if ch == ' ' || ch == '_' || ch == '-' {
            start = true;
            continue;
        }
        if start {
            out.push(ch);
            start = false;
        }
    }
    out
}

fn add_if_new(list: &mut Vec<PathBuf>, folder: PathBuf) {
    if !contains_path(list, &folder) {
        list.push(folder);
    }
}

fn contains_path(list: &[PathBuf], folder: &Path) -> bool {
    list.iter().any(|p| same_path(p, folder))
}

fn same_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy()
        .eq_ignore_ascii_case(&b.to_string_lossy())
}

pub fn normalize(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn save_mod_name_from_folder_above_save_games() {
        let p = Path::new(r"C:\Users\x\Documents\Paradox Interactive\Victoria II\GFM\save games\x.v2");
        assert_eq!(save_game_mod_name(p).as_deref(), Some("GFM"));
        let p2 = Path::new(
            r"C:\Users\x\Documents\Paradox Interactive\Victoria II\save games\x.v2",
        );
        assert_eq!(save_game_mod_name(p2), None);
    }

    #[test]
    fn initials_work() {
        assert_eq!(initials("Divergences of Darkness"), "DoD");
        assert_eq!(initials("GFM"), "G");
    }

    #[test]
    fn infers_game_dir_and_resolves_mod_from_user_path() {
        let tmp = std::env::temp_dir().join(format!("vic2_mods_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let game = tmp.join("game");
        let mod_dir = game.join("mod").join("MyMod");
        fs::create_dir_all(game.join("common")).unwrap();
        fs::create_dir_all(game.join("localisation")).unwrap();
        fs::create_dir_all(mod_dir.join("localisation")).unwrap();
        fs::create_dir_all(mod_dir.join("gfx").join("flags")).unwrap();
        let save = tmp.join("saves").join("MyMod").join("save games").join("x.v2");
        fs::create_dir_all(save.parent().unwrap()).unwrap();
        fs::write(&save, b"").unwrap();

        let resolution = resolve_mods(None, &[mod_dir.clone()], &save);
        assert_eq!(resolution.game_dir.as_deref(), Some(normalize(&game).as_path()));
        assert_eq!(resolution.save_mod_name.as_deref(), Some("MyMod"));
        assert_eq!(
            resolution.mods,
            vec![normalize(&mod_dir)]
        );
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn save_folder_initials_match_longer_mod_name() {
        let tmp = std::env::temp_dir().join(format!("vic2_mods_initials_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let game = tmp.join("game");
        let mod_dir = game.join("mod").join("Divergences of Darkness");
        fs::create_dir_all(game.join("common")).unwrap();
        fs::create_dir_all(game.join("localisation")).unwrap();
        fs::create_dir_all(mod_dir.join("localisation")).unwrap();
        let save = tmp.join("saves").join("DoD").join("save games").join("x.v2");
        fs::create_dir_all(save.parent().unwrap()).unwrap();
        fs::write(&save, b"").unwrap();

        let resolution = resolve_mods(
            Some(&game),
            &[],
            &save,
        );
        assert_eq!(resolution.save_mod_name.as_deref(), Some("DoD"));
        // Not installed in a mod root discovered automatically (Documents),
        // but the matching logic itself is covered directly:
        assert_eq!(
            find_by_name(&[mod_dir.clone()], "DoD"),
            Some(mod_dir)
        );
        let _ = fs::remove_dir_all(&tmp);
    }
}
