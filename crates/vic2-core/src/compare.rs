//! Free-form comparison between two countries or two dates.
//!
//! The comparator reuses the stored history snapshots, resolves lineages per
//! snapshot and builds a pair of [`CompareSide`] profiles (world or country)
//! plus metric deltas, world-market product changes and population breakdowns.
//! The same model drives the JSON/CSV exports so the UI and the exported files
//! always describe the same comparison.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::economy::{GdpSectors, MilitaryStats, SocietyStats};
use crate::evolution::pop_type_label;
use crate::export::csv_row;
use crate::history::{
    compare_snapshots_with_lineages, effective_deflator, effective_real, game_days_between,
    Snapshot, SnapshotComparison, SnapshotProduct,
};
use crate::lineage::{resolve_snapshot, LineageData};

pub const WORLD_TAG: &str = "WORLD";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompareCountryOption {
    pub tag: String,
    pub name: String,
    /// Raw tag stored in the snapshot when a lineage resolves it to `tag`.
    #[serde(default)]
    pub raw_tag: Option<String>,
    #[serde(default)]
    pub lineage: Option<String>,
    pub rank: usize,
    pub gdp: f64,
    pub population: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompareSide {
    pub snapshot_id: String,
    pub game_date: String,
    pub saved_at_ms: u64,
    pub player: String,
    pub player_name: String,
    #[serde(default)]
    pub mods: Vec<String>,
    /// `"country"` or `"world"`.
    pub scope: String,
    /// Effective tag, or `WORLD` for the world scope.
    pub tag: String,
    #[serde(default)]
    pub raw_tag: Option<String>,
    pub name: String,
    #[serde(default)]
    pub lineage: Option<String>,
    pub present: bool,
    #[serde(default)]
    pub has_evolution: bool,
    #[serde(default)]
    pub rank: Option<usize>,
    #[serde(default)]
    pub countries: usize,
    pub gdp: f64,
    pub gdp_per_capita: f64,
    pub gdp_share: f64,
    #[serde(default)]
    pub gdp_real: f64,
    #[serde(default)]
    pub gdp_real_per_capita: f64,
    #[serde(default)]
    pub gdp_deflator: f64,
    #[serde(default)]
    pub gdp_sectors: GdpSectors,
    pub population: i64,
    pub gold_income: i64,
    pub exports: f64,
    pub imports: f64,
    pub literacy: f64,
    pub militancy: f64,
    pub consciousness: f64,
    pub army_brigades: i64,
    pub army_strength: f64,
    pub navy_ships: i64,
    pub navy_strength: f64,
    #[serde(default)]
    pub society: SocietyStats,
    #[serde(default)]
    pub military: MilitaryStats,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompareMetric {
    pub key: String,
    /// `"economy"`, `"society"` or `"military"`.
    pub group: String,
    /// `"money"`, `"perCapita"`, `"percent"`, `"rate"` or `"number"`.
    pub kind: String,
    /// `"higher"`, `"lower"` or `"neutral"`.
    pub direction: String,
    pub a: f64,
    pub b: f64,
    pub delta: f64,
    /// Relative change from A to B in percent; `None` when A is 0 or missing.
    pub pct: Option<f64>,
    /// `"a"`, `"b"`, `"equal"` or `"none"`.
    pub better: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompareProductRow {
    pub name: String,
    pub display_name: String,
    pub category: String,
    pub present_a: bool,
    pub present_b: bool,
    pub price_a: f64,
    pub price_b: f64,
    pub price_delta: f64,
    pub price_pct: Option<f64>,
    pub inflation_a: f64,
    pub inflation_b: f64,
    pub supply_a: f64,
    pub supply_b: f64,
    pub supply_delta: f64,
    pub demand_a: f64,
    pub demand_b: f64,
    pub demand_delta: f64,
    pub consumption_a: f64,
    pub consumption_b: f64,
    pub consumption_delta: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompareBreakdownRow {
    /// `"popTypes"`, `"cultures"` or `"religions"`.
    pub category: String,
    pub key: String,
    pub name: String,
    pub a: i64,
    pub b: i64,
    pub delta: i64,
    /// Share of the category total on side A, in percent.
    pub a_share: f64,
    /// Share of the category total on side B, in percent.
    pub b_share: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FreeComparison {
    pub a: CompareSide,
    pub b: CompareSide,
    /// `"countries"`, `"dates"` or `"custom"`.
    pub mode: String,
    pub same_snapshot: bool,
    pub same_country: bool,
    pub days_elapsed: Option<i64>,
    pub has_economy: bool,
    #[serde(default)]
    pub applied_lineages: Vec<String>,
    #[serde(default)]
    pub metrics: Vec<CompareMetric>,
    #[serde(default)]
    pub products: Vec<CompareProductRow>,
    #[serde(default)]
    pub breakdowns: Vec<CompareBreakdownRow>,
    #[serde(default)]
    pub culture_names: BTreeMap<String, String>,
    #[serde(default)]
    pub religion_names: BTreeMap<String, String>,
    #[serde(default)]
    pub pop_type_names: BTreeMap<String, String>,
    /// Full snapshot comparison when the two sides use different snapshots.
    #[serde(default)]
    pub snapshot_diff: Option<SnapshotComparison>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FreeCompareExportKind {
    Json,
    MetricsCsv,
    ProductsCsv,
    SocietyCsv,
}

impl FreeCompareExportKind {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "compare-json" => Some(Self::Json),
            "compare-metrics-csv" => Some(Self::MetricsCsv),
            "compare-products-csv" => Some(Self::ProductsCsv),
            "compare-society-csv" => Some(Self::SocietyCsv),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Json => "compare-json",
            Self::MetricsCsv => "compare-metrics-csv",
            Self::ProductsCsv => "compare-products-csv",
            Self::SocietyCsv => "compare-society-csv",
        }
    }

    pub fn is_csv(self) -> bool {
        !matches!(self, Self::Json)
    }

    pub fn extension(self) -> &'static str {
        if self.is_csv() {
            "csv"
        } else {
            "json"
        }
    }
}

fn finite(n: f64) -> f64 {
    if n.is_finite() {
        n
    } else {
        0.0
    }
}

fn normalize_tag(tag: Option<&str>) -> Option<String> {
    tag.map(|t| t.trim().to_ascii_uppercase())
        .filter(|t| !t.is_empty() && t != WORLD_TAG)
}

fn pct_change(from: f64, to: f64, both_present: bool) -> Option<f64> {
    if !both_present || !from.is_finite() || !to.is_finite() || from == 0.0 {
        return None;
    }
    Some((to - from) / from.abs() * 100.0)
}

fn lineage_affects(snapshot: &Snapshot, lineages: &LineageData) -> bool {
    lineages
        .lineages
        .iter()
        .any(|l| !l.predecessors.is_empty() && l.predecessors.contains_key(&snapshot.id))
}

fn applied_lineages(snapshots: &[&Snapshot], lineages: &LineageData) -> Vec<String> {
    let mut out: BTreeSet<String> = BTreeSet::new();
    for lineage in &lineages.lineages {
        if lineage.predecessors.is_empty() {
            continue;
        }
        if snapshots
            .iter()
            .any(|snapshot| lineage.predecessors.contains_key(&snapshot.id))
        {
            out.insert(lineage.anchor_tag.to_ascii_uppercase());
        }
    }
    out.into_iter().collect()
}

#[derive(Debug, Default)]
struct SideData {
    side: CompareSide,
    pop_types: BTreeMap<String, i64>,
    cultures: BTreeMap<String, i64>,
    religions: BTreeMap<String, i64>,
}

/// Lists the countries available in one snapshot after applying lineages,
/// sorted by GDP rank and then by name.
pub fn compare_country_options(
    snapshot: &Snapshot,
    lineages: &LineageData,
) -> Vec<CompareCountryOption> {
    let mut by_tag: BTreeMap<String, CompareCountryOption> = BTreeMap::new();
    for resolved in resolve_snapshot(snapshot, Some(lineages)) {
        let tag = resolved.tag.trim().to_ascii_uppercase();
        if tag.is_empty() {
            continue;
        }
        let trimmed = resolved.name.trim();
        let option = CompareCountryOption {
            tag: tag.clone(),
            name: if trimmed.is_empty() {
                tag.clone()
            } else {
                trimmed.to_string()
            },
            raw_tag: (resolved.original_tag != tag).then_some(resolved.original_tag.clone()),
            lineage: resolved.lineage.clone(),
            rank: resolved.country.rank,
            gdp: finite(resolved.country.gdp),
            population: resolved.country.population,
        };
        let replace = match by_tag.get(&tag) {
            None => true,
            Some(existing) => {
                option.gdp > existing.gdp
                    || (option.gdp == existing.gdp && option.rank < existing.rank)
            }
        };
        if replace {
            by_tag.insert(tag, option);
        }
    }
    let mut out: Vec<CompareCountryOption> = by_tag.into_values().collect();
    out.sort_by(|a, b| {
        a.rank
            .cmp(&b.rank)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.tag.cmp(&b.tag))
    });
    out
}

fn world_side(snapshot: &Snapshot, lineages: &LineageData) -> SideData {
    let resolved = resolve_snapshot(snapshot, Some(lineages));
    let mut side = CompareSide {
        snapshot_id: snapshot.id.clone(),
        game_date: snapshot.game_date.clone(),
        saved_at_ms: snapshot.saved_at_ms,
        player: snapshot.player.clone(),
        player_name: snapshot.player_name.clone(),
        mods: snapshot.mods.clone(),
        scope: "world".to_string(),
        tag: WORLD_TAG.to_string(),
        name: "Mundo".to_string(),
        has_evolution: snapshot.has_evolution,
        countries: resolved.len(),
        ..Default::default()
    };
    let Some(eco) = snapshot.economy.as_ref() else {
        return SideData {
            side,
            ..Default::default()
        };
    };
    side.present = true;
    let (gdp, gdp_real, sectors, population, exports, imports, gold, raw_deflator) =
        if lineage_affects(snapshot, lineages) {
            let mut gdp = 0.0f64;
            let mut gdp_real = 0.0f64;
            let mut sectors = GdpSectors::default();
            let mut population = 0i64;
            let mut exports = 0.0f64;
            let mut imports = 0.0f64;
            let mut gold = 0i64;
            for resolved in &resolved {
                let country = &resolved.country;
                let nominal = finite(country.gdp);
                gdp += nominal;
                gdp_real += effective_real(country.gdp_real, nominal);
                sectors.add_assign(&country.gdp_sectors);
                population += country.population;
                exports += finite(country.exported);
                imports += finite(country.imported);
                gold += country.gold_income;
            }
            (
                gdp, gdp_real, sectors, population, exports, imports, gold, 0.0,
            )
        } else {
            let summary = &eco.summary;
            (
                finite(summary.total_gdp),
                effective_real(summary.total_gdp_real, finite(summary.total_gdp)),
                summary.gdp_sectors,
                summary.total_population,
                finite(summary.total_export),
                finite(summary.total_import),
                summary.gold_income,
                finite(summary.gdp_deflator),
            )
        };
    side.gdp = finite(gdp);
    side.gdp_real = finite(gdp_real);
    side.gdp_sectors = sectors;
    side.population = population;
    side.exports = finite(exports);
    side.imports = finite(imports);
    side.gold_income = gold;
    side.gdp_per_capita = if population > 0 {
        side.gdp / population as f64 * 100000.0
    } else {
        0.0
    };
    side.gdp_real_per_capita = if population > 0 {
        side.gdp_real / population as f64 * 100000.0
    } else {
        0.0
    };
    side.gdp_deflator = effective_deflator(raw_deflator, side.gdp, side.gdp_real);
    side.gdp_share = 100.0;

    let mut pop_types: BTreeMap<String, i64> = BTreeMap::new();
    let mut cultures: BTreeMap<String, i64> = BTreeMap::new();
    let mut religions: BTreeMap<String, i64> = BTreeMap::new();
    let mut army_types: BTreeMap<String, i64> = BTreeMap::new();
    let mut navy_types: BTreeMap<String, i64> = BTreeMap::new();
    let mut weight = 0.0f64;
    let mut lit_sum = 0.0f64;
    let mut mil_sum = 0.0f64;
    let mut con_sum = 0.0f64;
    for resolved in &resolved {
        let country = &resolved.country;
        let w = country.population.max(0) as f64;
        if w > 0.0 {
            weight += w;
            lit_sum += finite(country.society.literacy) * w;
            mil_sum += finite(country.society.militancy) * w;
            con_sum += finite(country.society.consciousness) * w;
        }
        for (key, value) in &country.society.pop_types {
            *pop_types.entry(key.clone()).or_insert(0) += *value;
        }
        for (key, value) in &country.society.cultures {
            *cultures.entry(key.clone()).or_insert(0) += *value;
        }
        for (key, value) in &country.society.religions {
            *religions.entry(key.clone()).or_insert(0) += *value;
        }
        for (key, value) in &country.military.army_types {
            *army_types.entry(key.clone()).or_insert(0) += *value;
        }
        for (key, value) in &country.military.navy_types {
            *navy_types.entry(key.clone()).or_insert(0) += *value;
        }
        side.army_brigades += country.military.army_brigades;
        side.army_strength += finite(country.military.army_strength);
        side.navy_ships += country.military.navy_ships;
        side.navy_strength += finite(country.military.navy_strength);
    }
    if weight > 0.0 {
        side.literacy = lit_sum / weight;
        side.militancy = mil_sum / weight;
        side.consciousness = con_sum / weight;
    }
    side.society = SocietyStats {
        literacy: side.literacy,
        militancy: side.militancy,
        consciousness: side.consciousness,
        pop_types: pop_types.clone(),
        cultures: cultures.clone(),
        religions: religions.clone(),
    };
    side.military = MilitaryStats {
        army_brigades: side.army_brigades,
        army_strength: side.army_strength,
        army_types,
        navy_ships: side.navy_ships,
        navy_strength: side.navy_strength,
        navy_types,
    };
    SideData {
        side,
        pop_types,
        cultures,
        religions,
    }
}

fn country_side(
    snapshot: &Snapshot,
    tag: &str,
    resolved: &[crate::lineage::ResolvedCountry],
) -> SideData {
    let upper = tag.trim().to_ascii_uppercase();
    let found = resolved
        .iter()
        .find(|entry| entry.tag.eq_ignore_ascii_case(&upper));
    let name = found
        .map(|entry| entry.name.trim().to_string())
        .filter(|name| !name.is_empty())
        .or_else(|| snapshot.country_names.get(&upper).cloned())
        .unwrap_or_else(|| upper.clone());
    let mut side = CompareSide {
        snapshot_id: snapshot.id.clone(),
        game_date: snapshot.game_date.clone(),
        saved_at_ms: snapshot.saved_at_ms,
        player: snapshot.player.clone(),
        player_name: snapshot.player_name.clone(),
        mods: snapshot.mods.clone(),
        scope: "country".to_string(),
        tag: found
            .map(|entry| entry.tag.clone())
            .unwrap_or_else(|| upper.clone()),
        name,
        has_evolution: snapshot.has_evolution,
        countries: resolved.len(),
        ..Default::default()
    };
    let Some(entry) = found else {
        return SideData {
            side,
            ..Default::default()
        };
    };
    let country = &entry.country;
    side.present = true;
    side.raw_tag = Some(entry.original_tag.clone());
    side.lineage = entry.lineage.clone();
    side.rank = Some(country.rank);
    side.gdp = finite(country.gdp);
    side.gdp_per_capita = finite(country.gdp_per_capita);
    side.gdp_share = finite(country.gdp_part);
    side.gdp_real = effective_real(country.gdp_real, side.gdp);
    side.gdp_real_per_capita = if country.gdp_real_per_capita != 0.0 || country.gdp == 0.0 {
        finite(country.gdp_real_per_capita)
    } else if country.population > 0 {
        side.gdp_real / country.population as f64 * 100000.0
    } else {
        0.0
    };
    side.gdp_deflator = effective_deflator(country.gdp_deflator, side.gdp, side.gdp_real);
    side.gdp_sectors = country.gdp_sectors;
    side.population = country.population;
    side.gold_income = country.gold_income;
    side.exports = finite(country.exported);
    side.imports = finite(country.imported);
    side.literacy = finite(country.society.literacy);
    side.militancy = finite(country.society.militancy);
    side.consciousness = finite(country.society.consciousness);
    side.army_brigades = country.military.army_brigades;
    side.army_strength = finite(country.military.army_strength);
    side.navy_ships = country.military.navy_ships;
    side.navy_strength = finite(country.military.navy_strength);
    side.society = country.society.clone();
    side.military = country.military.clone();
    SideData {
        side,
        pop_types: country.society.pop_types.clone(),
        cultures: country.society.cultures.clone(),
        religions: country.society.religions.clone(),
    }
}

fn side_data(snapshot: &Snapshot, tag: Option<&str>, lineages: &LineageData) -> SideData {
    match normalize_tag(tag) {
        Some(tag) => {
            let resolved = resolve_snapshot(snapshot, Some(lineages));
            country_side(snapshot, &tag, &resolved)
        }
        None => world_side(snapshot, lineages),
    }
}

fn build_metrics(a: &CompareSide, b: &CompareSide) -> Vec<CompareMetric> {
    let both = a.present && b.present;
    let rows: Vec<(&str, &str, &str, &str, f64, f64)> = vec![
        ("gdp", "economy", "money", "higher", a.gdp, b.gdp),
        (
            "gdpPerCapita",
            "economy",
            "perCapita",
            "higher",
            a.gdp_per_capita,
            b.gdp_per_capita,
        ),
        (
            "gdpShare",
            "economy",
            "percent",
            "higher",
            a.gdp_share,
            b.gdp_share,
        ),
        (
            "gdpReal", "economy", "money", "higher", a.gdp_real, b.gdp_real,
        ),
        (
            "gdpRealPerCapita",
            "economy",
            "perCapita",
            "higher",
            a.gdp_real_per_capita,
            b.gdp_real_per_capita,
        ),
        (
            "gdpDeflator",
            "economy",
            "rate",
            "neutral",
            a.gdp_deflator,
            b.gdp_deflator,
        ),
        (
            "gdpRgo",
            "economy",
            "money",
            "higher",
            a.gdp_sectors.rgo.nominal,
            b.gdp_sectors.rgo.nominal,
        ),
        (
            "gdpFactory",
            "economy",
            "money",
            "higher",
            a.gdp_sectors.factory.nominal,
            b.gdp_sectors.factory.nominal,
        ),
        (
            "gdpArtisan",
            "economy",
            "money",
            "higher",
            a.gdp_sectors.artisan.nominal,
            b.gdp_sectors.artisan.nominal,
        ),
        (
            "gdpRealRgo",
            "economy",
            "money",
            "higher",
            a.gdp_sectors.rgo.real,
            b.gdp_sectors.rgo.real,
        ),
        (
            "gdpRealFactory",
            "economy",
            "money",
            "higher",
            a.gdp_sectors.factory.real,
            b.gdp_sectors.factory.real,
        ),
        (
            "gdpRealArtisan",
            "economy",
            "money",
            "higher",
            a.gdp_sectors.artisan.real,
            b.gdp_sectors.artisan.real,
        ),
        (
            "population",
            "economy",
            "number",
            "higher",
            a.population as f64,
            b.population as f64,
        ),
        (
            "goldIncome",
            "economy",
            "money",
            "higher",
            a.gold_income as f64,
            b.gold_income as f64,
        ),
        (
            "exports", "economy", "money", "higher", a.exports, b.exports,
        ),
        (
            "imports", "economy", "money", "neutral", a.imports, b.imports,
        ),
        (
            "literacy", "society", "rate", "higher", a.literacy, b.literacy,
        ),
        (
            "militancy",
            "society",
            "rate",
            "lower",
            a.militancy,
            b.militancy,
        ),
        (
            "consciousness",
            "society",
            "rate",
            "neutral",
            a.consciousness,
            b.consciousness,
        ),
        (
            "armyBrigades",
            "military",
            "number",
            "higher",
            a.army_brigades as f64,
            b.army_brigades as f64,
        ),
        (
            "armyStrength",
            "military",
            "number",
            "higher",
            a.army_strength,
            b.army_strength,
        ),
        (
            "navyShips",
            "military",
            "number",
            "higher",
            a.navy_ships as f64,
            b.navy_ships as f64,
        ),
        (
            "navyStrength",
            "military",
            "number",
            "higher",
            a.navy_strength,
            b.navy_strength,
        ),
    ];
    rows.into_iter()
        .map(|(key, group, kind, direction, a_val, b_val)| {
            let a_val = finite(a_val);
            let b_val = finite(b_val);
            let delta = b_val - a_val;
            let pct = pct_change(a_val, b_val, both);
            let better = if !both {
                "none"
            } else if delta.abs() <= 1e-9 {
                "equal"
            } else {
                match direction {
                    "higher" => {
                        if delta > 0.0 {
                            "b"
                        } else {
                            "a"
                        }
                    }
                    "lower" => {
                        if delta < 0.0 {
                            "b"
                        } else {
                            "a"
                        }
                    }
                    _ => "none",
                }
            };
            CompareMetric {
                key: key.to_string(),
                group: group.to_string(),
                kind: kind.to_string(),
                direction: direction.to_string(),
                a: a_val,
                b: b_val,
                delta,
                pct,
                better: better.to_string(),
            }
        })
        .collect()
}

fn build_products(a: &Snapshot, b: &Snapshot) -> Vec<CompareProductRow> {
    let a_products: BTreeMap<String, &SnapshotProduct> = a
        .economy
        .as_ref()
        .map(|eco| eco.products.iter().map(|p| (p.name.clone(), p)).collect())
        .unwrap_or_default();
    let b_products: BTreeMap<String, &SnapshotProduct> = b
        .economy
        .as_ref()
        .map(|eco| eco.products.iter().map(|p| (p.name.clone(), p)).collect())
        .unwrap_or_default();
    let mut names: BTreeSet<String> = BTreeSet::new();
    names.extend(a_products.keys().cloned());
    names.extend(b_products.keys().cloned());
    let mut rows: Vec<CompareProductRow> = names
        .into_iter()
        .map(|name| {
            let pa = a_products.get(&name).copied();
            let pb = b_products.get(&name).copied();
            let price_a = finite(pa.map(|p| p.price).unwrap_or(0.0));
            let price_b = finite(pb.map(|p| p.price).unwrap_or(0.0));
            let supply_a = finite(pa.map(|p| p.supply).unwrap_or(0.0));
            let supply_b = finite(pb.map(|p| p.supply).unwrap_or(0.0));
            let demand_a = finite(pa.map(|p| p.demand).unwrap_or(0.0));
            let demand_b = finite(pb.map(|p| p.demand).unwrap_or(0.0));
            let consumption_a = finite(pa.map(|p| p.consumption).unwrap_or(0.0));
            let consumption_b = finite(pb.map(|p| p.consumption).unwrap_or(0.0));
            let display_name = pb
                .map(|p| p.display_name.clone())
                .filter(|value| !value.trim().is_empty())
                .or_else(|| {
                    pa.map(|p| p.display_name.clone())
                        .filter(|value| !value.trim().is_empty())
                })
                .unwrap_or_else(|| name.clone());
            let category = pb
                .map(|p| p.category.clone())
                .or_else(|| pa.map(|p| p.category.clone()))
                .unwrap_or_default();
            let present_a = pa.is_some();
            let present_b = pb.is_some();
            CompareProductRow {
                name,
                display_name,
                category,
                present_a,
                present_b,
                price_a,
                price_b,
                price_delta: price_b - price_a,
                price_pct: pct_change(price_a, price_b, present_a && present_b),
                inflation_a: finite(pa.map(|p| p.inflation).unwrap_or(0.0)),
                inflation_b: finite(pb.map(|p| p.inflation).unwrap_or(0.0)),
                supply_a,
                supply_b,
                supply_delta: supply_b - supply_a,
                demand_a,
                demand_b,
                demand_delta: demand_b - demand_a,
                consumption_a,
                consumption_b,
                consumption_delta: consumption_b - consumption_a,
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.price_delta
            .abs()
            .partial_cmp(&a.price_delta.abs())
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                b.price_pct
                    .unwrap_or(0.0)
                    .abs()
                    .partial_cmp(&a.price_pct.unwrap_or(0.0).abs())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| a.name.cmp(&b.name))
    });
    rows
}

fn breakdown_rows(
    category: &str,
    a_map: &BTreeMap<String, i64>,
    b_map: &BTreeMap<String, i64>,
    culture_names: &BTreeMap<String, String>,
    religion_names: &BTreeMap<String, String>,
) -> Vec<CompareBreakdownRow> {
    let mut keys: BTreeSet<String> = BTreeSet::new();
    keys.extend(a_map.keys().cloned());
    keys.extend(b_map.keys().cloned());
    let total_a: i64 = a_map.values().copied().sum();
    let total_b: i64 = b_map.values().copied().sum();
    let name_for = |key: &str| -> String {
        match category {
            "cultures" => culture_names
                .get(key)
                .filter(|name| !name.trim().is_empty())
                .cloned()
                .unwrap_or_else(|| key.to_string()),
            "religions" => religion_names
                .get(key)
                .filter(|name| !name.trim().is_empty())
                .cloned()
                .unwrap_or_else(|| key.to_string()),
            _ => pop_type_label(key),
        }
    };
    let mut rows: Vec<CompareBreakdownRow> = keys
        .into_iter()
        .map(|key| {
            let a = a_map.get(&key).copied().unwrap_or(0);
            let b = b_map.get(&key).copied().unwrap_or(0);
            let a_share = if total_a > 0 {
                a as f64 / total_a as f64 * 100.0
            } else {
                0.0
            };
            let b_share = if total_b > 0 {
                b as f64 / total_b as f64 * 100.0
            } else {
                0.0
            };
            CompareBreakdownRow {
                category: category.to_string(),
                name: name_for(&key),
                key,
                a,
                b,
                delta: b - a,
                a_share,
                b_share,
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.a_share
            .max(b.b_share)
            .partial_cmp(&a.a_share.max(a.b_share))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.a.max(b.b).cmp(&a.a.max(a.b)))
            .then_with(|| a.key.cmp(&b.key))
    });
    rows
}

type BreakdownBuild = (
    Vec<CompareBreakdownRow>,
    BTreeMap<String, String>,
    BTreeMap<String, String>,
    BTreeMap<String, String>,
);

fn build_breakdowns(
    a: &SideData,
    b: &SideData,
    snapshot_a: &Snapshot,
    snapshot_b: &Snapshot,
) -> BreakdownBuild {
    let mut culture_names = snapshot_a.culture_names.clone();
    for (key, value) in &snapshot_b.culture_names {
        if !value.trim().is_empty() || !culture_names.contains_key(key) {
            culture_names.insert(key.clone(), value.clone());
        }
    }
    let mut religion_names = snapshot_a.religion_names.clone();
    for (key, value) in &snapshot_b.religion_names {
        if !value.trim().is_empty() || !religion_names.contains_key(key) {
            religion_names.insert(key.clone(), value.clone());
        }
    }
    let mut pop_type_names: BTreeMap<String, String> = BTreeMap::new();
    for key in a.pop_types.keys().chain(b.pop_types.keys()) {
        pop_type_names
            .entry(key.clone())
            .or_insert_with(|| pop_type_label(key));
    }
    let mut rows = Vec::new();
    if snapshot_a.economy.is_none() || snapshot_b.economy.is_none() {
        return (rows, culture_names, religion_names, pop_type_names);
    }
    rows.extend(breakdown_rows(
        "popTypes",
        &a.pop_types,
        &b.pop_types,
        &culture_names,
        &religion_names,
    ));
    rows.extend(breakdown_rows(
        "cultures",
        &a.cultures,
        &b.cultures,
        &culture_names,
        &religion_names,
    ));
    rows.extend(breakdown_rows(
        "religions",
        &a.religions,
        &b.religions,
        &culture_names,
        &religion_names,
    ));
    (rows, culture_names, religion_names, pop_type_names)
}

/// Compares two scopes. Each side can be a country (`Some("TAG")`) or the
/// whole world (`None`/`Some("WORLD")`), and each side can live in a different
/// snapshot. Lineages are resolved before looking up each country.
pub fn compare_free_sides(
    snapshot_a: &Snapshot,
    tag_a: Option<&str>,
    snapshot_b: &Snapshot,
    tag_b: Option<&str>,
    lineages: &LineageData,
) -> FreeComparison {
    let a = side_data(snapshot_a, tag_a, lineages);
    let b = side_data(snapshot_b, tag_b, lineages);
    let same_snapshot = snapshot_a.id == snapshot_b.id;
    let same_country = a.side.scope == b.side.scope && a.side.tag.eq_ignore_ascii_case(&b.side.tag);
    let mode = if !same_snapshot {
        "dates"
    } else if a.side.scope == "country"
        && b.side.scope == "country"
        && !a.side.tag.eq_ignore_ascii_case(&b.side.tag)
    {
        "countries"
    } else {
        "custom"
    };
    let metrics = build_metrics(&a.side, &b.side);
    let products = build_products(snapshot_a, snapshot_b);
    let (breakdowns, culture_names, religion_names, pop_type_names) =
        build_breakdowns(&a, &b, snapshot_a, snapshot_b);
    let applied = applied_lineages(&[snapshot_a, snapshot_b], lineages);
    let snapshot_diff = if same_snapshot {
        None
    } else {
        Some(compare_snapshots_with_lineages(
            snapshot_a, snapshot_b, lineages,
        ))
    };
    FreeComparison {
        a: a.side,
        b: b.side,
        mode: mode.to_string(),
        same_snapshot,
        same_country,
        days_elapsed: if same_snapshot {
            None
        } else {
            game_days_between(&snapshot_a.game_date, &snapshot_b.game_date)
        },
        has_economy: snapshot_a.economy.is_some() && snapshot_b.economy.is_some(),
        applied_lineages: applied,
        metrics,
        products,
        breakdowns,
        culture_names,
        religion_names,
        pop_type_names,
        snapshot_diff,
    }
}

fn bool_label(value: bool, english: bool) -> &'static str {
    match (value, english) {
        (true, true) => "yes",
        (true, false) => "sí",
        (false, _) => "no",
    }
}

fn group_label(group: &str, english: bool) -> &'static str {
    match (group, english) {
        ("economy", true) => "economy",
        ("economy", false) => "economia",
        ("society", true) => "society",
        ("society", false) => "sociedad",
        ("military", true) => "military",
        ("military", false) => "militar",
        (_, true) => "other",
        (_, false) => "otros",
    }
}

fn direction_label(direction: &str, english: bool) -> &'static str {
    match (direction, english) {
        ("higher", true) => "higher",
        ("higher", false) => "mayor",
        ("lower", true) => "lower",
        ("lower", false) => "menor",
        (_, true) => "neutral",
        (_, false) => "neutral",
    }
}

fn better_label(better: &str, english: bool) -> &'static str {
    match (better, english) {
        ("a", _) => "A",
        ("b", _) => "B",
        ("equal", true) => "tie",
        ("equal", false) => "empate",
        (_, _) => "",
    }
}

fn json_error(e: serde_json::Error, english: bool) -> String {
    if english {
        format!("Could not serialize JSON: {e}")
    } else {
        format!("No se pudo serializar el JSON: {e}")
    }
}

/// Renders a free comparison as JSON or CSV. CSV headers and labels follow the
/// requested locale while the JSON payload is the serialized model.
pub fn export_free_comparison(
    kind: FreeCompareExportKind,
    comparison: &FreeComparison,
    locale: Option<&str>,
) -> Result<String, String> {
    let english = locale.is_some_and(|value| value.trim().to_ascii_lowercase().starts_with("en"));
    Ok(match kind {
        FreeCompareExportKind::Json => {
            serde_json::to_string_pretty(comparison).map_err(|e| json_error(e, english))?
        }
        FreeCompareExportKind::MetricsCsv => free_comparison_metrics_csv(comparison, english),
        FreeCompareExportKind::ProductsCsv => free_comparison_products_csv(comparison, english),
        FreeCompareExportKind::SocietyCsv => free_comparison_society_csv(comparison, english),
    })
}

pub fn free_comparison_metrics_csv(cmp: &FreeComparison, english: bool) -> String {
    let header: [&str; 8] = if english {
        [
            "group",
            "metric",
            "direction",
            "a",
            "b",
            "delta",
            "delta_pct",
            "better",
        ]
    } else {
        [
            "grupo",
            "metrica",
            "direccion",
            "a",
            "b",
            "variacion",
            "variacion_pct",
            "mejor",
        ]
    };
    let mut out = csv_row(&header);
    for metric in &cmp.metrics {
        let row: Vec<String> = vec![
            group_label(&metric.group, english).to_string(),
            metric.key.clone(),
            direction_label(&metric.direction, english).to_string(),
            crate::export::csv_float(metric.a),
            crate::export::csv_float(metric.b),
            crate::export::csv_float(metric.delta),
            metric.pct.map(crate::export::csv_float).unwrap_or_default(),
            better_label(&metric.better, english).to_string(),
        ];
        out.push_str(&csv_row(&row));
    }
    out
}

pub fn free_comparison_products_csv(cmp: &FreeComparison, english: bool) -> String {
    let header: [&str; 20] = if english {
        [
            "name",
            "display_name",
            "category",
            "present_a",
            "present_b",
            "price_a",
            "price_b",
            "price_delta",
            "price_delta_pct",
            "inflation_a",
            "inflation_b",
            "supply_a",
            "supply_b",
            "supply_delta",
            "demand_a",
            "demand_b",
            "demand_delta",
            "consumption_a",
            "consumption_b",
            "consumption_delta",
        ]
    } else {
        [
            "nombre",
            "nombre_mostrado",
            "categoria",
            "presente_a",
            "presente_b",
            "precio_a",
            "precio_b",
            "variacion_precio",
            "variacion_precio_pct",
            "inflacion_a",
            "inflacion_b",
            "oferta_a",
            "oferta_b",
            "variacion_oferta",
            "demanda_a",
            "demanda_b",
            "variacion_demanda",
            "consumo_a",
            "consumo_b",
            "variacion_consumo",
        ]
    };
    let mut out = csv_row(&header);
    for product in &cmp.products {
        let row: Vec<String> = vec![
            product.name.clone(),
            product.display_name.clone(),
            product.category.clone(),
            bool_label(product.present_a, english).to_string(),
            bool_label(product.present_b, english).to_string(),
            crate::export::csv_float(product.price_a),
            crate::export::csv_float(product.price_b),
            crate::export::csv_float(product.price_delta),
            product
                .price_pct
                .map(crate::export::csv_float)
                .unwrap_or_default(),
            crate::export::csv_float(product.inflation_a),
            crate::export::csv_float(product.inflation_b),
            crate::export::csv_float(product.supply_a),
            crate::export::csv_float(product.supply_b),
            crate::export::csv_float(product.supply_delta),
            crate::export::csv_float(product.demand_a),
            crate::export::csv_float(product.demand_b),
            crate::export::csv_float(product.demand_delta),
            crate::export::csv_float(product.consumption_a),
            crate::export::csv_float(product.consumption_b),
            crate::export::csv_float(product.consumption_delta),
        ];
        out.push_str(&csv_row(&row));
    }
    out
}

pub fn free_comparison_society_csv(cmp: &FreeComparison, english: bool) -> String {
    let header: [&str; 8] = if english {
        [
            "category", "key", "name", "a", "b", "delta", "share_a", "share_b",
        ]
    } else {
        [
            "categoria",
            "clave",
            "nombre",
            "a",
            "b",
            "variacion",
            "porcentaje_a",
            "porcentaje_b",
        ]
    };
    let mut out = csv_row(&header);
    for row in &cmp.breakdowns {
        let fields: Vec<String> = vec![
            row.category.clone(),
            row.key.clone(),
            row.name.clone(),
            row.a.to_string(),
            row.b.to_string(),
            row.delta.to_string(),
            crate::export::csv_float(row.a_share),
            crate::export::csv_float(row.b_share),
        ];
        out.push_str(&csv_row(&fields));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::economy::{MilitaryStats, SocietyStats};
    use crate::history::{SnapshotCountry, SnapshotEconomy, SnapshotWar};
    use crate::lineage::{Lineage, LineageData};

    fn country(
        tag: &str,
        name: &str,
        rank: usize,
        gdp: f64,
        population: i64,
        literacy: f64,
        militancy: f64,
    ) -> SnapshotCountry {
        let mut pop_types = BTreeMap::new();
        pop_types.insert("farmers".to_string(), population / 2);
        pop_types.insert("craftsmen".to_string(), population / 2);
        let mut cultures = BTreeMap::new();
        cultures.insert("north_german".to_string(), population);
        let mut religions = BTreeMap::new();
        religions.insert("catholic".to_string(), population);
        SnapshotCountry {
            tag: tag.to_string(),
            name: name.to_string(),
            rank,
            gdp,
            gdp_real: gdp,
            gdp_real_per_capita: if population > 0 {
                gdp / population as f64 * 100000.0
            } else {
                0.0
            },
            gdp_deflator: if gdp != 0.0 { 100.0 } else { 0.0 },
            gdp_sectors: GdpSectors::default(),
            gdp_per_capita: if population > 0 {
                gdp / population as f64 * 100000.0
            } else {
                0.0
            },
            population,
            gold_income: (gdp / 10.0).round() as i64,
            exported: gdp / 4.0,
            imported: gdp / 5.0,
            gdp_part: 0.0,
            society: SocietyStats {
                literacy,
                militancy,
                consciousness: 5.0,
                pop_types,
                cultures,
                religions,
            },
            military: MilitaryStats {
                army_brigades: population / 1000,
                army_strength: (population / 1000) as f64 * 1000.0,
                army_types: BTreeMap::from([("infantry".to_string(), population / 1000)]),
                navy_ships: 3,
                navy_strength: 2.5,
                navy_types: BTreeMap::from([("frigate".to_string(), 3)]),
            },
        }
    }

    fn product(name: &str, display: &str, price: f64, supply: f64) -> SnapshotProduct {
        SnapshotProduct {
            name: name.to_string(),
            display_name: display.to_string(),
            category: "raw_material_goods".to_string(),
            base_price: 1.0,
            price,
            inflation: 1.5,
            supply,
            consumption: supply * 0.8,
            demand: supply * 0.9,
            actual_supply: supply,
        }
    }

    fn snapshot(
        id: &str,
        date: &str,
        countries: Vec<SnapshotCountry>,
        products: Vec<SnapshotProduct>,
    ) -> Snapshot {
        let total_gdp: f64 = countries.iter().map(|c| c.gdp).sum();
        let total_population: i64 = countries.iter().map(|c| c.population).sum();
        let mut with_share = countries;
        for c in &mut with_share {
            c.gdp_part = if total_gdp > 0.0 {
                c.gdp / total_gdp * 100.0
            } else {
                0.0
            };
        }
        let summary = crate::economy::EconomySummary {
            total_gdp,
            total_population,
            total_export: with_share.iter().map(|c| c.exported).sum(),
            total_import: with_share.iter().map(|c| c.imported).sum(),
            gold_income: with_share.iter().map(|c| c.gold_income).sum(),
            ..Default::default()
        };
        let mut country_names = BTreeMap::new();
        for c in &with_share {
            country_names.insert(c.tag.clone(), c.name.clone());
        }
        Snapshot {
            id: id.to_string(),
            saved_at_ms: 1000,
            source_path: format!("{id}.v2"),
            save_modified_ms: None,
            save_size: 1,
            game_date: date.to_string(),
            start_date: "1836.1.1".to_string(),
            player: "MEX".to_string(),
            player_name: "México".to_string(),
            mods: vec![],
            save_mod: None,
            country_names,
            wars: Vec::<SnapshotWar>::new(),
            economy: Some(SnapshotEconomy {
                summary,
                countries: with_share,
                products,
            }),
            culture_names: BTreeMap::from([(
                "north_german".to_string(),
                "North German".to_string(),
            )]),
            religion_names: BTreeMap::from([("catholic".to_string(), "Catholic".to_string())]),
            has_evolution: true,
        }
    }

    fn sample_snapshot() -> Snapshot {
        snapshot(
            "s1",
            "1850.1.1",
            vec![
                country("MEX", "México", 2, 200.0, 1000, 0.5, 6.0),
                country("USA", "Estados Unidos", 1, 800.0, 4000, 0.9, 2.0),
                country("TEX", "Texas", 3, 50.0, 200, 0.4, 4.0),
            ],
            vec![product("grain", "Grano", 2.0, 100.0)],
        )
    }

    #[test]
    fn compares_two_countries_in_same_snapshot() {
        let snap = sample_snapshot();
        let cmp = compare_free_sides(
            &snap,
            Some("MEX"),
            &snap,
            Some("USA"),
            &LineageData::default(),
        );
        assert_eq!(cmp.mode, "countries");
        assert!(cmp.same_snapshot);
        assert!(!cmp.same_country);
        assert!(cmp.a.present && cmp.b.present);
        assert_eq!(cmp.a.tag, "MEX");
        assert_eq!(cmp.b.tag, "USA");
        assert!(cmp.days_elapsed.is_none());
        assert!(cmp.snapshot_diff.is_none());
        assert_eq!(cmp.a.rank, Some(2));
        assert!(cmp.products.len() == 1);
        assert_eq!(cmp.products[0].price_delta, 0.0);

        let gdp = cmp.metrics.iter().find(|m| m.key == "gdp").unwrap();
        assert_eq!(gdp.delta, 600.0);
        assert_eq!(gdp.pct, Some(300.0));
        assert_eq!(gdp.better, "b");
        let literacy = cmp.metrics.iter().find(|m| m.key == "literacy").unwrap();
        assert_eq!(literacy.better, "b");
        let militancy = cmp.metrics.iter().find(|m| m.key == "militancy").unwrap();
        assert_eq!(militancy.better, "b");
        let imports = cmp.metrics.iter().find(|m| m.key == "imports").unwrap();
        assert_eq!(imports.direction, "neutral");
        assert_eq!(imports.better, "none");

        let pop = cmp
            .breakdowns
            .iter()
            .find(|r| r.category == "popTypes" && r.key == "farmers")
            .unwrap();
        assert_eq!(pop.a, 500);
        assert_eq!(pop.b, 2000);
        assert_eq!(pop.delta, 1500);
        assert!((pop.a_share - 50.0).abs() < 1e-9);
        assert!((pop.b_share - 50.0).abs() < 1e-9);
        assert_eq!(
            cmp.breakdowns
                .iter()
                .find(|r| r.category == "cultures" && r.key == "north_german")
                .unwrap()
                .name,
            "North German"
        );

        let json = export_free_comparison(FreeCompareExportKind::Json, &cmp, Some("es")).unwrap();
        assert!(json.contains("\"mode\": \"countries\""));
        assert!(json.contains("\"delta\": 600.0"));
        let parsed: FreeComparison = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.metrics.len(), 23);

        let csv =
            export_free_comparison(FreeCompareExportKind::MetricsCsv, &cmp, Some("es")).unwrap();
        assert!(csv.starts_with("grupo,metrica,direccion,a,b,variacion,variacion_pct,mejor\r\n"));
        assert!(csv.contains("economia,gdp,mayor,200,800,600,300,B\r\n"));
        let en =
            export_free_comparison(FreeCompareExportKind::MetricsCsv, &cmp, Some("en")).unwrap();
        assert!(en.starts_with("group,metric,direction,a,b,delta,delta_pct,better\r\n"));
        assert!(en.contains("economy,gdp,higher,200,800,600,300,B\r\n"));

        let products =
            export_free_comparison(FreeCompareExportKind::ProductsCsv, &cmp, Some("es")).unwrap();
        assert!(products.contains("grain,Grano,raw_material_goods,sí,sí,2,2,0,0,"));
        let society =
            export_free_comparison(FreeCompareExportKind::SocietyCsv, &cmp, Some("es")).unwrap();
        assert!(society.contains("popTypes,farmers,"));
        assert_eq!(
            FreeCompareExportKind::parse("compare-json"),
            Some(FreeCompareExportKind::Json)
        );
        assert_eq!(
            FreeCompareExportKind::parse("compare-products-csv"),
            Some(FreeCompareExportKind::ProductsCsv)
        );
        assert!(FreeCompareExportKind::parse("unknown").is_none());
    }

    #[test]
    fn compares_two_dates_with_lineages() {
        let mut snap_a = snapshot(
            "a",
            "1840.1.1",
            vec![country("OLD", "Old Spain", 1, 100.0, 1000, 0.4, 8.0)],
            vec![product("grain", "Grano", 2.0, 50.0)],
        );
        snap_a.player = "OLD".to_string();
        let mut snap_b = snapshot(
            "b",
            "1850.1.1",
            vec![country("NEW", "New Spain", 1, 150.0, 2000, 0.6, 2.0)],
            vec![product("grain", "Grano", 3.0, 80.0)],
        );
        snap_b.player = "NEW".to_string();
        let mut lineages = LineageData::default();
        let mut predecessors = BTreeMap::new();
        predecessors.insert("a".to_string(), "OLD".to_string());
        lineages.lineages.push(Lineage {
            anchor_tag: "NEW".to_string(),
            predecessors,
        });

        let options_a = compare_country_options(&snap_a, &lineages);
        assert_eq!(options_a.len(), 1);
        assert_eq!(options_a[0].tag, "NEW");
        assert_eq!(options_a[0].raw_tag.as_deref(), Some("OLD"));
        assert_eq!(options_a[0].lineage.as_deref(), Some("NEW"));

        let cmp = compare_free_sides(&snap_a, Some("NEW"), &snap_b, Some("NEW"), &lineages);
        assert_eq!(cmp.mode, "dates");
        assert!(cmp.same_country);
        assert!(!cmp.same_snapshot);
        assert_eq!(cmp.a.tag, "NEW");
        assert_eq!(cmp.a.raw_tag.as_deref(), Some("OLD"));
        assert_eq!(cmp.a.lineage.as_deref(), Some("NEW"));
        assert_eq!(cmp.b.raw_tag.as_deref(), Some("NEW"));
        assert!(cmp.a.present);
        assert!(cmp.b.present);
        assert_eq!(cmp.applied_lineages, vec!["NEW".to_string()]);
        assert_eq!(cmp.days_elapsed, Some(3653));
        let gdp = cmp.metrics.iter().find(|m| m.key == "gdp").unwrap();
        assert_eq!(gdp.delta, 50.0);
        assert_eq!(gdp.pct, Some(50.0));
        assert_eq!(gdp.better, "b");
        let militancy = cmp.metrics.iter().find(|m| m.key == "militancy").unwrap();
        assert_eq!(militancy.better, "b");
        let pop = cmp.metrics.iter().find(|m| m.key == "population").unwrap();
        assert_eq!(pop.delta, 1000.0);

        let diff = cmp.snapshot_diff.as_ref().unwrap();
        // World totals with lineages applied come from resolved countries.
        assert_eq!(diff.totals.gdp_from, 100.0);
        assert_eq!(diff.totals.gdp_to, 150.0);
        assert_eq!(diff.applied_lineages, vec!["NEW".to_string()]);
        let gained = diff.products.iter().find(|p| p.name == "grain").unwrap();
        assert_eq!(gained.price_delta, 1.0);
        assert_eq!(gained.price_pct, Some(50.0));

        let world = compare_free_sides(&snap_a, None, &snap_b, None, &lineages);
        assert_eq!(world.mode, "dates");
        assert_eq!(world.a.scope, "world");
        assert_eq!(world.a.tag, "WORLD");
        assert_eq!(world.a.gdp, 100.0);
        assert_eq!(world.b.gdp, 150.0);
        assert_eq!(world.a.gdp_share, 100.0);
        assert_eq!(world.a.population, 1000);
        assert!((world.a.literacy - 0.4).abs() < 1e-9);
        assert_eq!(world.a.society.cultures.get("north_german"), Some(&1000));
        assert_eq!(world.a.military.army_types.get("infantry"), Some(&1));
        assert_eq!(world.a.countries, 1);
    }

    #[test]
    fn handles_missing_country_and_missing_economy() {
        let snap_a = snapshot(
            "a",
            "1840.1.1",
            vec![country("MEX", "México", 1, 100.0, 1000, 0.5, 3.0)],
            vec![],
        );
        let snap_b = snapshot(
            "b",
            "1850.1.1",
            vec![country("USA", "Estados Unidos", 1, 500.0, 5000, 0.8, 2.0)],
            vec![],
        );
        let cmp = compare_free_sides(
            &snap_a,
            Some("MEX"),
            &snap_b,
            Some("MEX"),
            &LineageData::default(),
        );
        assert!(!cmp.b.present);
        assert_eq!(cmp.b.gdp, 0.0);
        let gdp = cmp.metrics.iter().find(|m| m.key == "gdp").unwrap();
        assert_eq!(gdp.better, "none");
        assert!(gdp.pct.is_none());
        assert!(cmp.same_country);
        assert_eq!(
            compare_country_options(&snap_b, &LineageData::default())[0].tag,
            "USA"
        );

        let mut empty = snap_b.clone();
        empty.id = "c".to_string();
        empty.economy = None;
        let no_eco = compare_free_sides(&snap_a, None, &empty, None, &LineageData::default());
        assert!(!no_eco.has_economy);
        assert!(no_eco.a.present);
        assert!(!no_eco.b.present);
        assert!(no_eco.products.is_empty());
        assert!(no_eco.breakdowns.is_empty());
        let gdp = no_eco.metrics.iter().find(|m| m.key == "gdp").unwrap();
        assert_eq!(gdp.better, "none");
        assert!(compare_country_options(&empty, &LineageData::default()).is_empty());
    }

    #[test]
    fn flags_lower_is_better_and_decline() {
        let snap_a = snapshot(
            "a",
            "1850.1.1",
            vec![
                country("AAA", "A", 1, 500.0, 1000, 0.9, 8.0),
                country("BBB", "B", 2, 100.0, 1000, 0.5, 2.0),
            ],
            vec![],
        );
        let snap_b = snapshot(
            "b",
            "1860.1.1",
            vec![
                country("AAA", "A", 1, 400.0, 1000, 0.8, 7.0),
                country("BBB", "B", 2, 100.0, 1000, 0.5, 2.0),
            ],
            vec![],
        );
        let cmp = compare_free_sides(
            &snap_a,
            Some("AAA"),
            &snap_b,
            Some("AAA"),
            &LineageData::default(),
        );
        let gdp = cmp.metrics.iter().find(|m| m.key == "gdp").unwrap();
        assert_eq!(gdp.pct, Some(-20.0));
        assert_eq!(gdp.better, "a");
        let militancy = cmp.metrics.iter().find(|m| m.key == "militancy").unwrap();
        assert_eq!(militancy.better, "b");
        let imports = cmp.metrics.iter().find(|m| m.key == "imports").unwrap();
        assert_eq!(imports.better, "none");
        let literacy = cmp.metrics.iter().find(|m| m.key == "literacy").unwrap();
        assert_eq!(literacy.better, "a");
    }
}
