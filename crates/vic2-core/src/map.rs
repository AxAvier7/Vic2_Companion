//! Political world map.
//!
//! Reads `map/provinces.bmp`, `map/definition.csv`, `map/default.map` (sea
//! zones), `map/region.txt` (states), state localisation and country colours
//! (`common/countries.txt` + `common/countries/*.txt`) from the active mods
//! and the base game, combines them with province ownership from a savegame
//! and produces a raster of province ids (`u16`, `0` = water/unmapped) plus
//! the metadata needed by the UI.
//!
//! No map assets are bundled with the application: everything comes from the
//! user's own Victoria II installation/mod folders. The raster keeps the
//! native resolution (up to [`MAX_RASTER_WIDTH`] x [`MAX_RASTER_HEIGHT`]) so
//! province shapes and small islands stay crisp.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::config::GameConfig;
use crate::lexer::{decode_scalar, Token};
use crate::localisation::{load_country_names, load_localisation_values, read_governments};
use crate::model::SaveMetadata;
use crate::mods::{resolve_mods, ModResolution};
use crate::save::SaveFile;
use crate::value::{Block, TokenCursor, Value};

pub const MAX_RASTER_WIDTH: u32 = 8192;
pub const MAX_RASTER_HEIGHT: u32 = 4096;

#[derive(Debug)]
pub enum MapError {
    MissingGameDir,
    MissingProvincesBmp,
    MissingDefinitionCsv,
    InvalidBmp(String),
    InvalidDefinitionCsv(String),
    Save(io::Error),
    Io(io::Error),
}

impl fmt::Display for MapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MapError::MissingGameDir => write!(f, "Victoria II game folder not found"),
            MapError::MissingProvincesBmp => write!(f, "map/provinces.bmp not found"),
            MapError::MissingDefinitionCsv => write!(f, "map/definition.csv not found"),
            MapError::InvalidBmp(detail) => write!(f, "invalid provinces.bmp: {detail}"),
            MapError::InvalidDefinitionCsv(detail) => {
                write!(f, "invalid definition.csv: {detail}")
            }
            MapError::Save(error) => write!(f, "could not read the savegame: {error}"),
            MapError::Io(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for MapError {}

impl From<io::Error> for MapError {
    fn from(error: io::Error) -> Self {
        MapError::Io(error)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapProvince {
    pub id: u16,
    pub name: String,
    pub owner: String,
    pub controller: String,
    pub population: i64,
    /// Region/state key from `map/region.txt` (also its localisation key), or
    /// empty for provinces that do not belong to a state.
    pub state: String,
    /// True for sea zones listed in `sea_starts` of `map/default.map`.
    pub sea: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapCountry {
    pub tag: String,
    pub name: String,
    pub color: [u8; 3],
    /// Owned provinces that are actually rendered on the map.
    pub provinces: u32,
    pub population: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapState {
    /// State key from `map/region.txt` (for example `SIC_753`).
    pub id: String,
    pub name: String,
    pub provinces: Vec<u16>,
}

/// Diagnostic counters returned by the core so the Tauri layer can build
/// localised warnings without hardcoding strings in the analysis module.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MapStats {
    pub definition_provinces: usize,
    pub save_provinces: usize,
    pub provinces_not_in_definition: usize,
    pub owned_provinces_not_on_map: usize,
    pub missing_country_colors: usize,
    pub no_owned_provinces: bool,
}

pub struct MapData {
    pub metadata: SaveMetadata,
    pub width: u32,
    pub height: u32,
    pub provinces: Vec<MapProvince>,
    pub countries: Vec<MapCountry>,
    pub states: Vec<MapState>,
    pub mods: Vec<String>,
    pub save_mod: Option<String>,
    pub stats: MapStats,
    /// Row-major province ids, top-left origin, `0` = water/unmapped.
    pub raster: Vec<u16>,
}

// ---------------------------------------------------------------------------
// definition.csv
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct ProvinceDefinition {
    name: String,
}

#[derive(Debug, Clone, Default)]
struct DefinitionSet {
    by_id: BTreeMap<u16, ProvinceDefinition>,
    color_to_id: HashMap<u32, u16>,
}

fn color_key(r: u8, g: u8, b: u8) -> u32 {
    ((r as u32) << 16) | ((g as u32) << 8) | b as u32
}

fn parse_u8_field(bytes: &[u8]) -> Option<u8> {
    let trimmed = std::str::from_utf8(bytes).ok()?.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(value) = trimmed.parse::<i32>() {
        return Some(value.clamp(0, 255) as u8);
    }
    // Some mods contain decimal values (for example `223.` in DoD's
    // definition.csv); round them instead of dropping the whole province.
    let value = trimmed.parse::<f64>().ok()?;
    if !value.is_finite() {
        return None;
    }
    Some(value.round().clamp(0.0, 255.0) as u8)
}

fn parse_definition_csv(bytes: &[u8]) -> DefinitionSet {
    let mut defs = DefinitionSet::default();
    for raw_line in bytes.split(|&b| b == b'\n') {
        let mut line = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
        if let Some(stripped) = line.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
            line = stripped;
        }
        let line = trim_ascii(line);
        if line.is_empty() || line[0] == b'#' {
            continue;
        }
        let mut fields = line.split(|&b| b == b';');
        let Some(id_bytes) = fields.next() else {
            continue;
        };
        let id_text = match std::str::from_utf8(trim_ascii(id_bytes)) {
            Ok(text) => text,
            Err(_) => continue,
        };
        // Header, comments and lake rows have a non-numeric or empty id.
        if id_text.is_empty() || !id_text.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let Ok(id) = id_text.parse::<u32>() else {
            continue;
        };
        if id == 0 || id > u16::MAX as u32 {
            continue;
        }
        let (Some(r), Some(g), Some(b)) = (
            fields.next().and_then(parse_u8_field),
            fields.next().and_then(parse_u8_field),
            fields.next().and_then(parse_u8_field),
        ) else {
            continue;
        };
        let name = fields
            .next()
            .map(decode_scalar)
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let id = id as u16;
        let key = color_key(r, g, b);
        defs.color_to_id.entry(key).or_insert(id);
        defs.by_id.insert(id, ProvinceDefinition { name });
    }
    defs
}

fn trim_ascii(bytes: &[u8]) -> &[u8] {
    let start = bytes
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|b| !b.is_ascii_whitespace())
        .map(|i| i + 1)
        .unwrap_or(start);
    &bytes[start..end]
}

// ---------------------------------------------------------------------------
// BMP decoder (8-bit indexed, 24-bit and 32-bit, BI_RGB / BI_BITFIELDS)
// ---------------------------------------------------------------------------

struct BmpLayout {
    width: usize,
    height: usize,
    bytes_per_pixel: usize,
    row_stride: usize,
    data_offset: usize,
    palette: Option<Vec<u32>>,
}

fn read_u16_le(data: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([data[offset], data[offset + 1]])
}

fn read_u32_le(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ])
}

fn read_i32_le(data: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ])
}

fn parse_bmp_layout(data: &[u8]) -> Result<BmpLayout, MapError> {
    if data.len() < 54 {
        return Err(MapError::InvalidBmp("file is too short".into()));
    }
    if &data[0..2] != b"BM" {
        return Err(MapError::InvalidBmp("missing BM signature".into()));
    }
    let data_offset = read_u32_le(data, 10) as usize;
    let dib_size = read_u32_le(data, 14) as usize;
    if dib_size < 40 {
        return Err(MapError::InvalidBmp(format!(
            "unsupported DIB header size {dib_size}"
        )));
    }
    if 14usize.saturating_add(dib_size) > data.len() {
        return Err(MapError::InvalidBmp("DIB header is truncated".into()));
    }
    let width_i = read_i32_le(data, 18);
    let height_i = read_i32_le(data, 22);
    let planes = read_u16_le(data, 26);
    let bpp = read_u16_le(data, 28);
    let compression = read_u32_le(data, 30);
    let colors_used = read_u32_le(data, 46) as usize;

    if planes != 1 {
        return Err(MapError::InvalidBmp(format!(
            "unsupported plane count {planes}"
        )));
    }
    if width_i <= 0 || height_i == 0 {
        return Err(MapError::InvalidBmp("invalid dimensions".into()));
    }
    let width = width_i as usize;
    let height = height_i.unsigned_abs() as usize;
    if width > 32768 || height > 32768 {
        return Err(MapError::InvalidBmp(format!(
            "dimensions {width}x{height} are too large"
        )));
    }
    if !matches!(bpp, 8 | 24 | 32) {
        return Err(MapError::InvalidBmp(format!(
            "unsupported bit depth {bpp} (expected 8, 24 or 32)"
        )));
    }
    if compression != 0 && !(bpp == 32 && compression == 3) {
        return Err(MapError::InvalidBmp(format!(
            "unsupported compression {compression}"
        )));
    }
    let bytes_per_pixel = match bpp {
        8 => 1,
        24 => 3,
        _ => 4,
    };
    let row_stride = (width * bytes_per_pixel + 3) & !3;
    let palette = if bpp == 8 {
        let palette_offset = 14 + dib_size;
        let count = if colors_used == 0 {
            256
        } else {
            colors_used.min(256)
        };
        let palette_end = palette_offset
            .checked_add(
                count
                    .checked_mul(4)
                    .ok_or_else(|| MapError::InvalidBmp("palette size overflow".into()))?,
            )
            .ok_or_else(|| MapError::InvalidBmp("palette offset overflow".into()))?;
        if palette_end > data.len() {
            return Err(MapError::InvalidBmp("palette is truncated".into()));
        }
        let mut colors = Vec::with_capacity(count);
        for index in 0..count {
            let off = palette_offset + index * 4;
            let b = data[off] as u32;
            let g = data[off + 1] as u32;
            let r = data[off + 2] as u32;
            colors.push((r << 16) | (g << 8) | b);
        }
        Some(colors)
    } else {
        None
    };
    let pixel_bytes = row_stride
        .checked_mul(height)
        .ok_or_else(|| MapError::InvalidBmp("pixel size overflow".into()))?;
    let data_end = data_offset
        .checked_add(pixel_bytes)
        .ok_or_else(|| MapError::InvalidBmp("pixel offset overflow".into()))?;
    if data_end > data.len() {
        return Err(MapError::InvalidBmp("pixel data is truncated".into()));
    }
    Ok(BmpLayout {
        width,
        height,
        bytes_per_pixel,
        row_stride,
        data_offset,
        palette,
    })
}

fn scaled_dimensions(width: u32, height: u32) -> (u32, u32) {
    let width = width.max(1);
    let height = height.max(1);
    if width <= MAX_RASTER_WIDTH && height <= MAX_RASTER_HEIGHT {
        return (width, height);
    }
    let scale =
        (width as f64 / MAX_RASTER_WIDTH as f64).max(height as f64 / MAX_RASTER_HEIGHT as f64);
    let out_w = ((width as f64 / scale).round() as u32).clamp(1, MAX_RASTER_WIDTH);
    let out_h = ((height as f64 / scale).round() as u32).clamp(1, MAX_RASTER_HEIGHT);
    (out_w, out_h)
}

fn build_raster(
    data: &[u8],
    layout: &BmpLayout,
    defs: &DefinitionSet,
) -> Result<(u32, u32, Vec<u16>), MapError> {
    let (out_w, out_h) = scaled_dimensions(layout.width as u32, layout.height as u32);
    let out_w_usize = out_w as usize;
    let out_h_usize = out_h as usize;
    let mut ids = vec![0u16; out_w_usize * out_h_usize];

    // 8-bit indexed maps can be converted through a palette->id lookup table.
    let index_to_id: Option<Vec<u16>> = layout.palette.as_ref().map(|palette| {
        let mut table = vec![0u16; 256];
        for (index, color) in palette.iter().enumerate() {
            if let Some(id) = defs.color_to_id.get(color) {
                table[index] = *id;
            }
        }
        table
    });

    for out_y in 0..out_h_usize {
        let src_y_top = ((out_y as u64 * layout.height as u64) / out_h as u64) as usize;
        // Victoria II / Clausewitz `provinces.bmp` files store rows top-to-bottom
        // (north at the start of the pixel data) even when `biHeight` is positive,
        // unlike standard BMP files whose positive height means bottom-up. Read the
        // file row as the top-origin row so the map renders north-up.
        let src_row = src_y_top;
        let row_start = layout.data_offset + src_row * layout.row_stride;
        let row_end = row_start + layout.width * layout.bytes_per_pixel;
        let row = &data[row_start..row_end];
        let dst_row = out_y * out_w_usize;
        for out_x in 0..out_w_usize {
            let src_x = ((out_x as u64 * layout.width as u64) / out_w as u64) as usize;
            let id = match layout.bytes_per_pixel {
                1 => index_to_id
                    .as_ref()
                    .and_then(|table| table.get(row[src_x] as usize))
                    .copied()
                    .unwrap_or(0),
                3 => {
                    let off = src_x * 3;
                    let key = color_key(row[off + 2], row[off + 1], row[off]);
                    defs.color_to_id.get(&key).copied().unwrap_or(0)
                }
                4 => {
                    let off = src_x * 4;
                    let key = color_key(row[off + 2], row[off + 1], row[off]);
                    defs.color_to_id.get(&key).copied().unwrap_or(0)
                }
                _ => 0,
            };
            ids[dst_row + out_x] = id;
        }
    }
    Ok((out_w, out_h, ids))
}

// ---------------------------------------------------------------------------
// region.txt (states) and default.map (sea zones)
// ---------------------------------------------------------------------------

/// State keys in `map/region.txt` look like `SIC_753`, `ENG_1264`, `NA_1` or
/// `SA_1`: a 2-4 alphanumeric prefix followed by `_` and a number. Other keys
/// (for example DoD's `any_province_scope`) are quirks of the map format and
/// are ignored.
fn is_state_key(key: &str) -> bool {
    let Some((tag, number)) = key.split_once('_') else {
        return false;
    };
    (2..=4).contains(&tag.len())
        && tag
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        && !number.is_empty()
        && number.bytes().all(|b| b.is_ascii_digit())
}

fn parse_region_txt(bytes: &[u8]) -> Vec<(String, Vec<u16>)> {
    let mut entries = Vec::new();
    let mut cursor = TokenCursor::new(bytes);
    loop {
        match cursor.next() {
            Token::Eof => break,
            Token::Word(key_bytes) => {
                let key = decode_scalar(key_bytes);
                if cursor.peek() != Token::Eq {
                    continue;
                }
                cursor.next(); // '='
                if !is_state_key(&key) || cursor.peek() != Token::LBrace {
                    cursor.skip_value();
                    continue;
                }
                cursor.next(); // '{'
                let mut provinces = Vec::new();
                loop {
                    match cursor.next() {
                        Token::Word(value) => {
                            if let Ok(id) = decode_scalar(value).trim().parse::<u32>() {
                                if id > 0 && id <= u16::MAX as u32 {
                                    provinces.push(id as u16);
                                }
                            }
                        }
                        Token::RBrace | Token::Eof => break,
                        _ => {}
                    }
                }
                entries.push((key, provinces));
            }
            _ => {}
        }
    }
    entries
}

fn parse_sea_starts(bytes: &[u8]) -> BTreeSet<u16> {
    let mut sea = BTreeSet::new();
    let mut cursor = TokenCursor::new(bytes);
    loop {
        match cursor.next() {
            Token::Eof => break,
            Token::Word(key_bytes) => {
                let key = decode_scalar(key_bytes);
                if cursor.peek() != Token::Eq {
                    continue;
                }
                cursor.next(); // '='
                if key.eq_ignore_ascii_case("sea_starts") && cursor.peek() == Token::LBrace {
                    cursor.next(); // '{'
                    loop {
                        match cursor.next() {
                            Token::Word(value) => {
                                if let Ok(id) = decode_scalar(value).trim().parse::<u32>() {
                                    if id > 0 && id <= u16::MAX as u32 {
                                        sea.insert(id as u16);
                                    }
                                }
                            }
                            Token::RBrace | Token::Eof => break,
                            _ => {}
                        }
                    }
                } else {
                    cursor.skip_value();
                }
            }
            _ => {}
        }
    }
    sea
}

// ---------------------------------------------------------------------------
// Resource resolution and raster cache
// ---------------------------------------------------------------------------

struct MapResources {
    provinces_bmp: PathBuf,
    definition_csv: PathBuf,
    region_txt: Option<PathBuf>,
    default_map: Option<PathBuf>,
}

fn resource_roots(resolution: &ModResolution) -> Vec<PathBuf> {
    let mut roots = resolution.mods.clone();
    if let Some(game) = &resolution.game_dir {
        if !roots.iter().any(|root| root == game) {
            roots.push(game.clone());
        }
    }
    roots
}

fn resolve_map_resources(resolution: &ModResolution) -> Result<MapResources, MapError> {
    let roots = resource_roots(resolution);
    if roots.is_empty() {
        return Err(MapError::MissingGameDir);
    }
    let find = |name: &str| {
        roots
            .iter()
            .map(|root| root.join("map").join(name))
            .find(|path| path.is_file())
    };
    let provinces_bmp = find("provinces.bmp").ok_or(MapError::MissingProvincesBmp)?;
    let definition_csv = find("definition.csv").ok_or(MapError::MissingDefinitionCsv)?;
    Ok(MapResources {
        provinces_bmp,
        definition_csv,
        region_txt: find("region.txt"),
        default_map: find("default.map"),
    })
}

#[derive(Debug, Clone)]
struct MapRaster {
    width: u32,
    height: u32,
    ids: Vec<u16>,
    definitions: BTreeMap<u16, String>,
    province_state: HashMap<u16, String>,
    states: Vec<MapState>,
    sea_ids: BTreeSet<u16>,
}

fn file_stamp(path: &Path) -> String {
    let meta = fs::metadata(path).ok();
    let mtime_ms = meta
        .as_ref()
        .and_then(|m| m.modified().ok())
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let len = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    format!("{}|{mtime_ms}|{len}", path.to_string_lossy())
}

fn cache_key(resolution: &ModResolution, resources: &MapResources) -> String {
    let roots: Vec<String> = resource_roots(resolution)
        .iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect();
    format!(
        "roots={};bmp={};def={};region={};default={}",
        roots.join(";"),
        file_stamp(&resources.provinces_bmp),
        file_stamp(&resources.definition_csv),
        resources
            .region_txt
            .as_deref()
            .map(file_stamp)
            .unwrap_or_default(),
        resources
            .default_map
            .as_deref()
            .map(file_stamp)
            .unwrap_or_default()
    )
}

/// Cache of the decoded map raster. It is invalidated when the mod/game
/// folders change or when `provinces.bmp` / `definition.csv` change their
/// modification time or size.
#[derive(Default)]
pub struct MapCache {
    key: Option<String>,
    raster: Option<MapRaster>,
}

impl MapCache {
    fn load(&mut self, resolution: &ModResolution) -> Result<&MapRaster, MapError> {
        let resources = resolve_map_resources(resolution)?;
        let key = cache_key(resolution, &resources);
        let hit = self.key.as_deref() == Some(key.as_str()) && self.raster.is_some();
        if !hit {
            let bmp_bytes = fs::read(&resources.provinces_bmp)?;
            let layout = parse_bmp_layout(&bmp_bytes)?;
            let csv_bytes = fs::read(&resources.definition_csv)?;
            let defs = parse_definition_csv(&csv_bytes);
            if defs.by_id.is_empty() {
                return Err(MapError::InvalidDefinitionCsv(
                    "no valid province rows were found".into(),
                ));
            }
            let (width, height, ids) = build_raster(&bmp_bytes, &layout, &defs)?;
            let definitions: BTreeMap<u16, String> = defs
                .by_id
                .into_iter()
                .map(|(id, def)| (id, def.name))
                .collect();
            let sea_ids = resources
                .default_map
                .as_deref()
                .and_then(|path| fs::read(path).ok())
                .map(|bytes| parse_sea_starts(&bytes))
                .unwrap_or_default();
            let raw_states = resources
                .region_txt
                .as_deref()
                .and_then(|path| fs::read(path).ok())
                .map(|bytes| parse_region_txt(&bytes))
                .unwrap_or_default();
            let mut province_state: HashMap<u16, String> = HashMap::new();
            let mut state_entries: Vec<(String, Vec<u16>)> = Vec::new();
            for (state_key, province_ids) in raw_states {
                let mut kept = Vec::new();
                for id in province_ids {
                    // Only land provinces present in definition.csv belong to
                    // a state, and the first state listed wins if mods repeat
                    // a province.
                    if !definitions.contains_key(&id)
                        || sea_ids.contains(&id)
                        || province_state.contains_key(&id)
                    {
                        continue;
                    }
                    province_state.insert(id, state_key.clone());
                    kept.push(id);
                }
                if !kept.is_empty() {
                    kept.sort_unstable();
                    state_entries.push((state_key, kept));
                }
            }
            let state_keys: Vec<String> =
                state_entries.iter().map(|(key, _)| key.clone()).collect();
            let state_names = load_localisation_values(
                &resolution.mods,
                resolution.game_dir.as_deref(),
                &state_keys,
            );
            let states = state_entries
                .into_iter()
                .map(|(state_key, provinces)| {
                    let name = state_names
                        .get(&state_key)
                        .map(|value| value.trim().to_string())
                        .filter(|value| !value.is_empty())
                        .unwrap_or_else(|| state_key.clone());
                    MapState {
                        id: state_key,
                        name,
                        provinces,
                    }
                })
                .collect();
            self.key = Some(key);
            self.raster = Some(MapRaster {
                width,
                height,
                ids,
                definitions,
                province_state,
                states,
                sea_ids,
            });
        }
        self.raster
            .as_ref()
            .ok_or_else(|| MapError::InvalidDefinitionCsv("map raster cache is empty".into()))
    }
}

// ---------------------------------------------------------------------------
// Country colours
// ---------------------------------------------------------------------------

fn parse_countries_txt(bytes: &[u8]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for raw_line in bytes.split(|&b| b == b'\n') {
        let mut line = raw_line.strip_suffix(b"\r").unwrap_or(raw_line);
        if let Some(stripped) = line.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
            line = stripped;
        }
        let text = decode_scalar(line);
        let text = text.split('#').next().unwrap_or("").trim();
        if text.is_empty() {
            continue;
        }
        let Some((key, value)) = text.split_once('=') else {
            continue;
        };
        let tag = key.trim().trim_matches('"').to_ascii_uppercase();
        let rel = value.trim().trim_matches('"').to_string();
        if tag.is_empty() || rel.is_empty() {
            continue;
        }
        if tag.len() > 4 || !tag.bytes().all(|b| b.is_ascii_alphanumeric()) {
            continue;
        }
        out.push((tag, rel));
    }
    out
}

fn parse_country_color(bytes: &[u8]) -> Option<[u8; 3]> {
    let mut cursor = TokenCursor::new(bytes);
    loop {
        match cursor.next() {
            Token::Eof => return None,
            Token::Word(key_bytes) => {
                let key = decode_scalar(key_bytes);
                if cursor.peek() != Token::Eq {
                    continue;
                }
                cursor.next(); // '='
                if key.eq_ignore_ascii_case("color") {
                    if cursor.peek() != Token::LBrace {
                        cursor.skip_value();
                        continue;
                    }
                    cursor.next(); // '{'
                    let mut values: Vec<u8> = Vec::with_capacity(3);
                    loop {
                        match cursor.next() {
                            Token::Word(value) => {
                                if let Ok(number) = decode_scalar(value).trim().parse::<i32>() {
                                    if values.len() < 3 {
                                        values.push(number.clamp(0, 255) as u8);
                                    }
                                }
                            }
                            Token::RBrace | Token::Eof => break,
                            _ => {}
                        }
                    }
                    if values.len() == 3 {
                        return Some([values[0], values[1], values[2]]);
                    }
                } else {
                    cursor.skip_value();
                }
            }
            _ => {}
        }
    }
}

fn load_country_colors(
    mods: &[PathBuf],
    game_dir: Option<&Path>,
    tags: &BTreeSet<String>,
) -> HashMap<String, [u8; 3]> {
    let mut roots: Vec<PathBuf> = mods.to_vec();
    if let Some(game) = game_dir {
        if !roots.iter().any(|root| root == game) {
            roots.push(game.to_path_buf());
        }
    }
    let mut candidates: HashMap<String, Vec<(PathBuf, String)>> = HashMap::new();
    for root in &roots {
        let countries_txt = root.join("common").join("countries.txt");
        let Ok(bytes) = fs::read(&countries_txt) else {
            continue;
        };
        for (tag, rel) in parse_countries_txt(&bytes) {
            if tags.contains(&tag) {
                candidates.entry(tag).or_default().push((root.clone(), rel));
            }
        }
    }
    let mut colors = HashMap::new();
    for (tag, paths) in candidates {
        for (root, rel) in paths {
            let path = root.join("common").join(rel.trim());
            let Ok(bytes) = fs::read(&path) else {
                continue;
            };
            if let Some(color) = parse_country_color(&bytes) {
                colors.insert(tag, color);
                break;
            }
        }
    }
    colors
}

/// Deterministic fallback colour for countries without a `color` definition
/// (dynamic tags, incomplete mods, etc.).
pub fn fallback_country_color(tag: &str) -> [u8; 3] {
    let mut hash: u32 = 2_166_136_261;
    for byte in tag.trim().to_ascii_uppercase().bytes() {
        hash ^= byte as u32;
        hash = hash.wrapping_mul(16_777_619);
    }
    let hue = (hash % 360) as f32;
    let saturation = 0.55 + (((hash >> 9) % 20) as f32) / 100.0;
    let lightness = 0.42 + (((hash >> 17) % 16) as f32) / 100.0;
    hsl_to_rgb(hue, saturation, lightness)
}

fn hsl_to_rgb(hue: f32, saturation: f32, lightness: f32) -> [u8; 3] {
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let sector = hue / 60.0;
    let x = chroma * (1.0 - (sector % 2.0 - 1.0).abs());
    let (r1, g1, b1) = match sector as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let m = lightness - chroma / 2.0;
    [
        ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}

// ---------------------------------------------------------------------------
// Savegame province extraction
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
struct SaveProvince {
    name: String,
    owner: String,
    controller: String,
    population: i64,
}

#[derive(Debug, Default)]
struct SaveMapData {
    metadata: SaveMetadata,
    provinces: BTreeMap<u32, SaveProvince>,
}

fn is_province_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= 4 && key.bytes().all(|b| b.is_ascii_digit())
}

fn parse_i64(text: &str) -> i64 {
    let trimmed = text.trim();
    trimmed
        .parse::<i64>()
        .unwrap_or_else(|_| trimmed.parse::<f64>().unwrap_or(0.0) as i64)
}

fn load_save_province(block: &Block) -> SaveProvince {
    let name = block
        .get_scalar("name")
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let owner = block
        .get_scalar("owner")
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let controller = block
        .get_scalar("controller")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| owner.clone());
    let mut population = 0i64;
    for (_, value) in &block.fields {
        let Value::Block(child) = value else {
            continue;
        };
        if let Some(size) = child.get_scalar("size") {
            population += parse_i64(size) * 4;
        }
    }
    SaveProvince {
        name,
        owner,
        controller,
        population,
    }
}

fn parse_map_save(bytes: &[u8]) -> SaveMapData {
    let mut data = SaveMapData::default();
    let mut cursor = TokenCursor::new(bytes);
    loop {
        match cursor.next() {
            Token::Eof => break,
            Token::Word(key_bytes) => {
                let key = decode_scalar(key_bytes);
                if cursor.peek() != Token::Eq {
                    continue;
                }
                cursor.next(); // '='
                match key.as_str() {
                    "date" => {
                        if data.metadata.date.is_empty() {
                            if let Some(value) = cursor.read_scalar() {
                                data.metadata.date = value;
                            }
                        } else {
                            cursor.skip_value();
                        }
                    }
                    "start_date" => {
                        if data.metadata.start_date.is_empty() {
                            if let Some(value) = cursor.read_scalar() {
                                data.metadata.start_date = value;
                            }
                        } else {
                            cursor.skip_value();
                        }
                    }
                    "player" => {
                        if data.metadata.player.is_empty() {
                            if let Some(value) = cursor.read_scalar() {
                                data.metadata.player = value;
                            }
                        } else {
                            cursor.skip_value();
                        }
                    }
                    _ if is_province_key(&key) => {
                        if cursor.peek() == Token::LBrace {
                            cursor.next();
                            let block = cursor.parse_block();
                            if let Ok(id) = key.parse::<u32>() {
                                data.provinces.insert(id, load_save_province(&block));
                            }
                        } else {
                            cursor.skip_value();
                        }
                    }
                    _ => cursor.skip_value(),
                }
            }
            _ => {}
        }
    }
    data
}

// ---------------------------------------------------------------------------
// Public analysis entry points
// ---------------------------------------------------------------------------

/// Builds the political map for a save without keeping a cache between calls.
pub fn analyze_map(save_path: &Path, config: &GameConfig) -> Result<MapData, MapError> {
    let mut cache = MapCache::default();
    analyze_map_cached(&mut cache, save_path, config)
}

/// Builds the political map for a save reusing the decoded raster when the
/// game/mod map files have not changed.
pub fn analyze_map_cached(
    cache: &mut MapCache,
    save_path: &Path,
    config: &GameConfig,
) -> Result<MapData, MapError> {
    let file = SaveFile::open(save_path).map_err(MapError::Save)?;
    let save_bytes = file.bytes();
    let resolution = resolve_mods(
        config.game_dir_path().as_deref(),
        &config.mod_path_bufs(),
        save_path,
    );
    let raster = cache.load(&resolution)?;
    let save = parse_map_save(save_bytes);
    Ok(build_map_data(&save, save_bytes, raster, &resolution))
}

fn build_map_data(
    save: &SaveMapData,
    save_bytes: &[u8],
    raster: &MapRaster,
    resolution: &ModResolution,
) -> MapData {
    let mut stats = MapStats {
        definition_provinces: raster.definitions.len(),
        ..MapStats::default()
    };

    let present_ids: BTreeSet<u16> = raster.ids.iter().copied().collect();

    let mut provinces: BTreeMap<u16, MapProvince> = raster
        .definitions
        .iter()
        .map(|(id, name)| {
            (
                *id,
                MapProvince {
                    id: *id,
                    name: name.clone(),
                    owner: String::new(),
                    controller: String::new(),
                    population: 0,
                    state: raster.province_state.get(id).cloned().unwrap_or_default(),
                    sea: raster.sea_ids.contains(id),
                },
            )
        })
        .collect();

    let mut tags: BTreeSet<String> = BTreeSet::new();
    let mut owned_counts: HashMap<String, u32> = HashMap::new();
    let mut owned_population: HashMap<String, i64> = HashMap::new();

    for (raw_id, saved) in &save.provinces {
        if *raw_id == 0 || *raw_id > u16::MAX as u32 {
            stats.provinces_not_in_definition += 1;
            continue;
        }
        let id = *raw_id as u16;
        stats.save_provinces += 1;
        let in_definition = raster.definitions.contains_key(&id);
        if !in_definition {
            stats.provinces_not_in_definition += 1;
        }
        let state = raster.province_state.get(&id).cloned().unwrap_or_default();
        let sea = raster.sea_ids.contains(&id);
        let entry = provinces.entry(id).or_insert_with(|| MapProvince {
            id,
            name: String::new(),
            owner: String::new(),
            controller: String::new(),
            population: 0,
            state,
            sea,
        });
        if !saved.name.is_empty() {
            entry.name = saved.name.clone();
        }
        entry.owner = saved.owner.clone();
        entry.controller = saved.controller.clone();
        entry.population = saved.population;

        let visible = present_ids.contains(&id) && !entry.sea;
        if !saved.owner.is_empty() {
            if !visible {
                stats.owned_provinces_not_on_map += 1;
            }
            tags.insert(saved.owner.clone());
            if visible {
                *owned_counts.entry(saved.owner.clone()).or_insert(0) += 1;
                *owned_population.entry(saved.owner.clone()).or_insert(0) += saved.population;
            }
        }
        if !saved.controller.is_empty() {
            tags.insert(saved.controller.clone());
        }
    }

    stats.no_owned_provinces = owned_counts.is_empty();

    let governments = read_governments(save_bytes);
    let country_input: Vec<(String, String)> = tags
        .iter()
        .map(|tag| {
            (
                tag.clone(),
                governments.get(tag).cloned().unwrap_or_default(),
            )
        })
        .collect();
    let names = load_country_names(
        &resolution.mods,
        resolution.game_dir.as_deref(),
        &country_input,
    );
    let colors = load_country_colors(&resolution.mods, resolution.game_dir.as_deref(), &tags);

    let mut countries: Vec<MapCountry> = tags
        .iter()
        .map(|tag| {
            let color = match colors.get(tag) {
                Some(color) => *color,
                None => {
                    stats.missing_country_colors += 1;
                    fallback_country_color(tag)
                }
            };
            MapCountry {
                tag: tag.clone(),
                name: names.get(tag).cloned().unwrap_or_else(|| tag.clone()),
                color,
                provinces: owned_counts.get(tag).copied().unwrap_or(0),
                population: owned_population.get(tag).copied().unwrap_or(0),
            }
        })
        .collect();
    countries.sort_by(|a, b| {
        b.provinces
            .cmp(&a.provinces)
            .then_with(|| b.population.cmp(&a.population))
            .then_with(|| a.tag.cmp(&b.tag))
    });

    MapData {
        metadata: save.metadata.clone(),
        width: raster.width,
        height: raster.height,
        provinces: provinces.into_values().collect(),
        countries,
        states: raster.states.clone(),
        mods: resolution.mod_names(),
        save_mod: resolution.save_mod_name.clone(),
        stats,
        raster: raster.ids.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_bmp24(width: usize, height: usize, pixels: &[[u8; 3]]) -> Vec<u8> {
        assert_eq!(pixels.len(), width * height);
        let row_stride = (width * 3 + 3) & !3;
        let data_size = row_stride * height;
        let mut out = vec![0u8; 54 + data_size];
        out[0..2].copy_from_slice(b"BM");
        out[2..6].copy_from_slice(&((54 + data_size) as u32).to_le_bytes());
        out[10..14].copy_from_slice(&54u32.to_le_bytes());
        out[14..18].copy_from_slice(&40u32.to_le_bytes());
        out[18..22].copy_from_slice(&(width as i32).to_le_bytes());
        out[22..26].copy_from_slice(&(height as i32).to_le_bytes());
        out[26..28].copy_from_slice(&1u16.to_le_bytes());
        out[28..30].copy_from_slice(&24u16.to_le_bytes());
        // Store rows top-down like Victoria II `provinces.bmp` (positive height).
        for file_row in 0..height {
            let src_row = file_row;
            for x in 0..width {
                let pixel = pixels[src_row * width + x];
                let off = 54 + file_row * row_stride + x * 3;
                out[off] = pixel[2];
                out[off + 1] = pixel[1];
                out[off + 2] = pixel[0];
            }
        }
        out
    }

    fn make_bmp8(width: usize, height: usize, palette: &[[u8; 3]], indices: &[u8]) -> Vec<u8> {
        assert_eq!(indices.len(), width * height);
        let row_stride = (width + 3) & !3;
        let palette_size = palette.len() * 4;
        let data_offset = 14 + 40 + palette_size;
        let data_size = row_stride * height;
        let mut out = vec![0u8; data_offset + data_size];
        out[0..2].copy_from_slice(b"BM");
        out[2..6].copy_from_slice(&((data_offset + data_size) as u32).to_le_bytes());
        out[10..14].copy_from_slice(&(data_offset as u32).to_le_bytes());
        out[14..18].copy_from_slice(&40u32.to_le_bytes());
        out[18..22].copy_from_slice(&(width as i32).to_le_bytes());
        out[22..26].copy_from_slice(&(height as i32).to_le_bytes());
        out[26..28].copy_from_slice(&1u16.to_le_bytes());
        out[28..30].copy_from_slice(&8u16.to_le_bytes());
        out[46..50].copy_from_slice(&(palette.len() as u32).to_le_bytes());
        for (index, color) in palette.iter().enumerate() {
            let off = 14 + 40 + index * 4;
            out[off] = color[2];
            out[off + 1] = color[1];
            out[off + 2] = color[0];
        }
        for file_row in 0..height {
            let src_row = file_row;
            for x in 0..width {
                out[data_offset + file_row * row_stride + x] = indices[src_row * width + x];
            }
        }
        out
    }

    fn make_bmp32_top_down(width: usize, height: usize, pixels: &[[u8; 3]]) -> Vec<u8> {
        assert_eq!(pixels.len(), width * height);
        let data_size = width * height * 4;
        let mut out = vec![0u8; 54 + data_size];
        out[0..2].copy_from_slice(b"BM");
        out[2..6].copy_from_slice(&((54 + data_size) as u32).to_le_bytes());
        out[10..14].copy_from_slice(&54u32.to_le_bytes());
        out[14..18].copy_from_slice(&40u32.to_le_bytes());
        out[18..22].copy_from_slice(&(width as i32).to_le_bytes());
        out[22..26].copy_from_slice(&(-(height as i32)).to_le_bytes());
        out[26..28].copy_from_slice(&1u16.to_le_bytes());
        out[28..30].copy_from_slice(&32u16.to_le_bytes());
        for (index, pixel) in pixels.iter().enumerate() {
            let off = 54 + index * 4;
            out[off] = pixel[2];
            out[off + 1] = pixel[1];
            out[off + 2] = pixel[0];
            out[off + 3] = 255;
        }
        out
    }

    fn unique_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "vic2_map_{name}_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_file(path: &Path, bytes: &[u8]) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, bytes).unwrap();
    }

    fn sample_save() -> Vec<u8> {
        br#"date="1841.7.1"
player="FRA"
start_date="1836.1.1"
1=
{
    name="Alpha"
    owner="FRA"
    controller="FRA"
    farmers=
    {
        size=10
    }
    artisans=
    {
        size=3
    }
}
2=
{
    name="Beta"
    owner="FRA"
    controller="ENG"
    farmers=
    {
        size=5
    }
}
3=
{
    name="Sea"
    garrison=100.0
}
7=
{
    name="Modland"
    owner="FRA"
    controller="ENG"
    farmers=
    {
        size=4
    }
}
FRA=
{
	government="monarchy"
}
"#
        .to_vec()
    }

    #[test]
    fn parses_definition_csv_with_bom_crlf_comments_lakes_and_cp1252() {
        let mut csv = Vec::new();
        csv.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
        csv.extend_from_slice(b"province;red;green;blue;x;x\r\n");
        csv.extend_from_slice(b"\r\n");
        csv.extend_from_slice(b"# comment\r\n");
        csv.extend_from_slice(b"1;255;0;0;Alpha;x\r\n");
        csv.extend_from_slice(b"2;0;255;0;Espa\xF1a;x\r\n");
        csv.extend_from_slice(b";56;201;201;Lake 1;x\r\n");
        csv.extend_from_slice(b"bad-row\r\n");
        csv.extend_from_slice(b"3;0;0;255;Gamma;x\r\n");
        let defs = parse_definition_csv(&csv);
        assert_eq!(defs.by_id.len(), 3);
        assert_eq!(defs.by_id.get(&1).unwrap().name, "Alpha");
        assert_eq!(defs.by_id.get(&2).unwrap().name, "España");
        assert_eq!(defs.color_to_id.get(&color_key(255, 0, 0)), Some(&1));
        assert_eq!(defs.color_to_id.get(&color_key(0, 255, 0)), Some(&2));
        assert!(!defs.by_id.contains_key(&0));
    }

    #[test]
    fn decodes_24_bit_top_down_with_row_padding() {
        let red = [255u8, 0, 0];
        let green = [0u8, 255, 0];
        let blue = [0u8, 0, 255];
        // 3x2 (row stride 12 bytes: 9 bytes + 3 padding).
        let pixels = [red, green, blue, blue, green, red];
        let bmp = make_bmp24(3, 2, &pixels);
        let layout = parse_bmp_layout(&bmp).unwrap();
        let csv = b"1;255;0;0;R;x\n2;0;255;0;G;x\n3;0;0;255;B;x\n";
        let defs = parse_definition_csv(csv);
        let (w, h, ids) = build_raster(&bmp, &layout, &defs).unwrap();
        assert_eq!((w, h), (3, 2));
        assert_eq!(ids, vec![1, 2, 3, 3, 2, 1]);
    }

    #[test]
    fn decodes_8_bit_indexed_palette() {
        let palette = [[255u8, 0, 0], [0, 255, 0], [0, 0, 0]];
        let bmp = make_bmp8(2, 1, &palette, &[0, 1]);
        let layout = parse_bmp_layout(&bmp).unwrap();
        let defs = parse_definition_csv(b"1;255;0;0;R;x\n2;0;255;0;G;x\n");
        let (_, _, ids) = build_raster(&bmp, &layout, &defs).unwrap();
        assert_eq!(ids, vec![1, 2]);
    }

    #[test]
    fn decodes_32_bit_top_down_ignoring_alpha() {
        let bmp = make_bmp32_top_down(2, 2, &[[255, 0, 0], [0, 255, 0], [0, 0, 255], [0, 0, 0]]);
        let layout = parse_bmp_layout(&bmp).unwrap();
        let defs = parse_definition_csv(b"1;255;0;0;R;x\n2;0;255;0;G;x\n3;0;0;255;B;x\n");
        let (_, _, ids) = build_raster(&bmp, &layout, &defs).unwrap();
        assert_eq!(ids, vec![1, 2, 3, 0]);
    }

    #[test]
    fn rejects_invalid_bmp_and_keeps_native_map_resolution() {
        assert!(matches!(
            parse_bmp_layout(b"not a bitmap"),
            Err(MapError::InvalidBmp(_))
        ));
        assert_eq!(scaled_dimensions(5632, 2048), (5632, 2048));
        assert_eq!(scaled_dimensions(5616, 2160), (5616, 2160));
        assert_eq!(scaled_dimensions(100, 50), (100, 50));
        let (w, h) = scaled_dimensions(20000, 10000);
        assert!(w <= MAX_RASTER_WIDTH && h <= MAX_RASTER_HEIGHT);
    }

    #[test]
    fn parses_region_txt_keys_and_default_map_sea_starts() {
        assert!(is_state_key("SIC_753"));
        assert!(is_state_key("ENG_1264"));
        assert!(is_state_key("NA_1"));
        assert!(is_state_key("SA_1"));
        assert!(!is_state_key("any_province_scope"));
        assert!(!is_state_key("X_1"));
        assert!(!is_state_key("TOOLONG_1"));
        assert!(!is_state_key("ENG_"));
        assert!(!is_state_key("eng_1"));

        let region = br#"
            # comment
            SIC_753 = { 753 756 757 }
            NA_1 = { 145 147 }
            any_province_scope = { 1 2 3 4 5 }
            bad_key = { 6 }
            "#;
        let parsed = parse_region_txt(region);
        assert_eq!(
            parsed,
            vec![
                ("SIC_753".to_string(), vec![753, 756, 757]),
                ("NA_1".to_string(), vec![145, 147]),
            ]
        );

        let default_map = br#"
            max_provinces = 3249
            sea_starts = { 2703 2704 99999 }
            lakes = { 1 2 }
            sea_starts_more = { 5 }
        "#;
        let sea = parse_sea_starts(default_map);
        assert_eq!(sea.len(), 2);
        assert!(sea.contains(&2703));
        assert!(sea.contains(&2704));
        assert!(!sea.contains(&1));
    }

    #[test]
    fn parses_decimal_rgb_components_in_definition_csv() {
        let csv = b"province;red;green;blue;x;x\n1825;208;17;223.;Zouar;x\n";
        let defs = parse_definition_csv(csv);
        let def = defs.by_id.get(&1825).unwrap();
        assert_eq!(def.name, "Zouar");
        assert_eq!(defs.color_to_id.get(&color_key(208, 17, 223)), Some(&1825));
    }

    #[test]
    fn country_colours_respect_mod_priority_and_fallback_is_deterministic() {
        let root = unique_dir("colors");
        let game = root.join("game");
        let mod_a = root.join("ModA");
        let mod_b = root.join("ModB");
        write_file(
            &game.join("common").join("countries.txt"),
            b"FRA = \"countries/France.txt\"\nENG = \"countries/England.txt\"\n",
        );
        write_file(
            &game.join("common").join("countries").join("France.txt"),
            b"color = { 10 20 30 }\nparty = { color = { 1 2 3 } }\n",
        );
        write_file(
            &game.join("common").join("countries").join("England.txt"),
            b"color = { 40 50 60 }\n",
        );
        write_file(
            &mod_a.join("common").join("countries.txt"),
            b"FRA = \"countries/France.txt\"\n",
        );
        write_file(
            &mod_a.join("common").join("countries").join("France.txt"),
            b"# mod colour\ncolor={ 200 100 50 }\n",
        );
        write_file(
            &mod_b.join("common").join("countries.txt"),
            b"FRA = \"countries/France.txt\"\nENG = \"countries/England.txt\"\n",
        );
        write_file(
            &mod_b.join("common").join("countries").join("France.txt"),
            b"color = { 1 2 3 }\n",
        );
        write_file(
            &mod_b.join("common").join("countries").join("England.txt"),
            b"color = { 7 8 9 }\n",
        );
        let tags: BTreeSet<String> = ["FRA", "ENG", "ZZZ"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let colors = load_country_colors(&[mod_a, mod_b], Some(&game), &tags);
        assert_eq!(colors.get("FRA"), Some(&[200, 100, 50]));
        assert_eq!(colors.get("ENG"), Some(&[7, 8, 9]));
        assert!(!colors.contains_key("ZZZ"));

        assert_eq!(fallback_country_color("ZZZ"), fallback_country_color("ZZZ"));
        assert_ne!(fallback_country_color("AAA"), fallback_country_color("BBB"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn end_to_end_reads_mod_map_save_provinces_and_metadata() {
        let root = unique_dir("e2e");
        let game = root.join("game");
        let mod_dir = root.join("game").join("mod").join("TestMod");
        write_file(
            &game.join("localisation").join("00_countries.csv"),
            b"FRA;France;;;;;;;;\nENG;England;;;;;;;;\nFRA_monarchy;Kingdom of France;;;;;;;;\n",
        );
        write_file(
            &game.join("common").join("countries.txt"),
            b"FRA = \"countries/France.txt\"\nENG = \"countries/England.txt\"\n",
        );
        write_file(
            &game.join("common").join("countries").join("France.txt"),
            b"color = { 20 50 210 }\n",
        );
        write_file(
            &game.join("common").join("countries").join("England.txt"),
            b"color = { 200 30 30 }\n",
        );
        // Base map has a red province (id 1), a green one (id 2) and water.
        let red = [255u8, 0, 0];
        let green = [0u8, 255, 0];
        let water = [10u8, 20, 30];
        write_file(
            &game.join("map").join("provinces.bmp"),
            &make_bmp24(2, 2, &[red, green, water, water]),
        );
        write_file(
            &game.join("map").join("definition.csv"),
            b"province;red;green;blue;x;x\n1;255;0;0;Alpha;x\n2;0;255;0;Beta;x\n",
        );

        // Mod overrides the raster and definition (province 7 instead of 1/2)
        // but inherits country colours from the base game.
        let mod_color = [0u8, 0, 255];
        write_file(
            &mod_dir.join("map").join("provinces.bmp"),
            &make_bmp24(2, 2, &[mod_color, mod_color, water, water]),
        );
        write_file(
            &mod_dir.join("map").join("definition.csv"),
            b"province;red;green;blue;x;x\r\n7;0;0;255;Modland;x\r\n8;0;255;0;Modland2;x\r\n9;255;255;0;Unpainted;x\r\n",
        );
        write_file(
            &mod_dir.join("localisation").join("00_states.csv"),
            b"MOD_7;Mod State Seven;;;;;;;;\n",
        );
        write_file(
            &mod_dir.join("map").join("region.txt"),
            b"MOD_7 = { 7 8 999 }\nOTHER_7 = { 7 }\nany_province_scope = { 1 2 3 }\nLAND_9 = { 9 }\n",
        );
        write_file(
            &mod_dir.join("map").join("default.map"),
            b"max_provinces = 10\nsea_starts = { 8 }\n",
        );

        let save_path = root
            .join("Victoria II")
            .join("save games")
            .join("olderautosave.v2");
        write_file(&save_path, &sample_save());

        let config = GameConfig {
            game_dir: Some(game.to_string_lossy().to_string()),
            mod_paths: vec![mod_dir.to_string_lossy().to_string()],
        };
        let mut cache = MapCache::default();
        let data = analyze_map_cached(&mut cache, &save_path, &config).unwrap();
        assert_eq!((data.width, data.height), (2, 2));
        assert_eq!(data.raster, vec![7, 7, 0, 0]);
        assert_eq!(data.metadata.date, "1841.7.1");
        assert_eq!(data.metadata.player, "FRA");
        assert_eq!(data.save_mod, None);
        assert_eq!(data.mods, vec!["TestMod".to_string()]);

        // Provinces 7, 8 and 9 come from the mod definition; 1, 2 and 3 from
        // the save are flagged as not present in definition but still exposed.
        assert_eq!(data.stats.provinces_not_in_definition, 3);
        assert_eq!(data.stats.save_provinces, 4);
        assert_eq!(data.stats.owned_provinces_not_on_map, 2);
        assert!(!data.stats.no_owned_provinces);

        let p1 = data.provinces.iter().find(|p| p.id == 1).unwrap();
        assert_eq!(p1.name, "Alpha");
        assert_eq!(p1.owner, "FRA");
        assert_eq!(p1.controller, "FRA");
        assert_eq!(p1.population, (10 + 3) * 4);
        assert_eq!(p1.state, "");
        assert!(!p1.sea);

        let p2 = data.provinces.iter().find(|p| p.id == 2).unwrap();
        assert_eq!(p2.owner, "FRA");
        assert_eq!(p2.controller, "ENG");
        assert_eq!(p2.population, 20);

        // Province 3 has no owner/controller: no owner, controller empty.
        let p3 = data.provinces.iter().find(|p| p.id == 3).unwrap();
        assert_eq!(p3.owner, "");
        assert_eq!(p3.controller, "");
        assert_eq!(p3.population, 0);

        let p7 = data.provinces.iter().find(|p| p.id == 7).unwrap();
        assert_eq!(p7.name, "Modland");
        assert_eq!(p7.owner, "FRA");
        assert_eq!(p7.controller, "ENG");
        assert_eq!(p7.population, 16);
        assert_eq!(p7.state, "MOD_7");
        assert!(!p7.sea);

        // Province 8 is a sea zone, so it is not part of state MOD_7.
        let p8 = data.provinces.iter().find(|p| p.id == 8).unwrap();
        assert!(p8.sea);
        assert_eq!(p8.state, "");

        // Province 9 belongs to a state without localisation: the key is used.
        let p9 = data.provinces.iter().find(|p| p.id == 9).unwrap();
        assert_eq!(p9.state, "LAND_9");
        assert!(!p9.sea);

        let mod_state = data
            .states
            .iter()
            .find(|state| state.id == "MOD_7")
            .unwrap();
        assert_eq!(mod_state.name, "Mod State Seven");
        assert_eq!(mod_state.provinces, vec![7]);
        let fallback_state = data
            .states
            .iter()
            .find(|state| state.id == "LAND_9")
            .unwrap();
        assert_eq!(fallback_state.name, "LAND_9");
        assert_eq!(fallback_state.provinces, vec![9]);
        assert_eq!(data.states.len(), 2);

        // Only owned provinces that are actually rendered on the map count
        // towards a country's province and population totals.
        let fra = data.countries.iter().find(|c| c.tag == "FRA").unwrap();
        assert_eq!(fra.name, "Kingdom of France");
        assert_eq!(fra.color, [20, 50, 210]);
        assert_eq!(fra.provinces, 1);
        assert_eq!(fra.population, 16);
        let eng = data.countries.iter().find(|c| c.tag == "ENG").unwrap();
        assert_eq!(eng.name, "England");
        assert_eq!(eng.provinces, 0);
        assert_eq!(eng.population, 0);

        // Cache invalidation: overwrite the mod definition with a new
        // timestamp and id 9 instead of 7.
        let def_path = mod_dir.join("map").join("definition.csv");
        let new_csv =
            b"province;red;green;blue;x;x\r\n9;0;0;255;Modland;x\r\n8;0;255;0;Modland2;x\r\n";
        write_file(&def_path, new_csv);
        let future = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
        fs::File::options()
            .write(true)
            .open(&def_path)
            .unwrap()
            .set_modified(future)
            .unwrap();
        let data = analyze_map_cached(&mut cache, &save_path, &config).unwrap();
        assert_eq!(data.raster, vec![9, 9, 0, 0]);

        // Removing the mod changes the resource roots and returns the base map.
        let base_only = GameConfig {
            game_dir: Some(game.to_string_lossy().to_string()),
            mod_paths: Vec::new(),
        };
        let data = analyze_map_cached(&mut cache, &save_path, &base_only).unwrap();
        assert_eq!(data.raster, vec![1, 2, 0, 0]);
        assert!(data.states.is_empty());
        let fra = data.countries.iter().find(|c| c.tag == "FRA").unwrap();
        assert_eq!(fra.provinces, 2);
        assert_eq!(fra.population, 52 + 20);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn reports_missing_resources_with_specific_errors() {
        let root = unique_dir("missing");
        let save_path = root.join("save.v2");
        write_file(&save_path, b"date=\"1841.1.1\"\n");
        assert!(matches!(
            analyze_map(&root.join("missing.v2"), &GameConfig::default()),
            Err(MapError::Save(_))
        ));
        let empty_config = GameConfig::default();
        assert!(matches!(
            analyze_map(&save_path, &empty_config),
            Err(MapError::MissingGameDir)
        ));
        let game = root.join("game");
        write_file(&game.join("common").join("goods.txt"), b"");
        let config = GameConfig {
            game_dir: Some(game.to_string_lossy().to_string()),
            mod_paths: Vec::new(),
        };
        assert!(matches!(
            analyze_map(&save_path, &config),
            Err(MapError::MissingProvincesBmp)
        ));
        write_file(
            &game.join("map").join("provinces.bmp"),
            &make_bmp24(1, 1, &[[255, 0, 0]]),
        );
        assert!(matches!(
            analyze_map(&save_path, &config),
            Err(MapError::MissingDefinitionCsv)
        ));
        write_file(
            &game.join("map").join("definition.csv"),
            b"province;red;green;blue;x;x\n",
        );
        assert!(matches!(
            analyze_map(&save_path, &config),
            Err(MapError::InvalidDefinitionCsv(_))
        ));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn save_without_owned_provinces_flags_warning_stat() {
        let root = unique_dir("unowned");
        let game = root.join("game");
        write_file(
            &game.join("map").join("provinces.bmp"),
            &make_bmp24(1, 1, &[[255, 0, 0]]),
        );
        write_file(
            &game.join("map").join("definition.csv"),
            b"province;red;green;blue;x;x\n1;255;0;0;Alpha;x\n",
        );
        let save_path = root.join("save.v2");
        write_file(&save_path, b"date=\"1841.1.1\"\n1=\n{\n name=\"Sea\"\n}\n");
        let config = GameConfig {
            game_dir: Some(game.to_string_lossy().to_string()),
            mod_paths: Vec::new(),
        };
        let data = analyze_map(&save_path, &config).unwrap();
        assert!(data.stats.no_owned_provinces);
        assert!(data.countries.is_empty());
        let _ = fs::remove_dir_all(&root);
    }
}
