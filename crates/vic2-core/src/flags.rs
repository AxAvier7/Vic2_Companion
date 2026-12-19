//! Locates mod/game flag files for country tags.
//! Port of VickyWarAnalyzer's `ModFlags` indexing rules.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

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
        Self { indexes }
    }

    /// Finds the best flag file for a tag across mods first, then the game.
    pub fn find(&self, tag: &str) -> Option<PathBuf> {
        self.find_all(tag).into_iter().next()
    }

    /// Every candidate flag file for a tag, in search order (mods first).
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

    /// Loads the flag of a tag, decoding TGA files to PNG so any webview can
    /// display them. If the first candidate cannot be decoded, later ones are
    /// tried (same behaviour as `ModFlags.getFlag`).
    pub fn load(&self, tag: &str) -> Option<FlagImage> {
        self.find_all(tag)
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
        let tmp = std::env::temp_dir().join(format!(
            "vic2_flags_multimod_{}",
            std::process::id()
        ));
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
        fs::write(mod_a.join("gfx").join("flags").join("BAD.tga"), b"not a tga").unwrap();
        fs::write(mod_a.join("gfx").join("flags").join("ZZZ_readme.txt"), b"text").unwrap();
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
        assert!(provider.load("TST").unwrap().bytes.starts_with(&[0x89, b'P', b'N', b'G']));
        // A tag only present in a lower priority mod or the base game resolves too.
        assert!(provider
            .find("ONB")
            .unwrap()
            .starts_with(&mod_b));
        assert!(provider
            .find("BASE")
            .unwrap()
            .starts_with(&game));
        // Corrupt high priority file falls through to the next mod's flag.
        assert_eq!(provider.load("BAD").unwrap().bytes, b"good-png".to_vec());
        // Non-image files are ignored completely.
        assert!(provider.find("ZZZ").is_none());
        let _ = fs::remove_dir_all(&tmp);
    }
}
