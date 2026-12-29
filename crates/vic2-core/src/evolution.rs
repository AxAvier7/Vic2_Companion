//! Timeline series for the «Evolución» tab.
//!
//! A snapshot only knows one game date, so an evolution timeline is built by
//! taking every snapshot stored in the history, collapsing duplicate dates
//! and deriving aligned series (world totals, per-country metrics and
//! population/culture/religion/military breakdowns) across those dates.

use std::collections::{BTreeMap, BTreeSet};
use std::io;

use serde::{Deserialize, Serialize};

use crate::economy::{EconomySummary, GdpSectors};
use crate::export::csv_row;
use crate::history::{
    effective_deflator, effective_real, game_date_to_days, HistoryStore, Snapshot,
};
use crate::lineage::{resolve_snapshot, LineageData};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvolutionPoint {
    pub snapshot_id: String,
    pub game_date: String,
    /// Days since 1970-01-01 for the in-game date, when parseable.
    #[serde(default)]
    pub date_days: Option<i64>,
    pub saved_at_ms: u64,
    pub player: String,
    /// Effective tag of the player's country after applying lineages.
    #[serde(default)]
    pub player_effective: String,
    pub player_name: String,
    pub mods: Vec<String>,
    pub has_evolution: bool,
    pub countries: usize,
}

/// Nominal and real series for one GDP sector.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SectorSeries {
    #[serde(default)]
    pub nominal: Vec<Option<f64>>,
    #[serde(default)]
    pub real: Vec<Option<f64>>,
}

impl SectorSeries {
    fn push_sector(&mut self, nominal: f64, real: f64) {
        push_metric(&mut self.nominal, Some(nominal));
        push_metric(&mut self.real, Some(real));
    }

    fn extend_none(&mut self, padding: usize) {
        self.nominal.extend(std::iter::repeat_n(None, padding));
        self.real.extend(std::iter::repeat_n(None, padding));
    }
}

/// GDP sector breakdown series aligned with `EvolutionContext::points`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GdpSectorSeries {
    #[serde(default)]
    pub rgo: SectorSeries,
    #[serde(default)]
    pub factory: SectorSeries,
    #[serde(default)]
    pub artisan: SectorSeries,
}

impl GdpSectorSeries {
    fn push_sectors(&mut self, sectors: &GdpSectors) {
        self.rgo.push_sector(sectors.rgo.nominal, sectors.rgo.real);
        self.factory
            .push_sector(sectors.factory.nominal, sectors.factory.real);
        self.artisan
            .push_sector(sectors.artisan.nominal, sectors.artisan.real);
    }

    fn extend_none(&mut self, padding: usize) {
        self.rgo.extend_none(padding);
        self.factory.extend_none(padding);
        self.artisan.extend_none(padding);
    }

    fn set_at(&mut self, index: usize, sectors: &GdpSectors) {
        for (series, value) in [
            (&mut self.rgo, sectors.rgo),
            (&mut self.factory, sectors.factory),
            (&mut self.artisan, sectors.artisan),
        ] {
            if series.nominal.len() <= index {
                series.nominal.resize(index + 1, None);
                series.real.resize(index + 1, None);
            }
            series.nominal[index] = Some(value.nominal);
            series.real[index] = Some(value.real);
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvolutionWorldSeries {
    pub gdp: Vec<Option<f64>>,
    pub gdp_per_capita: Vec<Option<f64>>,
    #[serde(default)]
    pub gdp_real: Vec<Option<f64>>,
    #[serde(default)]
    pub gdp_real_per_capita: Vec<Option<f64>>,
    #[serde(default)]
    pub gdp_deflator: Vec<Option<f64>>,
    #[serde(default)]
    pub gdp_sectors: GdpSectorSeries,
    pub exports: Vec<Option<f64>>,
    pub imports: Vec<Option<f64>>,
    pub gold_income: Vec<Option<f64>>,
    pub population: Vec<Option<f64>>,
    pub literacy: Vec<Option<f64>>,
    pub militancy: Vec<Option<f64>>,
    pub consciousness: Vec<Option<f64>>,
    pub army_brigades: Vec<Option<f64>>,
    pub army_strength: Vec<Option<f64>>,
    pub navy_ships: Vec<Option<f64>>,
    pub navy_strength: Vec<Option<f64>>,
    pub population_by_type: BTreeMap<String, Vec<Option<f64>>>,
    pub cultures: BTreeMap<String, Vec<Option<f64>>>,
    pub religions: BTreeMap<String, Vec<Option<f64>>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvolutionCountrySeries {
    pub tag: String,
    pub name: String,
    /// Historical names seen for this lineage/series (newest last).
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Anchor tag of the lineage that resolved this series, if any.
    #[serde(default)]
    pub lineage: Option<String>,
    /// Raw tag stored in each snapshot for this series.
    #[serde(default)]
    pub original_tags: Vec<Option<String>>,
    pub gdp: Vec<Option<f64>>,
    pub gdp_per_capita: Vec<Option<f64>>,
    pub gdp_share: Vec<Option<f64>>,
    #[serde(default)]
    pub gdp_real: Vec<Option<f64>>,
    #[serde(default)]
    pub gdp_real_per_capita: Vec<Option<f64>>,
    #[serde(default)]
    pub gdp_deflator: Vec<Option<f64>>,
    #[serde(default)]
    pub gdp_sectors: GdpSectorSeries,
    pub exports: Vec<Option<f64>>,
    pub imports: Vec<Option<f64>>,
    pub gold_income: Vec<Option<f64>>,
    pub population: Vec<Option<f64>>,
    pub literacy: Vec<Option<f64>>,
    pub militancy: Vec<Option<f64>>,
    pub consciousness: Vec<Option<f64>>,
    pub army_brigades: Vec<Option<f64>>,
    pub army_strength: Vec<Option<f64>>,
    pub navy_ships: Vec<Option<f64>>,
    pub navy_strength: Vec<Option<f64>>,
}

impl EvolutionCountrySeries {
    fn new(tag: &str, name: &str, points: usize) -> Self {
        let empty = || vec![None; points];
        Self {
            tag: tag.to_string(),
            name: if name.trim().is_empty() {
                tag.to_string()
            } else {
                name.to_string()
            },
            aliases: Vec::new(),
            lineage: None,
            original_tags: vec![None; points],
            gdp: empty(),
            gdp_per_capita: empty(),
            gdp_share: empty(),
            gdp_real: empty(),
            gdp_real_per_capita: empty(),
            gdp_deflator: empty(),
            gdp_sectors: GdpSectorSeries::default(),
            exports: empty(),
            imports: empty(),
            gold_income: empty(),
            population: empty(),
            literacy: empty(),
            militancy: empty(),
            consciousness: empty(),
            army_brigades: empty(),
            army_strength: empty(),
            navy_ships: empty(),
            navy_strength: empty(),
        }
    }

    /// Pads every aligned series (and original tags) up to `padding` more points.
    fn extend_none(&mut self, padding: usize) {
        for series in [
            &mut self.gdp,
            &mut self.gdp_per_capita,
            &mut self.gdp_share,
            &mut self.gdp_real,
            &mut self.gdp_real_per_capita,
            &mut self.gdp_deflator,
            &mut self.exports,
            &mut self.imports,
            &mut self.gold_income,
            &mut self.population,
            &mut self.literacy,
            &mut self.militancy,
            &mut self.consciousness,
            &mut self.army_brigades,
            &mut self.army_strength,
            &mut self.navy_ships,
            &mut self.navy_strength,
        ] {
            series.extend(std::iter::repeat_n(None, padding));
        }
        self.gdp_sectors.extend_none(padding);
        self.original_tags
            .extend(std::iter::repeat_n(None, padding));
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvolutionContext {
    pub points: Vec<EvolutionPoint>,
    pub world: EvolutionWorldSeries,
    pub countries: Vec<EvolutionCountrySeries>,
    pub culture_names: BTreeMap<String, String>,
    pub religion_names: BTreeMap<String, String>,
    pub pop_type_names: BTreeMap<String, String>,
    /// POP type keys seen at least once, sorted alphabetically.
    pub pop_types: Vec<String>,
    /// Stored snapshots without economy data (not part of the timeline).
    #[serde(default)]
    pub skipped_snapshots: usize,
    /// Snapshots sharing a game date with a newer/better one (collapsed).
    #[serde(default)]
    pub merged_duplicates: usize,
}

/// Breakdown series for one scope (a country or the whole world), aligned with
/// `EvolutionContext::points`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BreakdownSeries {
    pub tag: String,
    pub name: String,
    pub population: Vec<Option<f64>>,
    pub pop_types: BTreeMap<String, Vec<Option<f64>>>,
    pub cultures: BTreeMap<String, Vec<Option<f64>>>,
    pub religions: BTreeMap<String, Vec<Option<f64>>>,
}

/// Spanish labels for POP type keys used by Victoria II / its mods.
pub fn pop_type_label(key: &str) -> String {
    let label = match key.to_ascii_lowercase().as_str() {
        "aristocrats" => "Aristócratas",
        "artisans" => "Artesanos",
        "bureaucrats" => "Burócratas",
        "capitalists" => "Capitalistas",
        "clergymen" => "Clérigos",
        "clerks" => "Oficinistas",
        "craftsmen" => "Obreros",
        "farmers" => "Campesinos",
        "labourers" => "Jornaleros",
        "officers" => "Oficiales",
        "serfs" => "Siervos",
        "slaves" => "Esclavos",
        "soldiers" => "Soldados",
        _ => return key.replace('_', " "),
    };
    label.to_string()
}

/// Selects one snapshot per game date, prefers extended snapshots over legacy
/// ones and returns them sorted from the oldest to the newest game date.
pub fn select_evolution_snapshots(
    store: &HistoryStore,
) -> io::Result<(Vec<Snapshot>, usize, usize)> {
    let summaries = store.list()?;
    let mut skipped = 0usize;
    let mut candidates: Vec<Snapshot> = Vec::new();
    for summary in summaries {
        if !summary.has_economy {
            skipped += 1;
            continue;
        }
        let snapshot = store.get(&summary.id)?;
        if snapshot.economy.is_none() {
            skipped += 1;
            continue;
        }
        candidates.push(snapshot);
    }
    let loaded = candidates.len();

    // Collapse snapshots that share a game date: an extended snapshot wins
    // over a legacy one, then the most recently stored snapshot wins.
    let mut by_date: BTreeMap<String, Snapshot> = BTreeMap::new();
    for snapshot in candidates {
        let key = date_dedupe_key(&snapshot.game_date);
        let replace = match by_date.get(&key) {
            None => true,
            Some(current) => {
                (
                    snapshot.has_evolution,
                    snapshot.saved_at_ms,
                    snapshot.id.as_str(),
                ) > (
                    current.has_evolution,
                    current.saved_at_ms,
                    current.id.as_str(),
                )
            }
        };
        if replace {
            by_date.insert(key, snapshot);
        }
    }
    let mut selected: Vec<Snapshot> = by_date.into_values().collect();
    selected.sort_by(|a, b| {
        date_sort_key(&a.game_date)
            .cmp(&date_sort_key(&b.game_date))
            .then_with(|| a.saved_at_ms.cmp(&b.saved_at_ms))
            .then_with(|| a.id.cmp(&b.id))
    });
    let merged = loaded.saturating_sub(selected.len());
    Ok((selected, skipped, merged))
}

fn date_dedupe_key(date: &str) -> String {
    match game_date_to_days(date) {
        Some(days) => format!("d{days}"),
        None => format!("s{}", date.trim()),
    }
}

fn date_sort_key(date: &str) -> (i64, String) {
    match game_date_to_days(date) {
        Some(days) => (days, String::new()),
        None => (i64::MAX, date.trim().to_string()),
    }
}

fn push_metric(series: &mut Vec<Option<f64>>, value: Option<f64>) {
    series.push(value.filter(|v| v.is_finite()));
}

fn finite_or_zero(value: f64) -> f64 {
    if value.is_finite() {
        value
    } else {
        0.0
    }
}

fn lineage_affects_point(snapshot: &Snapshot, lineages: &LineageData) -> bool {
    lineages
        .lineages
        .iter()
        .any(|l| !l.predecessors.is_empty() && l.predecessors.contains_key(&snapshot.id))
}

/// Builds the full evolution context from every eligible stored snapshot.
pub fn build_evolution(store: &HistoryStore) -> io::Result<EvolutionContext> {
    build_evolution_with_lineages(store, &LineageData::default())
}

/// Builds the evolution timeline applying the stored lineage links: each
/// snapshot is resolved to at most one effective tag per lineage.
pub fn build_evolution_with_lineages(
    store: &HistoryStore,
    lineages: &LineageData,
) -> io::Result<EvolutionContext> {
    let (snapshots, skipped_snapshots, merged_duplicates) = select_evolution_snapshots(store)?;
    let n = snapshots.len();
    let resolved_by_point: Vec<Vec<_>> = snapshots
        .iter()
        .map(|snapshot| resolve_snapshot(snapshot, Some(lineages)))
        .collect();
    let mut points = Vec::with_capacity(n);
    for (index, snapshot) in snapshots.iter().enumerate() {
        let resolved = &resolved_by_point[index];
        let raw_player = snapshot.player.trim().to_ascii_uppercase();
        let player_effective = resolved
            .iter()
            .find(|r| r.original_tag == raw_player)
            .map(|r| r.tag.clone())
            .unwrap_or(raw_player);
        points.push(EvolutionPoint {
            snapshot_id: snapshot.id.clone(),
            game_date: snapshot.game_date.clone(),
            date_days: game_date_to_days(&snapshot.game_date),
            saved_at_ms: snapshot.saved_at_ms,
            player: snapshot.player.clone(),
            player_effective,
            player_name: snapshot.player_name.clone(),
            mods: snapshot.mods.clone(),
            has_evolution: snapshot.has_evolution,
            countries: resolved.len(),
        });
    }

    // Universe keys across the whole timeline so every series has one entry
    // per point, even when a culture/religion/POP type is absent on a date.
    let mut pop_types = BTreeSet::new();
    let mut culture_keys = BTreeSet::new();
    let mut religion_keys = BTreeSet::new();
    for resolved in &resolved_by_point {
        for entry in resolved {
            let country = &entry.country;
            pop_types.extend(country.society.pop_types.keys().cloned());
            culture_keys.extend(country.society.cultures.keys().cloned());
            religion_keys.extend(country.society.religions.keys().cloned());
        }
    }

    let mut world = EvolutionWorldSeries {
        population_by_type: pop_types
            .iter()
            .map(|k| (k.clone(), Vec::with_capacity(n)))
            .collect(),
        cultures: culture_keys
            .iter()
            .map(|k| (k.clone(), Vec::with_capacity(n)))
            .collect(),
        religions: religion_keys
            .iter()
            .map(|k| (k.clone(), Vec::with_capacity(n)))
            .collect(),
        ..Default::default()
    };

    let mut countries: BTreeMap<String, EvolutionCountrySeries> = BTreeMap::new();
    let mut culture_names: BTreeMap<String, String> = BTreeMap::new();
    let mut religion_names: BTreeMap<String, String> = BTreeMap::new();

    for (index, snapshot) in snapshots.iter().enumerate() {
        let Some(eco) = snapshot.economy.as_ref() else {
            continue;
        };
        let resolved = &resolved_by_point[index];
        let summary: &EconomySummary = &eco.summary;
        let has_evo = snapshot.has_evolution;
        let affects = lineage_affects_point(snapshot, lineages);
        let (
            total_gdp,
            total_gdp_real,
            total_sectors,
            total_population,
            total_export,
            total_import,
            total_gold,
        ) = if affects {
            let mut gdp = 0.0f64;
            let mut gdp_real = 0.0f64;
            let mut sectors = GdpSectors::default();
            let mut population = 0i64;
            let mut export = 0.0f64;
            let mut import = 0.0f64;
            let mut gold = 0i64;
            for entry in resolved {
                let country = &entry.country;
                let nominal = finite_or_zero(country.gdp);
                gdp += nominal;
                gdp_real += effective_real(country.gdp_real, nominal);
                sectors.add_assign(&country.gdp_sectors);
                population += country.population;
                export += finite_or_zero(country.exported);
                import += finite_or_zero(country.imported);
                gold += country.gold_income;
            }
            (gdp, gdp_real, sectors, population, export, import, gold)
        } else {
            let gdp = finite_or_zero(summary.total_gdp);
            (
                gdp,
                effective_real(summary.total_gdp_real, gdp),
                summary.gdp_sectors,
                summary.total_population,
                finite_or_zero(summary.total_export),
                finite_or_zero(summary.total_import),
                summary.gold_income,
            )
        };

        for (key, value) in &snapshot.culture_names {
            if !value.trim().is_empty() {
                culture_names.insert(key.clone(), value.clone());
            }
        }
        for (key, value) in &snapshot.religion_names {
            if !value.trim().is_empty() {
                religion_names.insert(key.clone(), value.clone());
            }
        }

        // --- World totals ---------------------------------------------------
        let gdp_per_capita = if total_population > 0 {
            total_gdp / total_population as f64 * 100000.0
        } else {
            0.0
        };
        let gdp_real_per_capita = if total_population > 0 {
            total_gdp_real / total_population as f64 * 100000.0
        } else {
            0.0
        };
        let deflator = effective_deflator(summary.gdp_deflator, total_gdp, total_gdp_real);
        push_metric(&mut world.gdp, Some(total_gdp));
        push_metric(&mut world.gdp_per_capita, Some(gdp_per_capita));
        push_metric(&mut world.gdp_real, Some(total_gdp_real));
        push_metric(&mut world.gdp_real_per_capita, Some(gdp_real_per_capita));
        push_metric(&mut world.gdp_deflator, Some(deflator));
        world.gdp_sectors.push_sectors(&total_sectors);
        push_metric(&mut world.exports, Some(total_export));
        push_metric(&mut world.imports, Some(total_import));
        push_metric(&mut world.gold_income, Some(total_gold as f64));
        push_metric(&mut world.population, Some(total_population as f64));

        let (literacy, militancy, consciousness, army, navy) = if has_evo {
            let mut weight = 0.0f64;
            let mut lit_sum = 0.0f64;
            let mut mil_sum = 0.0f64;
            let mut con_sum = 0.0f64;
            let mut army_brigades = 0.0f64;
            let mut army_strength = 0.0f64;
            let mut navy_ships = 0.0f64;
            let mut navy_strength = 0.0f64;
            for entry in resolved {
                let country = &entry.country;
                let w = country.population.max(0) as f64;
                if w > 0.0 {
                    weight += w;
                    lit_sum += country.society.literacy * w;
                    mil_sum += country.society.militancy * w;
                    con_sum += country.society.consciousness * w;
                }
                army_brigades += country.military.army_brigades as f64;
                army_strength += country.military.army_strength;
                navy_ships += country.military.navy_ships as f64;
                navy_strength += country.military.navy_strength;
            }
            let (lit, mil, con) = if weight > 0.0 {
                (lit_sum / weight, mil_sum / weight, con_sum / weight)
            } else {
                (0.0, 0.0, 0.0)
            };
            (
                Some(lit),
                Some(mil),
                Some(con),
                Some((army_brigades, army_strength)),
                Some((navy_ships, navy_strength)),
            )
        } else {
            (None, None, None, None, None)
        };
        push_metric(&mut world.literacy, literacy);
        push_metric(&mut world.militancy, militancy);
        push_metric(&mut world.consciousness, consciousness);
        push_metric(&mut world.army_brigades, army.map(|(brigades, _)| brigades));
        push_metric(&mut world.army_strength, army.map(|(_, strength)| strength));
        push_metric(&mut world.navy_ships, navy.map(|(ships, _)| ships));
        push_metric(&mut world.navy_strength, navy.map(|(_, strength)| strength));

        for (key, series) in &mut world.population_by_type {
            if has_evo {
                let total: i64 = resolved
                    .iter()
                    .map(|entry| {
                        entry
                            .country
                            .society
                            .pop_types
                            .get(key)
                            .copied()
                            .unwrap_or(0)
                    })
                    .sum();
                series.push(Some(total as f64));
            } else {
                series.push(None);
            }
        }
        for (key, series) in &mut world.cultures {
            if has_evo {
                let total: i64 = resolved
                    .iter()
                    .map(|entry| {
                        entry
                            .country
                            .society
                            .cultures
                            .get(key)
                            .copied()
                            .unwrap_or(0)
                    })
                    .sum();
                series.push(Some(total as f64));
            } else {
                series.push(None);
            }
        }
        for (key, series) in &mut world.religions {
            if has_evo {
                let total: i64 = resolved
                    .iter()
                    .map(|entry| {
                        entry
                            .country
                            .society
                            .religions
                            .get(key)
                            .copied()
                            .unwrap_or(0)
                    })
                    .sum();
                series.push(Some(total as f64));
            } else {
                series.push(None);
            }
        }

        // --- Countries ------------------------------------------------------
        for resolved_country in resolved {
            let country = &resolved_country.country;
            let tag = resolved_country.tag.as_str();
            let entry = countries
                .entry(tag.to_string())
                .or_insert_with(|| EvolutionCountrySeries::new(tag, &country.name, index));
            let trimmed_name = country.name.trim();
            if !trimmed_name.is_empty() {
                if trimmed_name != entry.tag && !entry.aliases.iter().any(|n| n == trimmed_name) {
                    entry.aliases.push(trimmed_name.to_string());
                }
                if trimmed_name != entry.tag || entry.name.trim().is_empty() {
                    entry.name = trimmed_name.to_string();
                }
            }
            if let Some(lineage) = &resolved_country.lineage {
                entry.lineage = Some(lineage.clone());
            }
            if entry.gdp.len() < index + 1 {
                // A new country discovered mid-timeline: pad the earlier dates.
                let padding = index + 1 - entry.gdp.len();
                entry.extend_none(padding);
            }
            entry.original_tags[index] = Some(resolved_country.original_tag.clone());
            let share = if total_gdp != 0.0 {
                country.gdp / total_gdp * 100.0
            } else {
                0.0
            };
            let country_real = effective_real(country.gdp_real, country.gdp);
            let country_deflator =
                effective_deflator(country.gdp_deflator, country.gdp, country_real);
            entry.gdp[index] = Some(country.gdp);
            entry.gdp_per_capita[index] = Some(country.gdp_per_capita);
            entry.gdp_share[index] = Some(share);
            entry.gdp_real[index] = Some(country_real);
            entry.gdp_real_per_capita[index] = Some(
                if country.gdp_real_per_capita != 0.0 || country.gdp == 0.0 {
                    country.gdp_real_per_capita
                } else if country.population > 0 {
                    country_real / country.population as f64 * 100000.0
                } else {
                    0.0
                },
            );
            entry.gdp_deflator[index] = Some(country_deflator);
            entry.gdp_sectors.set_at(index, &country.gdp_sectors);
            entry.exports[index] = Some(country.exported);
            entry.imports[index] = Some(country.imported);
            entry.gold_income[index] = Some(country.gold_income as f64);
            entry.population[index] = Some(country.population as f64);
            if has_evo {
                entry.literacy[index] = Some(country.society.literacy);
                entry.militancy[index] = Some(country.society.militancy);
                entry.consciousness[index] = Some(country.society.consciousness);
                entry.army_brigades[index] = Some(country.military.army_brigades as f64);
                entry.army_strength[index] = Some(country.military.army_strength);
                entry.navy_ships[index] = Some(country.military.navy_ships as f64);
                entry.navy_strength[index] = Some(country.military.navy_strength);
            }
        }
        // Pre-existing series for countries absent on this date must keep the
        // alignment with the points vector.
        for entry in countries.values_mut() {
            if entry.gdp.len() < index + 1 {
                let padding = index + 1 - entry.gdp.len();
                entry.extend_none(padding);
            }
        }
    }

    let mut country_list: Vec<EvolutionCountrySeries> = countries.into_values().collect();
    for entry in &mut country_list {
        if entry.gdp.len() < n {
            let padding = n - entry.gdp.len();
            entry.extend_none(padding);
        }
    }
    country_list.sort_by(|a, b| {
        let last = |series: &[Option<f64>]| series.iter().rev().find_map(|v| *v).unwrap_or(0.0);
        last(&b.gdp)
            .partial_cmp(&last(&a.gdp))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.tag.cmp(&b.tag))
    });

    let pop_type_names: BTreeMap<String, String> = pop_types
        .iter()
        .map(|k| (k.clone(), pop_type_label(k)))
        .collect();
    let pop_types_vec: Vec<String> = pop_types.into_iter().collect();

    Ok(EvolutionContext {
        points,
        world,
        countries: country_list,
        culture_names,
        religion_names,
        pop_type_names,
        pop_types: pop_types_vec,
        skipped_snapshots,
        merged_duplicates,
    })
}

/// Builds the breakdown series (POP types, cultures and religions) for one
/// country across the evolution timeline.
pub fn evolution_country_breakdown(store: &HistoryStore, tag: &str) -> io::Result<BreakdownSeries> {
    evolution_country_breakdown_with_lineages(store, tag, &LineageData::default())
}

/// Builds the breakdown series for one lineage anchor (or raw tag when no
/// lineage applies), resolving every snapshot first.
pub fn evolution_country_breakdown_with_lineages(
    store: &HistoryStore,
    tag: &str,
    lineages: &LineageData,
) -> io::Result<BreakdownSeries> {
    let (snapshots, _, _) = select_evolution_snapshots(store)?;
    let tag_upper = tag.trim().to_ascii_uppercase();
    let n = snapshots.len();
    let resolved_by_point: Vec<Vec<_>> = snapshots
        .iter()
        .map(|snapshot| resolve_snapshot(snapshot, Some(lineages)))
        .collect();

    let mut type_keys = BTreeSet::new();
    let mut culture_keys = BTreeSet::new();
    let mut religion_keys = BTreeSet::new();
    for (snapshot, resolved) in snapshots.iter().zip(&resolved_by_point) {
        if !snapshot.has_evolution {
            continue;
        }
        if let Some(entry) = resolved.iter().find(|r| r.tag == tag_upper) {
            let country = &entry.country;
            type_keys.extend(country.society.pop_types.keys().cloned());
            culture_keys.extend(country.society.cultures.keys().cloned());
            religion_keys.extend(country.society.religions.keys().cloned());
        }
    }
    let mut series = BreakdownSeries {
        tag: tag_upper.clone(),
        name: tag_upper.clone(),
        population: vec![None; n],
        pop_types: type_keys
            .iter()
            .map(|k| (k.clone(), vec![None; n]))
            .collect(),
        cultures: culture_keys
            .iter()
            .map(|k| (k.clone(), vec![None; n]))
            .collect(),
        religions: religion_keys
            .iter()
            .map(|k| (k.clone(), vec![None; n]))
            .collect(),
    };
    for (index, entry) in resolved_by_point.iter().enumerate() {
        let snapshot = &snapshots[index];
        let Some(resolved) = entry.iter().find(|r| r.tag == tag_upper) else {
            continue;
        };
        let country = &resolved.country;
        let name = country.name.trim();
        if !name.is_empty() && name != series.tag {
            series.name = name.to_string();
        }
        series.population[index] = Some(country.population as f64);
        if !snapshot.has_evolution {
            continue;
        }
        for (key, vals) in &mut series.pop_types {
            let value = country.society.pop_types.get(key).copied().unwrap_or(0);
            vals[index] = Some(value as f64);
        }
        for (key, vals) in &mut series.cultures {
            let value = country.society.cultures.get(key).copied().unwrap_or(0);
            vals[index] = Some(value as f64);
        }
        for (key, vals) in &mut series.religions {
            let value = country.society.religions.get(key).copied().unwrap_or(0);
            vals[index] = Some(value as f64);
        }
    }
    Ok(series)
}

/// World-scope breakdown derived from an already built evolution context.
pub fn world_breakdown(ctx: &EvolutionContext) -> BreakdownSeries {
    BreakdownSeries {
        tag: "WORLD".to_string(),
        name: "Mundo".to_string(),
        population: ctx.world.population.clone(),
        pop_types: ctx.world.population_by_type.clone(),
        cultures: ctx.world.cultures.clone(),
        religions: ctx.world.religions.clone(),
    }
}

fn opt_num(value: Option<f64>) -> String {
    match value {
        Some(v) if v.is_finite() => format!("{v}"),
        _ => String::new(),
    }
}

fn opt_int(value: Option<f64>) -> String {
    match value {
        Some(v) if v.is_finite() => format!("{}", v.round() as i64),
        _ => String::new(),
    }
}

/// CSV with one row per date and the world totals/indicators.
pub fn evolution_world_csv(ctx: &EvolutionContext) -> String {
    let mut out = String::new();
    out.push_str(&csv_row(&[
        "fecha",
        "pib_total",
        "pib_percapita",
        "cuota_pib_mundial",
        "poblacion",
        "exportaciones",
        "importaciones",
        "ingresos_oro",
        "alfabetizacion_pct",
        "militancia",
        "conciencia",
        "brigadas",
        "fuerza_militar",
        "barcos",
        "fuerza_naval",
        "pib_real_total",
        "pib_real_percapita",
        "deflactor_pib",
        "pib_rgo",
        "pib_fabrica",
        "pib_artesano",
        "pib_real_rgo",
        "pib_real_fabrica",
        "pib_real_artesano",
    ]));
    let w = &ctx.world;
    for (i, point) in ctx.points.iter().enumerate() {
        let lit = w.literacy.get(i).copied().flatten().map(|v| v * 100.0);
        let sector = |series: &[Option<f64>]| opt_num(series.get(i).copied().flatten());
        out.push_str(&csv_row(&[
            point.game_date.clone(),
            opt_num(w.gdp.get(i).copied().flatten()),
            opt_num(w.gdp_per_capita.get(i).copied().flatten()),
            "100".to_string(),
            opt_int(w.population.get(i).copied().flatten()),
            opt_num(w.exports.get(i).copied().flatten()),
            opt_num(w.imports.get(i).copied().flatten()),
            opt_int(w.gold_income.get(i).copied().flatten()),
            opt_num(lit),
            opt_num(w.militancy.get(i).copied().flatten()),
            opt_num(w.consciousness.get(i).copied().flatten()),
            opt_int(w.army_brigades.get(i).copied().flatten()),
            opt_num(w.army_strength.get(i).copied().flatten()),
            opt_int(w.navy_ships.get(i).copied().flatten()),
            opt_num(w.navy_strength.get(i).copied().flatten()),
            opt_num(w.gdp_real.get(i).copied().flatten()),
            opt_num(w.gdp_real_per_capita.get(i).copied().flatten()),
            opt_num(w.gdp_deflator.get(i).copied().flatten()),
            sector(&w.gdp_sectors.rgo.nominal),
            sector(&w.gdp_sectors.factory.nominal),
            sector(&w.gdp_sectors.artisan.nominal),
            sector(&w.gdp_sectors.rgo.real),
            sector(&w.gdp_sectors.factory.real),
            sector(&w.gdp_sectors.artisan.real),
        ]));
    }
    out
}

/// CSV with one row per date and country.
pub fn evolution_countries_csv(ctx: &EvolutionContext) -> String {
    let mut out = String::new();
    out.push_str(&csv_row(&[
        "fecha",
        "pais",
        "etiqueta",
        "etiqueta_original",
        "linaje",
        "pib",
        "pib_percapita",
        "cuota_pib_pct",
        "poblacion",
        "exportaciones",
        "importaciones",
        "ingresos_oro",
        "alfabetizacion_pct",
        "militancia",
        "conciencia",
        "brigadas",
        "fuerza_militar",
        "barcos",
        "fuerza_naval",
        "pib_real",
        "pib_real_percapita",
        "deflactor_pib",
        "pib_rgo",
        "pib_fabrica",
        "pib_artesano",
        "pib_real_rgo",
        "pib_real_fabrica",
        "pib_real_artesano",
    ]));
    for (index, point) in ctx.points.iter().enumerate() {
        for country in &ctx.countries {
            let present = country.gdp.get(index).copied().flatten().is_some();
            if !present {
                continue;
            }
            let lit = country
                .literacy
                .get(index)
                .copied()
                .flatten()
                .map(|v| v * 100.0);
            let share = country.gdp_share.get(index).copied().flatten();
            let original_tag = country
                .original_tags
                .get(index)
                .and_then(|v| v.as_deref())
                .unwrap_or(country.tag.as_str())
                .to_string();
            let sector = |series: &[Option<f64>]| opt_num(series.get(index).copied().flatten());
            out.push_str(&csv_row(&[
                point.game_date.clone(),
                country.name.clone(),
                country.tag.clone(),
                original_tag,
                country.lineage.clone().unwrap_or_default(),
                opt_num(country.gdp.get(index).copied().flatten()),
                opt_num(country.gdp_per_capita.get(index).copied().flatten()),
                opt_num(share),
                opt_int(country.population.get(index).copied().flatten()),
                opt_num(country.exports.get(index).copied().flatten()),
                opt_num(country.imports.get(index).copied().flatten()),
                opt_int(country.gold_income.get(index).copied().flatten()),
                opt_num(lit),
                opt_num(country.militancy.get(index).copied().flatten()),
                opt_num(country.consciousness.get(index).copied().flatten()),
                opt_int(country.army_brigades.get(index).copied().flatten()),
                opt_num(country.army_strength.get(index).copied().flatten()),
                opt_int(country.navy_ships.get(index).copied().flatten()),
                opt_num(country.navy_strength.get(index).copied().flatten()),
                opt_num(country.gdp_real.get(index).copied().flatten()),
                opt_num(country.gdp_real_per_capita.get(index).copied().flatten()),
                opt_num(country.gdp_deflator.get(index).copied().flatten()),
                sector(&country.gdp_sectors.rgo.nominal),
                sector(&country.gdp_sectors.factory.nominal),
                sector(&country.gdp_sectors.artisan.nominal),
                sector(&country.gdp_sectors.rgo.real),
                sector(&country.gdp_sectors.factory.real),
                sector(&country.gdp_sectors.artisan.real),
            ]));
        }
    }
    out
}

/// CSV for a breakdown series (POP types, cultures or religions), long format:
/// one row per date/key with population and share of the scope population.
pub fn evolution_breakdown_csv(
    dates: &[String],
    series: &BreakdownSeries,
    category: &str,
    names: &BTreeMap<String, String>,
) -> String {
    let maps: Vec<&BTreeMap<String, Vec<Option<f64>>>> = match category {
        "pop-types" => vec![&series.pop_types],
        "cultures" => vec![&series.cultures],
        _ => vec![&series.religions],
    };
    let mut out = String::new();
    out.push_str(&csv_row(&[
        "fecha",
        "ambito",
        "categoria",
        "clave",
        "nombre",
        "poblacion",
        "porcentaje",
    ]));
    for (index, date) in dates.iter().enumerate() {
        let total = series.population.get(index).copied().flatten();
        for map in &maps {
            for (key, values) in map.iter() {
                let Some(Some(value)) = values.get(index).copied() else {
                    continue;
                };
                let share = match total {
                    Some(pop) if pop > 0.0 => format!("{:.4}", value / pop * 100.0),
                    _ => String::new(),
                };
                let name = names
                    .get(key)
                    .filter(|s| !s.trim().is_empty())
                    .cloned()
                    .unwrap_or_else(|| key.clone());
                out.push_str(&csv_row(&[
                    date.clone(),
                    series.tag.clone(),
                    category.to_string(),
                    key.clone(),
                    name,
                    format!("{}", value.round() as i64),
                    share,
                ]));
            }
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvolutionExportKind {
    Json,
    WorldCsv,
    CountriesCsv,
    CulturesCsv,
    ReligionsCsv,
    PopTypesCsv,
}

impl EvolutionExportKind {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "evolution-json" => Some(Self::Json),
            "evolution-world-csv" => Some(Self::WorldCsv),
            "evolution-countries-csv" => Some(Self::CountriesCsv),
            "evolution-cultures-csv" => Some(Self::CulturesCsv),
            "evolution-religions-csv" => Some(Self::ReligionsCsv),
            "evolution-pop-types-csv" => Some(Self::PopTypesCsv),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Json => "evolution-json",
            Self::WorldCsv => "evolution-world-csv",
            Self::CountriesCsv => "evolution-countries-csv",
            Self::CulturesCsv => "evolution-cultures-csv",
            Self::ReligionsCsv => "evolution-religions-csv",
            Self::PopTypesCsv => "evolution-pop-types-csv",
        }
    }

    pub fn is_csv(self) -> bool {
        !matches!(self, Self::Json)
    }
}

/// Renders an evolution export. `tag` selects the country scope for breakdown
/// CSVs; `None` exports the world scope.
pub fn export_evolution(
    store: &HistoryStore,
    kind: EvolutionExportKind,
    tag: Option<&str>,
) -> io::Result<String> {
    export_evolution_with_lineages(store, kind, tag, &LineageData::default())
}

/// Renders an evolution export applying the stored lineage links.
pub fn export_evolution_with_lineages(
    store: &HistoryStore,
    kind: EvolutionExportKind,
    tag: Option<&str>,
    lineages: &LineageData,
) -> io::Result<String> {
    let ctx = build_evolution_with_lineages(store, lineages)?;
    match kind {
        EvolutionExportKind::Json => serde_json::to_string_pretty(&ctx)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("serialize: {e}"))),
        EvolutionExportKind::WorldCsv => Ok(evolution_world_csv(&ctx)),
        EvolutionExportKind::CountriesCsv => Ok(evolution_countries_csv(&ctx)),
        EvolutionExportKind::CulturesCsv => {
            export_breakdown(&ctx, store, EvolutionExportKind::CulturesCsv, tag, lineages)
        }
        EvolutionExportKind::ReligionsCsv => export_breakdown(
            &ctx,
            store,
            EvolutionExportKind::ReligionsCsv,
            tag,
            lineages,
        ),
        EvolutionExportKind::PopTypesCsv => {
            export_breakdown(&ctx, store, EvolutionExportKind::PopTypesCsv, tag, lineages)
        }
    }
}

fn export_breakdown(
    ctx: &EvolutionContext,
    store: &HistoryStore,
    kind: EvolutionExportKind,
    tag: Option<&str>,
    lineages: &LineageData,
) -> io::Result<String> {
    let tag = tag.map(str::trim).filter(|t| !t.is_empty());
    let (series, category, names) = match tag {
        Some(tag) => {
            let series = evolution_country_breakdown_with_lineages(store, tag, lineages)?;
            match kind {
                EvolutionExportKind::CulturesCsv => (series, "cultures", ctx.culture_names.clone()),
                EvolutionExportKind::ReligionsCsv => {
                    (series, "religions", ctx.religion_names.clone())
                }
                _ => (series, "pop-types", ctx.pop_type_names.clone()),
            }
        }
        None => {
            let series = world_breakdown(ctx);
            match kind {
                EvolutionExportKind::CulturesCsv => (series, "cultures", ctx.culture_names.clone()),
                EvolutionExportKind::ReligionsCsv => {
                    (series, "religions", ctx.religion_names.clone())
                }
                _ => (series, "pop-types", ctx.pop_type_names.clone()),
            }
        }
    };
    let dates: Vec<String> = ctx.points.iter().map(|p| p.game_date.clone()).collect();
    Ok(evolution_breakdown_csv(&dates, &series, category, &names))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::{CountryInfo, WarContext};
    use crate::economy::{
        EconomyContext, EconomyCountry, EconomySummary, MilitaryStats, SocietyStats,
    };
    use crate::history::build_snapshot;
    use crate::model::SaveMetadata;
    use std::fs;
    use std::path::Path;

    fn temp_root(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "vic2_evolution_{name}_{}_{}",
            std::process::id(),
            crate::history::unix_ms_now()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn war_ctx(date: &str) -> WarContext {
        WarContext {
            metadata: SaveMetadata {
                date: date.to_string(),
                player: "MEX".to_string(),
                start_date: "1836.1.1".to_string(),
            },
            wars: Vec::new(),
            countries: BTreeMap::from([(
                "MEX".to_string(),
                CountryInfo {
                    tag: "MEX".to_string(),
                    name: "México".to_string(),
                    government: "republic".to_string(),
                    has_flag: true,
                },
            )]),
            mods: vec!["MyMod".to_string()],
            save_mod: Some("MyMod".to_string()),
        }
    }

    fn economy(date: &str, countries: Vec<EconomyCountry>) -> EconomyContext {
        let total_gdp = countries.iter().map(|c| c.gdp).sum();
        let total_population = countries.iter().map(|c| c.population).sum();
        EconomyContext {
            metadata: SaveMetadata {
                date: date.to_string(),
                player: "MEX".to_string(),
                start_date: "1836.1.1".to_string(),
            },
            pop_count: 10,
            summary: EconomySummary {
                total_gdp,
                total_population,
                total_export: 10.0,
                total_import: 4.0,
                gold_income: 7,
                ..Default::default()
            },
            countries,
            products: Vec::new(),
            spheres: Vec::new(),
            mods: vec!["MyMod".to_string()],
            save_mod: Some("MyMod".to_string()),
            culture_names: BTreeMap::from([("mexican".to_string(), "Mexican".to_string())]),
            religion_names: BTreeMap::from([("catholic".to_string(), "Catholic".to_string())]),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn country_snapshot(
        tag: &str,
        name: &str,
        gdp: f64,
        population: i64,
        culture: &str,
        religion: &str,
        pop: &str,
        brigades: i64,
    ) -> EconomyCountry {
        let gdp_per_capita = if population > 0 {
            gdp / population as f64 * 100000.0
        } else {
            0.0
        };
        EconomyCountry {
            tag: tag.to_string(),
            name: name.to_string(),
            gdp,
            gdp_per_capita,
            population,
            exported: 2.0,
            imported: 1.0,
            gold_income: 3,
            society: SocietyStats {
                literacy: 0.5,
                militancy: 2.0,
                consciousness: 3.0,
                pop_types: BTreeMap::from([(pop.to_string(), population)]),
                cultures: BTreeMap::from([(culture.to_string(), population)]),
                religions: BTreeMap::from([(religion.to_string(), population)]),
            },
            military: MilitaryStats {
                army_brigades: brigades,
                army_strength: brigades as f64 * 3000.0,
                army_types: BTreeMap::from([("infantry".to_string(), brigades)]),
                navy_ships: 2,
                navy_strength: 1.5,
                navy_types: BTreeMap::from([("frigate".to_string(), 2)]),
            },
            ..Default::default()
        }
    }

    #[test]
    fn builds_world_and_country_series_deduping_dates() {
        let root = temp_root("series");
        let store = HistoryStore::new(root.join("history"));
        let save_a = root.join("a.v2");
        let save_b = root.join("b.v2");
        fs::write(&save_a, b"a").unwrap();
        fs::write(&save_b, b"b").unwrap();

        let eco_a = economy(
            "1841.1.1",
            vec![
                country_snapshot(
                    "MEX", "México", 100.0, 100, "mexican", "catholic", "farmers", 2,
                ),
                country_snapshot(
                    "USA",
                    "Estados Unidos",
                    200.0,
                    200,
                    "english",
                    "protestant",
                    "craftsmen",
                    3,
                ),
            ],
        );
        let war_a = war_ctx("1841.1.1");
        let snap_a = build_snapshot("a".into(), 1000, &save_a, &war_a, Some(&eco_a));
        assert!(snap_a.has_evolution);
        store.save(&snap_a).unwrap();

        let eco_b = economy(
            "1842.1.1",
            vec![
                country_snapshot(
                    "MEX", "México", 120.0, 110, "mexican", "catholic", "farmers", 4,
                ),
                country_snapshot(
                    "USA",
                    "Estados Unidos",
                    260.0,
                    220,
                    "english",
                    "protestant",
                    "craftsmen",
                    5,
                ),
            ],
        );
        let war_b = war_ctx("1842.1.1");
        let snap_b = build_snapshot("b".into(), 2000, &save_b, &war_b, Some(&eco_b));
        store.save(&snap_b).unwrap();

        // Same game date as b, newer savedAt and different values: must replace b.
        let eco_c = economy(
            "1842.1.1",
            vec![country_snapshot(
                "MEX", "México", 150.0, 120, "mexican", "catholic", "farmers", 6,
            )],
        );
        let save_c = root.join("c.v2");
        fs::write(&save_c, b"c").unwrap();
        let war_c = war_ctx("1842.1.1");
        let snap_c = build_snapshot("c".into(), 3000, &save_c, &war_c, Some(&eco_c));
        store.save(&snap_c).unwrap();

        let ctx = build_evolution(&store).unwrap();
        assert_eq!(ctx.points.len(), 2);
        assert_eq!(ctx.points[0].game_date, "1841.1.1");
        assert_eq!(ctx.points[1].game_date, "1842.1.1");
        assert_eq!(ctx.points[1].snapshot_id, "c");
        assert_eq!(ctx.merged_duplicates, 1);
        assert_eq!(ctx.skipped_snapshots, 0);

        assert_eq!(ctx.world.gdp, vec![Some(300.0), Some(150.0)]);
        assert_eq!(ctx.world.population, vec![Some(300.0), Some(120.0)]);
        assert_eq!(ctx.world.army_brigades, vec![Some(5.0), Some(6.0)]);
        assert_eq!(ctx.world.navy_ships, vec![Some(4.0), Some(2.0)]);
        assert_eq!(
            ctx.world.cultures.get("mexican").unwrap(),
            &vec![Some(100.0), Some(120.0)]
        );
        assert_eq!(
            ctx.world.religions.get("protestant").unwrap(),
            &vec![Some(200.0), Some(0.0)]
        );
        assert!(ctx.pop_types.contains(&"farmers".to_string()));
        assert_eq!(
            ctx.pop_type_names.get("farmers").map(String::as_str),
            Some("Campesinos")
        );
        assert_eq!(
            ctx.culture_names.get("mexican").map(String::as_str),
            Some("Mexican")
        );

        let usa = ctx.countries.iter().find(|c| c.tag == "USA").unwrap();
        assert_eq!(usa.gdp, vec![Some(200.0), None]);
        assert_eq!(usa.population, vec![Some(200.0), None]);
        assert_eq!(usa.army_brigades, vec![Some(3.0), None]);
        let mex = ctx.countries.iter().find(|c| c.tag == "MEX").unwrap();
        assert_eq!(mex.gdp, vec![Some(100.0), Some(150.0)]);
        assert!((mex.gdp_share[0].unwrap() - 100.0 / 3.0).abs() < 1e-9);
        assert_eq!(mex.gdp_share[1], Some(100.0));
        assert_eq!(mex.army_strength, vec![Some(6000.0), Some(18000.0)]);

        let breakdown = evolution_country_breakdown(&store, "MEX").unwrap();
        assert_eq!(breakdown.population, vec![Some(100.0), Some(120.0)]);
        assert_eq!(
            breakdown.cultures.get("mexican").unwrap(),
            &vec![Some(100.0), Some(120.0)]
        );
        let usa_breakdown = evolution_country_breakdown(&store, "USA").unwrap();
        assert_eq!(
            usa_breakdown.cultures.get("english").unwrap(),
            &vec![Some(200.0), None]
        );

        let csv = evolution_world_csv(&ctx);
        assert!(csv.starts_with("fecha,pib_total,pib_percapita,"));
        assert!(csv.contains("1841.1.1,300,100000,100,300,"));
        let countries_csv = evolution_countries_csv(&ctx);
        assert!(countries_csv.contains("1842.1.1,México,MEX,MEX,,150,"));
        let breakdown_csv = evolution_breakdown_csv(
            &ctx.points
                .iter()
                .map(|p| p.game_date.clone())
                .collect::<Vec<_>>(),
            &breakdown,
            "cultures",
            &ctx.culture_names,
        );
        assert!(breakdown_csv.contains("1842.1.1,MEX,cultures,mexican,Mexican,120,100.0000"));
        let json = export_evolution(&store, EvolutionExportKind::Json, None).unwrap();
        assert!(json.contains("\"cultureNames\""));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn legacy_snapshots_keep_economy_but_leave_society_empty() {
        let root = temp_root("legacy");
        let store = HistoryStore::new(root.join("history"));
        // Simulate a snapshot serialized by an older version: has_evolution missing.
        let eco = economy(
            "1841.1.1",
            vec![country_snapshot(
                "MEX", "México", 100.0, 100, "mexican", "catholic", "farmers", 2,
            )],
        );
        let snap = build_snapshot(
            "legacy".into(),
            1000,
            Path::new("legacy.v2"),
            &war_ctx("1841.1.1"),
            Some(&eco),
        );
        let mut value = serde_json::to_value(&snap).unwrap();
        let obj = value.as_object_mut().unwrap();
        obj.remove("hasEvolution");
        obj.remove("cultureNames");
        obj.remove("religionNames");
        for c in obj
            .get_mut("economy")
            .unwrap()
            .get_mut("countries")
            .unwrap()
            .as_array_mut()
            .unwrap()
        {
            let c = c.as_object_mut().unwrap();
            c.remove("society");
            c.remove("military");
            c.remove("gdpPart");
            for k in [
                "population",
                "gdp",
                "gdpPerCapita",
                "goldIncome",
                "exported",
                "imported",
            ] {
                assert!(c.contains_key(k));
            }
            c.insert("literacy".into(), serde_json::Value::Null);
            c.remove("literacy");
        }
        let legacy: Snapshot = serde_json::from_value(value).unwrap();
        assert!(!legacy.has_evolution);
        store.save(&legacy).unwrap();

        let ctx = build_evolution(&store).unwrap();
        assert_eq!(ctx.points.len(), 1);
        assert!(!ctx.points[0].has_evolution);
        assert_eq!(ctx.world.gdp, vec![Some(100.0)]);
        assert_eq!(ctx.world.literacy, vec![None]);
        assert_eq!(ctx.world.army_brigades, vec![None]);
        let mex = ctx.countries.iter().find(|c| c.tag == "MEX").unwrap();
        assert_eq!(mex.gdp, vec![Some(100.0)]);
        assert_eq!(mex.literacy, vec![None]);
        let _ = fs::remove_dir_all(&root);
    }
}
