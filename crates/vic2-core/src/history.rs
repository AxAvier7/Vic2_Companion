//! Snapshot history and comparison.
//!
//! Every analysed save can be stored as a compact snapshot (game date, wars,
//! GDP/population per country and prices per product). Snapshots are kept in a
//! small directory with an index file so listing them does not deserialize the
//! full payloads, and any two snapshots can be compared to see what changed
//! between them.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::context::WarContext;
use crate::economy::{EconomyContext, EconomySummary, GdpSectors, MilitaryStats, SocietyStats};
use crate::lineage::{resolve_snapshot, LineageData, ResolvedCountry};

/// Milliseconds since the UNIX epoch, saturating to 0 if the clock is before it.
pub fn unix_ms_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Compact war record stored inside a snapshot.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotWar {
    pub name: String,
    #[serde(default)]
    pub active: bool,
    pub original_attacker: String,
    pub original_defender: String,
    pub start_date: String,
    pub end_date: String,
    pub casus_belli: String,
    pub battles: usize,
    pub losses: i64,
}

impl SnapshotWar {
    fn from_war(war: &crate::model::War) -> Self {
        let losses = war.battles.iter().map(|b| b.total_losses).sum();
        Self {
            name: war.name.clone(),
            active: war.active,
            original_attacker: war.original_attacker.clone(),
            original_defender: war.original_defender.clone(),
            start_date: war.start_date.clone(),
            end_date: war.end_date.clone(),
            casus_belli: war.casus_belli.clone(),
            battles: war.battles.len(),
            losses,
        }
    }

    /// Stable identity used to match wars across two snapshots.
    pub fn key(&self) -> String {
        format!(
            "{}|{}|{}|{}",
            self.name, self.start_date, self.original_attacker, self.original_defender
        )
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotCountry {
    pub tag: String,
    pub name: String,
    pub rank: usize,
    pub gdp: f64,
    /// Real GDP at base prices from `goods.txt`.
    #[serde(default)]
    pub gdp_real: f64,
    /// Real GDP per capita using the same scale as `gdp_per_capita`.
    #[serde(default)]
    pub gdp_real_per_capita: f64,
    /// GDP deflator (nominal / real * 100).
    #[serde(default)]
    pub gdp_deflator: f64,
    /// Value added breakdown by sector.
    #[serde(default)]
    pub gdp_sectors: GdpSectors,
    pub gdp_per_capita: f64,
    pub population: i64,
    pub gold_income: i64,
    pub exported: f64,
    pub imported: f64,
    /// Share of world GDP in percent.
    #[serde(default)]
    pub gdp_part: f64,
    /// Population structure, literacy and militancy/consciousness.
    #[serde(default)]
    pub society: SocietyStats,
    /// Land and naval forces.
    #[serde(default)]
    pub military: MilitaryStats,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotProduct {
    pub name: String,
    pub display_name: String,
    pub category: String,
    pub base_price: f64,
    pub price: f64,
    pub inflation: f64,
    pub supply: f64,
    pub consumption: f64,
    pub demand: f64,
    pub actual_supply: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotEconomy {
    /// Full economy summary (camelCase fields, same shape as `EconomySummary`).
    pub summary: EconomySummary,
    pub countries: Vec<SnapshotCountry>,
    pub products: Vec<SnapshotProduct>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub id: String,
    /// Real-world timestamp (ms since UNIX epoch) when the snapshot was taken.
    pub saved_at_ms: u64,
    pub source_path: String,
    /// Save file modification timestamp, when known.
    #[serde(default)]
    pub save_modified_ms: Option<u64>,
    pub save_size: u64,
    pub game_date: String,
    pub start_date: String,
    pub player: String,
    pub player_name: String,
    pub mods: Vec<String>,
    pub save_mod: Option<String>,
    /// Localised names for every tag seen in the war or economy context.
    pub country_names: BTreeMap<String, String>,
    pub wars: Vec<SnapshotWar>,
    #[serde(default)]
    pub economy: Option<SnapshotEconomy>,
    /// Localised culture and religion display names for the keys in `economy`.
    #[serde(default)]
    pub culture_names: BTreeMap<String, String>,
    #[serde(default)]
    pub religion_names: BTreeMap<String, String>,
    /// True when this snapshot was built with the extended evolution data
    /// (POP types, cultures, religions, literacy and military). Older
    /// snapshots deserialize as false and are upgraded when re-recorded.
    #[serde(default)]
    pub has_evolution: bool,
}

/// Lightweight metadata shown in the history list.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotSummary {
    pub id: String,
    pub saved_at_ms: u64,
    pub source_path: String,
    #[serde(default)]
    pub save_modified_ms: Option<u64>,
    pub save_size: u64,
    pub game_date: String,
    pub start_date: String,
    pub player: String,
    pub player_name: String,
    pub mods: Vec<String>,
    pub save_mod: Option<String>,
    pub wars: usize,
    pub active_wars: usize,
    pub battles: usize,
    pub battle_losses: i64,
    pub countries: usize,
    pub products: usize,
    pub total_gdp: f64,
    /// Sum of real GDP at base prices.
    #[serde(default)]
    pub total_gdp_real: f64,
    /// World GDP deflator (nominal / real * 100).
    #[serde(default)]
    pub gdp_deflator: f64,
    /// World value added breakdown by sector.
    #[serde(default)]
    pub gdp_sectors: GdpSectors,
    /// True when the recipe-based value-added model was used.
    #[serde(default)]
    pub gdp_advanced: bool,
    pub total_population: i64,
    pub has_economy: bool,
    /// True when the snapshot carries evolution data (society, military).
    #[serde(default)]
    pub has_evolution: bool,
}

impl From<&Snapshot> for SnapshotSummary {
    fn from(s: &Snapshot) -> Self {
        let active_wars = s.wars.iter().filter(|w| w.active).count();
        let battles = s.wars.iter().map(|w| w.battles).sum();
        let battle_losses = s.wars.iter().map(|w| w.losses).sum();
        let (
            countries,
            products,
            total_gdp,
            total_gdp_real,
            gdp_deflator,
            gdp_sectors,
            gdp_advanced,
            total_population,
        ) = match &s.economy {
            Some(eco) => {
                let sum = &eco.summary;
                let real = effective_real(sum.total_gdp_real, sum.total_gdp);
                let deflator = effective_deflator(sum.gdp_deflator, sum.total_gdp, real);
                (
                    eco.countries.len(),
                    eco.products.len(),
                    sum.total_gdp,
                    real,
                    deflator,
                    sum.gdp_sectors,
                    sum.gdp_advanced,
                    sum.total_population,
                )
            }
            None => (
                s.country_names.len(),
                0,
                0.0,
                0.0,
                0.0,
                GdpSectors::default(),
                false,
                0,
            ),
        };
        Self {
            id: s.id.clone(),
            saved_at_ms: s.saved_at_ms,
            source_path: s.source_path.clone(),
            save_modified_ms: s.save_modified_ms,
            save_size: s.save_size,
            game_date: s.game_date.clone(),
            start_date: s.start_date.clone(),
            player: s.player.clone(),
            player_name: s.player_name.clone(),
            mods: s.mods.clone(),
            save_mod: s.save_mod.clone(),
            wars: s.wars.len(),
            active_wars,
            battles,
            battle_losses,
            countries,
            products,
            total_gdp,
            total_gdp_real,
            gdp_deflator,
            gdp_sectors,
            gdp_advanced,
            total_population,
            has_economy: s.economy.is_some(),
            has_evolution: s.has_evolution && s.economy.is_some(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordOutcome {
    pub snapshot: SnapshotSummary,
    /// False when an identical snapshot already existed (e.g. reloading the
    /// same save file and game date).
    pub created: bool,
    /// True when an existing snapshot was upgraded in place with economy or
    /// evolution data.
    #[serde(default)]
    pub updated: bool,
}

/// Source file metadata captured with a snapshot.
#[derive(Debug, Clone, Copy, Default)]
pub struct SourceFileMeta {
    pub size: u64,
    pub modified_ms: Option<u64>,
}

fn source_meta(path: &Path) -> SourceFileMeta {
    match fs::metadata(path) {
        Ok(meta) => SourceFileMeta {
            size: meta.len(),
            modified_ms: meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as u64),
        },
        Err(_) => SourceFileMeta::default(),
    }
}

/// Builds a snapshot from the enriched war/economy contexts.
pub fn build_snapshot(
    id: String,
    saved_at_ms: u64,
    source_path: &Path,
    war: &WarContext,
    economy: Option<&EconomyContext>,
) -> Snapshot {
    let meta = source_meta(source_path);
    let mut country_names: BTreeMap<String, String> = BTreeMap::new();
    for (tag, info) in &war.countries {
        let name = if info.name.trim().is_empty() {
            tag.clone()
        } else {
            info.name.clone()
        };
        country_names.insert(tag.clone(), name);
    }
    let mut snapshot_economy = None;
    if let Some(eco) = economy {
        let mut countries = Vec::with_capacity(eco.countries.len());
        for c in &eco.countries {
            if !c.name.trim().is_empty() {
                match country_names.get(&c.tag) {
                    Some(existing) if existing != &c.tag && !existing.trim().is_empty() => {}
                    _ => {
                        country_names.insert(c.tag.clone(), c.name.clone());
                    }
                }
            } else if !country_names.contains_key(&c.tag) {
                country_names.insert(c.tag.clone(), c.tag.clone());
            }
            countries.push(SnapshotCountry {
                tag: c.tag.clone(),
                name: if c.name.trim().is_empty() {
                    c.tag.clone()
                } else {
                    c.name.clone()
                },
                rank: c.rank,
                gdp: c.gdp,
                gdp_real: c.gdp_real,
                gdp_real_per_capita: c.gdp_real_per_capita,
                gdp_deflator: c.gdp_deflator,
                gdp_sectors: c.gdp_sectors,
                gdp_per_capita: c.gdp_per_capita,
                population: c.population,
                gold_income: c.gold_income,
                exported: c.exported,
                imported: c.imported,
                gdp_part: c.gdp_part,
                society: c.society.clone(),
                military: c.military.clone(),
            });
        }
        let products = eco
            .products
            .iter()
            .map(|p| SnapshotProduct {
                name: p.name.clone(),
                display_name: if p.display_name.trim().is_empty() {
                    p.name.clone()
                } else {
                    p.display_name.clone()
                },
                category: p.category.clone(),
                base_price: p.base_price,
                price: p.price,
                inflation: p.inflation,
                supply: p.supply,
                consumption: p.consumption,
                demand: p.demand,
                actual_supply: p.actual_supply,
            })
            .collect();
        snapshot_economy = Some(SnapshotEconomy {
            summary: eco.summary.clone(),
            countries,
            products,
        });
    }

    let player = war.metadata.player.clone();
    let player_name = country_names
        .get(&player)
        .cloned()
        .unwrap_or_else(|| player.clone());
    let mods = if war.mods.is_empty() && economy.is_some() {
        economy.map(|e| e.mods.clone()).unwrap_or_default()
    } else {
        war.mods.clone()
    };
    let save_mod = war
        .save_mod
        .clone()
        .or_else(|| economy.and_then(|e| e.save_mod.clone()));
    let culture_names = economy.map(|e| e.culture_names.clone()).unwrap_or_default();
    let religion_names = economy
        .map(|e| e.religion_names.clone())
        .unwrap_or_default();
    let has_evolution = snapshot_economy.is_some();

    Snapshot {
        id,
        saved_at_ms,
        source_path: source_path.to_string_lossy().to_string(),
        save_modified_ms: meta.modified_ms,
        save_size: meta.size,
        game_date: war.metadata.date.clone(),
        start_date: war.metadata.start_date.clone(),
        player,
        player_name,
        mods,
        save_mod,
        country_names,
        wars: war.wars.iter().map(SnapshotWar::from_war).collect(),
        economy: snapshot_economy,
        culture_names,
        religion_names,
        has_evolution,
    }
}

/// Persistent snapshot store: `<root>/index.json` plus `<root>/snapshots/<id>.json`.
#[derive(Debug, Clone)]
pub struct HistoryStore {
    root: PathBuf,
    english: bool,
}

fn localize(english: bool, es: impl Into<String>, en: impl Into<String>) -> String {
    if english {
        en.into()
    } else {
        es.into()
    }
}

impl HistoryStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            english: false,
        }
    }

    /// Selects the language of user-facing store errors (English when `locale`
    /// starts with `en`, Spanish otherwise).
    pub fn localized(mut self, locale: Option<&str>) -> Self {
        self.english =
            locale.is_some_and(|value| value.trim().to_ascii_lowercase().starts_with("en"));
        self
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn index_path(&self) -> PathBuf {
        self.root.join("index.json")
    }

    fn snapshots_dir(&self) -> PathBuf {
        self.root.join("snapshots")
    }

    fn snapshot_path(&self, id: &str) -> PathBuf {
        self.snapshots_dir().join(format!("{id}.json"))
    }

    /// Lists snapshot metadata, newest first.
    pub fn list(&self) -> io::Result<Vec<SnapshotSummary>> {
        let path = self.index_path();
        let bytes = match fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        let mut list: Vec<SnapshotSummary> = serde_json::from_slice(&bytes).map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                localize(
                    self.english,
                    format!("historial corrupto ({}): {e}", path.display()),
                    format!("corrupt history ({}): {e}", path.display()),
                ),
            )
        })?;
        list.sort_by(|a, b| {
            b.saved_at_ms
                .cmp(&a.saved_at_ms)
                .then_with(|| b.id.cmp(&a.id))
        });
        Ok(list)
    }

    pub fn get(&self, id: &str) -> io::Result<Snapshot> {
        if !is_safe_id(id) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                localize(
                    self.english,
                    format!("id de snapshot inválido: {id}"),
                    format!("invalid snapshot id: {id}"),
                ),
            ));
        }
        let path = self.snapshot_path(id);
        let bytes = fs::read(&path)?;
        serde_json::from_slice(&bytes).map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                localize(
                    self.english,
                    format!("snapshot corrupto ({}): {e}", path.display()),
                    format!("corrupt snapshot ({}): {e}", path.display()),
                ),
            )
        })
    }

    /// Writes a snapshot (replacing the same id if present) and updates the index.
    pub fn save(&self, snapshot: &Snapshot) -> io::Result<SnapshotSummary> {
        if !is_safe_id(&snapshot.id) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                localize(
                    self.english,
                    format!("id de snapshot inválido: {}", snapshot.id),
                    format!("invalid snapshot id: {}", snapshot.id),
                ),
            ));
        }
        fs::create_dir_all(self.snapshots_dir())?;
        let bytes = serde_json::to_vec(snapshot)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("serialize: {e}")))?;
        write_atomic(&self.snapshot_path(&snapshot.id), &bytes)?;
        let summary = SnapshotSummary::from(snapshot);
        let mut index = self.list()?;
        index.retain(|s| s.id != summary.id);
        index.push(summary.clone());
        index.sort_by(|a, b| {
            b.saved_at_ms
                .cmp(&a.saved_at_ms)
                .then_with(|| b.id.cmp(&a.id))
        });
        let index_bytes = serde_json::to_vec_pretty(&index)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("serialize: {e}")))?;
        write_atomic(&self.index_path(), &index_bytes)?;
        Ok(summary)
    }

    pub fn delete(&self, id: &str) -> io::Result<bool> {
        if !is_safe_id(id) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                localize(
                    self.english,
                    format!("id de snapshot inválido: {id}"),
                    format!("invalid snapshot id: {id}"),
                ),
            ));
        }
        let index = self.list()?;
        let had_index = index.iter().any(|s| s.id == id);
        let path = self.snapshot_path(id);
        let had_file = match fs::remove_file(&path) {
            Ok(()) => true,
            Err(e) if e.kind() == io::ErrorKind::NotFound => false,
            Err(e) => return Err(e),
        };
        if had_index {
            let mut remaining = index;
            remaining.retain(|s| s.id != id);
            let bytes = serde_json::to_vec_pretty(&remaining).map_err(|e| {
                io::Error::new(io::ErrorKind::InvalidData, format!("serialize: {e}"))
            })?;
            write_atomic(&self.index_path(), &bytes)?;
        } else if had_file {
            // Orphan snapshot: leave the index untouched.
        }
        Ok(had_index || had_file)
    }

    /// Records a snapshot from the analysed contexts. Loading the exact same
    /// save file (same path, game date, file size, modification time and mods)
    /// again returns the existing snapshot instead of creating a duplicate. If
    /// the existing snapshot had no economy data and this pass does, it is
    /// upgraded in place.
    pub fn record(
        &self,
        source_path: &Path,
        war: &WarContext,
        economy: Option<&EconomyContext>,
    ) -> io::Result<RecordOutcome> {
        self.record_at(source_path, war, economy, unix_ms_now())
    }

    pub fn record_at(
        &self,
        source_path: &Path,
        war: &WarContext,
        economy: Option<&EconomyContext>,
        saved_at_ms: u64,
    ) -> io::Result<RecordOutcome> {
        let meta = source_meta(source_path);
        let source = source_path.to_string_lossy().to_string();
        let index = self.list()?;
        let mods = if war.mods.is_empty() && economy.is_some() {
            economy.map(|e| e.mods.clone()).unwrap_or_default()
        } else {
            war.mods.clone()
        };
        if let Some(existing) = index.iter().find(|s| {
            s.source_path == source
                && s.game_date == war.metadata.date
                && s.save_size == meta.size
                && s.save_modified_ms == meta.modified_ms
                && s.mods == mods
        }) {
            if economy.is_none() || (existing.has_economy && existing.has_evolution) {
                return Ok(RecordOutcome {
                    snapshot: existing.clone(),
                    created: false,
                    updated: false,
                });
            }
            // Upgrade an economy-less or pre-evolution snapshot in place.
            let mut upgraded = build_snapshot(
                existing.id.clone(),
                existing.saved_at_ms,
                source_path,
                war,
                economy,
            );
            upgraded.id = existing.id.clone();
            let summary = self.save(&upgraded)?;
            return Ok(RecordOutcome {
                snapshot: summary,
                created: false,
                updated: true,
            });
        }

        let mut id = format!("s{saved_at_ms}");
        if index.iter().any(|s| s.id == id) || self.snapshot_path(&id).exists() {
            let mut n = 2;
            loop {
                let candidate = format!("s{saved_at_ms}-{n}");
                if !index.iter().any(|s| s.id == candidate)
                    && !self.snapshot_path(&candidate).exists()
                {
                    id = candidate;
                    break;
                }
                n += 1;
            }
        }
        let snapshot = build_snapshot(id, saved_at_ms, source_path, war, economy);
        let summary = self.save(&snapshot)?;
        Ok(RecordOutcome {
            snapshot: summary,
            created: true,
            updated: false,
        })
    }
}

/// Snapshot ids become file names, so only allow a conservative alphabet.
fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!(
        "{}.tmp",
        path.extension().and_then(|e| e.to_str()).unwrap_or("tmp")
    ));
    fs::write(&tmp, bytes)?;
    match fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(first) => {
            // Windows can refuse to replace an existing file on some network
            // shares; remove the destination and retry once.
            let _ = fs::remove_file(path);
            fs::rename(&tmp, path).map_err(|_| first)
        }
    }
}

// ---------------------------------------------------------------------------
// Comparison
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TotalsComparison {
    pub has_economy_from: bool,
    pub has_economy_to: bool,
    pub gdp_from: f64,
    pub gdp_to: f64,
    pub gdp_delta: f64,
    pub population_from: i64,
    pub population_to: i64,
    pub population_delta: i64,
    pub gdp_per_capita_from: f64,
    pub gdp_per_capita_to: f64,
    pub gdp_per_capita_delta: f64,
    #[serde(default)]
    pub gdp_real_from: f64,
    #[serde(default)]
    pub gdp_real_to: f64,
    #[serde(default)]
    pub gdp_real_delta: f64,
    #[serde(default)]
    pub gdp_deflator_from: f64,
    #[serde(default)]
    pub gdp_deflator_to: f64,
    #[serde(default)]
    pub gdp_deflator_delta: f64,
    #[serde(default)]
    pub gdp_sectors_from: GdpSectors,
    #[serde(default)]
    pub gdp_sectors_to: GdpSectors,
    #[serde(default)]
    pub gdp_sectors_delta: GdpSectors,
    pub consumption_from: f64,
    pub consumption_to: f64,
    pub consumption_delta: f64,
    pub export_from: f64,
    pub export_to: f64,
    pub export_delta: f64,
    pub import_from: f64,
    pub import_to: f64,
    pub import_delta: f64,
    pub gold_income_from: i64,
    pub gold_income_to: i64,
    pub gold_income_delta: i64,
    pub world_avg_price_from: f64,
    pub world_avg_price_to: f64,
    pub world_avg_price_delta: f64,
    pub wars_from: usize,
    pub wars_to: usize,
    pub active_wars_from: usize,
    pub active_wars_to: usize,
    pub active_wars_delta: i64,
    pub battles_from: usize,
    pub battles_to: usize,
    pub battles_delta: i64,
    pub battle_losses_from: i64,
    pub battle_losses_to: i64,
    pub battle_losses_delta: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CountryDelta {
    pub tag: String,
    pub name: String,
    /// Original raw tag stored in the older snapshot, when present.
    #[serde(default)]
    pub from_tag: Option<String>,
    /// Original raw tag stored in the newer snapshot, when present.
    #[serde(default)]
    pub to_tag: Option<String>,
    /// Anchor tag of the lineage that resolved this row, if any.
    #[serde(default)]
    pub lineage: Option<String>,
    #[serde(default)]
    pub present_from: bool,
    #[serde(default)]
    pub present_to: bool,
    pub rank_from: Option<usize>,
    pub rank_to: Option<usize>,
    pub gdp_from: f64,
    pub gdp_to: f64,
    pub gdp_delta: f64,
    /// Percentage change in GDP; `None` when the baseline is 0 or missing.
    pub gdp_pct: Option<f64>,
    pub population_from: i64,
    pub population_to: i64,
    pub population_delta: i64,
    pub gdp_per_capita_from: f64,
    pub gdp_per_capita_to: f64,
    pub gdp_per_capita_delta: f64,
    #[serde(default)]
    pub gdp_real_from: f64,
    #[serde(default)]
    pub gdp_real_to: f64,
    #[serde(default)]
    pub gdp_real_delta: f64,
    #[serde(default)]
    pub gdp_deflator_from: f64,
    #[serde(default)]
    pub gdp_deflator_to: f64,
    #[serde(default)]
    pub gdp_sectors_from: GdpSectors,
    #[serde(default)]
    pub gdp_sectors_to: GdpSectors,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductDelta {
    pub name: String,
    pub display_name: String,
    pub category: String,
    #[serde(default)]
    pub present_from: bool,
    #[serde(default)]
    pub present_to: bool,
    pub price_from: f64,
    pub price_to: f64,
    pub price_delta: f64,
    /// Percentage change in price; `None` when the baseline price is 0 or missing.
    pub price_pct: Option<f64>,
    pub inflation_from: f64,
    pub inflation_to: f64,
    pub inflation_delta: f64,
    pub supply_from: f64,
    pub supply_to: f64,
    pub supply_delta: f64,
    pub demand_from: f64,
    pub demand_to: f64,
    pub demand_delta: f64,
    pub consumption_from: f64,
    pub consumption_to: f64,
    pub consumption_delta: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotComparison {
    pub from: SnapshotSummary,
    pub to: SnapshotSummary,
    /// Difference in days between the two in-game dates, when parseable.
    pub days_elapsed: Option<i64>,
    pub totals: TotalsComparison,
    pub countries: Vec<CountryDelta>,
    pub products: Vec<ProductDelta>,
    pub wars_started: Vec<SnapshotWar>,
    pub wars_ended: Vec<SnapshotWar>,
    pub wars_ongoing: Vec<SnapshotWar>,
    pub has_economy: bool,
    /// Anchor tags of lineages whose links affected either snapshot.
    #[serde(default)]
    pub applied_lineages: Vec<String>,
}

fn finite(n: f64) -> f64 {
    if n.is_finite() {
        n
    } else {
        0.0
    }
}

/// Falls back to nominal GDP for legacy snapshots without real GDP data.
pub(crate) fn effective_real(real: f64, nominal: f64) -> f64 {
    let real = finite(real);
    let nominal = finite(nominal);
    if real != 0.0 || nominal == 0.0 {
        real
    } else {
        nominal
    }
}

/// Falls back to 100 for legacy snapshots that only stored nominal GDP.
pub(crate) fn effective_deflator(deflator: f64, nominal: f64, real: f64) -> f64 {
    let deflator = finite(deflator);
    if deflator != 0.0 {
        deflator
    } else if nominal != 0.0 && real != 0.0 {
        nominal / real * 100.0
    } else {
        0.0
    }
}

fn pct_change(from: f64, to: f64, present_from: bool) -> Option<f64> {
    if !present_from || !from.is_finite() || !to.is_finite() || from == 0.0 {
        return None;
    }
    Some((to - from) / from.abs() * 100.0)
}

fn per_capita(summary: &EconomySummary) -> f64 {
    if summary.total_population > 0 {
        // Same scale as `EconomyCountry::gdp_per_capita`.
        summary.total_gdp / summary.total_population as f64 * 100000.0
    } else {
        0.0
    }
}

fn resolved_countries(
    snapshot: &Snapshot,
    lineages: &LineageData,
) -> BTreeMap<String, ResolvedCountry> {
    resolve_snapshot(snapshot, Some(lineages))
        .into_iter()
        .map(|r| (r.tag.clone(), r))
        .collect()
}

fn lineage_affects(snapshot: &Snapshot, lineages: &LineageData) -> bool {
    lineages
        .lineages
        .iter()
        .any(|l| !l.predecessors.is_empty() && l.predecessors.contains_key(&snapshot.id))
}

fn country_display_name(
    primary: Option<&ResolvedCountry>,
    fallback: Option<&ResolvedCountry>,
    tag: &str,
) -> String {
    let mut candidates = Vec::new();
    if let Some(c) = primary {
        candidates.push(c.name.as_str());
    }
    if let Some(c) = fallback {
        candidates.push(c.name.as_str());
    }
    for name in candidates {
        let name = name.trim();
        if !name.is_empty() && name != tag {
            return name.to_string();
        }
    }
    tag.to_string()
}

/// Compares two snapshots (`from` = older baseline, `to` = newer).
pub fn compare_snapshots(from: &Snapshot, to: &Snapshot) -> SnapshotComparison {
    compare_snapshots_with_lineages(from, to, &LineageData::default())
}

/// Compares two snapshots applying the stored lineage links: a predecessor tag
/// resolved to its lineage anchor in one snapshot is compared against the
/// anchor tag in the other, so the delta follows the same country.
pub fn compare_snapshots_with_lineages(
    from: &Snapshot,
    to: &Snapshot,
    lineages: &LineageData,
) -> SnapshotComparison {
    let from_eco = from.economy.as_ref();
    let to_eco = to.economy.as_ref();
    let from_sum = from_eco.map(|e| &e.summary);
    let to_sum = to_eco.map(|e| &e.summary);

    let from_resolved = resolved_countries(from, lineages);
    let to_resolved = resolved_countries(to, lineages);
    let from_lineage = lineage_affects(from, lineages);
    let to_lineage = lineage_affects(to, lineages);

    let resolved_totals = |map: &BTreeMap<String, ResolvedCountry>| {
        let mut gdp = 0.0f64;
        let mut gdp_real = 0.0f64;
        let mut sectors = GdpSectors::default();
        let mut pop = 0i64;
        let mut export = 0.0f64;
        let mut import = 0.0f64;
        let mut gold = 0i64;
        for resolved in map.values() {
            let c = &resolved.country;
            let nominal = finite(c.gdp);
            gdp += nominal;
            gdp_real += effective_real(c.gdp_real, nominal);
            sectors.add_assign(&c.gdp_sectors);
            pop += c.population;
            export += finite(c.exported);
            import += finite(c.imported);
            gold += c.gold_income;
        }
        (
            finite(gdp),
            finite(gdp_real),
            sectors,
            pop,
            finite(export),
            finite(import),
            gold,
        )
    };

    let (gdp_from, gdp_real_from, sectors_from, pop_from, exp_from, imp_from, gold_from) =
        if from_lineage {
            resolved_totals(&from_resolved)
        } else {
            let gdp = finite(from_sum.map(|s| s.total_gdp).unwrap_or(0.0));
            (
                gdp,
                effective_real(from_sum.map(|s| s.total_gdp_real).unwrap_or(0.0), gdp),
                from_sum.map(|s| s.gdp_sectors).unwrap_or_default(),
                from_sum.map(|s| s.total_population).unwrap_or(0),
                finite(from_sum.map(|s| s.total_export).unwrap_or(0.0)),
                finite(from_sum.map(|s| s.total_import).unwrap_or(0.0)),
                from_sum.map(|s| s.gold_income).unwrap_or(0),
            )
        };
    let (gdp_to, gdp_real_to, sectors_to, pop_to, exp_to, imp_to, gold_to) = if to_lineage {
        resolved_totals(&to_resolved)
    } else {
        let gdp = finite(to_sum.map(|s| s.total_gdp).unwrap_or(0.0));
        (
            gdp,
            effective_real(to_sum.map(|s| s.total_gdp_real).unwrap_or(0.0), gdp),
            to_sum.map(|s| s.gdp_sectors).unwrap_or_default(),
            to_sum.map(|s| s.total_population).unwrap_or(0),
            finite(to_sum.map(|s| s.total_export).unwrap_or(0.0)),
            finite(to_sum.map(|s| s.total_import).unwrap_or(0.0)),
            to_sum.map(|s| s.gold_income).unwrap_or(0),
        )
    };
    let deflator_from = effective_deflator(
        from_sum.map(|s| s.gdp_deflator).unwrap_or(0.0),
        gdp_from,
        gdp_real_from,
    );
    let deflator_to = effective_deflator(
        to_sum.map(|s| s.gdp_deflator).unwrap_or(0.0),
        gdp_to,
        gdp_real_to,
    );
    let per_capita_from = |gdp: f64, pop: i64| {
        if pop > 0 {
            gdp / pop as f64 * 100000.0
        } else {
            0.0
        }
    };
    let gpc_from = if from_lineage {
        per_capita_from(gdp_from, pop_from)
    } else {
        from_sum.map(per_capita).map(finite).unwrap_or(0.0)
    };
    let gpc_to = if to_lineage {
        per_capita_from(gdp_to, pop_to)
    } else {
        to_sum.map(per_capita).map(finite).unwrap_or(0.0)
    };
    let cons_from = finite(from_sum.map(|s| s.total_consumption).unwrap_or(0.0));
    let cons_to = finite(to_sum.map(|s| s.total_consumption).unwrap_or(0.0));
    let price_from = finite(from_sum.map(|s| s.world_avg_price).unwrap_or(0.0));
    let price_to = finite(to_sum.map(|s| s.world_avg_price).unwrap_or(0.0));

    let count_active = |s: &Snapshot| s.wars.iter().filter(|w| w.active).count();
    let count_battles = |s: &Snapshot| -> usize { s.wars.iter().map(|w| w.battles).sum() };
    let count_losses = |s: &Snapshot| -> i64 { s.wars.iter().map(|w| w.losses).sum() };

    let totals = TotalsComparison {
        has_economy_from: from_eco.is_some(),
        has_economy_to: to_eco.is_some(),
        gdp_from,
        gdp_to,
        gdp_delta: gdp_to - gdp_from,
        population_from: pop_from,
        population_to: pop_to,
        population_delta: pop_to - pop_from,
        gdp_per_capita_from: gpc_from,
        gdp_per_capita_to: gpc_to,
        gdp_per_capita_delta: gpc_to - gpc_from,
        gdp_real_from,
        gdp_real_to,
        gdp_real_delta: gdp_real_to - gdp_real_from,
        gdp_deflator_from: deflator_from,
        gdp_deflator_to: deflator_to,
        gdp_deflator_delta: deflator_to - deflator_from,
        gdp_sectors_from: sectors_from,
        gdp_sectors_to: sectors_to,
        gdp_sectors_delta: sectors_to.sub(&sectors_from),
        consumption_from: cons_from,
        consumption_to: cons_to,
        consumption_delta: cons_to - cons_from,
        export_from: exp_from,
        export_to: exp_to,
        export_delta: exp_to - exp_from,
        import_from: imp_from,
        import_to: imp_to,
        import_delta: imp_to - imp_from,
        gold_income_from: gold_from,
        gold_income_to: gold_to,
        gold_income_delta: gold_to - gold_from,
        world_avg_price_from: price_from,
        world_avg_price_to: price_to,
        world_avg_price_delta: price_to - price_from,
        wars_from: from.wars.len(),
        wars_to: to.wars.len(),
        active_wars_from: count_active(from),
        active_wars_to: count_active(to),
        active_wars_delta: count_active(to) as i64 - count_active(from) as i64,
        battles_from: count_battles(from),
        battles_to: count_battles(to),
        battles_delta: count_battles(to) as i64 - count_battles(from) as i64,
        battle_losses_from: count_losses(from),
        battle_losses_to: count_losses(to),
        battle_losses_delta: count_losses(to) - count_losses(from),
    };

    // --- Countries ---------------------------------------------------------
    let mut country_tags: BTreeSet<String> = BTreeSet::new();
    country_tags.extend(from_resolved.keys().cloned());
    country_tags.extend(to_resolved.keys().cloned());

    let mut countries: Vec<CountryDelta> = country_tags
        .into_iter()
        .map(|tag| {
            let a = from_resolved.get(&tag);
            let b = to_resolved.get(&tag);
            let gdp_from = finite(a.map(|r| r.country.gdp).unwrap_or(0.0));
            let gdp_to = finite(b.map(|r| r.country.gdp).unwrap_or(0.0));
            let gpc_from = finite(a.map(|r| r.country.gdp_per_capita).unwrap_or(0.0));
            let gpc_to = finite(b.map(|r| r.country.gdp_per_capita).unwrap_or(0.0));
            let gdp_real_from =
                effective_real(a.map(|r| r.country.gdp_real).unwrap_or(0.0), gdp_from);
            let gdp_real_to = effective_real(b.map(|r| r.country.gdp_real).unwrap_or(0.0), gdp_to);
            let deflator_from = effective_deflator(
                a.map(|r| r.country.gdp_deflator).unwrap_or(0.0),
                gdp_from,
                gdp_real_from,
            );
            let deflator_to = effective_deflator(
                b.map(|r| r.country.gdp_deflator).unwrap_or(0.0),
                gdp_to,
                gdp_real_to,
            );
            let sectors_from = a.map(|r| r.country.gdp_sectors).unwrap_or_default();
            let sectors_to = b.map(|r| r.country.gdp_sectors).unwrap_or_default();
            let pop_from = a.map(|r| r.country.population).unwrap_or(0);
            let pop_to = b.map(|r| r.country.population).unwrap_or(0);
            CountryDelta {
                name: country_display_name(b, a, &tag),
                from_tag: a.map(|r| r.original_tag.clone()),
                to_tag: b.map(|r| r.original_tag.clone()),
                lineage: b
                    .and_then(|r| r.lineage.clone())
                    .or_else(|| a.and_then(|r| r.lineage.clone())),
                present_from: a.is_some(),
                present_to: b.is_some(),
                rank_from: a.map(|r| r.country.rank),
                rank_to: b.map(|r| r.country.rank),
                gdp_from,
                gdp_to,
                gdp_delta: gdp_to - gdp_from,
                gdp_pct: pct_change(gdp_from, gdp_to, a.is_some()),
                population_from: pop_from,
                population_to: pop_to,
                population_delta: pop_to - pop_from,
                gdp_per_capita_from: gpc_from,
                gdp_per_capita_to: gpc_to,
                gdp_per_capita_delta: gpc_to - gpc_from,
                gdp_real_from,
                gdp_real_to,
                gdp_real_delta: gdp_real_to - gdp_real_from,
                gdp_deflator_from: deflator_from,
                gdp_deflator_to: deflator_to,
                gdp_sectors_from: sectors_from,
                gdp_sectors_to: sectors_to,
                tag,
            }
        })
        .collect();
    countries.sort_by(|a, b| {
        b.gdp_delta
            .abs()
            .partial_cmp(&a.gdp_delta.abs())
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.population_delta.abs().cmp(&a.population_delta.abs()))
            .then_with(|| a.tag.cmp(&b.tag))
    });

    // --- Products ----------------------------------------------------------
    let mut product_names: BTreeSet<String> = BTreeSet::new();
    if let Some(eco) = from_eco {
        product_names.extend(eco.products.iter().map(|p| p.name.clone()));
    }
    if let Some(eco) = to_eco {
        product_names.extend(eco.products.iter().map(|p| p.name.clone()));
    }
    let from_products: BTreeMap<&str, &SnapshotProduct> = from_eco
        .map(|e| e.products.iter().map(|p| (p.name.as_str(), p)).collect())
        .unwrap_or_default();
    let to_products: BTreeMap<&str, &SnapshotProduct> = to_eco
        .map(|e| e.products.iter().map(|p| (p.name.as_str(), p)).collect())
        .unwrap_or_default();
    let mut products: Vec<ProductDelta> = product_names
        .into_iter()
        .map(|name| {
            let a = from_products.get(name.as_str()).copied();
            let b = to_products.get(name.as_str()).copied();
            let price_from = finite(a.map(|p| p.price).unwrap_or(0.0));
            let price_to = finite(b.map(|p| p.price).unwrap_or(0.0));
            let inflation_from = finite(a.map(|p| p.inflation).unwrap_or(0.0));
            let inflation_to = finite(b.map(|p| p.inflation).unwrap_or(0.0));
            let supply_from = finite(a.map(|p| p.supply).unwrap_or(0.0));
            let supply_to = finite(b.map(|p| p.supply).unwrap_or(0.0));
            let demand_from = finite(a.map(|p| p.demand).unwrap_or(0.0));
            let demand_to = finite(b.map(|p| p.demand).unwrap_or(0.0));
            let consumption_from = finite(a.map(|p| p.consumption).unwrap_or(0.0));
            let consumption_to = finite(b.map(|p| p.consumption).unwrap_or(0.0));
            let display_name = b
                .map(|p| p.display_name.clone())
                .filter(|s| !s.trim().is_empty())
                .or_else(|| {
                    a.map(|p| p.display_name.clone())
                        .filter(|s| !s.trim().is_empty())
                })
                .unwrap_or_else(|| name.clone());
            let category = b
                .map(|p| p.category.clone())
                .or_else(|| a.map(|p| p.category.clone()))
                .unwrap_or_default();
            ProductDelta {
                name,
                display_name,
                category,
                present_from: a.is_some(),
                present_to: b.is_some(),
                price_from,
                price_to,
                price_delta: price_to - price_from,
                price_pct: pct_change(price_from, price_to, a.is_some()),
                inflation_from,
                inflation_to,
                inflation_delta: inflation_to - inflation_from,
                supply_from,
                supply_to,
                supply_delta: supply_to - supply_from,
                demand_from,
                demand_to,
                demand_delta: demand_to - demand_from,
                consumption_from,
                consumption_to,
                consumption_delta: consumption_to - consumption_from,
            }
        })
        .collect();
    products.sort_by(|a, b| {
        b.price_delta
            .abs()
            .partial_cmp(&a.price_delta.abs())
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                b.inflation_delta
                    .abs()
                    .partial_cmp(&a.inflation_delta.abs())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| a.name.cmp(&b.name))
    });

    // --- Wars --------------------------------------------------------------
    let from_wars: BTreeMap<String, &SnapshotWar> =
        from.wars.iter().map(|w| (w.key(), w)).collect();
    let to_wars: BTreeMap<String, &SnapshotWar> = to.wars.iter().map(|w| (w.key(), w)).collect();
    let mut wars_started = Vec::new();
    let mut wars_ended = Vec::new();
    let mut wars_ongoing = Vec::new();
    for (key, war) in &to_wars {
        match from_wars.get(key) {
            None => wars_started.push((*war).clone()),
            Some(prev) => {
                if war.active {
                    wars_ongoing.push((*war).clone());
                } else if prev.active {
                    wars_ended.push((*war).clone());
                }
            }
        }
    }
    for (key, war) in &from_wars {
        if !to_wars.contains_key(key) && war.active {
            wars_ended.push((*war).clone());
        }
    }
    let by_start = |a: &SnapshotWar, b: &SnapshotWar| {
        b.start_date
            .cmp(&a.start_date)
            .then_with(|| a.name.cmp(&b.name))
    };
    wars_started.sort_by(by_start);
    wars_ended.sort_by(by_start);
    wars_ongoing.sort_by(by_start);

    let mut applied: BTreeSet<String> = BTreeSet::new();
    for lineage in &lineages.lineages {
        if lineage.predecessors.is_empty() {
            continue;
        }
        if lineage.predecessors.contains_key(&from.id) || lineage.predecessors.contains_key(&to.id)
        {
            applied.insert(lineage.anchor_tag.to_ascii_uppercase());
        }
    }
    SnapshotComparison {
        from: SnapshotSummary::from(from),
        to: SnapshotSummary::from(to),
        days_elapsed: game_days_between(&from.game_date, &to.game_date),
        totals,
        countries,
        products,
        wars_started,
        wars_ended,
        wars_ongoing,
        has_economy: from_eco.is_some() && to_eco.is_some(),
        applied_lineages: applied.into_iter().collect(),
    }
}

/// Parses a Victoria II date (`"1868.3.14"`) into days since 1970-01-01.
pub fn game_date_to_days(date: &str) -> Option<i64> {
    let mut parts = date.trim().split('.');
    let y: i64 = parts.next()?.trim().parse().ok()?;
    let m: i64 = parts.next()?.trim().parse().ok()?;
    let d: i64 = parts.next()?.trim().parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || y <= 0 {
        return None;
    }
    Some(days_from_civil(y, m as u32, d as u32))
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Days elapsed between two in-game dates (positive when `to` is later).
pub fn game_days_between(from: &str, to: &str) -> Option<i64> {
    Some(game_date_to_days(to)? - game_date_to_days(from)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::CountryInfo;
    use crate::economy::{EconomyCountry, EconomyProduct, MilitaryStats, SocietyStats};
    use crate::model::{SaveMetadata, War};

    fn war(name: &str, attacker: &str, defender: &str, active: bool, start: &str) -> War {
        War {
            name: name.to_string(),
            active,
            original_attacker: attacker.to_string(),
            original_defender: defender.to_string(),
            attacker: attacker.to_string(),
            defender: defender.to_string(),
            action: if active {
                String::new()
            } else {
                "1840.6.1".to_string()
            },
            start_date: start.to_string(),
            end_date: if active {
                String::new()
            } else {
                "1840.6.1".to_string()
            },
            casus_belli: "conquest".to_string(),
            original_wargoal: Default::default(),
            joined_countries: Vec::new(),
            battles: if active {
                Vec::new()
            } else {
                vec![crate::model::Battle {
                    date: "1840.3.1".to_string(),
                    name: "Battle of Test".to_string(),
                    location: 1,
                    result: None,
                    battle_type: crate::model::BattleType::Land,
                    attacker: Default::default(),
                    defender: Default::default(),
                    total_losses: 500,
                }]
            },
            war_goals: Vec::new(),
        }
    }

    fn war_context(date: &str, wars: Vec<War>) -> WarContext {
        let mut countries = BTreeMap::new();
        for (tag, name) in [
            ("MEX", "México"),
            ("TEX", "Texas"),
            ("USA", "Estados Unidos"),
        ] {
            countries.insert(
                tag.to_string(),
                CountryInfo {
                    tag: tag.to_string(),
                    name: name.to_string(),
                    government: "republic".to_string(),
                    has_flag: true,
                },
            );
        }
        WarContext {
            metadata: SaveMetadata {
                date: date.to_string(),
                player: "MEX".to_string(),
                start_date: "1836.1.1".to_string(),
            },
            wars,
            countries,
            mods: vec!["MyMod".to_string()],
            save_mod: Some("MyMod".to_string()),
        }
    }

    fn economy_context(
        date: &str,
        countries: &[(&str, &str, usize, f64, i64, f64, f64)],
        products: &[(&str, &str, f64, f64)],
    ) -> EconomyContext {
        let mut total_gdp = 0.0;
        let mut total_pop = 0;
        let eco_countries = countries
            .iter()
            .map(|(tag, name, rank, gdp, population, exported, imported)| {
                total_gdp += gdp;
                total_pop += population;
                EconomyCountry {
                    tag: tag.to_string(),
                    name: name.to_string(),
                    government: "republic".to_string(),
                    has_flag: true,
                    rank: *rank,
                    gdp: *gdp,
                    gdp_real: *gdp,
                    gdp_real_per_capita: if *population > 0 {
                        gdp / *population as f64
                    } else {
                        0.0
                    },
                    gdp_deflator: if *gdp != 0.0 { 100.0 } else { 0.0 },
                    gdp_sectors: crate::economy::GdpSectors::default(),
                    gdp_per_capita: if *population > 0 {
                        gdp / *population as f64
                    } else {
                        0.0
                    },
                    gdp_part: 0.0,
                    population: *population,
                    employment_rgo: 0,
                    employment_factory: 0,
                    workforce_rgo: 0,
                    workforce_factory: 0,
                    unemployment_rgo: 0.0,
                    unemployment_factory: 0.0,
                    wages_rgo: 0.0,
                    wages_factory: 0.0,
                    gold_income: 10,
                    total_supply: 0.0,
                    sold: 0.0,
                    bought: 0.0,
                    exported: *exported,
                    imported: *imported,
                    storage: BTreeMap::new(),
                    society: SocietyStats::default(),
                    military: MilitaryStats::default(),
                    sphere_leader: None,
                    puppet_of: None,
                    substate_of: None,
                    capital: None,
                }
            })
            .collect();
        let eco_products = products
            .iter()
            .map(|(name, display, price, inflation)| EconomyProduct {
                name: name.to_string(),
                display_name: display.to_string(),
                category: "raw_material_goods".to_string(),
                color: [100, 150, 200],
                base_price: 2.0,
                price: *price,
                min_price: 0.0,
                max_price: 10.0,
                inflation: *inflation,
                overproduced: 0.0,
                supply: 100.0,
                consumption: 90.0,
                demand: 90.0,
                max_demand: 120.0,
                actual_supply: 95.0,
                trend: "UP".to_string(),
                price_change: 0.0,
                worldmarket_pool: 0.0,
                actual_sold_world: 0.0,
                value_added: 0.0,
                value_added_real: 0.0,
            })
            .collect();
        EconomyContext {
            metadata: SaveMetadata {
                date: date.to_string(),
                player: "MEX".to_string(),
                start_date: "1836.1.1".to_string(),
            },
            pop_count: 1000,
            summary: EconomySummary {
                total_gdp,
                total_population: total_pop,
                total_consumption: 50.0,
                total_export: 10.0,
                total_import: 5.0,
                gold_income: 20,
                world_avg_price: 2.5,
                ..Default::default()
            },
            countries: eco_countries,
            products: eco_products,
            spheres: Vec::new(),
            mods: vec!["MyMod".to_string()],
            save_mod: Some("MyMod".to_string()),
            culture_names: BTreeMap::new(),
            religion_names: BTreeMap::new(),
        }
    }

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "vic2_history_{tag}_{}_{}",
            std::process::id(),
            unix_ms_now()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn records_dedupes_lists_and_persists() {
        let root = temp_root("record");
        let saves = root.join("saves");
        fs::create_dir_all(&saves).unwrap();
        let save = saves.join("autosave.v2");
        fs::write(&save, b"date=\"1841.9.1\"").unwrap();

        let store = HistoryStore::new(root.join("history"));
        let war = war_context("1841.9.1", vec![war("W1", "MEX", "TEX", true, "1840.1.1")]);
        let eco = economy_context(
            "1841.9.1",
            &[
                ("MEX", "México", 1, 1000.0, 100, 20.0, 10.0),
                ("TEX", "Texas", 2, 500.0, 50, 5.0, 5.0),
            ],
            &[("timber", "Madera", 2.0, 5.0)],
        );

        let first = store.record_at(&save, &war, Some(&eco), 1_000).unwrap();
        assert!(first.created);
        assert_eq!(first.snapshot.total_gdp, 1500.0);
        assert_eq!(first.snapshot.active_wars, 1);
        assert_eq!(first.snapshot.player_name, "México");
        assert_eq!(first.snapshot.id, "s1000");

        // Same file + date + mods -> dedupe.
        let again = store.record_at(&save, &war, Some(&eco), 2_000).unwrap();
        assert!(!again.created);
        assert_eq!(again.snapshot.id, "s1000");
        assert_eq!(store.list().unwrap().len(), 1);

        // A new persistable store instance reads it back from disk.
        let reopened = HistoryStore::new(root.join("history"));
        let list = reopened.list().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].countries, 2);
        assert_eq!(list[0].products, 1);
        let loaded = reopened.get("s1000").unwrap();
        assert_eq!(loaded.game_date, "1841.9.1");
        assert_eq!(loaded.economy.as_ref().unwrap().countries.len(), 2);
        assert_eq!(loaded.country_names.get("USA").unwrap(), "Estados Unidos");

        // Invalid ids do not escape the snapshots folder.
        assert!(reopened.get("../index").is_err());

        // Delete removes both file and index entry.
        assert!(reopened.delete("s1000").unwrap());
        assert!(reopened.list().unwrap().is_empty());
        assert!(!reopened.delete("s1000").unwrap());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn upgrades_snapshot_without_economy() {
        let root = temp_root("upgrade");
        let save = root.join("save.v2");
        fs::create_dir_all(&root).unwrap();
        fs::write(&save, b"x").unwrap();
        let store = HistoryStore::new(root.join("history"));
        let war = war_context("1841.9.1", vec![]);
        let first = store.record_at(&save, &war, None, 1_000).unwrap();
        assert!(first.created);
        assert!(!first.snapshot.has_economy);
        assert_eq!(first.snapshot.countries, 3); // tags known from war context

        let eco = economy_context(
            "1841.9.1",
            &[("MEX", "México", 1, 1000.0, 100, 0.0, 0.0)],
            &[("timber", "Madera", 2.0, 0.0)],
        );
        let second = store.record_at(&save, &war, Some(&eco), 2_000).unwrap();
        assert!(!second.created);
        assert_eq!(second.snapshot.id, "s1000");
        assert!(second.snapshot.has_economy);
        assert_eq!(second.snapshot.countries, 1);
        assert_eq!(store.list().unwrap().len(), 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn compares_snapshots() {
        let mut root = temp_root("compare");
        fs::create_dir_all(&root).unwrap();
        root.push("history");
        let store = HistoryStore::new(&root);

        let war_a = war_context(
            "1841.1.1",
            vec![
                war("Old War", "MEX", "TEX", true, "1840.1.1"),
                war("Ended War", "USA", "TEX", true, "1839.1.1"),
            ],
        );
        let mut eco_a = economy_context(
            "1841.1.1",
            &[
                ("MEX", "México", 1, 1000.0, 100, 20.0, 10.0),
                ("TEX", "Texas", 2, 500.0, 50, 5.0, 5.0),
            ],
            &[("timber", "Madera", 2.0, 5.0), ("coffee", "Café", 1.5, 0.0)],
        );
        eco_a.summary.world_avg_price = 2.5;
        let a = build_snapshot("a".into(), 1000, Path::new("a.v2"), &war_a, Some(&eco_a));
        store.save(&a).unwrap();

        let war_b = war_context(
            "1842.2.11",
            vec![
                war("Old War", "MEX", "TEX", true, "1840.1.1"),
                war("Ended War", "USA", "TEX", false, "1839.1.1"),
                war("New War", "USA", "MEX", true, "1841.6.1"),
            ],
        );
        let mut eco_b = economy_context(
            "1842.2.11",
            &[
                ("MEX", "México", 1, 1200.0, 110, 25.0, 12.0),
                ("USA", "Estados Unidos", 2, 800.0, 80, 15.0, 2.0),
            ],
            &[
                ("timber", "Madera", 2.5, 25.0),
                ("coffee", "Café", 1.5, 0.0),
            ],
        );
        eco_b.summary.world_avg_price = 3.0;
        let b = build_snapshot("b".into(), 2000, Path::new("b.v2"), &war_b, Some(&eco_b));
        store.save(&b).unwrap();
        assert_eq!(store.list().unwrap().len(), 2);
        assert_eq!(store.list().unwrap()[0].id, "b");

        let a = store.get("a").unwrap();
        let b = store.get("b").unwrap();
        let cmp = compare_snapshots(&a, &b);
        assert_eq!(cmp.days_elapsed, Some(406));
        assert!((cmp.totals.gdp_delta - 500.0).abs() < 1e-9);
        assert_eq!(cmp.totals.population_delta, 40);
        assert!((cmp.totals.world_avg_price_delta - 0.5).abs() < 1e-9);
        assert_eq!(cmp.totals.active_wars_delta, 0);
        assert_eq!(cmp.wars_started.len(), 1);
        assert_eq!(cmp.wars_started[0].name, "New War");
        assert_eq!(cmp.wars_ended.len(), 1);
        assert_eq!(cmp.wars_ended[0].name, "Ended War");
        assert_eq!(cmp.wars_ongoing.len(), 1);
        assert_eq!(cmp.wars_ongoing[0].name, "Old War");

        // MEX grew by 200, TEX disappeared (-500), USA appeared (+800).
        let tex = cmp.countries.iter().find(|c| c.tag == "TEX").unwrap();
        assert!(tex.present_from && !tex.present_to);
        assert_eq!(tex.gdp_delta, -500.0);
        assert!(tex.gdp_pct.is_some());
        let usa = cmp.countries.iter().find(|c| c.tag == "USA").unwrap();
        assert!(!usa.present_from && usa.present_to);
        assert_eq!(usa.name, "Estados Unidos");
        assert!(usa.gdp_pct.is_none());
        let mex = cmp.countries.iter().find(|c| c.tag == "MEX").unwrap();
        assert!((mex.gdp_pct.unwrap() - 20.0).abs() < 1e-9);
        assert_eq!(mex.population_delta, 10);

        let timber = cmp.products.iter().find(|p| p.name == "timber").unwrap();
        assert_eq!(timber.display_name, "Madera");
        assert!((timber.price_delta - 0.5).abs() < 1e-9);
        assert!((timber.price_pct.unwrap() - 25.0).abs() < 1e-9);
        assert!((timber.inflation_delta - 20.0).abs() < 1e-9);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn parses_game_dates() {
        assert_eq!(game_date_to_days("1970.1.1"), Some(0));
        assert_eq!(game_days_between("1868.3.14", "1868.3.15"), Some(1));
        assert_eq!(game_days_between("1841.1.1", "1842.2.11"), Some(406));
        assert_eq!(game_date_to_days("bad"), None);
        assert_eq!(game_date_to_days("1868.13.1"), None);
    }
}
