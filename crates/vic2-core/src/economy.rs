//! Economy analysis, ported from `vic2_economy_analyzer` (Nashetovich /
//! aekrylov). It reads the world market, country markets, factories, RGOs and
//! POPs from a savegame and computes prices, supply/demand, GDP, consumption,
//! exports/imports, employment and population exactly like the Java tool.
//!
//! One deliberate deviation: the Java tool lets the synthetic `TOT` country
//! take part in the GDP ranking and aggregate itself, which double-counts
//! unowned provinces and shifts every real country's rank by one. Here `TOT`
//! is kept only as an internal bucket for unowned provinces and real
//! countries are ranked cleanly from 1.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::config::GameConfig;
use crate::flags::FlagProvider;
use crate::lexer::{decode_scalar, Token};
use crate::localisation::{load_country_names, load_localisation_values, read_governments};
use crate::model::SaveMetadata;
use crate::mods::{resolve_mods, ModResolution};
use crate::save::SaveFile;
use crate::value::{Block, TokenCursor, Value};

const TOTAL_TAG: &str = "TOT";
/// In Victoria II saves, a relation entry with `level=5` marks the target as
/// a member of the source great power's sphere of influence. `influence_value`
/// stores accumulated influence points (often below 100 for existing members),
/// so it is only used as a legacy fallback when `level` is absent.
const SPHERE_RELATION_LEVEL: i64 = 5;
const SPHERE_INFLUENCE_THRESHOLD: f64 = 99.5;
/// The game always tracks eight great powers; their eight spheres are shown
/// even when a leader currently has no members.
const GREAT_POWER_COUNT: usize = 8;
const GOODS_CATEGORIES: &[&str] = &[
    "military_goods",
    "raw_material_goods",
    "industrial_goods",
    "consumer_goods",
];
const POPS_RGO: &[&str] = &["farmers", "labourers", "slaves", "serfs"];
const POPS_FACTORY: &[&str] = &["craftsmen", "clerks"];

/// Value added of one sector, in pounds per day. `nominal` uses the current
/// world-market prices and `real` uses the base prices from `goods.txt`.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GdpSectorValue {
    pub nominal: f64,
    pub real: f64,
}

/// Value added breakdown by economic sector.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GdpSectors {
    pub rgo: GdpSectorValue,
    pub factory: GdpSectorValue,
    pub artisan: GdpSectorValue,
}

impl GdpSectors {
    pub fn add_assign(&mut self, other: &Self) {
        self.rgo.nominal += other.rgo.nominal;
        self.rgo.real += other.rgo.real;
        self.factory.nominal += other.factory.nominal;
        self.factory.real += other.factory.real;
        self.artisan.nominal += other.artisan.nominal;
        self.artisan.real += other.artisan.real;
    }

    pub fn sub(&self, other: &Self) -> Self {
        Self {
            rgo: GdpSectorValue {
                nominal: self.rgo.nominal - other.rgo.nominal,
                real: self.rgo.real - other.rgo.real,
            },
            factory: GdpSectorValue {
                nominal: self.factory.nominal - other.factory.nominal,
                real: self.factory.real - other.factory.real,
            },
            artisan: GdpSectorValue {
                nominal: self.artisan.nominal - other.artisan.nominal,
                real: self.artisan.real - other.artisan.real,
            },
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductStorageInfo {
    /// All values are in units (pieces) of the good, not pounds.
    pub total_supply: f64,
    pub sold: f64,
    pub bought: f64,
    pub exported: f64,
    pub imported: f64,
    /// Legacy market-based net units (kept for compatibility). New GDP
    /// calculations use `value_added` instead.
    pub gdp: f64,
    pub sold_domestic: f64,
    pub max_demand: f64,
    /// Value added attributed to this product, in pounds per day at current
    /// market prices.
    #[serde(default)]
    pub value_added: f64,
    /// Value added attributed to this product at base prices from `goods.txt`.
    #[serde(default)]
    pub value_added_real: f64,
}

/// Population structure and social indicators of a country (or of the world
/// once aggregated), extracted from every POP in the country's provinces.
/// Population figures are people (`size * 4`, like `population`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SocietyStats {
    /// Population-weighted literacy rate in `0..=1`.
    pub literacy: f64,
    /// Population-weighted militancy in `0..=10`.
    pub militancy: f64,
    /// Population-weighted consciousness in `0..=10`.
    pub consciousness: f64,
    /// Lower-case POP type (`farmers`, `craftsmen`…) -> people.
    pub pop_types: BTreeMap<String, i64>,
    /// Culture key as stored in the save (`north_german`, `russian`…) -> people.
    pub cultures: BTreeMap<String, i64>,
    /// Religion key as stored in the save (`catholic`, `orthodox`…) -> people.
    pub religions: BTreeMap<String, i64>,
}

/// Land and naval forces of a country, extracted from the `army` and `navy`
/// blocks of its savegame entry.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MilitaryStats {
    /// Regiments/brigades: sum of each regiment entry's `count`.
    pub army_brigades: i64,
    /// Men: `strength * 1000 * count` summed over every regiment.
    pub army_strength: f64,
    /// Brigades by lower-case unit type (`infantry`, `artillery`…).
    pub army_types: BTreeMap<String, i64>,
    /// Ships: sum of each ship entry's `count` (defaults to 1).
    pub navy_ships: i64,
    /// Full-strength ship equivalents: `strength * count / 100`.
    pub navy_strength: f64,
    /// Ships by lower-case unit type (`manowar`, `frigate`…).
    pub navy_types: BTreeMap<String, i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SphereProduct {
    /// Internal good name (`grain`, `steel`…).
    pub name: String,
    /// Units sold in the market by countries in the sphere.
    pub output: f64,
    /// Contribution to the sphere's GDP in pounds.
    pub gdp: f64,
    /// Share of the sphere's GDP (%).
    pub gdp_part: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InfluenceSphere {
    /// Great power that leads the sphere.
    pub leader: String,
    /// Country tags in the sphere, excluding the leader, sorted by GDP rank.
    pub members: Vec<String>,
    /// Combined GDP of the leader and its members.
    pub gdp: f64,
    /// Sphere GDP as percent of total world GDP.
    pub gdp_part: f64,
    /// GDP per capita using the same scale as `EconomyCountry`.
    #[serde(default)]
    pub gdp_per_capita: f64,
    pub population: i64,
    /// Sphere population as percent of total world population.
    #[serde(default)]
    pub population_part: f64,
    pub army_brigades: i64,
    /// Men in land forces (`army_strength`), not brigades.
    pub army_strength: f64,
    pub navy_ships: i64,
    /// Full-strength ship equivalents.
    pub navy_strength: f64,
    /// Combined real GDP at base prices (same scale as `gdp`).
    #[serde(default)]
    pub gdp_real: f64,
    #[serde(default)]
    pub gdp_deflator: f64,
    #[serde(default)]
    pub gdp_sectors: GdpSectors,
    #[serde(default)]
    pub gold_income: i64,
    #[serde(default)]
    pub exports: f64,
    #[serde(default)]
    pub imports: f64,
    /// Main goods produced by the sphere, sorted by GDP contribution.
    #[serde(default)]
    pub production: Vec<SphereProduct>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EconomyCountry {
    pub tag: String,
    pub name: String,
    pub government: String,
    /// Display name of the capital province when present in the save.
    #[serde(default)]
    pub capital: Option<String>,
    pub has_flag: bool,
    /// 1-based GDP rank among real countries.
    pub rank: usize,
    /// Nominal GDP (value added at current market prices), pounds per day.
    pub gdp: f64,
    /// Real GDP (value added at base prices from `goods.txt`), pounds per day.
    #[serde(default)]
    pub gdp_real: f64,
    /// Real GDP per capita using the same scale as `gdp_per_capita`.
    #[serde(default)]
    pub gdp_real_per_capita: f64,
    /// GDP deflator as an index (nominal / real * 100).
    #[serde(default)]
    pub gdp_deflator: f64,
    /// Value added breakdown by sector (RGO, factory, artisan).
    #[serde(default)]
    pub gdp_sectors: GdpSectors,
    pub gdp_per_capita: f64,
    pub gdp_part: f64,
    pub population: i64,
    pub employment_rgo: i64,
    pub employment_factory: i64,
    pub workforce_rgo: i64,
    pub workforce_factory: i64,
    pub unemployment_rgo: f64,
    pub unemployment_factory: f64,
    pub wages_rgo: f64,
    pub wages_factory: f64,
    pub gold_income: i64,
    pub total_supply: f64,
    pub sold: f64,
    pub bought: f64,
    pub exported: f64,
    pub imported: f64,
    /// product name -> market figures (zero-only entries are omitted).
    pub storage: BTreeMap<String, ProductStorageInfo>,
    /// Population structure, literacy, militancy/consciousness and cultures/religions.
    #[serde(default)]
    pub society: SocietyStats,
    /// Land and naval forces.
    #[serde(default)]
    pub military: MilitaryStats,
    /// Leader tag of the influence sphere this country belongs to, if any.
    #[serde(default)]
    pub sphere_leader: Option<String>,
    /// Overlord tag when the country is a puppet (`vassal` relation).
    #[serde(default)]
    pub puppet_of: Option<String>,
    /// Overlord tag when the country is a substate (`substate` relation).
    #[serde(default)]
    pub substate_of: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EconomyProduct {
    pub name: String,
    pub display_name: String,
    pub category: String,
    pub color: [u8; 3],
    pub base_price: f64,
    pub price: f64,
    pub min_price: f64,
    pub max_price: f64,
    pub inflation: f64,
    pub overproduced: f64,
    pub supply: f64,
    pub consumption: f64,
    pub demand: f64,
    pub max_demand: f64,
    pub actual_supply: f64,
    /// "UP", "DOWN" or "".
    pub trend: String,
    pub price_change: f64,
    pub worldmarket_pool: f64,
    pub actual_sold_world: f64,
    /// World value added attributed to this product, in pounds per day at
    /// current market prices.
    #[serde(default)]
    pub value_added: f64,
    /// World value added attributed to this product at base prices.
    #[serde(default)]
    pub value_added_real: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EconomySummary {
    pub total_gdp: f64,
    /// Sum of real GDP at base prices.
    #[serde(default)]
    pub total_gdp_real: f64,
    /// World GDP deflator as an index (nominal / real * 100).
    #[serde(default)]
    pub gdp_deflator: f64,
    /// World value added breakdown by sector.
    #[serde(default)]
    pub gdp_sectors: GdpSectors,
    /// True when the recipe-based value-added model was available; false when
    /// the legacy market-based fallback was used because `production_types.txt`
    /// was missing.
    #[serde(default)]
    pub gdp_advanced: bool,
    pub total_population: i64,
    pub total_consumption: f64,
    pub total_export: f64,
    pub total_import: f64,
    pub total_supply: f64,
    pub gold_income: i64,
    /// World-market totals weighted by price ("total_pounds" in Java).
    pub world_product_supply: f64,
    pub world_product_consumption: f64,
    pub world_product_demand: f64,
    pub world_product_max_demand: f64,
    pub world_product_actual_supply: f64,
    pub world_avg_price: f64,
    pub world_avg_base_price: f64,
    pub goods_count: usize,
    pub countries_count: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EconomyContext {
    pub metadata: SaveMetadata,
    pub pop_count: u64,
    pub summary: EconomySummary,
    pub countries: Vec<EconomyCountry>,
    pub products: Vec<EconomyProduct>,
    /// Spheres of influence with aggregate economy and military totals.
    #[serde(default)]
    pub spheres: Vec<InfluenceSphere>,
    pub mods: Vec<String>,
    pub save_mod: Option<String>,
    /// Localised display names for every culture key found in the save.
    #[serde(default)]
    pub culture_names: BTreeMap<String, String>,
    /// Localised display names for every religion key found in the save.
    #[serde(default)]
    pub religion_names: BTreeMap<String, String>,
}

pub fn analyze_economy(save_path: &Path, config: &GameConfig) -> io::Result<EconomyContext> {
    Ok(analyze_economy_with(save_path, config)?.0)
}

pub fn analyze_economy_with(
    save_path: &Path,
    config: &GameConfig,
) -> io::Result<(EconomyContext, ModResolution)> {
    let file = SaveFile::open(save_path)?;
    let game_dir = config.game_dir_path();
    let user_mods = config.mod_path_bufs();
    let resolution = resolve_mods(game_dir.as_deref(), &user_mods, save_path);
    let catalog = load_goods_catalog(&resolution.mods, resolution.game_dir.as_deref());
    let production = load_production_catalog(&resolution.mods, resolution.game_dir.as_deref());
    let raw = parse_economy_save(file.bytes(), &catalog);
    let keys: Vec<String> = raw.products.keys().cloned().collect();
    let loc = load_localisation_values(&resolution.mods, resolution.game_dir.as_deref(), &keys);
    let context = build_context(file.bytes(), raw, &resolution, &loc, &production);
    Ok((context, resolution))
}

// ---------------------------------------------------------------------------
// Goods catalog (common/goods.txt)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct GoodsDef {
    base_price: f64,
    color: [u8; 3],
    category: String,
    money: bool,
}

fn load_goods_catalog(
    mods: &[std::path::PathBuf],
    game_dir: Option<&Path>,
) -> BTreeMap<String, GoodsDef> {
    let mut catalog = BTreeMap::new();
    if let Some(game) = game_dir {
        read_goods_file(&game.join("common").join("goods.txt"), &mut catalog);
    }
    // Mods override the base game; earlier (user supplied) mods win.
    for m in mods.iter().rev() {
        read_goods_file(&m.join("common").join("goods.txt"), &mut catalog);
    }
    catalog
}

fn read_goods_file(path: &Path, catalog: &mut BTreeMap<String, GoodsDef>) {
    let Ok(bytes) = fs::read(path) else {
        return;
    };
    let mut cur = TokenCursor::new(&bytes);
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
                    skip_block_body(&mut cur);
                    continue;
                }
                parse_goods_category(&mut cur, &category, catalog);
            }
            _ => {}
        }
    }
}

fn skip_block_body(cur: &mut TokenCursor) {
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

fn parse_goods_category(
    cur: &mut TokenCursor,
    category: &str,
    catalog: &mut BTreeMap<String, GoodsDef>,
) {
    loop {
        match cur.next() {
            Token::RBrace | Token::Eof => break,
            Token::Word(name_bytes) => {
                let name = decode_scalar(name_bytes);
                if cur.peek() != Token::Eq {
                    continue;
                }
                cur.next(); // '='
                if cur.next() != Token::LBrace {
                    continue;
                }
                let mut base_price = 0.0;
                let mut color = [200u8, 200, 200];
                let mut money = false;
                loop {
                    match cur.next() {
                        Token::RBrace | Token::Eof => break,
                        Token::Word(field_bytes) => {
                            let field = decode_scalar(field_bytes);
                            if cur.peek() != Token::Eq {
                                continue;
                            }
                            cur.next(); // '='
                            match field.as_str() {
                                "cost" => {
                                    if let Some(v) = cur.read_scalar() {
                                        base_price = parse_f64(&v);
                                    }
                                }
                                "color" => {
                                    if cur.next() == Token::LBrace {
                                        let mut rgb = [200u8, 200, 200];
                                        let mut idx = 0usize;
                                        loop {
                                            match cur.next() {
                                                Token::RBrace | Token::Eof => break,
                                                Token::Word(v) if idx < 3 => {
                                                    rgb[idx] = parse_f64(&decode_scalar(v))
                                                        .clamp(0.0, 255.0)
                                                        .round()
                                                        as u8;
                                                    idx += 1;
                                                }
                                                _ => {}
                                            }
                                        }
                                        color = rgb;
                                    }
                                }
                                "money" => {
                                    if let Some(v) = cur.read_scalar() {
                                        let v = v.trim();
                                        money = v.eq_ignore_ascii_case("yes")
                                            || v.eq_ignore_ascii_case("true")
                                            || v == "1";
                                    }
                                }
                                "tradeable" => {
                                    let _ = cur.read_scalar();
                                }
                                _ => cur.skip_value(),
                            }
                        }
                        _ => {}
                    }
                }
                catalog.insert(
                    name,
                    GoodsDef {
                        base_price,
                        color,
                        category: category.to_string(),
                        money,
                    },
                );
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// Production catalog (common/production_types.txt)
// ---------------------------------------------------------------------------

/// One fully resolved production recipe. Recipes inherit missing fields from
/// their `template` chain; mods override the base game at entry level.
#[derive(Debug, Clone, Default)]
struct ProductionRecipe {
    /// `factory`, `rgo` or `artisan`.
    kind: String,
    output_goods: String,
    /// Output units produced by one unit of activity scale.
    value: f64,
    /// Input units consumed by one unit of activity scale.
    inputs: BTreeMap<String, f64>,
    /// Declared workforce from the recipe (kept for completeness).
    #[allow(dead_code)]
    workforce: f64,
}

#[derive(Debug, Clone, Default)]
struct RawProductionDef {
    template: Option<String>,
    kind: Option<String>,
    output_goods: Option<String>,
    value: Option<f64>,
    inputs: Option<BTreeMap<String, f64>>,
    workforce: Option<f64>,
}

#[derive(Debug, Clone, Default)]
struct ProductionCatalog {
    recipes: BTreeMap<String, ProductionRecipe>,
    /// Output good -> recipe name for RGO definitions.
    rgo_by_good: BTreeMap<String, String>,
}

impl ProductionCatalog {
    fn is_empty(&self) -> bool {
        self.recipes.is_empty()
    }

    fn recipe(&self, name: &str) -> Option<&ProductionRecipe> {
        self.recipes.get(name)
    }
}

fn load_production_catalog(
    mods: &[std::path::PathBuf],
    game_dir: Option<&Path>,
) -> ProductionCatalog {
    let mut defs: BTreeMap<String, RawProductionDef> = BTreeMap::new();
    if let Some(game) = game_dir {
        read_production_file(&game.join("common").join("production_types.txt"), &mut defs);
    }
    // Earlier (user supplied) mods win over later ones and over the base game.
    for m in mods.iter().rev() {
        read_production_file(&m.join("common").join("production_types.txt"), &mut defs);
    }

    let mut catalog = ProductionCatalog::default();
    for name in defs.keys() {
        let resolved = resolve_production_def(name, &defs);
        let Some(kind) = resolved.kind else {
            continue;
        };
        let Some(output_goods) = resolved.output_goods else {
            continue;
        };
        if output_goods.trim().is_empty() {
            continue;
        }
        let kind = kind.trim().to_ascii_lowercase();
        let mut value = resolved.value.unwrap_or(1.0);
        if !value.is_finite() || value <= 0.0 {
            value = 1.0;
        }
        let recipe = ProductionRecipe {
            kind: kind.clone(),
            output_goods: output_goods.trim().to_ascii_lowercase(),
            value,
            inputs: resolved.inputs.unwrap_or_default(),
            workforce: resolved.workforce.unwrap_or(0.0),
        };
        if kind == "rgo" {
            catalog
                .rgo_by_good
                .entry(recipe.output_goods.clone())
                .or_insert_with(|| name.clone());
        }
        catalog.recipes.insert(name.clone(), recipe);
    }
    catalog
}

fn resolve_production_def(
    name: &str,
    defs: &BTreeMap<String, RawProductionDef>,
) -> RawProductionDef {
    let mut chain: Vec<&RawProductionDef> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut current = Some(name.to_string());
    while let Some(cur) = current {
        if !seen.insert(cur.clone()) {
            break;
        }
        let Some(def) = defs.get(&cur) else {
            break;
        };
        chain.push(def);
        current = def.template.clone();
    }
    let mut merged = RawProductionDef::default();
    for def in chain.into_iter().rev() {
        if def.kind.is_some() {
            merged.kind = def.kind.clone();
        }
        if def.output_goods.is_some() {
            merged.output_goods = def.output_goods.clone();
        }
        if def.value.is_some() {
            merged.value = def.value;
        }
        if def.inputs.is_some() {
            merged.inputs = def.inputs.clone();
        }
        if def.workforce.is_some() {
            merged.workforce = def.workforce;
        }
    }
    merged
}

fn read_production_file(path: &Path, defs: &mut BTreeMap<String, RawProductionDef>) {
    let Ok(bytes) = fs::read(path) else {
        return;
    };
    let mut cur = TokenCursor::new(&bytes);
    loop {
        match cur.next() {
            Token::Eof => break,
            Token::Word(name_bytes) => {
                let name = decode_scalar(name_bytes);
                if cur.peek() != Token::Eq {
                    continue;
                }
                cur.next(); // '='
                if cur.peek() != Token::LBrace {
                    cur.skip_value();
                    continue;
                }
                cur.next(); // '{'
                let mut def = RawProductionDef::default();
                parse_production_fields(&mut cur, &mut def);
                defs.insert(name, def);
            }
            _ => {}
        }
    }
}

fn read_quoted_scalar(cur: &mut TokenCursor<'_>) -> Option<String> {
    let raw = cur.read_scalar()?;
    let value = raw.trim().trim_matches('"').trim().to_string();
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

fn parse_production_fields(cur: &mut TokenCursor<'_>, def: &mut RawProductionDef) {
    loop {
        match cur.next() {
            Token::RBrace | Token::Eof => break,
            Token::Word(field_bytes) => {
                let field = decode_scalar(field_bytes);
                if cur.peek() != Token::Eq {
                    continue;
                }
                cur.next(); // '='
                match field.to_ascii_lowercase().as_str() {
                    "template" => def.template = read_quoted_scalar(cur),
                    "type" => def.kind = read_quoted_scalar(cur),
                    "output_goods" => def.output_goods = read_quoted_scalar(cur),
                    "value" => def.value = cur.read_scalar().map(|v| parse_f64(&v)),
                    "workforce" => def.workforce = cur.read_scalar().map(|v| parse_f64(&v)),
                    "input_goods" => {
                        if cur.peek() == Token::LBrace {
                            cur.next();
                            let mut inputs = BTreeMap::new();
                            loop {
                                match cur.next() {
                                    Token::RBrace | Token::Eof => break,
                                    Token::Word(good_bytes) => {
                                        let good = decode_scalar(good_bytes);
                                        if cur.peek() != Token::Eq {
                                            continue;
                                        }
                                        cur.next();
                                        if let Some(raw) = cur.read_scalar() {
                                            let amount = parse_f64(&raw);
                                            if amount != 0.0 {
                                                inputs.insert(good.to_ascii_lowercase(), amount);
                                            }
                                        }
                                    }
                                    _ => {}
                                }
                            }
                            def.inputs = Some(inputs);
                        } else {
                            cur.skip_value();
                        }
                    }
                    _ => cur.skip_value(),
                }
            }
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// Savegame parsing
// ---------------------------------------------------------------------------

fn is_money_good_name(name: &str) -> bool {
    name.eq_ignore_ascii_case("precious_metal") || name.eq_ignore_ascii_case("precious_goods")
}

#[derive(Debug, Clone)]
struct ProductState {
    name: String,
    base_price: f64,
    color: [u8; 3],
    category: String,
    money: bool,
    price: f64,
    consumption: f64,
    supply: f64,
    demand: f64,
    max_demand: f64,
    price_change: f64,
    actual_supply: f64,
    worldmarket_pool: f64,
    actual_sold_world: f64,
}

impl ProductState {
    fn from_def(name: &str, def: &GoodsDef) -> Self {
        Self {
            name: name.to_string(),
            base_price: def.base_price,
            color: def.color,
            category: def.category.clone(),
            money: def.money || is_money_good_name(name),
            price: 0.0,
            consumption: 0.0,
            supply: 0.0,
            demand: 0.0,
            max_demand: 0.0,
            price_change: 0.0,
            actual_supply: 0.0,
            worldmarket_pool: 0.0,
            actual_sold_world: 0.0,
        }
    }

    fn unknown(name: &str) -> Self {
        Self {
            name: name.to_string(),
            base_price: 0.0,
            color: [200, 200, 200],
            category: "other".to_string(),
            money: is_money_good_name(name),
            price: 0.0,
            consumption: 0.0,
            supply: 0.0,
            demand: 0.0,
            max_demand: 0.0,
            price_change: 0.0,
            actual_supply: 0.0,
            worldmarket_pool: 0.0,
            actual_sold_world: 0.0,
        }
    }
}

#[derive(Debug, Clone, Default)]
struct StorageState {
    total_supply: f64,
    sold: f64,
    bought: f64,
    exported: f64,
    imported: f64,
    gdp: f64,
    sold_domestic: f64,
    max_demand: f64,
    value_added: f64,
    value_added_real: f64,
}

#[derive(Debug, Clone, Default)]
struct CountryState {
    population: i64,
    employment_rgo: i64,
    employment_factory: i64,
    workforce_rgo: i64,
    workforce_factory: i64,
    wages_rgo: f64,
    wages_factory: f64,
    gold_income: f64,
    storage: BTreeMap<String, StorageState>,
    // Demography and society from province POPs.
    pop_types: BTreeMap<String, i64>,
    cultures: BTreeMap<String, i64>,
    religions: BTreeMap<String, i64>,
    pop_weight: i64,
    literacy_sum: f64,
    militancy_sum: f64,
    consciousness_sum: f64,
    // Land and naval forces from country army/navy blocks.
    army_brigades: i64,
    army_strength: f64,
    army_types: BTreeMap<String, i64>,
    navy_ships: i64,
    navy_strength: f64,
    navy_types: BTreeMap<String, i64>,
    // Capital province id (`capital` field of the country block).
    capital_province: Option<u32>,
    // Great-power tracking (`last_greatness_date` + `prestige` tie-break).
    last_greatness_date: String,
    prestige: f64,
    // Production activities used by the value-added GDP model.
    /// Factory building type -> aggregated daily output (`produces`) and
    /// fallback income/spending figures (pounds per day).
    factories: BTreeMap<String, FactoryActivity>,
    /// Artisan production type -> sum of `current_producing` across POPs.
    artisan_scale: BTreeMap<String, f64>,
    /// RGO good -> sum of `last_income / 1000` (pounds per day).
    rgo_income: BTreeMap<String, f64>,
    /// Goods that have at least one RGO province in this country.
    rgo_goods: BTreeSet<String>,
    // Computed after parsing.
    total_supply: f64,
    sold: f64,
    bought: f64,
    exported: f64,
    imported: f64,
    gdp: f64,
    gdp_real: f64,
    gdp_deflator: f64,
    gdp_sectors: GdpSectors,
    rank: usize,
    gdp_part: f64,
}

#[derive(Debug, Clone, Default)]
struct FactoryActivity {
    produces: f64,
    last_income: f64,
    last_spending: f64,
}

#[derive(Debug, Default)]
struct EconomyRaw {
    metadata: SaveMetadata,
    pop_count: u64,
    products: BTreeMap<String, ProductState>,
    countries: BTreeMap<String, CountryState>,
    /// Leader tag -> member tags (`level=5` in the leader's relations).
    spheres: BTreeMap<String, BTreeSet<String>>,
    /// Puppet tag -> overlord tag from `diplomacy.vassal`.
    puppets: BTreeMap<String, String>,
    /// Substate tag -> overlord tag from `diplomacy.substate`.
    substates: BTreeMap<String, String>,
    /// Province id -> name stored in the province block (when present).
    province_names: BTreeMap<u32, String>,
}

fn parse_f64(s: &str) -> f64 {
    s.trim().parse::<f64>().unwrap_or(0.0)
}

fn parse_date_key(s: &str) -> (i32, i32, i32) {
    let mut parts = s.trim().split('.');
    let year = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let month = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let day = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    (year, month, day)
}

fn parse_i64(s: &str) -> i64 {
    s.trim()
        .parse::<i64>()
        .unwrap_or_else(|_| parse_f64(s) as i64)
}

fn is_province_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= 4 && key.bytes().all(|b| b.is_ascii_digit())
}

fn is_country_block_key(key: &str) -> bool {
    let b = key.as_bytes();
    b.len() == 3
        && b[0].is_ascii_uppercase()
        && b[1..]
            .iter()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

fn parse_economy_save(bytes: &[u8], catalog: &BTreeMap<String, GoodsDef>) -> EconomyRaw {
    let mut raw = EconomyRaw::default();
    for (name, def) in catalog {
        raw.products
            .insert(name.clone(), ProductState::from_def(name, def));
    }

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
                        if raw.metadata.date.is_empty() {
                            if let Some(v) = cursor.read_scalar() {
                                raw.metadata.date = v;
                            }
                        } else {
                            cursor.skip_value();
                        }
                    }
                    "start_date" => {
                        if raw.metadata.start_date.is_empty() {
                            if let Some(v) = cursor.read_scalar() {
                                raw.metadata.start_date = v;
                            }
                        } else {
                            cursor.skip_value();
                        }
                    }
                    "player" => {
                        if raw.metadata.player.is_empty() {
                            if let Some(v) = cursor.read_scalar() {
                                raw.metadata.player = v;
                            }
                        } else {
                            cursor.skip_value();
                        }
                    }
                    "worldmarket" => {
                        if cursor.peek() == Token::LBrace {
                            cursor.next();
                            let block = cursor.parse_block();
                            load_worldmarket(&block, &mut raw.products);
                        } else {
                            cursor.skip_value();
                        }
                    }
                    "diplomacy" => {
                        if cursor.peek() == Token::LBrace {
                            cursor.next();
                            let block = cursor.parse_block();
                            load_diplomacy(&block, &mut raw.puppets, &mut raw.substates);
                        } else {
                            cursor.skip_value();
                        }
                    }
                    _ if is_province_key(&key) => {
                        if cursor.peek() == Token::LBrace {
                            cursor.next();
                            let block = cursor.parse_block();
                            let province_id = key.parse::<u32>().unwrap_or(0);
                            load_province(
                                province_id,
                                &block,
                                &mut raw.countries,
                                &mut raw.pop_count,
                                &mut raw.province_names,
                                catalog,
                            );
                        } else {
                            cursor.skip_value();
                        }
                    }
                    _ if is_country_block_key(&key) => {
                        if cursor.peek() == Token::LBrace {
                            cursor.next();
                            let block = cursor.parse_block();
                            let has_state = block
                                .fields
                                .iter()
                                .any(|(k, v)| k == "state" && matches!(v, Value::Block(_)));
                            if has_state {
                                load_country(&key, &block, &mut raw.countries, &mut raw.spheres);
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
    raw
}

fn load_worldmarket(block: &Block, products: &mut BTreeMap<String, ProductState>) {
    for (field, value) in &block.fields {
        let Value::Block(sub) = value else {
            continue;
        };
        let is_known = matches!(
            field.as_str(),
            "price_pool"
                | "price_change"
                | "demand"
                | "real_demand"
                | "supply_pool"
                | "actual_sold"
                | "actual_sold_world"
                | "worldmarket_pool"
        );
        if !is_known {
            continue;
        }
        for (good, val) in &sub.fields {
            let Value::Scalar(s) = val else {
                continue;
            };
            let number = parse_f64(s);
            let product = products
                .entry(good.clone())
                .or_insert_with(|| ProductState::unknown(good));
            match field.as_str() {
                "price_pool" => product.price = number,
                "price_change" => product.price_change = number,
                // In the Java tool `demand` maps to maxDemand and `real_demand`
                // maps to demand (the affordable demand).
                "demand" => product.max_demand = number,
                "real_demand" => product.demand = number,
                "supply_pool" => product.supply = number,
                "actual_sold" => product.consumption += number,
                "actual_sold_world" => {
                    product.actual_sold_world = number;
                    product.consumption += number;
                }
                "worldmarket_pool" => product.worldmarket_pool = number,
                _ => {}
            }
        }
    }
}

/// Reads the active puppet (`vassal`) and substate relations from the
/// top-level `diplomacy` block. `first` is the overlord and `second` the
/// dependent country.
fn load_diplomacy(
    block: &Block,
    puppets: &mut BTreeMap<String, String>,
    substates: &mut BTreeMap<String, String>,
) {
    for (kind, value) in &block.fields {
        let target = match kind.as_str() {
            "vassal" => &mut *puppets,
            "substate" => &mut *substates,
            _ => continue,
        };
        let Value::Block(entry) = value else {
            continue;
        };
        let Some(overlord) = entry.get_scalar("first").map(str::trim) else {
            continue;
        };
        let Some(subject) = entry.get_scalar("second").map(str::trim) else {
            continue;
        };
        if !is_country_block_key(overlord) || !is_country_block_key(subject) || overlord == subject
        {
            continue;
        }
        target.insert(subject.to_string(), overlord.to_string());
    }
}

fn load_country(
    tag: &str,
    block: &Block,
    countries: &mut BTreeMap<String, CountryState>,
    spheres: &mut BTreeMap<String, BTreeSet<String>>,
) {
    // Membership in a sphere is encoded in the leader's relation blocks: the
    // target has `level=5`. `influence_value=100` alone is only accumulated
    // influence and is kept as a fallback for saves without a `level` field.
    for (target, value) in &block.fields {
        if target == tag || !is_country_block_key(target) {
            continue;
        }
        let Value::Block(relation) = value else {
            continue;
        };
        let in_sphere = match relation.get_scalar("level") {
            Some(level) => parse_i64(level) == SPHERE_RELATION_LEVEL,
            None => relation
                .get_scalar("influence_value")
                .map(parse_f64)
                .is_some_and(|influence| influence >= SPHERE_INFLUENCE_THRESHOLD),
        };
        if in_sphere {
            spheres
                .entry(tag.to_string())
                .or_default()
                .insert(target.clone());
        }
    }

    let country = countries.entry(tag.to_string()).or_default();
    if let Some(capital) = block.get_scalar("capital") {
        if let Ok(id) = capital.trim().parse::<u32>() {
            country.capital_province = Some(id);
        }
    }
    if let Some(date) = block.get_scalar("last_greatness_date") {
        let date = date.trim();
        if !date.is_empty() {
            country.last_greatness_date = date.to_string();
        }
    }
    if let Some(prestige) = block.get_scalar("prestige") {
        country.prestige = parse_f64(prestige);
    }

    for (container, kind) in [
        ("saved_country_supply", 0u8),
        ("domestic_demand_pool", 1u8),
        ("actual_sold_domestic", 2u8),
    ] {
        let Some(sub) = block.get_block(container) else {
            continue;
        };
        for (good, val) in &sub.fields {
            let Value::Scalar(s) = val else {
                continue;
            };
            let number = parse_f64(s);
            let storage = country.storage.entry(good.clone()).or_default();
            match kind {
                0 => storage.total_supply = number,
                1 => storage.max_demand = number,
                _ => {
                    storage.sold_domestic = number;
                    storage.bought = number;
                }
            }
        }
    }

    for (key, value) in &block.fields {
        if !key.eq_ignore_ascii_case("army") && !key.eq_ignore_ascii_case("navy") {
            continue;
        }
        let Value::Block(container) = value else {
            continue;
        };
        let is_army = key.eq_ignore_ascii_case("army");
        let unit_key = if is_army { "regiment" } else { "ship" };
        for (child_key, child_value) in &container.fields {
            if !child_key.eq_ignore_ascii_case(unit_key) {
                continue;
            }
            let Value::Block(unit) = child_value else {
                continue;
            };
            let count = unit
                .get_scalar("count")
                .map(parse_i64)
                .filter(|n| *n > 0)
                .unwrap_or(1);
            let strength = unit
                .get_scalar("strength")
                .map(parse_f64)
                .unwrap_or(0.0)
                .max(0.0);
            let raw_type = unit.get_scalar("type").map(str::trim).unwrap_or("");
            let unit_type = if raw_type.is_empty() {
                "unknown".to_string()
            } else {
                raw_type.to_ascii_lowercase()
            };
            if is_army {
                // `strength` is in thousands of men per brigade; `count` is the
                // number of brigades grouped in this entry.
                country.army_brigades += count;
                country.army_strength += strength * count as f64 * 1000.0;
                *country.army_types.entry(unit_type).or_default() += count;
            } else {
                // Ship `strength` is hull strength (0..=100), not men.
                country.navy_ships += count;
                country.navy_strength += strength * count as f64 / 100.0;
                *country.navy_types.entry(unit_type).or_default() += count;
            }
        }
    }

    for (key, value) in &block.fields {
        if key != "state" {
            continue;
        }
        let Value::Block(state) = value else {
            continue;
        };
        for (sku, sv) in &state.fields {
            if sku != "state_buildings" {
                continue;
            }
            let Value::Block(building) = sv else {
                continue;
            };
            if building.get_block("employment").is_none() {
                continue;
            }
            if let Some(name) = building.get_scalar("building") {
                let name = name.trim().trim_matches('"').to_ascii_lowercase();
                if !name.is_empty() {
                    let activity = country.factories.entry(name).or_default();
                    activity.produces += building
                        .get_scalar("produces")
                        .map(parse_f64)
                        .unwrap_or(0.0);
                    activity.last_income += building
                        .get_scalar("last_income")
                        .map(parse_f64)
                        .unwrap_or(0.0)
                        / 1000.0;
                    activity.last_spending += building
                        .get_scalar("last_spending")
                        .map(parse_f64)
                        .unwrap_or(0.0)
                        / 1000.0;
                }
            }
            if let Some(stockpile) = building.get_block("stockpile") {
                let mut deltas = Vec::new();
                for (good, val) in &stockpile.fields {
                    if let Value::Scalar(s) = val {
                        deltas.push((good.clone(), parse_f64(s)));
                    }
                }
                for (good, value) in deltas {
                    // Intermediate consumption reduces the sector's GDP.
                    country.storage.entry(good).or_default().gdp -= value;
                }
            }
            country.employment_factory += employee_count(building);
            // Money in factory paychecks is stored multiplied by 1000.
            let paychecks = building
                .get_scalar("pops_paychecks")
                .map(parse_f64)
                .unwrap_or(0.0);
            country.wages_factory += paychecks / 1000.0;
        }
    }
}

/// Fields of a POP block that are never the `<culture>=<religion>` line.
const POP_META_FIELDS: &[&str] = &[
    "id",
    "size",
    "money",
    "literacy",
    "mil",
    "militancy",
    "con",
    "consciousness",
    "bank",
    "con_factor",
    "everyday_needs",
    "luxury_needs",
    "life_needs",
    "random",
    "promoted",
    "demoted",
    "production_type",
    "stockpile",
    "need",
    "days_of_loss",
    "converted",
    "faction",
    "size_changes",
    "movement_tag",
    "movement_issue",
    "last_spending",
    "current_producing",
    "percent_afforded",
    "percent_sold_domestic",
    "percent_sold_export",
    "leftover",
    "throttle",
    "needs_cost",
    "production_income",
    "type",
    "ideology",
    "issues",
    "culture",
    "religion",
];

/// Extracts `(culture, religion)` from a POP block. Vanilla saves encode them
/// as a single scalar line such as `russian=orthodox`; explicit `culture=` and
/// `religion=` fields are accepted as a fallback for modded saves.
fn pop_culture_religion(child: &Block) -> Option<(String, String)> {
    if let (Some(culture), Some(religion)) =
        (child.get_scalar("culture"), child.get_scalar("religion"))
    {
        let culture = culture.trim().to_ascii_lowercase();
        let religion = religion.trim().to_ascii_lowercase();
        if !culture.is_empty() && !religion.is_empty() {
            return Some((culture, religion));
        }
    }
    for (key, value) in &child.fields {
        if key.is_empty()
            || POP_META_FIELDS
                .iter()
                .any(|known| key.eq_ignore_ascii_case(known))
        {
            continue;
        }
        let Value::Scalar(raw) = value else {
            continue;
        };
        let religion = raw.trim();
        if religion.is_empty() || religion.starts_with('"') || religion.parse::<f64>().is_ok() {
            continue;
        }
        return Some((
            key.trim().to_ascii_lowercase(),
            religion.to_ascii_lowercase(),
        ));
    }
    None
}

fn load_province(
    province_id: u32,
    block: &Block,
    countries: &mut BTreeMap<String, CountryState>,
    pop_count: &mut u64,
    province_names: &mut BTreeMap<u32, String>,
    goods_catalog: &BTreeMap<String, GoodsDef>,
) {
    if let Some(name) = block.get_scalar("name") {
        let name = name.trim().trim_matches('"').trim();
        if !name.is_empty() {
            province_names.insert(province_id, name.to_string());
        }
    }
    let owner_tag = block
        .get_scalar("owner")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(TOTAL_TAG);
    let owner = countries.entry(owner_tag.to_string()).or_default();
    let mut pops_here = 0u64;

    for (child_name, child_value) in &block.fields {
        let Value::Block(child) = child_value else {
            continue;
        };
        if let Some(size_s) = child.get_scalar("size") {
            pops_here += 1;
            let size = parse_i64(size_s);
            let people = size * 4;
            owner.population += people;
            let lname = child_name.to_ascii_lowercase();
            let weight = size.max(0) as f64;
            if weight > 0.0 {
                owner.pop_weight += size.max(0);
                *owner.pop_types.entry(lname.clone()).or_default() += people;
                if let Some((culture, religion)) = pop_culture_religion(child) {
                    *owner.cultures.entry(culture).or_default() += people;
                    *owner.religions.entry(religion).or_default() += people;
                }
                let literacy = child.get_scalar("literacy").map(parse_f64).unwrap_or(0.0);
                let militancy = child
                    .get_scalar("mil")
                    .or_else(|| child.get_scalar("militancy"))
                    .map(parse_f64)
                    .unwrap_or(0.0);
                let consciousness = child
                    .get_scalar("con")
                    .or_else(|| child.get_scalar("consciousness"))
                    .map(parse_f64)
                    .unwrap_or(0.0);
                owner.literacy_sum += literacy * weight;
                owner.militancy_sum += militancy * weight;
                owner.consciousness_sum += consciousness * weight;
            }
            if POPS_RGO.contains(&lname.as_str()) {
                owner.workforce_rgo += size;
            } else if POPS_FACTORY.contains(&lname.as_str()) {
                owner.workforce_factory += size;
            } else if lname == "artisans" {
                if let Some(production_type) = child.get_scalar("production_type") {
                    let production_type = production_type
                        .trim()
                        .trim_matches('"')
                        .to_ascii_lowercase();
                    if !production_type.is_empty() {
                        let current = child
                            .get_scalar("current_producing")
                            .map(parse_f64)
                            .unwrap_or(0.0);
                        if current > 0.0 {
                            *owner.artisan_scale.entry(production_type).or_default() += current;
                        }
                    }
                    if let Some(stockpile) = child.get_block("stockpile") {
                        let mut deltas = Vec::new();
                        for (good, val) in &stockpile.fields {
                            if let Value::Scalar(s) = val {
                                deltas.push((good.clone(), parse_f64(s)));
                            }
                        }
                        for (good, value) in deltas {
                            owner.storage.entry(good).or_default().gdp -= value;
                        }
                    }
                }
            }
        } else if child_name.eq_ignore_ascii_case("rgo") {
            // RGO output is not stored directly; last_income is the best proxy.
            let last_income = child
                .get_scalar("last_income")
                .map(parse_f64)
                .unwrap_or(0.0)
                / 1000.0;
            owner.wages_rgo += last_income;
            if let Some(goods_type) = child.get_scalar("goods_type") {
                let good = goods_type.trim().trim_matches('"').to_ascii_lowercase();
                if !good.is_empty() {
                    *owner.rgo_income.entry(good.clone()).or_default() += last_income;
                    owner.rgo_goods.insert(good.clone());
                    let money = goods_catalog
                        .get(&good)
                        .map(|def| def.money || is_money_good_name(&good))
                        .unwrap_or_else(|| is_money_good_name(&good));
                    if money {
                        owner.gold_income += last_income;
                    }
                }
            }
            owner.employment_rgo += employee_count(child);
        }
    }
    *pop_count += pops_here;
}

/// Sums the positive `count` values of anonymous employee entries inside
/// `employment.employees`.
fn employee_count(block: &Block) -> i64 {
    let Some(employment) = block.get_block("employment") else {
        return 0;
    };
    let Some(employees) = employment.get_block("employees") else {
        return 0;
    };
    let mut total = 0i64;
    for (key, value) in &employees.fields {
        if !key.is_empty() {
            continue;
        }
        if let Value::Block(entry) = value {
            if let Some(count) = entry.get_scalar("count") {
                let n = parse_i64(count);
                if n > 0 {
                    total += n;
                }
            }
        }
    }
    total
}

// ---------------------------------------------------------------------------
// Calculations and output
// ---------------------------------------------------------------------------

fn storage_inner(
    storage: &mut StorageState,
    product: &mut ProductState,
) -> (f64, f64, f64, f64, f64) {
    let thrown_to_market = storage.total_supply - storage.sold_domestic;
    let precious = product.name.eq_ignore_ascii_case("precious_metal");
    let sold = if thrown_to_market <= 0.0 || precious {
        storage.total_supply
    } else if product.worldmarket_pool > 0.0 {
        storage.sold_domestic
            + thrown_to_market * product.actual_sold_world / product.worldmarket_pool
    } else {
        storage.sold_domestic
    };
    storage.gdp += sold;
    if storage.gdp < 0.0 {
        storage.gdp = 0.0;
    }
    storage.imported = (storage.bought - sold).max(0.0);
    if !precious {
        storage.exported = (sold - storage.bought).max(0.0);
    }
    storage.sold = sold;
    product.actual_supply += sold;

    (
        storage.total_supply,
        sold,
        storage.bought,
        storage.imported,
        storage.exported,
    )
}

fn country_inner(country: &mut CountryState, products: &mut BTreeMap<String, ProductState>) {
    let mut total_supply = 0.0;
    let mut sold = 0.0;
    let mut bought = 0.0;
    let mut imported = 0.0;
    let mut exported = 0.0;
    let mut gdp = 0.0;
    for (good, storage) in country.storage.iter_mut() {
        let product = products
            .entry(good.clone())
            .or_insert_with(|| ProductState::unknown(good));
        let price = product.price;
        let (sup, sol, buy, imp, exp) = storage_inner(storage, product);
        let storage_gdp = storage.gdp;
        total_supply += sup * price;
        sold += sol * price;
        bought += buy * price;
        imported += imp * price;
        exported += exp * price;
        gdp += storage_gdp * price;
    }
    country.total_supply = total_supply;
    country.sold = sold;
    country.bought = bought;
    country.imported = imported;
    country.exported = exported;
    country.gdp = gdp;
}

fn product_prices(products: &BTreeMap<String, ProductState>, good: &str) -> (f64, f64) {
    products
        .get(good)
        .map(|p| (p.price, p.base_price))
        .unwrap_or((0.0, 0.0))
}

/// Computes recipe-based value added for one country and overwrites its GDP
/// fields. Returns false only when the catalog is empty (caller keeps the
/// legacy market-based fallback).
fn apply_value_added_gdp(
    country: &mut CountryState,
    products: &BTreeMap<String, ProductState>,
    production: &ProductionCatalog,
) -> bool {
    if production.is_empty() {
        return false;
    }
    let mut sectors = GdpSectors::default();
    let mut product_values: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    let mut output_by_good: BTreeMap<String, f64> = BTreeMap::new();
    let mut all_recipes_known = true;

    // Factories: gross output is the saved `produces`; input quantities come
    // from the recipe scaled by `produces / recipe.value`.
    for (building, fac) in &country.factories {
        let Some(recipe) = production.recipe(building) else {
            all_recipes_known = false;
            // Unknown recipe: fall back to the factory's own saved income and
            // input spending instead of dropping the activity.
            let fallback = fac.last_income - fac.last_spending;
            sectors.factory.nominal += fallback;
            sectors.factory.real += fallback;
            continue;
        };
        if !recipe.kind.eq_ignore_ascii_case("factory") {
            all_recipes_known = false;
            continue;
        }
        let out_good = recipe.output_goods.as_str();
        let out_qty = if fac.produces.is_finite() {
            fac.produces
        } else {
            0.0
        };
        let scale = if recipe.value > 0.0 {
            out_qty / recipe.value
        } else {
            0.0
        };
        let (out_price, out_base) = product_prices(products, out_good);
        let mut nominal = out_qty * out_price;
        let mut real = out_qty * out_base;
        for (input_good, amount) in &recipe.inputs {
            let qty = scale * amount;
            let (price, base) = product_prices(products, input_good);
            nominal -= qty * price;
            real -= qty * base;
        }
        sectors.factory.nominal += nominal;
        sectors.factory.real += real;
        let entry = product_values.entry(out_good.to_string()).or_default();
        entry.0 += nominal;
        entry.1 += real;
        *output_by_good.entry(out_good.to_string()).or_default() += out_qty;
    }

    // Artisans: `current_producing` is the activity scale; output and inputs
    // are both linear in that scale.
    for (production_type, scale) in &country.artisan_scale {
        let Some(recipe) = production.recipe(production_type) else {
            all_recipes_known = false;
            continue;
        };
        if !recipe.kind.eq_ignore_ascii_case("artisan") {
            all_recipes_known = false;
            continue;
        }
        let scale = if scale.is_finite() { *scale } else { 0.0 };
        let out_good = recipe.output_goods.as_str();
        let out_qty = scale * recipe.value;
        let (out_price, out_base) = product_prices(products, out_good);
        let mut nominal = out_qty * out_price;
        let mut real = out_qty * out_base;
        for (input_good, amount) in &recipe.inputs {
            let qty = scale * amount;
            let (price, base) = product_prices(products, input_good);
            nominal -= qty * price;
            real -= qty * base;
        }
        sectors.artisan.nominal += nominal;
        sectors.artisan.real += real;
        let entry = product_values.entry(out_good.to_string()).or_default();
        entry.0 += nominal;
        entry.1 += real;
        *output_by_good.entry(out_good.to_string()).or_default() += out_qty;
    }

    // RGOs: no recipe inputs. For normal goods, use the saved country supply
    // residual (total supply minus known factory/artisan output) so quantities
    // are exact; fall back to RGO income / price. Money goods (gold) are never
    // traded: their daily income is the value produced, and the game stores
    // their saved supply divided by the recipe value.
    for good in &country.rgo_goods {
        let (price, base) = product_prices(products, good);
        let income = country.rgo_income.get(good).copied().unwrap_or(0.0);
        let income = if income.is_finite() { income } else { 0.0 };
        let money = products
            .get(good)
            .map(|p| p.money || is_money_good_name(good))
            .unwrap_or_else(|| is_money_good_name(good));
        let (nominal, real) = if money {
            let qty = if price > 0.0 { income / price } else { 0.0 };
            let real = if price > 0.0 { qty * base } else { income };
            (income, real)
        } else {
            let mut residual_qty: Option<f64> = None;
            if all_recipes_known {
                if let Some(storage) = country.storage.get(good) {
                    let known = output_by_good.get(good).copied().unwrap_or(0.0);
                    let residual = storage.total_supply - known;
                    if residual >= -0.001 {
                        residual_qty = Some(residual.max(0.0));
                    }
                }
            }
            let qty = match residual_qty {
                Some(qty) => qty,
                None if price > 0.0 => income / price,
                None => 0.0,
            };
            let nominal = if price > 0.0 { qty * price } else { income };
            let real = if price > 0.0 || base > 0.0 {
                qty * base
            } else {
                nominal
            };
            (nominal, real)
        };
        sectors.rgo.nominal += nominal;
        sectors.rgo.real += real;
        let entry = product_values.entry(good.clone()).or_default();
        entry.0 += nominal;
        entry.1 += real;
    }

    country.gdp = sectors.rgo.nominal + sectors.factory.nominal + sectors.artisan.nominal;
    country.gdp_real = sectors.rgo.real + sectors.factory.real + sectors.artisan.real;
    country.gdp_deflator = if country.gdp_real != 0.0 {
        country.gdp / country.gdp_real * 100.0
    } else {
        0.0
    };
    country.gdp_sectors = sectors;
    for (good, (nominal, real)) in product_values {
        let storage = country.storage.entry(good).or_default();
        storage.value_added = nominal;
        storage.value_added_real = real;
    }
    true
}

fn build_context(
    save_bytes: &[u8],
    mut raw: EconomyRaw,
    resolution: &ModResolution,
    product_loc: &std::collections::HashMap<String, String>,
    production: &ProductionCatalog,
) -> EconomyContext {
    // 1. Calculate every real country once. `TOT` only collects unowned
    //    provinces and is not part of the ranking.
    let real_tags: Vec<String> = raw
        .countries
        .iter()
        .filter(|(tag, c)| tag.as_str() != TOTAL_TAG && c.population > 0)
        .map(|(tag, _)| tag.clone())
        .collect();
    {
        let EconomyRaw {
            countries,
            products,
            ..
        } = &mut raw;
        for tag in &real_tags {
            if let Some(country) = countries.get_mut(tag) {
                country_inner(country, products);
                if !apply_value_added_gdp(country, products, production) {
                    // No `production_types.txt`: keep the legacy market-based
                    // GDP so the analysis still works without game files.
                    country.gdp_real = country.gdp;
                    country.gdp_deflator = if country.gdp != 0.0 { 100.0 } else { 0.0 };
                    country.gdp_sectors = GdpSectors::default();
                    for (good, storage) in country.storage.iter_mut() {
                        let (price, base) = products
                            .get(good)
                            .map(|p| (p.price, p.base_price))
                            .unwrap_or((0.0, 0.0));
                        storage.value_added = storage.gdp * price;
                        storage.value_added_real = storage.gdp * base;
                    }
                }
            }
        }
    }

    // 2. Summary and clean rankings.
    let mut total_gdp = 0.0;
    let mut total_gdp_real = 0.0;
    let mut total_sectors = GdpSectors::default();
    let mut total_population = 0i64;
    let mut total_consumption = 0.0;
    let mut total_export = 0.0;
    let mut total_import = 0.0;
    let mut total_supply = 0.0;
    let mut gold_income_total = 0.0;
    for tag in &real_tags {
        let c = &raw.countries[tag];
        total_gdp += c.gdp;
        total_gdp_real += c.gdp_real;
        total_sectors.rgo.nominal += c.gdp_sectors.rgo.nominal;
        total_sectors.rgo.real += c.gdp_sectors.rgo.real;
        total_sectors.factory.nominal += c.gdp_sectors.factory.nominal;
        total_sectors.factory.real += c.gdp_sectors.factory.real;
        total_sectors.artisan.nominal += c.gdp_sectors.artisan.nominal;
        total_sectors.artisan.real += c.gdp_sectors.artisan.real;
        total_population += c.population;
        total_consumption += c.bought;
        total_export += c.exported;
        total_import += c.imported;
        total_supply += c.total_supply;
        gold_income_total += c.gold_income;
    }
    let total_gdp_deflator = if total_gdp_real != 0.0 {
        total_gdp / total_gdp_real * 100.0
    } else {
        0.0
    };
    let mut ranking = real_tags.clone();
    ranking.sort_by(|a, b| {
        let ca = &raw.countries[a];
        let cb = &raw.countries[b];
        cb.gdp
            .partial_cmp(&ca.gdp)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.cmp(b))
    });
    for (idx, tag) in ranking.iter().enumerate() {
        let c = raw.countries.get_mut(tag).unwrap();
        c.rank = idx + 1;
        c.gdp_part = if total_gdp != 0.0 {
            c.gdp / total_gdp * 100.0
        } else {
            0.0
        };
    }

    // 3. World product totals (`total_pounds` in the Java analyzer).
    let mut world_supply = 0.0;
    let mut world_consumption = 0.0;
    let mut world_demand = 0.0;
    let mut world_max_demand = 0.0;
    let mut world_actual_supply = 0.0;
    let mut weighted_base_price = 0.0;
    let mut weighted_price = 0.0;
    let mut total_items = 0.0;
    for product in raw.products.values() {
        let volume = product.consumption;
        world_supply += product.supply * product.price;
        world_consumption += product.consumption * product.price;
        world_demand += product.demand * product.price;
        world_max_demand += product.max_demand * product.price;
        world_actual_supply += product.actual_supply * product.price;
        weighted_base_price += product.base_price * volume;
        weighted_price += product.price * volume;
        total_items += volume;
    }
    let (world_avg_price, world_avg_base_price) = if total_items != 0.0 {
        (
            weighted_price / total_items,
            weighted_base_price / total_items,
        )
    } else {
        (0.0, 0.0)
    };

    // 4. Product output.
    let mut products: Vec<EconomyProduct> = raw
        .products
        .values()
        .map(|p| {
            let trend = if p.price_change < 0.0 {
                "DOWN"
            } else if p.price_change > 0.0 {
                "UP"
            } else {
                ""
            };
            EconomyProduct {
                name: p.name.clone(),
                display_name: product_loc
                    .get(&p.name)
                    .filter(|s| !s.is_empty())
                    .cloned()
                    .unwrap_or_else(|| p.name.clone()),
                category: p.category.clone(),
                color: p.color,
                base_price: p.base_price,
                price: p.price,
                min_price: p.base_price / 5.0,
                max_price: p.base_price * 5.0,
                inflation: if p.base_price > 0.0 {
                    p.price / p.base_price * 100.0
                } else {
                    0.0
                },
                overproduced: if p.demand > 0.0 {
                    p.supply / p.demand * 100.0
                } else {
                    0.0
                },
                supply: p.supply,
                consumption: p.consumption,
                demand: p.demand,
                max_demand: p.max_demand,
                actual_supply: p.actual_supply,
                trend: trend.to_string(),
                price_change: p.price_change,
                worldmarket_pool: p.worldmarket_pool,
                actual_sold_world: p.actual_sold_world,
                value_added: 0.0,
                value_added_real: 0.0,
            }
        })
        .collect();

    // 5. Country names, governments and flag availability.
    let governments = read_governments(save_bytes);
    let country_input: Vec<(String, String)> = real_tags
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
    let flags = FlagProvider::new(&resolution.mods, resolution.game_dir.as_deref());

    // Localised culture, religion and capital-province names (mods first, base
    // game fallback). Province blocks often carry their own `name`, but the
    // `PROV<id>` localisation key covers saves without it.
    let mut culture_keys: BTreeSet<String> = BTreeSet::new();
    let mut religion_keys: BTreeSet<String> = BTreeSet::new();
    let mut province_keys: BTreeSet<String> = BTreeSet::new();
    for tag in &real_tags {
        let c = &raw.countries[tag];
        culture_keys.extend(c.cultures.keys().cloned());
        religion_keys.extend(c.religions.keys().cloned());
        if let Some(id) = c.capital_province {
            province_keys.insert(format!("PROV{id}"));
        }
    }
    let mut wanted: Vec<String> = culture_keys
        .union(&religion_keys)
        .cloned()
        .chain(province_keys.iter().cloned())
        .collect();
    wanted.sort();
    wanted.dedup();
    let loc_names =
        load_localisation_values(&resolution.mods, resolution.game_dir.as_deref(), &wanted);
    let culture_names: BTreeMap<String, String> = culture_keys
        .iter()
        .filter_map(|k| loc_names.get(k).map(|v| (k.clone(), v.clone())))
        .collect();
    let religion_names: BTreeMap<String, String> = religion_keys
        .iter()
        .filter_map(|k| loc_names.get(k).map(|v| (k.clone(), v.clone())))
        .collect();

    let real_set: BTreeSet<&str> = real_tags.iter().map(String::as_str).collect();

    // The eight great powers are the countries with the most recent
    // `last_greatness_date` values. Current great powers refresh that date
    // while former great powers keep an older one.
    let mut greatness: Vec<((i32, i32, i32), f64, String)> = real_tags
        .iter()
        .filter_map(|tag| {
            let c = &raw.countries[tag];
            let date = c.last_greatness_date.trim();
            if date.is_empty() {
                return None;
            }
            Some((parse_date_key(date), c.prestige, tag.clone()))
        })
        .collect();
    greatness.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal))
            .then_with(|| a.2.cmp(&b.2))
    });
    let great_power_tags: Vec<String> = if greatness.is_empty() {
        // Legacy/modded saves without greatness dates: keep any leader that
        // already has a detected sphere.
        let mut leaders: Vec<String> = raw
            .spheres
            .keys()
            .filter(|tag| real_set.contains(tag.as_str()))
            .cloned()
            .collect();
        leaders.sort();
        leaders
    } else {
        greatness
            .into_iter()
            .take(GREAT_POWER_COUNT)
            .map(|(_, _, tag)| tag)
            .collect()
    };
    let great_power_set: BTreeSet<&str> = great_power_tags.iter().map(String::as_str).collect();

    let mut sphere_of: BTreeMap<String, String> = BTreeMap::new();
    for leader in &great_power_tags {
        let Some(members) = raw.spheres.get(leader) else {
            continue;
        };
        for member in members {
            if member != leader
                && real_set.contains(member.as_str())
                && !great_power_set.contains(member.as_str())
            {
                sphere_of
                    .entry(member.clone())
                    .or_insert_with(|| leader.clone());
            }
        }
    }
    let filter_relations = |relations: &BTreeMap<String, String>| -> BTreeMap<String, String> {
        relations
            .iter()
            .filter(|(subject, overlord)| {
                subject != overlord
                    && real_set.contains(subject.as_str())
                    && real_set.contains(overlord.as_str())
            })
            .map(|(subject, overlord)| (subject.clone(), overlord.clone()))
            .collect()
    };
    let puppet_of = filter_relations(&raw.puppets);
    let substate_of = filter_relations(&raw.substates);

    let mut countries: Vec<EconomyCountry> = real_tags
        .iter()
        .map(|tag| {
            let c = &raw.countries[tag];
            let gdp_per_capita = if c.population > 0 {
                c.gdp / c.population as f64 * 100000.0
            } else {
                0.0
            };
            let gdp_real_per_capita = if c.population > 0 {
                c.gdp_real / c.population as f64 * 100000.0
            } else {
                0.0
            };
            let unemployment_rgo = if c.workforce_rgo > 0 {
                (c.workforce_rgo - c.employment_rgo) as f64 / c.workforce_rgo as f64 * 100.0
            } else {
                0.0
            };
            let unemployment_factory = if c.workforce_factory > 0 {
                (c.workforce_factory - c.employment_factory) as f64 / c.workforce_factory as f64
                    * 100.0
            } else {
                0.0
            };
            let storage = c
                .storage
                .iter()
                .map(|(good, s)| {
                    (
                        good.clone(),
                        ProductStorageInfo {
                            total_supply: s.total_supply,
                            sold: s.sold,
                            bought: s.bought,
                            exported: s.exported,
                            imported: s.imported,
                            gdp: s.gdp,
                            sold_domestic: s.sold_domestic,
                            max_demand: s.max_demand,
                            value_added: s.value_added,
                            value_added_real: s.value_added_real,
                        },
                    )
                })
                .collect();
            let capital = c.capital_province.map(|id| {
                raw.province_names
                    .get(&id)
                    .map(|name| name.trim())
                    .filter(|name| !name.is_empty())
                    .map(str::to_string)
                    .or_else(|| {
                        loc_names
                            .get(&format!("PROV{id}"))
                            .map(|name| name.trim())
                            .filter(|name| !name.is_empty())
                            .map(str::to_string)
                    })
                    .unwrap_or_else(|| format!("#{id}"))
            });
            EconomyCountry {
                tag: tag.clone(),
                name: names.get(tag).cloned().unwrap_or_else(|| tag.clone()),
                government: governments.get(tag).cloned().unwrap_or_default(),
                capital,
                has_flag: flags
                    .find_for_government(
                        tag,
                        governments.get(tag).map(String::as_str).unwrap_or(""),
                    )
                    .is_some(),
                rank: c.rank,
                gdp: c.gdp,
                gdp_real: c.gdp_real,
                gdp_real_per_capita,
                gdp_deflator: c.gdp_deflator,
                gdp_sectors: c.gdp_sectors,
                gdp_per_capita,
                gdp_part: c.gdp_part,
                population: c.population,
                employment_rgo: c.employment_rgo,
                employment_factory: c.employment_factory,
                workforce_rgo: c.workforce_rgo,
                workforce_factory: c.workforce_factory,
                unemployment_rgo,
                unemployment_factory,
                wages_rgo: c.wages_rgo,
                wages_factory: c.wages_factory,
                gold_income: c.gold_income as i64,
                total_supply: c.total_supply,
                sold: c.sold,
                bought: c.bought,
                exported: c.exported,
                imported: c.imported,
                storage,
                society: SocietyStats {
                    literacy: if c.pop_weight > 0 {
                        c.literacy_sum / c.pop_weight as f64
                    } else {
                        0.0
                    },
                    militancy: if c.pop_weight > 0 {
                        c.militancy_sum / c.pop_weight as f64
                    } else {
                        0.0
                    },
                    consciousness: if c.pop_weight > 0 {
                        c.consciousness_sum / c.pop_weight as f64
                    } else {
                        0.0
                    },
                    pop_types: c.pop_types.clone(),
                    cultures: c.cultures.clone(),
                    religions: c.religions.clone(),
                },
                military: MilitaryStats {
                    army_brigades: c.army_brigades,
                    army_strength: c.army_strength,
                    army_types: c.army_types.clone(),
                    navy_ships: c.navy_ships,
                    navy_strength: c.navy_strength,
                    navy_types: c.navy_types.clone(),
                },
                sphere_leader: sphere_of.get(tag).cloned(),
                puppet_of: puppet_of.get(tag).cloned(),
                substate_of: substate_of.get(tag).cloned(),
            }
        })
        .collect();
    countries.sort_by_key(|c| c.rank);

    // Product-level world value added, summed over every country's storage.
    let mut product_value_added: BTreeMap<String, (f64, f64)> = BTreeMap::new();
    for country in &countries {
        for (good, storage) in &country.storage {
            let entry = product_value_added.entry(good.clone()).or_default();
            entry.0 += storage.value_added;
            entry.1 += storage.value_added_real;
        }
    }
    for product in &mut products {
        if let Some((nominal, real)) = product_value_added.get(&product.name) {
            product.value_added = *nominal;
            product.value_added_real = *real;
        }
    }

    // Aggregate each great power's sphere, including spheres with no members.
    let country_by_tag: BTreeMap<&str, &EconomyCountry> =
        countries.iter().map(|c| (c.tag.as_str(), c)).collect();
    let mut spheres: Vec<InfluenceSphere> = Vec::new();
    for leader in &great_power_tags {
        let Some(leader_country) = country_by_tag.get(leader.as_str()).copied() else {
            continue;
        };
        let mut members: Vec<&EconomyCountry> = raw
            .spheres
            .get(leader)
            .into_iter()
            .flatten()
            .filter(|member| {
                member.as_str() != leader.as_str()
                    && real_set.contains(member.as_str())
                    && !great_power_set.contains(member.as_str())
                    && sphere_of
                        .get(member.as_str())
                        .is_some_and(|assigned| assigned == leader)
            })
            .filter_map(|member| country_by_tag.get(member.as_str()).copied())
            .collect();
        members.sort_by_key(|c| c.rank);

        let mut gdp = leader_country.gdp;
        let mut gdp_real = leader_country.gdp_real;
        let mut gdp_sectors = leader_country.gdp_sectors;
        let mut population = leader_country.population;
        let mut army_brigades = leader_country.military.army_brigades;
        let mut army_strength = leader_country.military.army_strength;
        let mut navy_ships = leader_country.military.navy_ships;
        let mut navy_strength = leader_country.military.navy_strength;
        let mut gold_income = leader_country.gold_income;
        let mut exports = leader_country.exported;
        let mut imports = leader_country.imported;
        for member in &members {
            gdp += member.gdp;
            gdp_real += member.gdp_real;
            gdp_sectors.rgo.nominal += member.gdp_sectors.rgo.nominal;
            gdp_sectors.rgo.real += member.gdp_sectors.rgo.real;
            gdp_sectors.factory.nominal += member.gdp_sectors.factory.nominal;
            gdp_sectors.factory.real += member.gdp_sectors.factory.real;
            gdp_sectors.artisan.nominal += member.gdp_sectors.artisan.nominal;
            gdp_sectors.artisan.real += member.gdp_sectors.artisan.real;
            population += member.population;
            army_brigades += member.military.army_brigades;
            army_strength += member.military.army_strength;
            navy_ships += member.military.navy_ships;
            navy_strength += member.military.navy_strength;
            gold_income += member.gold_income;
            exports += member.exported;
            imports += member.imported;
        }

        let mut production_totals: BTreeMap<String, (f64, f64)> = BTreeMap::new();
        for country in std::iter::once(leader_country).chain(members.iter().copied()) {
            for (good, storage) in &country.storage {
                let output = storage.sold.max(0.0);
                let value = storage.value_added;
                if output > 0.0 || value != 0.0 {
                    let entry = production_totals.entry(good.clone()).or_default();
                    entry.0 += output;
                    entry.1 += value;
                }
            }
        }
        let mut production: Vec<SphereProduct> = production_totals
            .into_iter()
            .map(|(name, (output, value))| SphereProduct {
                name,
                output,
                gdp: value,
                gdp_part: if gdp != 0.0 { value / gdp * 100.0 } else { 0.0 },
            })
            .collect();
        production.sort_by(|a, b| {
            b.gdp
                .partial_cmp(&a.gdp)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    b.output
                        .partial_cmp(&a.output)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| a.name.cmp(&b.name))
        });

        spheres.push(InfluenceSphere {
            leader: leader.clone(),
            members: members.iter().map(|c| c.tag.clone()).collect(),
            gdp,
            gdp_real,
            gdp_deflator: if gdp_real != 0.0 {
                gdp / gdp_real * 100.0
            } else {
                0.0
            },
            gdp_sectors,
            gdp_part: if total_gdp != 0.0 {
                gdp / total_gdp * 100.0
            } else {
                0.0
            },
            gdp_per_capita: if population > 0 {
                gdp / population as f64 * 100000.0
            } else {
                0.0
            },
            population,
            population_part: if total_population > 0 {
                population as f64 / total_population as f64 * 100.0
            } else {
                0.0
            },
            army_brigades,
            army_strength,
            navy_ships,
            navy_strength,
            gold_income,
            exports,
            imports,
            production,
        });
    }
    spheres.sort_by(|a, b| {
        b.gdp
            .partial_cmp(&a.gdp)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.leader.cmp(&b.leader))
    });

    let summary = EconomySummary {
        total_gdp,
        total_gdp_real,
        gdp_deflator: total_gdp_deflator,
        gdp_sectors: total_sectors,
        gdp_advanced: !production.is_empty(),
        total_population,
        total_consumption,
        total_export,
        total_import,
        total_supply,
        gold_income: gold_income_total as i64,
        world_product_supply: world_supply,
        world_product_consumption: world_consumption,
        world_product_demand: world_demand,
        world_product_max_demand: world_max_demand,
        world_product_actual_supply: world_actual_supply,
        world_avg_price,
        world_avg_base_price,
        goods_count: products.len(),
        countries_count: countries.len(),
    };

    EconomyContext {
        metadata: raw.metadata,
        pop_count: raw.pop_count,
        summary,
        countries,
        products,
        spheres,
        mods: resolution.mod_names(),
        save_mod: resolution.save_mod_name.clone(),
        culture_names,
        religion_names,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny_goods() -> GoodsDef {
        GoodsDef {
            base_price: 10.0,
            color: [10, 20, 30],
            category: "raw_material_goods".to_string(),
            money: false,
        }
    }

    #[test]
    fn goods_txt_parses_cost_color_and_categories() {
        let tmp = std::env::temp_dir().join(format!("vic2_goods_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("common")).unwrap();
        fs::write(
            tmp.join("common").join("goods.txt"),
            r#"
            raw_material_goods = {
                grain = {
                    cost = 2.5
                    color = { 240 200 10 }
                    # bare list in an unrelated field must not break parsing
                    weird = { a b c }
                }
            }
            industrial_goods = {
                steel = { cost = 40.0 color = { 100 120 140 } }
            }
            unknown_category = { ignored = { cost = 1 } }
            "#,
        )
        .unwrap();
        let catalog = load_goods_catalog(&[], Some(&tmp));
        assert_eq!(catalog.len(), 2);
        let grain = catalog.get("grain").unwrap();
        assert_eq!(grain.base_price, 2.5);
        assert_eq!(grain.color, [240, 200, 10]);
        assert_eq!(grain.category, "raw_material_goods");
        let steel = catalog.get("steel").unwrap();
        assert_eq!(steel.base_price, 40.0);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn goods_catalog_merges_multiple_mods_with_first_mod_priority() {
        let tmp = std::env::temp_dir().join(format!("vic2_goods_multimod_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let game = tmp.join("game");
        let mod_a = tmp.join("ModA");
        let mod_b = tmp.join("ModB");
        for dir in [
            game.join("common"),
            mod_a.join("common"),
            mod_b.join("common"),
        ] {
            fs::create_dir_all(dir).unwrap();
        }
        fs::write(
            game.join("common").join("goods.txt"),
            "raw_material_goods = { grain = { cost = 1.0 color = { 1 1 1 } } base_only = { cost = 2.0 } }",
        )
        .unwrap();
        fs::write(
            mod_a.join("common").join("goods.txt"),
            "raw_material_goods = { grain = { cost = 5.0 color = { 5 5 5 } } tea = { cost = 3.0 } }",
        )
        .unwrap();
        fs::write(
            mod_b.join("common").join("goods.txt"),
            "raw_material_goods = { grain = { cost = 9.0 } coffee = { cost = 4.0 } }",
        )
        .unwrap();
        let catalog = load_goods_catalog(&[mod_a, mod_b], Some(&game));
        assert_eq!(catalog.get("grain").unwrap().base_price, 5.0);
        assert_eq!(catalog.get("grain").unwrap().color, [5, 5, 5]);
        assert_eq!(catalog.get("tea").unwrap().base_price, 3.0);
        assert_eq!(catalog.get("coffee").unwrap().base_price, 4.0);
        assert_eq!(catalog.get("base_only").unwrap().base_price, 2.0);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn analyzes_mod_added_countries_goods_and_flags_with_multiple_mods() {
        let tmp = std::env::temp_dir().join(format!("vic2_eco_multimod_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let game = tmp.join("game");
        let mod_a = game.join("mod").join("Vic2EcoModA");
        let mod_b = game.join("mod").join("Vic2EcoModB");
        for dir in [
            game.join("common"),
            game.join("localisation"),
            game.join("gfx").join("flags"),
            mod_a.join("common"),
            mod_a.join("localisation"),
            mod_a.join("gfx").join("flags"),
            mod_b.join("common"),
            mod_b.join("localisation"),
            mod_b.join("gfx").join("flags"),
        ] {
            fs::create_dir_all(dir).unwrap();
        }
        // Mod descriptors let the automatic save-mod lookup find ModB (and
        // ModA as its dependency) without scanning unrelated installed mods.
        fs::write(
            game.join("mod").join("Vic2EcoModA.mod"),
            "name = \"Vic2 Eco Mod A\"\npath = \"mod/Vic2EcoModA\"\nuser_dir = \"Vic2EcoModAUser\"\n",
        )
        .unwrap();
        fs::write(
            game.join("mod").join("Vic2EcoModB.mod"),
            "name = \"Vic2 Eco Mod B\"\npath = \"mod/Vic2EcoModB\"\nuser_dir = \"Vic2EcoModBUser\"\ndependencies = { \"Vic2 Eco Mod A\" }\n",
        )
        .unwrap();
        fs::write(
            game.join("common").join("goods.txt"),
            "raw_material_goods = { grain = { cost = 10.0 color = { 10 10 10 } } }",
        )
        .unwrap();
        fs::write(
            game.join("localisation").join("0.csv"),
            "AAA;Base A;;;;;;;;\ngrain;Base Grain;;;;;;;;\ntea;Base Tea;;;;;;;;\ncoffee;Base Coffee;;;;;;;;\n",
        )
        .unwrap();
        fs::write(
            mod_a.join("common").join("goods.txt"),
            "raw_material_goods = { grain = { cost = 2.0 color = { 20 20 20 } } tea = { cost = 5.0 color = { 30 30 30 } } }",
        )
        .unwrap();
        fs::write(
            mod_a.join("localisation").join("0.csv"),
            "AAA;Mod A Country;;;;;;;;\ngrain;Mod A Grain;;;;;;;;\ntea;Mod A Tea;;;;;;;;\n",
        )
        .unwrap();
        fs::write(
            mod_b.join("common").join("goods.txt"),
            "raw_material_goods = { grain = { cost = 99.0 } coffee = { cost = 7.0 color = { 40 40 40 } } }",
        )
        .unwrap();
        fs::write(
            mod_b.join("localisation").join("0.csv"),
            "AAA;Mod B Country;;;;;;;;\nBBB;Mod B Country;;;;;;;;\ngrain;Mod B Grain;;;;;;;;\ncoffee;Mod B Coffee;;;;;;;;\n",
        )
        .unwrap();
        let base_flag = b"\x89PNG\r\n\x1a\nBASE".to_vec();
        let mod_a_flag = b"\x89PNG\r\n\x1a\nMODA".to_vec();
        let mod_b_flag = b"\x89PNG\r\n\x1a\nMODB".to_vec();
        fs::write(game.join("gfx").join("flags").join("AAA.png"), &base_flag).unwrap();
        fs::write(mod_a.join("gfx").join("flags").join("AAA.png"), &mod_a_flag).unwrap();
        fs::write(mod_b.join("gfx").join("flags").join("AAA.png"), &mod_b_flag).unwrap();
        fs::write(mod_b.join("gfx").join("flags").join("BBB.png"), &mod_b_flag).unwrap();

        let save_dir = tmp.join("Vic2EcoModBUser").join("save games");
        fs::create_dir_all(&save_dir).unwrap();
        let save = save_dir.join("save.v2");
        let save_text = r#"date="1841.1.1"
start_date="1836.1.1"
player="AAA"
worldmarket = {
    price_pool = { grain = 3.0 tea = 5.0 }
}
1 = {
    name="One"
    owner="AAA"
    farmers = { size = 100 }
}
2 = {
    name="Two"
    owner="BBB"
    farmers = { size = 50 }
}
AAA = {
    government="monarchy"
    saved_country_supply = { grain = 100 }
    state = {
        state_buildings = {
            building="steel_mill"
            employment = { employees = { { province_pop_id = { province_id = 1 index = 0 type = 7 } count = 30 } } }
        }
    }
}
BBB = {
    government="republic"
    saved_country_supply = { grain = 40 }
    state = {
        state_buildings = {
            building="steel_mill"
            employment = { employees = { { province_pop_id = { province_id = 2 index = 0 type = 7 } count = 10 } } }
        }
    }
}
"#;
        fs::write(&save, save_text).unwrap();

        let config = GameConfig {
            game_dir: Some(game.to_string_lossy().to_string()),
            mod_paths: vec![
                mod_a.to_string_lossy().to_string(),
                mod_b.to_string_lossy().to_string(),
            ],
        };
        let (ctx, resolution) = analyze_economy_with(&save, &config).unwrap();
        assert_eq!(
            resolution.mods,
            vec![
                crate::mods::normalize(&mod_a),
                crate::mods::normalize(&mod_b)
            ]
        );
        assert_eq!(ctx.mods, vec!["Vic2EcoModA", "Vic2EcoModB"]);
        assert_eq!(ctx.save_mod.as_deref(), Some("Vic2EcoModBUser"));

        let aaa = ctx.countries.iter().find(|c| c.tag == "AAA").unwrap();
        let bbb = ctx.countries.iter().find(|c| c.tag == "BBB").unwrap();
        assert_eq!(aaa.name, "Mod A Country");
        assert_eq!(bbb.name, "Mod B Country");
        assert!(aaa.has_flag);
        assert!(bbb.has_flag);

        let grain = ctx.products.iter().find(|p| p.name == "grain").unwrap();
        let tea = ctx.products.iter().find(|p| p.name == "tea").unwrap();
        let coffee = ctx.products.iter().find(|p| p.name == "coffee").unwrap();
        assert_eq!(grain.base_price, 2.0);
        assert_eq!(grain.display_name, "Mod A Grain");
        assert_eq!(tea.base_price, 5.0);
        assert_eq!(tea.display_name, "Mod A Tea");
        assert_eq!(coffee.base_price, 7.0);
        assert_eq!(coffee.display_name, "Mod B Coffee");

        let flags = FlagProvider::new(&resolution.mods, resolution.game_dir.as_deref());
        assert_eq!(flags.load("AAA").unwrap().bytes, mod_a_flag);
        assert_eq!(flags.load("BBB").unwrap().bytes, mod_b_flag);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn parses_small_save_and_computes_gdp_and_world_market() {
        let save = br#"
date="1841.1.1"
start_date="1836.1.1"
player="AAA"
worldmarket = {
    price_pool = { grain = 3.0 }
    price_change = { grain = -0.01 }
    demand = { grain = 1000 }
    real_demand = { grain = 500 }
    supply_pool = { grain = 400 }
    actual_sold = { grain = 300 }
    actual_sold_world = { grain = 100 }
    worldmarket_pool = { grain = 50 }
}
1 = {
    name="One"
    owner="AAA"
    farmers = {
        size = 100
        literacy = 0.6
        mil = 2.0
        con = 3.0
        russian = orthodox
    }
    artisans = {
        id = 1
        size = 20
        literacy = 0.3
        mil = 4.0
        con = 1.0
        mexican = catholic
        production_type="artisan_steel"
        stockpile = { coal = 5 }
    }
    rgo = {
        employment = {
            province_id = 1
            employees = {
                { province_pop_id = { province_id = 1 index = 0 type = 9 } count = 40 }
                { province_pop_id = { province_id = 1 index = 1 type = 9 } count = 10 }
            }
        }
        last_income = 5000.0
        goods_type="grain"
    }
}
AAA = {
    capital=1
    saved_country_supply = { grain = 100 }
    domestic_demand_pool = { grain = 80 }
    actual_sold_domestic = { grain = 60 }
    army = {
        regiment = {
            count = 2
            strength = 3.0
            type = infantry
        }
        regiment = {
            strength = 1.5
            type = artillery
        }
    }
    navy = {
        ship = {
            strength = 100.0
            type = frigate
        }
        ship = {
            count = 3
            strength = 50.0
            type = manowar
        }
    }
    state = {
        state_buildings = {
            building="steel_mill"
            stockpile = { coal = 2 }
            employment = {
                employees = {
                    { province_pop_id = { province_id = 1 index = 0 type = 7 } count = 30 }
                    { province_pop_id = { province_id = 1 index = 1 type = 7 } count = 5 }
                }
            }
            pops_paychecks = 2250.0
        }
    }
}
"#;
        let mut catalog = BTreeMap::new();
        catalog.insert("grain".to_string(), tiny_goods());
        catalog.insert("coal".to_string(), tiny_goods());
        let raw = parse_economy_save(save, &catalog);
        assert_eq!(raw.pop_count, 2); // farmers + artisans
        assert_eq!(raw.metadata.player, "AAA");
        let aaa = raw.countries.get("AAA").unwrap();
        assert_eq!(aaa.population, 480); // (100 + 20) * 4
        assert_eq!(aaa.workforce_rgo, 100);
        assert_eq!(aaa.workforce_factory, 0);
        assert_eq!(aaa.employment_rgo, 50);
        assert_eq!(aaa.employment_factory, 35);
        assert_eq!(aaa.wages_factory, 2.25);
        assert_eq!(aaa.gold_income, 0.0); // grain is not precious_metal
        assert_eq!(aaa.wages_rgo, 5.0);

        let grain = raw.products.get("grain").unwrap();
        assert_eq!(grain.price, 3.0);
        assert_eq!(grain.consumption, 400.0);
        assert_eq!(grain.base_price, 10.0);

        let resolution = ModResolution::default();
        let loc = std::collections::HashMap::new();
        let ctx = build_context(save, raw, &resolution, &loc, &ProductionCatalog::default());
        let country = &ctx.countries[0];
        assert_eq!(country.tag, "AAA");
        assert_eq!(country.capital.as_deref(), Some("One"));
        assert_eq!(country.rank, 1);
        // sold = 60 + (100-40) * 100/50 = 140 pieces; coal stockpiles (7)
        // push intermediate GDP below zero, which is clamped to 0.
        let grain_storage = &country.storage["grain"];
        assert_eq!(grain_storage.sold, 140.0);
        assert_eq!(grain_storage.gdp, 140.0);
        assert_eq!(grain_storage.exported, 80.0);
        assert_eq!(grain_storage.imported, 0.0);
        let coal_storage = &country.storage["coal"];
        assert_eq!(coal_storage.gdp, 0.0);
        assert_eq!(grain_storage.max_demand, 80.0);
        assert_eq!(grain_storage.sold_domestic, 60.0);
        assert_eq!(country.society.pop_types.get("farmers"), Some(&400));
        assert_eq!(country.society.pop_types.get("artisans"), Some(&80));
        assert_eq!(country.society.cultures.get("russian"), Some(&400));
        assert_eq!(country.society.cultures.get("mexican"), Some(&80));
        assert_eq!(country.society.religions.get("orthodox"), Some(&400));
        assert_eq!(country.society.religions.get("catholic"), Some(&80));
        assert!((country.society.literacy - 0.55).abs() < 1e-9);
        assert!((country.society.militancy - 280.0 / 120.0).abs() < 1e-9);
        assert!((country.society.consciousness - 320.0 / 120.0).abs() < 1e-9);
        assert_eq!(country.military.army_brigades, 3);
        assert_eq!(country.military.army_strength, 7500.0);
        assert_eq!(country.military.army_types.get("infantry"), Some(&2));
        assert_eq!(country.military.army_types.get("artillery"), Some(&1));
        assert_eq!(country.military.navy_ships, 4);
        assert_eq!(country.military.navy_strength, 2.5);
        assert_eq!(country.military.navy_types.get("frigate"), Some(&1));
        assert_eq!(country.military.navy_types.get("manowar"), Some(&3));
        assert_eq!(country.gdp, 420.0); // 140 pieces * 3 pounds
                                        // Without a production catalog the legacy market-based model is kept
                                        // and mirrored into the real/sector fields.
        assert!(!ctx.summary.gdp_advanced);
        assert_eq!(ctx.summary.total_gdp_real, 420.0);
        assert_eq!(ctx.summary.gdp_deflator, 100.0);
        assert_eq!(ctx.summary.gdp_sectors.rgo.nominal, 0.0);
        assert_eq!(country.gdp_real, 420.0);
        assert_eq!(country.gdp_deflator, 100.0);
        assert_eq!(grain_storage.value_added, 420.0);
        assert_eq!(grain_storage.value_added_real, 1400.0);
        assert_eq!(country.total_supply, 300.0);
        assert_eq!(country.sold, 420.0);
        assert_eq!(country.bought, 180.0);
        assert_eq!(country.exported, 240.0);
        assert_eq!(country.imported, 0.0);
        assert_eq!(country.gdp_part, 100.0);
        assert_eq!(ctx.summary.total_gdp, 420.0);
        assert_eq!(ctx.summary.total_population, 480);
        assert_eq!(ctx.products.len(), 2);
        let grain_out = ctx.products.iter().find(|p| p.name == "grain").unwrap();
        assert_eq!(grain_out.trend, "DOWN");
        assert_eq!(grain_out.overproduced, 80.0);
        assert_eq!(grain_out.inflation, 30.0);
        assert_eq!(grain_out.actual_supply, 140.0);
        assert_eq!(grain_out.max_demand, 1000.0);
        assert_eq!(grain_out.demand, 500.0);
        assert_eq!(grain_out.actual_sold_world, 100.0);
        assert_eq!(grain_out.worldmarket_pool, 50.0);
        assert_eq!(grain_out.min_price, 2.0);
        assert_eq!(grain_out.max_price, 50.0);
        assert_eq!(ctx.summary.world_avg_price, 3.0);
        assert_eq!(ctx.summary.world_avg_base_price, 10.0);
        assert_eq!(ctx.summary.world_product_supply, 1200.0);
        assert_eq!(ctx.summary.world_product_actual_supply, 420.0);
        assert!(ctx.spheres.is_empty());
        assert_eq!(country.sphere_leader, None);
        assert_eq!(country.puppet_of, None);
        assert_eq!(country.substate_of, None);
    }

    #[test]
    fn extracts_influence_spheres_puppets_and_substates() {
        let save = br#"
date="1880.1.1"
start_date="1836.1.1"
player="AAA"
worldmarket = { price_pool = { grain = 3.0 } }
1 = { owner="AAA" farmers = { size = 10 } }
2 = { owner="BBB" farmers = { size = 20 } }
3 = { owner="CCC" farmers = { size = 5 } }
4 = { owner="DDD" farmers = { size = 7 } }
AAA = {
    government="monarchy"
    last_greatness_date="1880.1.1"
    prestige=50.0
    saved_country_supply = { grain = 10 }
    actual_sold_domestic = { grain = 10 }
    BBB = { level=5 influence_value=10.000 value=80 }
    CCC = { influence_value=50.000 level=4 value=40 }
    DDD = { level=5 value=70 }
    ZZZ = { level=5 influence_value=10.000 value=10 }
    army = {
        regiment = { count = 2 strength = 1.0 type = infantry }
    }
    navy = {
        ship = { count = 3 strength = 50.0 type = frigate }
    }
    state = { }
}
BBB = {
    government="republic"
    saved_country_supply = { grain = 20 }
    actual_sold_domestic = { grain = 20 }
    AAA = { influence_value=25.000 }
    ZZZ = { level=5 }
    army = {
        regiment = { count = 1 strength = 2.0 type = infantry }
    }
    state = { }
}
CCC = {
    saved_country_supply = { grain = 5 }
    actual_sold_domestic = { grain = 5 }
    army = {
        regiment = { count = 1 strength = 1.0 type = infantry }
    }
    state = { }
}
DDD = {
    saved_country_supply = { grain = 7 }
    actual_sold_domestic = { grain = 7 }
    army = {
        regiment = { count = 4 strength = 0.5 type = infantry }
    }
    navy = {
        ship = { strength = 100.0 type = manowar }
    }
    state = { }
}
diplomacy = {
    vassal = {
        first="AAA"
        second="CCC"
        start_date="1850.1.1"
    }
    substate = {
        first="AAA"
        second="DDD"
        start_date="1850.1.1"
    }
    alliance = {
        first="AAA"
        second="BBB"
    }
}
"#;
        let mut catalog = BTreeMap::new();
        catalog.insert("grain".to_string(), tiny_goods());
        let raw = parse_economy_save(save, &catalog);
        assert_eq!(
            raw.spheres
                .get("AAA")
                .unwrap()
                .iter()
                .cloned()
                .collect::<Vec<_>>(),
            vec!["BBB", "DDD", "ZZZ"]
        );
        assert_eq!(
            raw.spheres
                .get("BBB")
                .unwrap()
                .iter()
                .cloned()
                .collect::<Vec<_>>(),
            vec!["ZZZ"]
        );
        assert_eq!(raw.puppets.get("CCC").map(String::as_str), Some("AAA"));
        assert_eq!(raw.substates.get("DDD").map(String::as_str), Some("AAA"));
        assert_eq!(raw.puppets.len(), 1);
        assert_eq!(raw.substates.len(), 1);

        let resolution = ModResolution::default();
        let loc = std::collections::HashMap::new();
        let ctx = build_context(save, raw, &resolution, &loc, &ProductionCatalog::default());

        // Only great powers contribute spheres; empty spheres are kept too.
        assert_eq!(ctx.spheres.len(), 1);
        let sphere = &ctx.spheres[0];
        assert_eq!(sphere.leader, "AAA");
        assert_eq!(sphere.members, vec!["BBB", "DDD"]);
        assert_eq!(sphere.gdp, 111.0);
        assert!((sphere.gdp_part - 111.0 / 126.0 * 100.0).abs() < 1e-9);
        assert!((sphere.population_part - 148.0 / 168.0 * 100.0).abs() < 1e-9);
        assert_eq!(sphere.population, 148);
        assert_eq!(sphere.army_brigades, 7);
        assert_eq!(sphere.army_strength, 6000.0);
        assert_eq!(sphere.navy_ships, 4);
        assert_eq!(sphere.navy_strength, 2.5);
        assert_eq!(sphere.production.len(), 1);
        assert_eq!(sphere.production[0].name, "grain");
        assert_eq!(sphere.production[0].output, 37.0);
        assert_eq!(sphere.production[0].gdp, 111.0);
        assert!((sphere.production[0].gdp_part - 100.0).abs() < 1e-9);

        let country = |tag: &str| ctx.countries.iter().find(|c| c.tag == tag).unwrap();
        assert_eq!(country("AAA").sphere_leader, None);
        assert_eq!(country("AAA").puppet_of, None);
        assert_eq!(country("BBB").sphere_leader.as_deref(), Some("AAA"));
        assert_eq!(country("BBB").puppet_of, None);
        assert_eq!(country("DDD").sphere_leader.as_deref(), Some("AAA"));
        assert_eq!(country("DDD").substate_of.as_deref(), Some("AAA"));
        assert_eq!(country("CCC").sphere_leader, None);
        assert_eq!(country("CCC").puppet_of.as_deref(), Some("AAA"));
    }

    #[test]
    fn keeps_eight_great_power_spheres_with_level_five_members() {
        let great_powers = [
            ("G01", "1892.1.1"),
            ("G02", "1892.1.1"),
            ("G03", "1892.1.1"),
            ("G04", "1892.1.1"),
            ("G05", "1892.1.1"),
            ("G06", "1892.1.1"),
            ("G07", "1892.1.1"),
            ("G08", "1891.12.28"),
            ("G09", "1891.3.1"),
            ("G10", "1880.1.1"),
        ];
        let mut save = String::from(
            "date=\"1892.1.1\"\nplayer=\"G01\"\nworldmarket = { price_pool = { grain = 3.0 } }\n",
        );
        for (idx, (tag, date)) in great_powers.iter().enumerate() {
            let relations = if *tag == "G01" {
                "M01 = { level=5 influence_value=1.0 value=0 }\nG09 = { level=4 influence_value=100.0 value=0 }\n"
            } else {
                ""
            };
            save.push_str(&format!(
                "{tag} = {{\n  last_greatness_date=\"{date}\"\n  prestige=1.0\n  {relations}  saved_country_supply = {{ grain = 1 }}\n  actual_sold_domestic = {{ grain = 1 }}\n  state = {{ }}\n}}\n"
            ));
            save.push_str(&format!(
                "{} = {{ owner=\"{tag}\" farmers = {{ size = 1 }} }}\n",
                100 + idx
            ));
        }
        save.push_str(
            "M01 = {\n  saved_country_supply = { grain = 2 }\n  actual_sold_domestic = { grain = 2 }\n  state = { }\n}\n",
        );
        save.push_str("200 = { owner=\"M01\" farmers = { size = 2 } }\n");

        let mut catalog = BTreeMap::new();
        catalog.insert("grain".to_string(), tiny_goods());
        let raw = parse_economy_save(save.as_bytes(), &catalog);
        let resolution = ModResolution::default();
        let loc = std::collections::HashMap::new();
        let ctx = build_context(
            save.as_bytes(),
            raw,
            &resolution,
            &loc,
            &ProductionCatalog::default(),
        );

        assert_eq!(ctx.spheres.len(), 8);
        let leaders: BTreeSet<&str> = ctx
            .spheres
            .iter()
            .map(|sphere| sphere.leader.as_str())
            .collect();
        assert!(leaders.contains("G08"));
        assert!(!leaders.contains("G09"));
        assert!(!leaders.contains("G10"));
        let g01 = ctx.spheres.iter().find(|s| s.leader == "G01").unwrap();
        assert_eq!(g01.members, vec!["M01"]);
        assert!(g01.production.iter().any(|p| p.name == "grain"));
        // Empty spheres are retained so there are always eight spheres.
        assert!(ctx
            .spheres
            .iter()
            .any(|s| s.leader == "G02" && s.members.is_empty()));
        let country = |tag: &str| ctx.countries.iter().find(|c| c.tag == tag).unwrap();
        assert_eq!(country("M01").sphere_leader.as_deref(), Some("G01"));
        assert_eq!(country("G09").sphere_leader, None);
    }

    fn price_good(base_price: f64, money: bool) -> GoodsDef {
        GoodsDef {
            base_price,
            color: [100, 120, 140],
            category: "raw_material_goods".to_string(),
            money,
        }
    }

    #[test]
    fn goods_txt_parses_money_flag() {
        let tmp = std::env::temp_dir().join(format!("vic2_goods_money_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("common")).unwrap();
        fs::write(
            tmp.join("common").join("goods.txt"),
            r#"
            raw_material_goods = {
                precious_metal = { cost = 8.0 money = yes color = { 200 180 0 } }
                grain = { cost = 2.0 }
            }
            industrial_goods = {
                bank_notes = { cost = 1.0 money = true }
            }
            "#,
        )
        .unwrap();
        let catalog = load_goods_catalog(&[], Some(&tmp));
        assert!(catalog.get("precious_metal").unwrap().money);
        assert!(!catalog.get("grain").unwrap().money);
        assert!(catalog.get("bank_notes").unwrap().money);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn production_catalog_resolves_templates_and_mods() {
        let tmp = std::env::temp_dir().join(format!("vic2_prod_catalog_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let game = tmp.join("game");
        let mod_a = tmp.join("ModA");
        let mod_b = tmp.join("ModB");
        for dir in [
            game.join("common"),
            mod_a.join("common"),
            mod_b.join("common"),
        ] {
            fs::create_dir_all(dir).unwrap();
        }
        fs::write(
            game.join("common").join("production_types.txt"),
            r#"
            factory_template = {
                type = "factory"
                input_goods = { coal = 2 }
                value = 2
            }
            steel_mill = {
                template = "factory_template"
                output_goods = "steel"
            }
            artisan_bread = {
                type = "artisan"
                output_goods = "bread"
                value = 2.0
                workforce = 5
                input_goods = { grain = 3 }
            }
            rgo_grain = {
                type = "rgo"
                output_goods = "grain"
                value = 1
            }
            broken = { type = "factory" }
            "#,
        )
        .unwrap();
        fs::write(
            mod_a.join("common").join("production_types.txt"),
            r#"
            steel_mill = {
                template = "factory_template"
                output_goods = "steel"
                value = 4
                input_goods = { coal = 1 }
            }
            artisan_bread = {
                type = "artisan"
                output_goods = "bread"
                value = 3
                input_goods = { grain = 2 }
            }
            "#,
        )
        .unwrap();
        fs::write(
            mod_b.join("common").join("production_types.txt"),
            r#"
            steel_mill = {
                template = "factory_template"
                output_goods = "steel"
                value = 9
            }
            "#,
        )
        .unwrap();

        let catalog = load_production_catalog(&[mod_a, mod_b], Some(&game));
        assert!(!catalog.is_empty());
        assert_eq!(
            catalog.rgo_by_good.get("grain").map(String::as_str),
            Some("rgo_grain")
        );
        let steel = catalog.recipe("steel_mill").unwrap();
        assert_eq!(steel.kind, "factory");
        assert_eq!(steel.output_goods, "steel");
        // ModA has priority over ModB and supplies its own inputs.
        assert_eq!(steel.value, 4.0);
        assert_eq!(steel.inputs.get("coal"), Some(&1.0));

        // ModA overrides the artisan recipe completely (base value 2 -> 3).
        let bread = catalog.recipe("artisan_bread").unwrap();
        assert_eq!(bread.kind, "artisan");
        assert_eq!(bread.value, 3.0);
        assert_eq!(bread.inputs.get("grain"), Some(&2.0));
        // A mod definition replaces the base entry instead of merging it.
        assert_eq!(bread.workforce, 0.0);

        // Entries without type/output are skipped.
        assert!(catalog.recipe("broken").is_none());
        assert!(catalog.recipe("factory_template").is_none());
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn advanced_gdp_uses_recipes_inputs_sectors_and_money_goods() {
        let tmp = std::env::temp_dir().join(format!("vic2_adv_gdp_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let game = tmp.join("game");
        fs::create_dir_all(game.join("common")).unwrap();
        fs::write(
            game.join("common").join("production_types.txt"),
            r#"
            rgo_grain = { type = "rgo" output_goods = "grain" value = 1 }
            rgo_tools = { type = "rgo" output_goods = "tools" value = 1 }
            rgo_precious = {
                type = "rgo"
                output_goods = "precious_metal"
                value = 1
            }
            artisan_bread = {
                type = "artisan"
                output_goods = "bread"
                value = 2
                input_goods = { grain = 3 }
            }
            steel_mill = {
                type = "factory"
                output_goods = "steel"
                value = 2
                input_goods = { coal = 2 }
            }
            tools_factory = {
                type = "factory"
                output_goods = "tools"
                value = 1
                input_goods = { coal = 4 }
            }
            "#,
        )
        .unwrap();
        let production = load_production_catalog(&[], Some(&game));

        let save = br#"
date="1841.1.1"
start_date="1836.1.1"
player="AAA"
worldmarket = {
    price_pool = { grain = 4 coal = 10 steel = 20 bread = 15 tools = 5 precious_metal = 8 }
}
1 = {
    owner="AAA"
    farmers = { size = 10 }
    artisans = {
        size = 20
        production_type="artisan_bread"
        current_producing=2.0
    }
    rgo = {
        last_income = 5000.0
        goods_type="grain"
    }
}
2 = {
    owner="AAA"
    rgo = {
        last_income = 16000.0
        goods_type="precious_metal"
    }
}
3 = {
    owner="AAA"
    rgo = {
        last_income = 5000.0
        goods_type="tools"
    }
}
AAA = {
    capital=1
    saved_country_supply = {
        grain = 100
        tools = 0.5
        precious_metal = 1
        bread = 0
        steel = 0
    }
    actual_sold_domestic = {
        grain = 100
        tools = 0.5
        precious_metal = 1
        bread = 0
        steel = 0
    }
    state = {
        state_buildings = {
            building="steel_mill"
            produces = 10
            last_income = 50000.0
            last_spending = 10000.0
            employment = { employees = { { count = 5 } } }
        }
        state_buildings = {
            building="tools_factory"
            produces = 1
            last_income = 1000.0
            last_spending = 9000.0
            employment = { employees = { { count = 5 } } }
        }
    }
}
"#;
        let mut goods = BTreeMap::new();
        goods.insert("grain".to_string(), price_good(2.0, false));
        goods.insert("coal".to_string(), price_good(5.0, false));
        goods.insert("steel".to_string(), price_good(10.0, false));
        goods.insert("bread".to_string(), price_good(12.0, false));
        goods.insert("tools".to_string(), price_good(10.0, false));
        goods.insert("precious_metal".to_string(), price_good(10.0, true));

        let raw = parse_economy_save(save, &goods);
        let resolution = ModResolution::default();
        let loc = std::collections::HashMap::new();
        let ctx = build_context(save, raw, &resolution, &loc, &production);
        assert!(ctx.summary.gdp_advanced);

        let country = &ctx.countries[0];
        let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
        // Artisan: 2 * value(2) = 4 bread (£60), consumes 6 grain (£24) ->
        // nominal 36. Real: 4*12 - 6*2 = 36.
        // Factory steel: 10 steel (£200), consumes 10 coal (£100) -> 100/50.
        // Factory tools: 1 tool (£5), consumes 4 coal (£40) -> -35/-10
        // (negative value added is kept, never clamped).
        // RGO grain: residual supply 100 -> 400 nominal / 200 real.
        // RGO precious_metal (money): income 16/day, price 8, base 10 ->
        // nominal 16 / real 20; also counted as gold income.
        // RGO tools: factory already outputs 1 > saved supply 0.5, so the
        // residual is negative and it falls back to income/price = 1 unit
        // -> 5 nominal / 10 real. World product VA ends at -30 / 0.
        assert!(close(country.gdp, 522.0));
        assert!(close(country.gdp_real, 306.0));
        assert!(close(country.gdp_deflator, 522.0 / 306.0 * 100.0));
        assert!(close(country.gdp_sectors.rgo.nominal, 421.0));
        assert!(close(country.gdp_sectors.rgo.real, 230.0));
        assert!(close(country.gdp_sectors.factory.nominal, 65.0));
        assert!(close(country.gdp_sectors.factory.real, 40.0));
        assert!(close(country.gdp_sectors.artisan.nominal, 36.0));
        assert!(close(country.gdp_sectors.artisan.real, 36.0));
        assert_eq!(country.gold_income, 16);

        let va = |good: &str| {
            let s = &country.storage[good];
            (s.value_added, s.value_added_real)
        };
        assert_eq!(va("grain"), (400.0, 200.0));
        assert_eq!(va("bread"), (36.0, 36.0));
        assert_eq!(va("steel"), (100.0, 50.0));
        assert_eq!(va("tools"), (-30.0, 0.0));
        assert_eq!(va("precious_metal"), (16.0, 20.0));

        let product = |name: &str| ctx.products.iter().find(|p| p.name == name).unwrap();
        assert_eq!(product("tools").value_added, -30.0);
        assert_eq!(product("tools").value_added_real, 0.0);
        assert_eq!(product("grain").value_added, 400.0);
        assert_eq!(product("precious_metal").value_added, 16.0);
        assert_eq!(product("precious_metal").value_added_real, 20.0);

        assert!(close(ctx.summary.total_gdp, 522.0));
        assert!(close(ctx.summary.total_gdp_real, 306.0));
        assert!(close(ctx.summary.gdp_deflator, 522.0 / 306.0 * 100.0));
        assert!(close(ctx.summary.gdp_sectors.rgo.nominal, 421.0));
        assert!(close(ctx.summary.gdp_sectors.factory.nominal, 65.0));
        assert!(close(ctx.summary.gdp_sectors.artisan.nominal, 36.0));
        let _ = fs::remove_dir_all(&tmp);
    }
}
