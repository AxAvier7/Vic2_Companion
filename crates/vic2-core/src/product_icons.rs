//! Resolves product icons from Victoria II / mod sprite sheets.
//!
//! Vic2 stores goods icons in a horizontal sprite strip (`GFX_resources`,
//! usually `gfx/interface/resources.dds`) with one blank frame at index 0
//! followed by one frame per good in `common/goods.txt` order. Mods that add
//! goods ship their own `goods.txt` and sprite strip, so the icon is resolved
//! from the same layer that defines the good, with mods taking precedence
//! over the base game.

use std::fs;
use std::path::{Path, PathBuf};

use crate::dds;
use crate::flags::base64_encode;
use crate::lexer::{decode_scalar, Token};
use crate::tga::{self, RgbaImage};
use crate::value::TokenCursor;

const SPRITE_NAME: &str = "GFX_resources";
const GOODS_CATEGORIES: &[&str] = &[
    "military_goods",
    "raw_material_goods",
    "industrial_goods",
    "consumer_goods",
];
const DEFAULT_SHEETS: &[&str] = &["gfx/interface/resources.dds", "gfx/interface/resources.tga"];

/// PNG bytes ready to be served to the UI.
#[derive(Debug, Clone)]
pub struct IconImage {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
}

impl IconImage {
    /// `data:` URL that can be assigned directly to an `<img src>`.
    pub fn data_url(&self) -> String {
        format!("data:{};base64,{}", self.mime, base64_encode(&self.bytes))
    }
}

#[derive(Debug, Clone)]
struct SpriteSheet {
    image: RgbaImage,
    frames: u32,
    frame_width: u32,
}

#[derive(Debug, Clone)]
struct IconLayer {
    /// Good names in `common/goods.txt` order, if this layer ships that file.
    goods: Option<Vec<String>>,
    /// Decoded `GFX_resources` strip, if this layer provides one.
    sheet: Option<SpriteSheet>,
}

/// Resolves product names to icons using the same mod precedence as flags
/// and localisation: user mods first, base game last.
#[derive(Debug, Clone)]
pub struct ProductIconProvider {
    layers: Vec<IconLayer>,
}

impl ProductIconProvider {
    pub fn new(mods: &[PathBuf], game_dir: Option<&Path>) -> Self {
        let mut layers = Vec::new();
        for m in mods {
            layers.push(load_layer(m));
        }
        if let Some(game) = game_dir {
            layers.push(load_layer(game));
        }
        Self { layers }
    }

    /// Loads the icon of a product as PNG. Returns `None` when no layer has
    /// an icon for that product (the UI then falls back to the colour swatch).
    pub fn load_icon(&self, product: &str) -> Option<IconImage> {
        let name = product.trim();
        if name.is_empty() {
            return None;
        }

        // Primary path: the effective goods list (highest priority layer that
        // ships common/goods.txt) paired with the effective sprite strip
        // (highest priority layer that ships GFX_resources). This also covers
        // icon-only mods that override resources.dds without changing goods.
        if let (Some(goods_pos), Some(sheet_pos)) = (
            self.layers.iter().position(|l| l.goods.is_some()),
            self.layers.iter().position(|l| l.sheet.is_some()),
        ) {
            let goods_layer = &self.layers[goods_pos];
            let sheet_layer = &self.layers[sheet_pos];
            let goods = goods_layer.goods.as_ref().unwrap();
            let compatible = match &sheet_layer.goods {
                None => true,
                Some(sheet_goods) => goods_pos == sheet_pos || sheet_goods == goods,
            };
            if compatible {
                if let Some(pos) = position_of(goods, name) {
                    if let Some(image) = crop_sheet(sheet_layer.sheet.as_ref().unwrap(), pos + 1) {
                        return Some(image);
                    }
                }
            }
        }

        // Fallback: pair each layer's own goods list with its own strip. This
        // resolves products that only exist in a lower priority mod (merged
        // catalog) and avoids shifted vanilla icons when a mod adds goods
        // without shipping a matching sprite sheet.
        for layer in &self.layers {
            let (Some(goods), Some(sheet)) = (&layer.goods, &layer.sheet) else {
                continue;
            };
            if let Some(pos) = position_of(goods, name) {
                if let Some(image) = crop_sheet(sheet, pos + 1) {
                    return Some(image);
                }
            }
        }
        None
    }
}

fn load_layer(dir: &Path) -> IconLayer {
    let goods = read_goods_order(&dir.join("common").join("goods.txt"));
    let expected_frames = goods.as_ref().map(|g| g.len() as u32 + 1);
    let sheet = load_sheet(dir, expected_frames);
    IconLayer { goods, sheet }
}

fn load_sheet(dir: &Path, expected_frames: Option<u32>) -> Option<SpriteSheet> {
    let sprite_path = dir.join("interface").join("core.gfx");
    let sprite = parse_gfx_sprite(&sprite_path, SPRITE_NAME);
    let declared_frames = sprite
        .as_ref()
        .and_then(|s| s.no_of_frames)
        .filter(|n| *n > 0);

    let mut candidates = Vec::new();
    if let Some(rel) = sprite.as_ref().and_then(|s| s.texture_file.as_deref()) {
        candidates.push(resolve_texture_path(dir, rel));
    }
    for rel in DEFAULT_SHEETS {
        let path = dir.join(rel);
        if !candidates.contains(&path) {
            candidates.push(path);
        }
    }
    // A declared texture that is missing or corrupt falls through to the
    // remaining candidates (which may belong to the same layer).
    let image = candidates
        .iter()
        .find_map(|path| decode_texture_file(path))?;
    let frames = declared_frames
        .or(expected_frames)
        .or_else(|| {
            if image.width % 28 == 0 && image.width / 28 > 1 {
                Some(image.width / 28)
            } else {
                None
            }
        })
        .filter(|n| *n > 0)?;
    let frame_width = image.width / frames;
    if frame_width == 0 {
        return None;
    }
    Some(SpriteSheet {
        image,
        frames,
        frame_width,
    })
}

fn decode_texture_file(path: &Path) -> Option<RgbaImage> {
    let data = fs::read(path).ok()?;
    let kind = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match kind.as_str() {
        "dds" => dds::decode(&data).ok(),
        "tga" => tga::decode(&data).ok(),
        _ => None,
    }
}

fn position_of(goods: &[String], product: &str) -> Option<usize> {
    goods
        .iter()
        .position(|g| g == product)
        .or_else(|| goods.iter().position(|g| g.eq_ignore_ascii_case(product)))
}

fn crop_sheet(sheet: &SpriteSheet, frame_index: usize) -> Option<IconImage> {
    if frame_index >= sheet.frames as usize {
        return None;
    }
    let width = sheet.image.width as usize;
    let height = sheet.image.height as usize;
    let frame_width = sheet.frame_width as usize;
    let x0 = frame_index.checked_mul(frame_width)?;
    if frame_width == 0 || x0 + frame_width > width || height == 0 {
        return None;
    }
    let mut cropped = Vec::with_capacity(frame_width * height * 4);
    for y in 0..height {
        let start = (y * width + x0) * 4;
        cropped.extend_from_slice(&sheet.image.pixels[start..start + frame_width * 4]);
    }
    let png = tga::encode_png(frame_width as u32, height as u32, &cropped);
    Some(IconImage {
        bytes: png,
        mime: "image/png",
    })
}

fn resolve_texture_path(base: &Path, raw: &str) -> PathBuf {
    let mut path = base.to_path_buf();
    for part in raw.split(['/', '\\']) {
        let part = part.trim();
        if part.is_empty() || part == "." || part == ".." {
            continue;
        }
        path.push(part);
    }
    path
}

fn read_goods_order(path: &Path) -> Option<Vec<String>> {
    let bytes = fs::read(path).ok()?;
    let mut cur = TokenCursor::new(&bytes);
    let mut goods = Vec::new();
    loop {
        match cur.next() {
            Token::Eof => break,
            Token::Word(cat_bytes) => {
                let category = decode_scalar(cat_bytes);
                if cur.next() != Token::Eq {
                    continue;
                }
                if cur.next() != Token::LBrace {
                    continue;
                }
                if !GOODS_CATEGORIES.iter().any(|c| *c == category) {
                    skip_block(&mut cur);
                    continue;
                }
                loop {
                    match cur.next() {
                        Token::RBrace | Token::Eof => break,
                        Token::Word(name_bytes) => {
                            let name = decode_scalar(name_bytes);
                            if cur.peek() != Token::Eq {
                                continue;
                            }
                            cur.next(); // '='
                            if cur.next() == Token::LBrace {
                                goods.push(name);
                                skip_block(&mut cur);
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    if goods.is_empty() {
        None
    } else {
        Some(goods)
    }
}

fn skip_block(cur: &mut TokenCursor<'_>) {
    let mut depth = 1usize;
    loop {
        match cur.next() {
            Token::LBrace => depth += 1,
            Token::RBrace => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            Token::Eof => break,
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// interface/core.gfx sprite definition
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
struct SpriteDef {
    texture_file: Option<String>,
    no_of_frames: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
enum GfxToken {
    Word(String),
    Str(String),
    Eq,
    LBrace,
    RBrace,
}

fn parse_gfx_sprite(path: &Path, target: &str) -> Option<SpriteDef> {
    let bytes = fs::read(path).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let tokens = tokenize_gfx(&text);
    let mut i = 0usize;
    while i < tokens.len() {
        let is_sprite_type = matches!(&tokens[i], GfxToken::Word(w) if w.eq_ignore_ascii_case("spriteType"));
        if is_sprite_type {
            let mut j = i + 1;
            if tokens.get(j) == Some(&GfxToken::Eq) {
                j += 1;
            }
            if tokens.get(j) == Some(&GfxToken::LBrace) {
                j += 1;
                let (name, def, next) = parse_sprite_block(&tokens, j);
                if name
                    .as_deref()
                    .is_some_and(|n| n.eq_ignore_ascii_case(target))
                {
                    return Some(def);
                }
                i = next;
                continue;
            }
        }
        i += 1;
    }
    None
}

fn parse_sprite_block(
    tokens: &[GfxToken],
    mut i: usize,
) -> (Option<String>, SpriteDef, usize) {
    let mut name = None;
    let mut def = SpriteDef::default();
    while i < tokens.len() {
        match &tokens[i] {
            GfxToken::RBrace => {
                i += 1;
                break;
            }
            GfxToken::LBrace => {
                i = skip_gfx_block(tokens, i + 1);
            }
            GfxToken::Word(field) => {
                let field = field.to_ascii_lowercase();
                i += 1;
                if tokens.get(i) == Some(&GfxToken::Eq) {
                    i += 1;
                }
                match tokens.get(i) {
                    Some(GfxToken::LBrace) => {
                        i = skip_gfx_block(tokens, i + 1);
                    }
                    Some(GfxToken::Str(value)) | Some(GfxToken::Word(value)) => {
                        match field.as_str() {
                            "name" => name = Some(value.clone()),
                            "texturefile" => def.texture_file = Some(value.clone()),
                            "noofframes" => def.no_of_frames = value.parse::<u32>().ok(),
                            _ => {}
                        }
                        i += 1;
                    }
                    Some(GfxToken::Eq) => {
                        i += 1;
                    }
                    _ => {}
                }
            }
            _ => i += 1,
        }
    }
    (name, def, i)
}

fn skip_gfx_block(tokens: &[GfxToken], mut i: usize) -> usize {
    let mut depth = 1usize;
    while i < tokens.len() {
        match &tokens[i] {
            GfxToken::LBrace => depth += 1,
            GfxToken::RBrace => {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    i
}

fn tokenize_gfx(text: &str) -> Vec<GfxToken> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '#' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        match c {
            '=' => {
                tokens.push(GfxToken::Eq);
                i += 1;
            }
            '{' => {
                tokens.push(GfxToken::LBrace);
                i += 1;
            }
            '}' => {
                tokens.push(GfxToken::RBrace);
                i += 1;
            }
            '"' => {
                i += 1;
                let mut value = String::new();
                while i < chars.len() {
                    let ch = chars[i];
                    i += 1;
                    if ch == '"' {
                        break;
                    }
                    if ch == '\\' && i < chars.len() {
                        let next = chars[i];
                        if next == '\\' || next == '"' {
                            value.push(next);
                            i += 1;
                        } else {
                            value.push('\\');
                        }
                    } else {
                        value.push(ch);
                    }
                }
                tokens.push(GfxToken::Str(value));
            }
            _ => {
                let mut word = String::new();
                while i < chars.len() {
                    let ch = chars[i];
                    if ch.is_whitespace() || matches!(ch, '=' | '{' | '}' | '#' | '"') {
                        break;
                    }
                    word.push(ch);
                    i += 1;
                }
                if !word.is_empty() {
                    tokens.push(GfxToken::Word(word));
                } else {
                    i += 1;
                }
            }
        }
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME_W: usize = 4;
    const FRAME_H: usize = 2;

    fn solid_frame(color: [u8; 4], width: usize, height: usize) -> Vec<u8> {
        let mut pixels = Vec::with_capacity(width * height * 4);
        for _ in 0..width * height {
            pixels.extend_from_slice(&color);
        }
        pixels
    }

    /// Builds an uncompressed BGRA DDS sprite strip. Column 0..frames*fw gets
    /// the frame colours; any extra columns stay transparent.
    fn sheet_dds(frames: usize, colors: &[[u8; 4]], extra_columns: usize) -> Vec<u8> {
        let width = frames * FRAME_W + extra_columns;
        let height = FRAME_H;
        let mut data = vec![0u8; 128];
        data[..4].copy_from_slice(b"DDS ");
        data[4..8].copy_from_slice(&124u32.to_le_bytes());
        data[12..16].copy_from_slice(&(height as u32).to_le_bytes());
        data[16..20].copy_from_slice(&(width as u32).to_le_bytes());
        data[76..80].copy_from_slice(&32u32.to_le_bytes());
        data[80..84].copy_from_slice(&(0x41u32).to_le_bytes());
        data[88..92].copy_from_slice(&32u32.to_le_bytes());
        data[92..96].copy_from_slice(&0x00FF0000u32.to_le_bytes());
        data[96..100].copy_from_slice(&0x0000FF00u32.to_le_bytes());
        data[100..104].copy_from_slice(&0x000000FFu32.to_le_bytes());
        data[104..108].copy_from_slice(&0xFF000000u32.to_le_bytes());
        let mut pixels = vec![0u8; width * height * 4];
        for (frame, color) in colors.iter().enumerate() {
            for y in 0..height {
                for x in 0..FRAME_W {
                    let px = ((y * width) + frame * FRAME_W + x) * 4;
                    // DDS memory order is BGRA for the masks above.
                    pixels[px..px + 4].copy_from_slice(&[color[2], color[1], color[0], color[3]]);
                }
            }
        }
        data.extend_from_slice(&pixels);
        data
    }

    fn sheet_tga(frames: usize, colors: &[[u8; 4]]) -> Vec<u8> {
        let width = frames * FRAME_W;
        let height = FRAME_H;
        let mut data = vec![0u8; 18];
        data[2] = 2; // uncompressed true-colour
        data[12..14].copy_from_slice(&(width as u16).to_le_bytes());
        data[14..16].copy_from_slice(&(height as u16).to_le_bytes());
        data[16] = 32;
        data[17] = 0x28; // top-left origin + 8 alpha bits
        for _y in 0..height {
            for x in 0..width {
                let frame = x / FRAME_W;
                let color = colors[frame];
                data.extend_from_slice(&[color[2], color[1], color[0], color[3]]);
            }
        }
        data
    }

    fn expected_png(color: [u8; 4]) -> Vec<u8> {
        tga::encode_png(
            FRAME_W as u32,
            FRAME_H as u32,
            &solid_frame(color, FRAME_W, FRAME_H),
        )
    }

    fn write_goods(dir: &Path, goods: &[&str]) {
        fs::create_dir_all(dir.join("common")).unwrap();
        let mut text = String::from("raw_material_goods = {\n");
        for g in goods {
            text.push_str(&format!("  {g} = {{ cost = 1.0 }}\n"));
        }
        text.push_str("}\n");
        fs::write(dir.join("common").join("goods.txt"), text).unwrap();
    }

    fn write_core_gfx(dir: &Path, texture: &str, frames: usize) {
        fs::create_dir_all(dir.join("interface")).unwrap();
        let text = format!(
            r#"
            # Big icons must not be picked for GFX_resources.
            spriteType = {{
                name = "GFX_resources_big"
                texturefile = "gfx\\interface\\resources_big.dds"
                noOfFrames = {frames}
            }}
            spriteType = {{
                name = "GFX_resources"
                texturefile = "{texture}"
                noOfFrames = {frames}
                norefcount = yes
            }}
            "#
        );
        fs::write(dir.join("interface").join("core.gfx"), text).unwrap();
    }

    fn png_width(png: &[u8]) -> u32 {
        u32::from_be_bytes([png[16], png[17], png[18], png[19]])
    }

    fn png_height(png: &[u8]) -> u32 {
        u32::from_be_bytes([png[20], png[21], png[22], png[23]])
    }

    #[test]
    fn resolves_products_from_sprite_strip_with_frame_zero_blank() {
        let tmp = std::env::temp_dir().join(format!(
            "vic2_icons_base_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&tmp);
        let game = tmp.join("game");
        write_goods(&game, &["grain", "tools"]);
        let grain = [10, 20, 30, 255];
        let tools = [40, 50, 60, 255];
        // 3 frames (blank + 2 goods) with 2 extra transparent columns, like
        // GFM's 1598px strip for 57 frames.
        let dds = sheet_dds(
            3,
            &[[0, 0, 0, 0], grain, tools],
            2,
        );
        fs::create_dir_all(game.join("gfx").join("interface")).unwrap();
        fs::write(game.join("gfx").join("interface").join("resources.dds"), &dds).unwrap();
        write_core_gfx(&game, r"gfx\\interface\\resources.dds", 3);

        let provider = ProductIconProvider::new(&[], Some(&game));
        // Frame 1 of the strip is the first good; frame 0 is blank.
        let icon = provider.load_icon("grain").unwrap();
        assert_eq!(icon.mime, "image/png");
        assert_eq!(icon.bytes, expected_png(grain));
        assert_eq!(png_width(&icon.bytes), FRAME_W as u32);
        assert_eq!(png_height(&icon.bytes), FRAME_H as u32);
        assert_eq!(
            provider.load_icon("TOOLS").unwrap().bytes,
            expected_png(tools)
        );
        assert!(icon.data_url().starts_with("data:image/png;base64,"));
        assert!(provider.load_icon("unknown").is_none());
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn decodes_tga_sprite_strips() {
        let tmp = std::env::temp_dir().join(format!(
            "vic2_icons_tga_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&tmp);
        let game = tmp.join("game");
        write_goods(&game, &["grain", "tools"]);
        let grain = [1, 2, 3, 255];
        let tools = [4, 5, 6, 255];
        fs::create_dir_all(game.join("gfx").join("interface")).unwrap();
        fs::write(
            game.join("gfx").join("interface").join("resources.tga"),
            sheet_tga(3, &[[0, 0, 0, 0], grain, tools]),
        )
        .unwrap();
        write_core_gfx(&game, "gfx/interface/resources.tga", 3);
        let provider = ProductIconProvider::new(&[], Some(&game));
        assert_eq!(
            provider.load_icon("tools").unwrap().bytes,
            expected_png(tools)
        );
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn multiple_mods_resolve_own_goods_and_fall_back_to_game() {
        let tmp = std::env::temp_dir().join(format!(
            "vic2_icons_multimod_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&tmp);
        let game = tmp.join("game");
        let mod_a = tmp.join("ModA");
        let mod_b = tmp.join("ModB");

        write_goods(&game, &["base_only", "grain"]);
        let game_sheet = sheet_dds(
            3,
            &[[0, 0, 0, 0], [5, 5, 5, 255], [6, 6, 6, 255]],
            0,
        );
        fs::create_dir_all(game.join("gfx").join("interface")).unwrap();
        fs::write(game.join("gfx").join("interface").join("resources.dds"), game_sheet).unwrap();
        write_core_gfx(&game, "gfx/interface/resources.dds", 3);

        // ModA (highest priority): custom_a plus grain (vanilla goods present
        // in a different order than in the base game).
        write_goods(&mod_a, &["custom_a", "grain"]);
        let a_custom = [10, 0, 0, 255];
        let a_grain = [20, 0, 0, 255];
        let mod_a_sheet = sheet_dds(3, &[[0, 0, 0, 0], a_custom, a_grain], 0);
        fs::create_dir_all(mod_a.join("gfx").join("interface")).unwrap();
        fs::write(mod_a.join("gfx").join("interface").join("resources.dds"), mod_a_sheet).unwrap();
        write_core_gfx(&mod_a, "gfx/interface/resources.dds", 3);

        // ModB: a product that exists in no other mod or the base game.
        write_goods(&mod_b, &["grain", "custom_b"]);
        let b_grain = [0, 30, 0, 255];
        let b_custom = [0, 40, 0, 255];
        let mod_b_sheet = sheet_dds(3, &[[0, 0, 0, 0], b_grain, b_custom], 0);
        fs::create_dir_all(mod_b.join("gfx").join("interface")).unwrap();
        fs::write(mod_b.join("gfx").join("interface").join("resources.dds"), mod_b_sheet).unwrap();
        write_core_gfx(&mod_b, "gfx/interface/resources.dds", 3);

        let provider = ProductIconProvider::new(&[mod_a, mod_b], Some(&game));
        assert_eq!(
            provider.load_icon("grain").unwrap().bytes,
            expected_png(a_grain)
        );
        assert_eq!(
            provider.load_icon("custom_a").unwrap().bytes,
            expected_png(a_custom)
        );
        // Mod-only product from a lower priority mod still resolves.
        assert_eq!(
            provider.load_icon("custom_b").unwrap().bytes,
            expected_png(b_custom)
        );
        // Vanilla-only product from the game layer still resolves.
        assert_eq!(
            provider.load_icon("base_only").unwrap().bytes,
            expected_png([5, 5, 5, 255])
        );
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn mod_without_own_sheet_does_not_shift_vanilla_icons() {
        let tmp = std::env::temp_dir().join(format!(
            "vic2_icons_nosheet_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&tmp);
        let game = tmp.join("game");
        let mod_nosheet = tmp.join("ModNoSheet");

        write_goods(&game, &["base_only", "grain"]);
        let base_grain = [7, 7, 7, 255];
        let game_sheet = sheet_dds(3, &[[0, 0, 0, 0], [1, 1, 1, 255], base_grain], 0);
        fs::create_dir_all(game.join("gfx").join("interface")).unwrap();
        fs::write(game.join("gfx").join("interface").join("resources.dds"), game_sheet).unwrap();
        write_core_gfx(&game, "gfx/interface/resources.dds", 3);

        // The mod inserts a new good before grain but ships no sprite strip:
        // grain must still resolve from its own position in the base strip.
        write_goods(&mod_nosheet, &["custom_new", "grain"]);

        let provider = ProductIconProvider::new(&[mod_nosheet], Some(&game));
        assert_eq!(
            provider.load_icon("grain").unwrap().bytes,
            expected_png(base_grain)
        );
        assert!(provider.load_icon("custom_new").is_none());
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn icon_only_mod_overrides_effective_goods_sheet() {
        let tmp = std::env::temp_dir().join(format!(
            "vic2_icons_override_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&tmp);
        let game = tmp.join("game");
        let icon_mod = tmp.join("IconMod");

        write_goods(&game, &["grain", "tools"]);
        fs::create_dir_all(game.join("gfx").join("interface")).unwrap();
        fs::write(
            game.join("gfx").join("interface").join("resources.dds"),
            sheet_dds(3, &[[0, 0, 0, 0], [1, 2, 3, 255], [4, 5, 6, 255]], 0),
        )
        .unwrap();
        write_core_gfx(&game, "gfx/interface/resources.dds", 3);

        // No common/goods.txt: the effective goods order still comes from
        // the base game, while the strip comes from this mod.
        let override_tools = [90, 91, 92, 255];
        fs::create_dir_all(icon_mod.join("gfx").join("interface")).unwrap();
        fs::write(
            icon_mod.join("gfx").join("interface").join("resources.dds"),
            sheet_dds(3, &[[0, 0, 0, 0], [9, 9, 9, 255], override_tools], 0),
        )
        .unwrap();
        write_core_gfx(&icon_mod, "gfx/interface/resources.dds", 3);

        let provider = ProductIconProvider::new(&[icon_mod], Some(&game));
        assert_eq!(
            provider.load_icon("tools").unwrap().bytes,
            expected_png(override_tools)
        );
        let _ = fs::remove_dir_all(&tmp);
    }
}
