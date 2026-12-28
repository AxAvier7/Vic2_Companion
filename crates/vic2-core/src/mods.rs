//! Mod discovery, ported from VickyWarAnalyzer's `ModFinder`.
//!
//! Mods pointed at by the user come first. Then the mod matching the save
//! game folder name (usually the one the save belongs to) is added, or every
//! discovered mod when none matches. The game itself is always the last
//! fallback for names and flags.

use std::path::{Path, PathBuf};

const MAX_DEPTH: usize = 3;
const MOD_FOLDERS: &[&str] = &["localisation", "common", "gfx", "map"];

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
    let auto_roots = automatic_roots(game_dir.as_deref());
    let mut automatic = Vec::new();
    for root in &auto_roots {
        collect_mods(root, MAX_DEPTH, &mut automatic);
    }
    let metas = read_mod_metas(&auto_roots, game_dir.as_deref());

    if let Some(name) = &save_mod_name {
        if let Some(m) = find_auto_mod_for_save(&automatic, &metas, name) {
            // A save played with a submod also needs the mods it declares as
            // dependencies. The save's own mod keeps the highest priority.
            let mut visited = Vec::new();
            add_mod_with_dependencies(&m, &metas, &mut result, &mut visited);
        } else {
            // Save belongs to a mod that is not installed: add all found mods.
            for m in automatic {
                add_if_new(&mut result, m);
            }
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
    children.sort_by(|a, b| {
        a.file_name()
            .unwrap_or_default()
            .cmp(b.file_name().unwrap_or_default())
    });
    for child in children {
        collect_mods(&child, depth - 1, out);
    }
}

/// Metadata read from a Victoria II `.mod` descriptor file.
#[derive(Debug, Clone, Default)]
struct ModMeta {
    name: String,
    file_stem: String,
    folder: Option<PathBuf>,
    user_dir: Option<String>,
    dependencies: Vec<String>,
}

/// Reads every `.mod` descriptor directly inside the automatic mod roots and
/// resolves the folder it describes. Descriptors are only used to find
/// stacked submods whose base mod is a dependency (`dependencies = { ... }`).
fn read_mod_metas(roots: &[PathBuf], game_dir: Option<&Path>) -> Vec<ModMeta> {
    let mut metas = Vec::new();
    for root in roots {
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        let mut files: Vec<PathBuf> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .map(|e| e.to_string_lossy().eq_ignore_ascii_case("mod"))
                        .unwrap_or(false)
            })
            .collect();
        files.sort();
        for file in files {
            if let Some(meta) = parse_mod_descriptor(&file, root, game_dir) {
                if !metas.iter().any(|m: &ModMeta| {
                    m.folder
                        .as_ref()
                        .zip(meta.folder.as_ref())
                        .map(|(a, b)| same_path(a, b))
                        .unwrap_or(false)
                }) {
                    metas.push(meta);
                }
            }
        }
    }
    metas
}

fn parse_mod_descriptor(file: &Path, root: &Path, game_dir: Option<&Path>) -> Option<ModMeta> {
    let bytes = std::fs::read(file).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let tokens = tokenize_mod(&text);
    let mut name = String::new();
    let mut path_value: Option<String> = None;
    let mut user_dir: Option<String> = None;
    let mut dependencies = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        let key = match &tokens[i] {
            ModToken::Word(w) => w.clone(),
            _ => {
                i += 1;
                continue;
            }
        };
        if !matches!(tokens.get(i + 1), Some(ModToken::Eq)) {
            i += 1;
            continue;
        }
        i += 2;
        match key.to_ascii_lowercase().as_str() {
            "name" => {
                if let Some(val) = tokens.get(i).and_then(ModToken::as_word) {
                    name = val.to_string();
                    i += 1;
                }
            }
            "path" => {
                if let Some(val) = tokens.get(i).and_then(ModToken::as_word) {
                    path_value = Some(val.to_string());
                    i += 1;
                }
            }
            "user_dir" => {
                if let Some(val) = tokens.get(i).and_then(ModToken::as_word) {
                    user_dir = Some(val.to_string());
                    i += 1;
                }
            }
            "dependencies" => {
                if matches!(tokens.get(i), Some(ModToken::LBrace)) {
                    i += 1;
                    while i < tokens.len() && !matches!(tokens[i], ModToken::RBrace) {
                        if let Some(dep) = tokens[i].as_word() {
                            dependencies.push(dep.to_string());
                        }
                        i += 1;
                    }
                    if i < tokens.len() {
                        i += 1;
                    }
                }
            }
            _ => skip_mod_value(&tokens, &mut i),
        }
    }
    let file_stem = file
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    if name.is_empty() {
        name = file_stem.clone();
    }

    let mut folder = None;
    if let Some(raw) = &path_value {
        let raw_path = PathBuf::from(raw);
        let candidates: Vec<PathBuf> = if raw_path.is_absolute() {
            vec![raw_path]
        } else {
            let mut list = Vec::new();
            if let Some(game) = game_dir {
                list.push(game.join(&raw_path));
            }
            list.push(root.join(&raw_path));
            list
        };
        folder = candidates
            .into_iter()
            .find(|p| p.is_dir())
            .map(|p| normalize(&p));
    }
    if folder.is_none() {
        let by_stem = root.join(&file_stem);
        if by_stem.is_dir() {
            folder = Some(normalize(&by_stem));
        }
    }
    let folder = folder?;
    Some(ModMeta {
        name,
        file_stem,
        folder: Some(folder),
        user_dir,
        dependencies,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ModToken {
    Word(String),
    Eq,
    LBrace,
    RBrace,
}

impl ModToken {
    fn as_word(&self) -> Option<&str> {
        match self {
            ModToken::Word(w) => Some(w.as_str()),
            _ => None,
        }
    }
}

fn tokenize_mod(text: &str) -> Vec<ModToken> {
    let mut tokens = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(&ch) = chars.peek() {
        if ch.is_whitespace() {
            chars.next();
            continue;
        }
        if ch == '#' {
            for c in chars.by_ref() {
                if c == '\n' {
                    break;
                }
            }
            continue;
        }
        match ch {
            '=' => {
                chars.next();
                tokens.push(ModToken::Eq);
            }
            '{' => {
                chars.next();
                tokens.push(ModToken::LBrace);
            }
            '}' => {
                chars.next();
                tokens.push(ModToken::RBrace);
            }
            '"' => {
                chars.next();
                let mut word = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => {
                            if let Some(next) = chars.next() {
                                word.push(next);
                            }
                        }
                        _ => word.push(c),
                    }
                }
                tokens.push(ModToken::Word(word));
            }
            _ => {
                let mut word = String::new();
                while let Some(&c) = chars.peek() {
                    if c.is_whitespace() || matches!(c, '=' | '{' | '}' | '#' | '"') {
                        break;
                    }
                    word.push(c);
                    chars.next();
                }
                if !word.is_empty() {
                    tokens.push(ModToken::Word(word));
                } else {
                    chars.next();
                }
            }
        }
    }
    tokens
}

fn skip_mod_value(tokens: &[ModToken], i: &mut usize) {
    match tokens.get(*i) {
        Some(ModToken::LBrace) => {
            let mut depth = 1usize;
            *i += 1;
            while *i < tokens.len() && depth > 0 {
                match tokens[*i] {
                    ModToken::LBrace => depth += 1,
                    ModToken::RBrace => depth -= 1,
                    _ => {}
                }
                *i += 1;
            }
        }
        Some(_) => *i += 1,
        None => {}
    }
}

fn find_meta_for_folder<'a>(folder: &Path, metas: &'a [ModMeta]) -> Option<&'a ModMeta> {
    let folder_name = folder
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    metas
        .iter()
        .find(|m| {
            m.folder
                .as_ref()
                .map(|p| same_path(p, folder))
                .unwrap_or(false)
        })
        .or_else(|| {
            metas
                .iter()
                .find(|m| m.file_stem.eq_ignore_ascii_case(&folder_name))
        })
        .or_else(|| {
            metas
                .iter()
                .find(|m| m.name.eq_ignore_ascii_case(&folder_name))
        })
}

fn resolve_dependency<'a>(name: &str, metas: &'a [ModMeta]) -> Option<&'a PathBuf> {
    metas
        .iter()
        .find(|m| {
            m.name.eq_ignore_ascii_case(name)
                || m.file_stem.eq_ignore_ascii_case(name)
                || m.user_dir
                    .as_deref()
                    .map(|u| u.eq_ignore_ascii_case(name))
                    .unwrap_or(false)
        })
        .and_then(|m| m.folder.as_ref())
}

fn add_mod_with_dependencies(
    folder: &Path,
    metas: &[ModMeta],
    result: &mut Vec<PathBuf>,
    visited: &mut Vec<PathBuf>,
) {
    let norm = normalize(folder);
    if contains_path(visited, &norm) {
        return;
    }
    add_if_new(result, norm.clone());
    visited.push(norm.clone());
    if let Some(meta) = find_meta_for_folder(&norm, metas) {
        for dep in &meta.dependencies {
            if let Some(dep_folder) = resolve_dependency(dep, metas) {
                add_mod_with_dependencies(dep_folder, metas, result, visited);
            }
        }
    }
}

fn find_auto_mod_for_save(automatic: &[PathBuf], metas: &[ModMeta], name: &str) -> Option<PathBuf> {
    if let Some(found) = find_by_name(automatic, name) {
        return Some(found);
    }
    for meta in metas {
        let matches = meta.name.eq_ignore_ascii_case(name)
            || meta.file_stem.eq_ignore_ascii_case(name)
            || meta
                .user_dir
                .as_deref()
                .map(|u| u.eq_ignore_ascii_case(name))
                .unwrap_or(false);
        if matches {
            if let Some(folder) = &meta.folder {
                if automatic.iter().any(|m| same_path(m, folder)) {
                    return Some(folder.clone());
                }
            }
        }
    }
    None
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
        let p =
            Path::new(r"C:\Users\x\Documents\Paradox Interactive\Victoria II\GFM\save games\x.v2");
        assert_eq!(save_game_mod_name(p).as_deref(), Some("GFM"));
        let p2 = Path::new(r"C:\Users\x\Documents\Paradox Interactive\Victoria II\save games\x.v2");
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
        let save = tmp
            .join("saves")
            .join("MyMod")
            .join("save games")
            .join("x.v2");
        fs::create_dir_all(save.parent().unwrap()).unwrap();
        fs::write(&save, b"").unwrap();

        let resolution = resolve_mods(None, std::slice::from_ref(&mod_dir), &save);
        assert_eq!(
            resolution.game_dir.as_deref(),
            Some(normalize(&game).as_path())
        );
        assert_eq!(resolution.save_mod_name.as_deref(), Some("MyMod"));
        assert_eq!(resolution.mods, vec![normalize(&mod_dir)]);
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
        let save = tmp
            .join("saves")
            .join("DoD")
            .join("save games")
            .join("x.v2");
        fs::create_dir_all(save.parent().unwrap()).unwrap();
        fs::write(&save, b"").unwrap();

        let resolution = resolve_mods(Some(&game), &[], &save);
        assert_eq!(resolution.save_mod_name.as_deref(), Some("DoD"));
        // Not installed in a mod root discovered automatically (Documents),
        // but the matching logic itself is covered directly:
        assert_eq!(
            find_by_name(std::slice::from_ref(&mod_dir), "DoD"),
            Some(mod_dir)
        );
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn multiple_user_mods_keep_order_and_auto_save_mod_loads_dependencies() {
        let tmp = std::env::temp_dir().join(format!("vic2_mods_multi_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let game = tmp.join("game");
        let mod_root = game.join("mod");
        let extra = mod_root.join("Vic2TestExtra");
        let base = mod_root.join("Vic2TestBase");
        let sub = mod_root.join("Vic2TestSub");
        for mod_dir in [&extra, &base, &sub] {
            fs::create_dir_all(mod_dir.join("localisation")).unwrap();
        }
        fs::create_dir_all(game.join("common")).unwrap();
        fs::create_dir_all(game.join("localisation")).unwrap();
        fs::write(
            mod_root.join("Vic2TestBase.mod"),
            r#"name = "Vic2 Test Base"
path = "mod/Vic2TestBase"
user_dir = "Vic2TestBaseUser"
"#,
        )
        .unwrap();
        fs::write(
            mod_root.join("Vic2TestSub.mod"),
            r#"name = "Vic2 Test Sub"
path = "mod/Vic2TestSub"
user_dir = "Vic2TestSubUser"
dependencies = { "Vic2 Test Base" }
"#,
        )
        .unwrap();
        let save = tmp.join("Vic2TestSubUser").join("save games").join("x.v2");
        fs::create_dir_all(save.parent().unwrap()).unwrap();
        fs::write(&save, b"").unwrap();

        // No user mod paths: the save's user_dir finds the submod, and its
        // declared dependency is loaded right after it (submod wins first).
        let auto = resolve_mods(Some(&game), &[], &save);
        assert_eq!(auto.save_mod_name.as_deref(), Some("Vic2TestSubUser"));
        assert_eq!(auto.mods, vec![normalize(&sub), normalize(&base)]);

        // Explicit mods keep the user's order; dependencies already present
        // are not duplicated and stay in their user supplied position.
        let explicit = resolve_mods(Some(&game), &[extra.clone(), sub.clone()], &save);
        assert_eq!(
            explicit.mods,
            vec![normalize(&extra), normalize(&sub), normalize(&base)]
        );
        let _ = fs::remove_dir_all(&tmp);
    }
}
