//! Locates mod/game flag files for country tags.
//! Port of VickyWarAnalyzer's `ModFlags` indexing rules.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::localisation::load_government_flag_types;

const EXTENSIONS: &[&str] = &["tga", "png", "gif", "jpg", "jpeg", "bmp"];
const VARIANTS: &[&str] = &[
    "default",
    "generic",
    "common",
    "monarchy",
    "republic",
    "democracy",
    "neutral",
    "fascist",
    "communist",
    "empire",
    "despotism",
    "theocracy",
];

#[derive(Debug, Clone)]
pub struct FlagProvider {
    indexes: Vec<HashMap<String, PathBuf>>,
    /// `government name -> flagType` from each mod/game `common/governments.txt`.
    /// Systems like GFM use it to pick `TAG_republic`, `TAG_monarchy`, etc.
    government_flag_types: HashMap<String, Option<String>>,
}

impl FlagProvider {
    pub fn new(mods: &[PathBuf], game_dir: Option<&Path>) -> Self {
        let mut indexes = Vec::new();
        for m in mods {
            let folder = m.join("gfx").join("flags");
            if folder.is_dir() {
                indexes.push(index_folder(&folder));
            }
        }
        if let Some(game) = game_dir {
            let folder = game.join("gfx").join("flags");
            if folder.is_dir() {
                indexes.push(index_folder(&folder));
            }
        }
        let government_flag_types = load_government_flag_types(mods, game_dir);
        Self {
            indexes,
            government_flag_types,
        }
    }

    /// Flag-type suffix configured for a government (for example `republic`
    /// for GFM's `democracy`). `None` means the plain `TAG` flag is used.
    pub fn flag_type_for_government(&self, government: &str) -> Option<&str> {
        let key = government.trim().to_ascii_lowercase();
        if key.is_empty() {
            return None;
        }
        self.government_flag_types
            .get(&key)
            .and_then(|value| value.as_deref())
    }

    /// Finds the best default (government-agnostic) flag file for a tag.
    pub fn find(&self, tag: &str) -> Option<PathBuf> {
        self.find_all(tag).into_iter().next()
    }

    /// Every candidate default flag file for a tag, in search order (mods first).
    pub fn find_all(&self, tag: &str) -> Vec<PathBuf> {
        let tag = tag.trim();
        if !is_country_tag(tag) {
            return Vec::new();
        }
        let key = tag.to_ascii_uppercase();
        let mut found = Vec::new();
        for index in &self.indexes {
            if let Some(path) = find_in_index(index, &key) {
                if !found.contains(&path) {
                    found.push(path);
                }
            }
        }
        found
    }

    /// Every candidate flag file for a tag under a government, in search order.
    /// Each mod/game source is exhausted before falling back to a lower
    /// priority one: inside a source the government-specific variant
    /// (`TAG_<flagType>`) beats the plain `TAG`, but a plain flag from a mod
    /// always beats a government variant from the base game.
    pub fn find_all_for_government(&self, tag: &str, government: &str) -> Vec<PathBuf> {
        let tag = tag.trim();
        if !is_country_tag(tag) {
            return Vec::new();
        }
        let key = tag.to_ascii_uppercase();
        let mut found = Vec::new();
        let flag_type = self.flag_type_for_government(government);
        for index in &self.indexes {
            if let Some(flag_type) = flag_type {
                let suffix = flag_type.trim().to_ascii_uppercase();
                if !suffix.is_empty() {
                    let base = format!("{key}_{suffix}");
                    if let Some(path) = find_exact(index, &base) {
                        if !found.contains(&path) {
                            found.push(path);
                        }
                    }
                }
            }
            if let Some(path) = find_exact(index, &key) {
                if !found.contains(&path) {
                    found.push(path);
                }
            }
        }
        found
    }

    /// Best flag file for a tag when its current government is known.
    pub fn find_for_government(&self, tag: &str, government: &str) -> Option<PathBuf> {
        self.find_all_for_government(tag, government)
            .into_iter()
            .next()
    }

    /// Loads the default flag of a tag, decoding TGA files to PNG so any
    /// webview can display them. If the first candidate cannot be decoded,
    /// later ones are tried (same behaviour as `ModFlags.getFlag`).
    pub fn load(&self, tag: &str) -> Option<FlagImage> {
        self.find_all(tag).iter().find_map(|path| load_image(path))
    }

    /// Loads the flag of a tag for its current government, picking the
    /// government variant first and falling back to the plain tag flag (and
    /// to lower-priority files if a candidate cannot be decoded).
    pub fn load_for_government(&self, tag: &str, government: &str) -> Option<FlagImage> {
        self.find_all_for_government(tag, government)
            .iter()
            .find_map(|path| load_image(path))
    }
}

/// Raw image bytes ready to be served to the UI (TGA already converted).
#[derive(Debug, Clone)]
pub struct FlagImage {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
}

impl FlagImage {
    /// `data:` URL that can be assigned directly to an `<img src>`.
    pub fn data_url(&self) -> String {
        format!("data:{};base64,{}", self.mime, base64_encode(&self.bytes))
    }
}

/// Minimal standard base64 encoder (RFC 4648, with padding).
pub fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((bytes.len() + 2) / 3 * 4);
    let mut chunks = bytes.chunks_exact(3);
    for chunk in &mut chunks {
        let n = ((chunk[0] as u32) << 16) | ((chunk[1] as u32) << 8) | chunk[2] as u32;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(TABLE[((n >> 6) & 63) as usize] as char);
        out.push(TABLE[(n & 63) as usize] as char);
    }
    match chunks.remainder() {
        [a] => {
            let n = (*a as u32) << 16;
            out.push(TABLE[((n >> 18) & 63) as usize] as char);
            out.push(TABLE[((n >> 12) & 63) as usize] as char);
            out.push('=');
            out.push('=');
        }
        [a, b] => {
            let n = ((*a as u32) << 16) | ((*b as u32) << 8);
            out.push(TABLE[((n >> 18) & 63) as usize] as char);
            out.push(TABLE[((n >> 12) & 63) as usize] as char);
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
            out.push('=');
        }
        _ => {}
    }
    out
}

pub fn load_image(path: &Path) -> Option<FlagImage> {
    let data = fs::read(path).ok()?;
    match flag_kind(path) {
        FlagKind::Tga => {
            let decoded = crate::tga::decode(&data).ok()?;
            let png = crate::tga::encode_png(decoded.width, decoded.height, &decoded.pixels);
            Some(FlagImage {
                bytes: png,
                mime: "image/png",
            })
        }
        FlagKind::Png => Some(FlagImage {
            bytes: data,
            mime: "image/png",
        }),
        FlagKind::Gif => Some(FlagImage {
            bytes: data,
            mime: "image/gif",
        }),
        FlagKind::Jpeg => Some(FlagImage {
            bytes: data,
            mime: "image/jpeg",
        }),
        FlagKind::Bmp => Some(FlagImage {
            bytes: data,
            mime: "image/bmp",
        }),
        FlagKind::Other => None,
    }
}

pub fn is_country_tag(tag: &str) -> bool {
    (2..=4).contains(&tag.len())
        && tag
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

fn index_folder(folder: &Path) -> HashMap<String, PathBuf> {
    let mut index = HashMap::new();
    if let Ok(rows) = fs::read_dir(folder) {
        for entry in rows.filter_map(|e| e.ok()) {
            let path = entry.path();
            if !path.is_file() || !has_flag_extension(&path) {
                continue;
            }
            if let Some(name) = path.file_name() {
                index.insert(name.to_string_lossy().to_ascii_uppercase(), path);
            }
        }
    }
    index
}

fn has_flag_extension(path: &Path) -> bool {
    path.extension()
        .map(|ext| {
            let ext = ext.to_string_lossy().to_ascii_lowercase();
            EXTENSIONS.iter().any(|known| *known == ext)
        })
        .unwrap_or(false)
}

fn find_exact(index: &HashMap<String, PathBuf>, base: &str) -> Option<PathBuf> {
    for ext in EXTENSIONS {
        let key = format!("{base}.{}", ext.to_ascii_uppercase());
        if let Some(p) = index.get(&key) {
            return Some(p.clone());
        }
    }
    None
}

fn find_in_index(index: &HashMap<String, PathBuf>, tag: &str) -> Option<PathBuf> {
    for ext in EXTENSIONS {
        let key = format!("{tag}.{}", ext.to_ascii_uppercase());
        if let Some(p) = index.get(&key) {
            return Some(p.clone());
        }
    }
    for variant in VARIANTS {
        for sep in ["_", " ", "-"] {
            let base = format!("{tag}{sep}{variant}").to_ascii_uppercase();
            for ext in EXTENSIONS {
                let key = format!("{base}.{}", ext.to_ascii_uppercase());
                if let Some(p) = index.get(&key) {
                    return Some(p.clone());
                }
            }
        }
    }
    let mut names: Vec<&String> = index.keys().collect();
    names.sort();
    for name in names {
        if name.starts_with(&format!("{tag}_"))
            || name.starts_with(&format!("{tag} "))
            || name.starts_with(&format!("{tag}-"))
        {
            return index.get(name).cloned();
        }
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlagKind {
    Tga,
    Png,
    Gif,
    Jpeg,
    Bmp,
    Other,
}

pub fn flag_kind(path: &Path) -> FlagKind {
    match path
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .as_deref()
    {
        Some("tga") => FlagKind::Tga,
        Some("png") => FlagKind::Png,
        Some("gif") => FlagKind::Gif,
        Some("jpg") | Some("jpeg") => FlagKind::Jpeg,
        Some("bmp") => FlagKind::Bmp,
        _ => FlagKind::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tiny_tga() -> Vec<u8> {
        let mut data = vec![0u8; 18];
        data[2] = 2; // uncompressed true-colour
        data[12] = 1;
        data[14] = 1;
        data[16] = 24;
        data[17] = 0x20; // top-left
        data.extend_from_slice(&[10, 20, 30]); // BGR
        data
    }

    #[test]
    fn base64_matches_rfc_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn resolves_plain_flag_before_government_variants_and_converts_tga() {
        let tmp = std::env::temp_dir().join(format!("vic2_flags_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let mod_dir = tmp.join("MyMod");
        let flags_dir = mod_dir.join("gfx").join("flags");
        fs::create_dir_all(&flags_dir).unwrap();
        fs::write(flags_dir.join("TST_monarchy.png"), b"pngdata").unwrap();
        fs::write(flags_dir.join("TST.tga"), tiny_tga()).unwrap();

        let provider = FlagProvider::new(&[mod_dir], None);
        let found = provider.find("TST").unwrap();
        assert_eq!(found.file_name().unwrap(), "TST.tga");
        let image = provider.load("TST").unwrap();
        assert_eq!(image.mime, "image/png");
        assert_eq!(&image.bytes[..4], &[0x89, b'P', b'N', b'G']);
        assert!(image.data_url().starts_with("data:image/png;base64,"));
        assert!(provider.load("???").is_none());
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn multiple_mods_override_game_flags_and_later_candidates_are_fallbacks() {
        let tmp = std::env::temp_dir().join(format!("vic2_flags_multimod_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let mod_a = tmp.join("ModA");
        let mod_b = tmp.join("ModB");
        let game = tmp.join("Game");
        for dir in [
            mod_a.join("gfx").join("flags"),
            mod_b.join("gfx").join("flags"),
            game.join("gfx").join("flags"),
        ] {
            fs::create_dir_all(dir).unwrap();
        }
        fs::write(mod_a.join("gfx").join("flags").join("TST.tga"), tiny_tga()).unwrap();
        fs::write(
            mod_a.join("gfx").join("flags").join("BAD.tga"),
            b"not a tga",
        )
        .unwrap();
        fs::write(
            mod_a.join("gfx").join("flags").join("ZZZ_readme.txt"),
            b"text",
        )
        .unwrap();
        fs::write(mod_b.join("gfx").join("flags").join("TST.png"), b"modb").unwrap();
        fs::write(mod_b.join("gfx").join("flags").join("BAD.png"), b"good-png").unwrap();
        fs::write(mod_b.join("gfx").join("flags").join("ONB.png"), b"only-b").unwrap();
        fs::write(game.join("gfx").join("flags").join("TST.png"), b"game").unwrap();
        fs::write(game.join("gfx").join("flags").join("BASE.png"), b"base").unwrap();

        let provider = FlagProvider::new(&[mod_a.clone(), mod_b.clone()], Some(&game));
        // First mod wins for the same tag, the game remains the last fallback.
        let candidates = provider.find_all("TST");
        assert_eq!(candidates.len(), 3);
        assert!(candidates[0].starts_with(&mod_a));
        assert!(candidates[1].starts_with(&mod_b));
        assert!(candidates[2].starts_with(&game));
        assert!(provider
            .load("TST")
            .unwrap()
            .bytes
            .starts_with(&[0x89, b'P', b'N', b'G']));
        // A tag only present in a lower priority mod or the base game resolves too.
        assert!(provider.find("ONB").unwrap().starts_with(&mod_b));
        assert!(provider.find("BASE").unwrap().starts_with(&game));
        // Corrupt high priority file falls through to the next mod's flag.
        assert_eq!(provider.load("BAD").unwrap().bytes, b"good-png".to_vec());
        // Non-image files are ignored completely.
        assert!(provider.find("ZZZ").is_none());
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn chooses_government_flag_type_and_falls_back_to_plain_flag() {
        let tmp =
            std::env::temp_dir().join(format!("vic2_flags_government_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let mod_a = tmp.join("ModA");
        let game = tmp.join("Game");
        for dir in [
            mod_a.join("common"),
            mod_a.join("gfx").join("flags"),
            game.join("common"),
            game.join("gfx").join("flags"),
        ] {
            fs::create_dir_all(dir).unwrap();
        }
        // A mod government definition wins over the base game one. A block
        // without flagType means the plain TAG flag must be used.
        fs::write(
            mod_a.join("common").join("governments.txt"),
            r#"
            democracy = { flagType = republic }
            theocracy = { election = no }
            "#,
        )
        .unwrap();
        fs::write(
            game.join("common").join("governments.txt"),
            r#"
            democracy = { flagType = monarchy }
            hms_government = { flagType = monarchy }
            "#,
        )
        .unwrap();
        fs::write(
            mod_a.join("gfx").join("flags").join("ARG.png"),
            b"arg-plain",
        )
        .unwrap();
        fs::write(
            mod_a.join("gfx").join("flags").join("ARG_republic.png"),
            b"arg-republic",
        )
        .unwrap();
        fs::write(
            mod_a.join("gfx").join("flags").join("ARG_monarchy.png"),
            b"arg-monarchy",
        )
        .unwrap();
        fs::write(game.join("gfx").join("flags").join("ENG.png"), b"eng-plain").unwrap();
        fs::write(
            game.join("gfx").join("flags").join("ENG_monarchy.png"),
            b"eng-monarchy",
        )
        .unwrap();

        let provider = FlagProvider::new(&[mod_a], Some(&game));
        assert_eq!(
            provider.flag_type_for_government("democracy"),
            Some("republic")
        );
        assert_eq!(
            provider.flag_type_for_government("hms_government"),
            Some("monarchy")
        );
        assert_eq!(provider.flag_type_for_government("theocracy"), None);
        // Government variant beats the plain flag; GFM's Argentina is a democracy.
        assert_eq!(
            provider
                .load_for_government("ARG", "democracy")
                .unwrap()
                .bytes,
            b"arg-republic".to_vec()
        );
        assert_eq!(
            provider
                .find_for_government("ARG", "democracy")
                .unwrap()
                .file_name()
                .unwrap(),
            "ARG_republic.png"
        );
        // Game government and flag still resolve when the mod does not define them.
        assert_eq!(
            provider
                .load_for_government("ENG", "hms_government")
                .unwrap()
                .bytes,
            b"eng-monarchy".to_vec()
        );
        // No flagType or no matching variant file: fall back to the plain flag.
        assert_eq!(
            provider
                .load_for_government("ARG", "theocracy")
                .unwrap()
                .bytes,
            b"arg-plain".to_vec()
        );
        assert_eq!(
            provider
                .load_for_government("ENG", "democracy")
                .unwrap()
                .bytes,
            b"eng-plain".to_vec()
        );
        // Unknown government also falls back to the plain flag.
        assert_eq!(
            provider
                .load_for_government("ARG", "nonexistent")
                .unwrap()
                .bytes,
            b"arg-plain".to_vec()
        );
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn mod_plain_flag_beats_base_game_government_variant() {
        let tmp =
            std::env::temp_dir().join(format!("vic2_flags_mod_priority_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let mod_dir = tmp.join("Mod");
        let game = tmp.join("Game");
        for dir in [
            mod_dir.join("common"),
            mod_dir.join("gfx").join("flags"),
            game.join("common"),
            game.join("gfx").join("flags"),
        ] {
            fs::create_dir_all(dir).unwrap();
        }
        fs::write(
            mod_dir.join("common").join("governments.txt"),
            "monarchy = { flagType = monarchy }\n",
        )
        .unwrap();
        fs::write(
            game.join("common").join("governments.txt"),
            "monarchy = { flagType = monarchy }\n",
        )
        .unwrap();
        fs::write(
            mod_dir.join("gfx").join("flags").join("ARA.png"),
            b"mod-plain",
        )
        .unwrap();
        fs::write(
            game.join("gfx").join("flags").join("ARA_monarchy.png"),
            b"base-monarchy",
        )
        .unwrap();
        fs::write(
            game.join("gfx").join("flags").join("ARA.png"),
            b"base-plain",
        )
        .unwrap();

        let provider = FlagProvider::new(&[mod_dir], Some(&game));
        assert_eq!(
            provider
                .load_for_government("ARA", "monarchy")
                .unwrap()
                .bytes,
            b"mod-plain".to_vec()
        );
        let _ = fs::remove_dir_all(&tmp);
    }
}
