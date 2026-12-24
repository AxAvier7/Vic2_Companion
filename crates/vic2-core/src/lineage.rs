//! Manual per-save predecessor links (lineages).
//!
//! A country can change its tag or name during a campaign (formables, events,
//! mods). Instead of guessing or merging tags automatically, the user can
//! assign for each stored snapshot at most one predecessor tag that represents
//! the same country in that save. Links are tied to concrete snapshot ids, so
//! another campaign or mod save never inherits them.
//!
//! The raw snapshots are never modified: resolution happens on read when the
//! evolution timeline or a comparison is built, and only one tag per lineage
//! and snapshot is ever counted.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::evolution::select_evolution_snapshots;
use crate::history::{HistoryStore, Snapshot, SnapshotCountry};

/// A country lineage anchored at its most recent tag.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Lineage {
    pub anchor_tag: String,
    /// Snapshot id -> predecessor tag. Empty when no predecessor is assigned.
    #[serde(default)]
    pub predecessors: BTreeMap<String, String>,
}

/// All persisted lineages. Kept in its own file, separate from snapshots.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LineageData {
    #[serde(default)]
    pub lineages: Vec<Lineage>,
}

impl LineageData {
    pub fn lineage(&self, anchor_tag: &str) -> Option<&Lineage> {
        let key = anchor_tag.trim();
        self.lineages
            .iter()
            .find(|l| l.anchor_tag.eq_ignore_ascii_case(key))
    }

    pub fn is_active(&self, anchor_tag: &str) -> bool {
        self.lineage(anchor_tag)
            .is_some_and(|l| !l.predecessors.is_empty())
    }

    pub fn active_anchors(&self) -> BTreeSet<String> {
        self.lineages
            .iter()
            .filter(|l| !l.predecessors.is_empty())
            .map(|l| l.anchor_tag.to_ascii_uppercase())
            .collect()
    }

    /// Normalises tags, removes empty lineages and merges duplicated anchors.
    pub fn normalize(&mut self) {
        let mut merged: BTreeMap<String, Lineage> = BTreeMap::new();
        for mut lineage in self.lineages.drain(..) {
            lineage.anchor_tag = lineage.anchor_tag.trim().to_ascii_uppercase();
            if lineage.anchor_tag.is_empty() {
                continue;
            }
            let anchor = lineage.anchor_tag.clone();
            let mut predecessors = BTreeMap::new();
            for (snapshot_id, tag) in lineage.predecessors {
                let snapshot_id = snapshot_id.trim().to_string();
                let tag = tag.trim().to_ascii_uppercase();
                if snapshot_id.is_empty() || tag.is_empty() || tag == anchor {
                    continue;
                }
                predecessors.insert(snapshot_id, tag);
            }
            match merged.get_mut(&anchor) {
                Some(existing) => existing.predecessors.extend(predecessors),
                None => {
                    merged.insert(
                        anchor.clone(),
                        Lineage {
                            anchor_tag: anchor,
                            predecessors,
                        },
                    );
                }
            }
        }
        self.lineages = merged
            .into_values()
            .filter(|l| !l.predecessors.is_empty())
            .collect();
    }

    /// Drops links pointing to snapshot ids that no longer exist. Returns true
    /// when anything changed.
    pub fn remove_snapshot(&mut self, snapshot_id: &str) -> bool {
        let mut changed = false;
        for lineage in &mut self.lineages {
            if lineage.predecessors.remove(snapshot_id).is_some() {
                changed = true;
            }
        }
        let before = self.lineages.len();
        self.lineages.retain(|l| !l.predecessors.is_empty());
        changed || before != self.lineages.len()
    }
}

/// File-backed lineage store (`lineages.json` inside the app data folder).
#[derive(Debug, Clone)]
pub struct LineageStore {
    path: PathBuf,
    english: bool,
}

fn wants_english(locale: Option<&str>) -> bool {
    locale.is_some_and(|value| value.trim().to_ascii_lowercase().starts_with("en"))
}

fn localize(english: bool, es: impl Into<String>, en: impl Into<String>) -> String {
    if english {
        en.into()
    } else {
        es.into()
    }
}

impl LineageStore {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            english: false,
        }
    }

    /// Selects the language of user-facing store errors (English when `locale`
    /// starts with `en`, Spanish otherwise).
    pub fn localized(mut self, locale: Option<&str>) -> Self {
        self.english = wants_english(locale);
        self
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> io::Result<LineageData> {
        let bytes = match fs::read(&self.path) {
            Ok(b) => b,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(LineageData::default()),
            Err(e) => return Err(e),
        };
        let mut data: LineageData = serde_json::from_slice(&bytes).map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                localize(
                    self.english,
                    format!("linajes corruptos ({}): {e}", self.path.display()),
                    format!("corrupt lineages ({}): {e}", self.path.display()),
                ),
            )
        })?;
        data.normalize();
        Ok(data)
    }

    pub fn save(&self, data: &LineageData) -> io::Result<()> {
        let mut clean = data.clone();
        clean.normalize();
        let bytes = serde_json::to_vec_pretty(&clean)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("serialize: {e}")))?;
        write_atomic(&self.path, &bytes)
    }

    /// Assigns (`Some`) or clears (`None`) the predecessor of `anchor_tag` for
    /// one snapshot, validating the invariant and persisting the result.
    pub fn set_predecessor(
        &self,
        history: &HistoryStore,
        anchor_tag: &str,
        snapshot_id: &str,
        predecessor_tag: Option<&str>,
    ) -> io::Result<LineageData> {
        let mut data = self.load()?;
        apply_predecessor(history, &mut data, anchor_tag, snapshot_id, predecessor_tag)?;
        self.save(&data)?;
        Ok(data)
    }

    /// Assigns or clears one predecessor and, when assigning, automatically
    /// extends the predecessor tag to every earlier or later save where the
    /// anchor tag is absent, the predecessor tag exists and no explicit
    /// different predecessor is already stored. Returns the refreshed data
    /// and how many extra snapshots were filled.
    pub fn set_predecessor_and_fill(
        &self,
        history: &HistoryStore,
        anchor_tag: &str,
        snapshot_id: &str,
        predecessor_tag: Option<&str>,
    ) -> io::Result<(LineageData, usize)> {
        self.set_predecessor_and_fill_localized(
            history,
            anchor_tag,
            snapshot_id,
            predecessor_tag,
            None,
        )
    }

    /// Localized variant of [`Self::set_predecessor_and_fill`] for the UI.
    pub fn set_predecessor_and_fill_localized(
        &self,
        history: &HistoryStore,
        anchor_tag: &str,
        snapshot_id: &str,
        predecessor_tag: Option<&str>,
        locale: Option<&str>,
    ) -> io::Result<(LineageData, usize)> {
        let english = wants_english(locale);
        let mut data = self.load()?;
        apply_predecessor_with_english(
            history,
            &mut data,
            anchor_tag,
            snapshot_id,
            predecessor_tag,
            english,
        )?;
        self.save(&data)?;
        let applied = match predecessor_tag.map(str::trim).filter(|s| !s.is_empty()) {
            Some(tag) => self.fill_predecessor_with_english(history, anchor_tag, tag, english)?,
            None => 0,
        };
        Ok((self.load()?, applied))
    }

    /// Assigns `predecessor_tag` to every save where the anchor tag is absent,
    /// the predecessor is present and no valid predecessor is already stored.
    /// Saves conflicting with another lineage are skipped. Returns the number
    /// of snapshots updated.
    pub fn fill_predecessor(
        &self,
        history: &HistoryStore,
        anchor_tag: &str,
        predecessor_tag: &str,
    ) -> io::Result<usize> {
        self.fill_predecessor_with_english(history, anchor_tag, predecessor_tag, false)
    }

    fn fill_predecessor_with_english(
        &self,
        history: &HistoryStore,
        anchor_tag: &str,
        predecessor_tag: &str,
        english: bool,
    ) -> io::Result<usize> {
        let (snapshots, _, _) = select_evolution_snapshots(history)?;
        let mut data = self.load()?;
        let anchor = anchor_tag.trim().to_ascii_uppercase();
        let predecessor = predecessor_tag.trim().to_ascii_uppercase();
        if anchor.is_empty() || predecessor.is_empty() {
            return Err(invalid(localize(
                english,
                "Indica el tag actual y el predecesor.",
                "Enter the current tag and the predecessor.",
            )));
        }
        if predecessor == anchor {
            return Err(invalid(localize(
                english,
                format!("El predecesor debe tener un tag distinto al actual ({anchor})."),
                format!(
                    "The predecessor must have a tag different from the current one ({anchor})."
                ),
            )));
        }
        let mut changed = 0usize;
        for snapshot in &snapshots {
            let raw = economy_tags(snapshot);
            if raw.contains(&anchor) || !raw.contains(&predecessor) {
                continue;
            }
            let existing = data
                .lineage(&anchor)
                .and_then(|l| l.predecessors.get(&snapshot.id))
                .cloned();
            if let Some(tag) = existing {
                if tag != anchor && tag != predecessor && raw.contains(&tag) {
                    // Keep an explicit valid predecessor assigned in this save.
                    continue;
                }
                if tag == predecessor {
                    continue;
                }
            }
            if apply_predecessor_with_english(
                history,
                &mut data,
                &anchor,
                &snapshot.id,
                Some(&predecessor),
                english,
            )
            .is_ok()
            {
                changed += 1;
            }
        }
        if changed > 0 {
            self.save(&data)?;
        }
        Ok(changed)
    }

    /// Removes every predecessor link of one anchor lineage.
    pub fn clear_lineage(&self, anchor_tag: &str) -> io::Result<LineageData> {
        let mut data = self.load()?;
        let key = anchor_tag.trim();
        data.lineages
            .retain(|l| !l.anchor_tag.eq_ignore_ascii_case(key));
        data.normalize();
        self.save(&data)?;
        Ok(data)
    }

    /// Removes links referencing a snapshot that was deleted. Returns true if
    /// the persisted file changed.
    pub fn remove_snapshot(&self, snapshot_id: &str) -> io::Result<bool> {
        let mut data = self.load()?;
        if !data.remove_snapshot(snapshot_id) {
            return Ok(false);
        }
        self.save(&data)?;
        Ok(true)
    }

    /// Builds the lineage editor view for an anchor tag (or the latest
    /// snapshot's player country when `anchor_tag` is `None`).
    pub fn view(
        &self,
        history: &HistoryStore,
        anchor_tag: Option<&str>,
    ) -> io::Result<LineageView> {
        let data = self.load()?;
        lineage_view(history, &data, anchor_tag)
    }

    /// Localized variant of [`Self::view`] for the UI.
    pub fn view_localized(
        &self,
        history: &HistoryStore,
        anchor_tag: Option<&str>,
        locale: Option<&str>,
    ) -> io::Result<LineageView> {
        let data = self.load()?;
        lineage_view_localized(history, &data, anchor_tag, locale)
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let tmp = path.with_extension(format!(
        "{}.tmp",
        path.extension().and_then(|e| e.to_str()).unwrap_or("tmp")
    ));
    fs::write(&tmp, bytes)?;
    match fs::rename(&tmp, path) {
        Ok(()) => Ok(()),
        Err(first) => {
            let _ = fs::remove_file(path);
            fs::rename(&tmp, path).map_err(|_| first)
        }
    }
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}

fn economy_tags(snapshot: &Snapshot) -> BTreeSet<String> {
    snapshot
        .economy
        .as_ref()
        .map(|eco| eco.countries.iter().map(|c| c.tag.clone()).collect())
        .unwrap_or_default()
}

/// Checks that `predecessor` can represent `anchor` in one snapshot:
/// - the anchor tag must be absent from that snapshot,
/// - the predecessor must exist in it and differ from the anchor,
/// - the raw predecessor tag cannot already be claimed by another lineage
///   (either because that lineage's anchor is present, or because its stored
///   predecessor claims it in a save lacking its own anchor).
fn validate_predecessor_assignment(
    data: &LineageData,
    snapshot: &Snapshot,
    anchor: &str,
    predecessor: &str,
    english: bool,
) -> io::Result<()> {
    let Some(eco) = snapshot.economy.as_ref() else {
        return Err(invalid(localize(
            english,
            "Ese snapshot no tiene análisis económico; no se puede asignar un predecesor.",
            "That snapshot has no economic analysis; no predecessor can be assigned.",
        )));
    };
    if !eco.countries.iter().any(|c| c.tag == predecessor) {
        return Err(invalid(localize(
            english,
            format!("El país {predecessor} no está presente en esa save."),
            format!("Country {predecessor} is not present in that save."),
        )));
    }
    let raw_tags = economy_tags(snapshot);
    if raw_tags.contains(anchor) {
        return Err(invalid(localize(
            english,
            format!(
                "El tag {anchor} de esa save ya existe en la propia save; no se puede elegir predecesor ahí. Elige una save donde falte {anchor}."
            ),
            format!(
                "Tag {anchor} already exists in that save; no predecessor can be chosen there. Choose a save where {anchor} is missing."
            ),
        )));
    }

    for other in &data.lineages {
        if other.anchor_tag == anchor || other.predecessors.is_empty() {
            continue;
        }
        if other.anchor_tag == predecessor {
            // The predecessor exists in this save, so this other lineage's
            // anchor is present and represents itself (its own stored link is
            // ignored): the raw tag cannot be taken by another lineage.
            return Err(invalid(localize(
                english,
                format!(
                    "El tag {predecessor} de esa save pertenece al linaje de {predecessor}; no puede ser predecesor de {anchor}."
                ),
                format!(
                    "Tag {predecessor} in that save belongs to the {predecessor} lineage; it cannot be a predecessor of {anchor}."
                ),
            )));
        }
        if other
            .predecessors
            .get(&snapshot.id)
            .is_some_and(|p| p == predecessor)
            && !raw_tags.contains(&other.anchor_tag)
        {
            // The other lineage's anchor is absent, so its valid stored
            // predecessor claims this raw tag in this save.
            return Err(invalid(localize(
                english,
                format!(
                    "El país {predecessor} de esa save ya está asignado como predecesor de {}.",
                    other.anchor_tag
                ),
                format!(
                    "Country {predecessor} in that save is already assigned as a predecessor of {}.",
                    other.anchor_tag
                ),
            )));
        }
    }
    Ok(())
}

/// Applies a predecessor change to an in-memory data set, enforcing:
/// - one predecessor per lineage/snapshot (map key),
/// - a predecessor can only be assigned when the current anchor tag is absent
///   from that snapshot,
/// - the predecessor exists in that snapshot's economy and differs from the
///   current tag,
/// - a raw tag in a snapshot cannot be effectively claimed by two lineages.
pub fn apply_predecessor(
    history: &HistoryStore,
    data: &mut LineageData,
    anchor_tag: &str,
    snapshot_id: &str,
    predecessor_tag: Option<&str>,
) -> io::Result<()> {
    apply_predecessor_with_english(
        history,
        data,
        anchor_tag,
        snapshot_id,
        predecessor_tag,
        false,
    )
}

fn apply_predecessor_with_english(
    history: &HistoryStore,
    data: &mut LineageData,
    anchor_tag: &str,
    snapshot_id: &str,
    predecessor_tag: Option<&str>,
    english: bool,
) -> io::Result<()> {
    let anchor = anchor_tag.trim().to_ascii_uppercase();
    if anchor.is_empty() {
        return Err(invalid(localize(
            english,
            "Indica el tag del país actual del linaje.",
            "Enter the tag of the lineage's current country.",
        )));
    }
    let snapshot_id = snapshot_id.trim();
    if snapshot_id.is_empty() {
        return Err(invalid(localize(
            english,
            "Indica el snapshot de la save.",
            "Specify the save's snapshot.",
        )));
    }
    data.normalize();

    match predecessor_tag {
        Some(raw) => {
            let predecessor = raw.trim().to_ascii_uppercase();
            if predecessor.is_empty() {
                return Err(invalid(localize(
                    english,
                    "El tag del predecesor está vacío.",
                    "The predecessor tag is empty.",
                )));
            }
            if predecessor == anchor {
                return Err(invalid(localize(
                    english,
                    format!("El predecesor debe tener un tag distinto al actual ({anchor})."),
                    format!(
                        "The predecessor must have a tag different from the current one ({anchor})."
                    ),
                )));
            }
            let snapshot = history.get(snapshot_id)?;
            validate_predecessor_assignment(data, &snapshot, &anchor, &predecessor, english)?;
            let entry = match data.lineages.iter_mut().find(|l| l.anchor_tag == anchor) {
                Some(lineage) => lineage,
                None => {
                    data.lineages.push(Lineage {
                        anchor_tag: anchor.clone(),
                        predecessors: BTreeMap::new(),
                    });
                    data.lineages.last_mut().expect("lineage just pushed")
                }
            };
            entry
                .predecessors
                .insert(snapshot_id.to_string(), predecessor);
        }
        None => {
            if let Some(lineage) = data.lineages.iter_mut().find(|l| l.anchor_tag == anchor) {
                lineage.predecessors.remove(snapshot_id);
            }
        }
    }
    data.normalize();
    Ok(())
}

/// One raw snapshot country resolved to its effective lineage tag.
#[derive(Debug, Clone)]
pub struct ResolvedCountry {
    /// Effective target tag (the lineage anchor when a lineage claims it).
    pub tag: String,
    /// Original tag stored in the snapshot.
    pub original_tag: String,
    pub name: String,
    /// Anchor tag of the lineage that claims this raw country, if any.
    pub lineage: Option<String>,
    /// Country data with `tag` already replaced by the effective tag.
    pub country: SnapshotCountry,
}

/// Resolves the countries of one snapshot using the stored lineage links.
/// Raw snapshots are untouched and each effective tag appears at most once.
pub fn resolve_snapshot(
    snapshot: &Snapshot,
    lineages: Option<&LineageData>,
) -> Vec<ResolvedCountry> {
    let Some(eco) = snapshot.economy.as_ref() else {
        return Vec::new();
    };
    let mut data = lineages.cloned().unwrap_or_default();
    data.normalize();
    let active = data.active_anchors();
    if active.is_empty() {
        return eco
            .countries
            .iter()
            .map(|c| ResolvedCountry {
                tag: c.tag.clone(),
                original_tag: c.tag.clone(),
                name: c.name.clone(),
                lineage: None,
                country: c.clone(),
            })
            .collect();
    }
    let raw_tags = economy_tags(snapshot);

    // Intended effective raw tag per active lineage anchor. When the anchor
    // tag already exists in this snapshot, it represents itself and any stored
    // predecessor is ignored (predecessors are only for saves lacking it).
    let mut effective: BTreeMap<String, Option<String>> = BTreeMap::new();
    for anchor in &active {
        let Some(lineage) = data.lineage(anchor) else {
            continue;
        };
        if raw_tags.contains(anchor) {
            effective.insert(anchor.clone(), Some(anchor.clone()));
            continue;
        }
        let pred = lineage
            .predecessors
            .get(&snapshot.id)
            .filter(|p| p.as_str() != anchor.as_str() && raw_tags.contains(p.as_str()))
            .cloned();
        effective.insert(anchor.clone(), pred);
    }

    // Raw tag -> claiming anchor. Self claims first so a country's own lineage
    // is never stolen by a conflicting predecessor link.
    let mut claims: BTreeMap<String, String> = BTreeMap::new();
    for anchor in &active {
        if effective.get(anchor).and_then(|v| v.as_deref()) == Some(anchor.as_str()) {
            claims.insert(anchor.clone(), anchor.clone());
        }
    }
    for anchor in &active {
        if let Some(pred) = effective.get(anchor).and_then(|v| v.as_deref()) {
            if pred == anchor.as_str() {
                continue;
            }
            claims
                .entry(pred.to_string())
                .or_insert_with(|| anchor.clone());
        }
    }

    let mut out = Vec::new();
    for c in &eco.countries {
        if let Some(target) = claims.get(&c.tag) {
            let mut country = c.clone();
            country.tag = target.clone();
            out.push(ResolvedCountry {
                tag: target.clone(),
                original_tag: c.tag.clone(),
                name: c.name.clone(),
                lineage: Some(target.clone()),
                country,
            });
        } else {
            out.push(ResolvedCountry {
                tag: c.tag.clone(),
                original_tag: c.tag.clone(),
                name: c.name.clone(),
                lineage: None,
                country: c.clone(),
            });
        }
    }
    out
}

/// Effective tag that represents a raw tag (e.g. the player tag) in a
/// snapshot after applying the lineage links.
pub fn effective_tag_of_raw(snapshot: &Snapshot, lineages: &LineageData, raw_tag: &str) -> String {
    let raw = raw_tag.trim().to_ascii_uppercase();
    if raw.is_empty() {
        return raw;
    }
    let resolved = resolve_snapshot(snapshot, Some(lineages));
    if let Some(entry) = resolved.iter().find(|r| r.original_tag == raw) {
        return entry.tag.clone();
    }
    raw
}

/// Effective raw tag representing `anchor` in one snapshot, without applying
/// conflicts with other lineages (used by the editor view and breakdowns).
pub fn effective_tag_for(
    snapshot: &Snapshot,
    lineages: &LineageData,
    anchor: &str,
) -> Option<String> {
    let anchor = anchor.trim().to_ascii_uppercase();
    let raw = economy_tags(snapshot);
    if raw.contains(&anchor) {
        return Some(anchor);
    }
    if let Some(lineage) = lineages.lineage(&anchor) {
        if let Some(pred) = lineage.predecessors.get(&snapshot.id) {
            if pred != &anchor && raw.contains(pred) {
                return Some(pred.clone());
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Editor view and suggestions
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LineageCountryOption {
    pub tag: String,
    pub name: String,
    pub rank: usize,
    pub gdp: f64,
    pub population: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LineageSuggestion {
    pub tag: String,
    pub name: String,
    pub score: f64,
    pub reasons: Vec<String>,
    pub gdp: f64,
    pub population: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LineageSnapshotView {
    pub snapshot_id: String,
    pub game_date: String,
    pub player: String,
    pub player_name: String,
    pub anchor_present: bool,
    pub anchor_name: String,
    pub assigned_predecessor: Option<String>,
    /// Stored link that cannot be used (anchor present or predecessor missing).
    #[serde(default)]
    pub ignored_predecessor: Option<String>,
    pub effective_tag: Option<String>,
    /// False when the current anchor tag exists in this save.
    #[serde(default)]
    pub can_assign: bool,
    pub suggestions: Vec<LineageSuggestion>,
    pub countries: Vec<LineageCountryOption>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LineageView {
    pub anchor_tag: String,
    pub anchor_name: String,
    pub anchor_aliases: Vec<String>,
    pub anchor_present_anywhere: bool,
    pub previous_tags: Vec<String>,
    pub has_links: bool,
    pub snapshots: Vec<LineageSnapshotView>,
    pub warnings: Vec<String>,
    /// Historical names observed per raw tag in the timeline (for searching).
    pub aliases: BTreeMap<String, Vec<String>>,
}

fn push_name(map: &mut BTreeMap<String, Vec<String>>, tag: &str, name: &str) {
    let name = name.trim();
    if name.is_empty() || name == tag {
        return;
    }
    let entry = map.entry(tag.to_string()).or_default();
    if !entry.iter().any(|n| n == name) {
        entry.push(name.to_string());
    }
}

fn latest_name(map: &BTreeMap<String, Vec<String>>, tag: &str) -> String {
    map.get(tag)
        .and_then(|names| names.last())
        .cloned()
        .unwrap_or_else(|| tag.to_string())
}

fn normalize_text(text: &str) -> String {
    let mut out = String::new();
    let mut last_space = true;
    for ch in text.to_lowercase().chars() {
        let mapped = match ch {
            'á' | 'à' | 'ä' | 'â' => Some('a'),
            'é' | 'è' | 'ë' | 'ê' => Some('e'),
            'í' | 'ì' | 'ï' | 'î' => Some('i'),
            'ó' | 'ò' | 'ö' | 'ô' => Some('o'),
            'ú' | 'ù' | 'ü' | 'û' => Some('u'),
            'ñ' => Some('n'),
            'ç' => Some('c'),
            c if c.is_alphanumeric() => Some(c),
            _ => None,
        };
        match mapped {
            Some(c) => {
                out.push(c);
                last_space = false;
            }
            None => {
                if !last_space && !out.is_empty() {
                    out.push(' ');
                    last_space = true;
                }
            }
        }
    }
    out.trim().to_string()
}

fn name_tokens(name: &str) -> BTreeSet<String> {
    const STOP: &[&str] = &[
        "de",
        "del",
        "la",
        "el",
        "los",
        "las",
        "y",
        "of",
        "the",
        "reino",
        "kingdom",
        "imperio",
        "empire",
        "republica",
        "republic",
        "estado",
        "state",
        "gran",
        "great",
    ];
    normalize_text(name)
        .split_whitespace()
        .filter(|t| !t.is_empty() && !STOP.contains(t))
        .map(str::to_string)
        .collect()
}

fn name_similarity(a: &str, b: &str) -> f64 {
    let na = normalize_text(a);
    let nb = normalize_text(b);
    if na.is_empty() || nb.is_empty() {
        return 0.0;
    }
    if na == nb {
        return 1.0;
    }
    if na.contains(&nb) || nb.contains(&na) {
        return 0.85;
    }
    let ta = name_tokens(a);
    let tb = name_tokens(b);
    if ta.is_empty() || tb.is_empty() {
        return 0.0;
    }
    let inter = ta.intersection(&tb).count();
    let union = ta.union(&tb).count();
    if union == 0 {
        0.0
    } else {
        inter as f64 / union as f64
    }
}

fn best_name_similarity(candidate_names: &[String], anchor_names: &[String]) -> f64 {
    let mut best = 0.0f64;
    for a in candidate_names {
        for b in anchor_names {
            best = best.max(name_similarity(a, b));
        }
    }
    best
}

fn ratio_sim(a: f64, b: f64) -> Option<f64> {
    if a.is_finite() && b.is_finite() && a > 0.0 && b > 0.0 {
        Some(a.min(b) / a.max(b))
    } else {
        None
    }
}

fn country_by_tag<'a>(snapshot: &'a Snapshot, tag: &str) -> Option<&'a SnapshotCountry> {
    snapshot
        .economy
        .as_ref()
        .and_then(|eco| eco.countries.iter().find(|c| c.tag == tag))
}

fn find_anchor_reference<'a>(
    snapshots: &'a [Snapshot],
    index: usize,
    anchor: &str,
) -> Option<(usize, &'a SnapshotCountry)> {
    if let Some(c) = country_by_tag(&snapshots[index], anchor) {
        return Some((index, c));
    }
    for (j, snapshot) in snapshots.iter().enumerate().skip(index + 1) {
        if let Some(c) = country_by_tag(snapshot, anchor) {
            return Some((j, c));
        }
    }
    for (j, snapshot) in snapshots.iter().enumerate().take(index).rev() {
        if let Some(c) = country_by_tag(snapshot, anchor) {
            return Some((j, c));
        }
    }
    None
}

fn provider_names(map: &BTreeMap<String, Vec<String>>, tag: &str) -> Vec<String> {
    let mut names = map.get(tag).cloned().unwrap_or_default();
    if !names.iter().any(|n| n == tag) {
        names.push(tag.to_string());
    }
    names
}

fn suggestions_for(
    snapshots: &[Snapshot],
    index: usize,
    anchor: &str,
    anchor_names: &[String],
    raw_aliases: &BTreeMap<String, Vec<String>>,
    excluded: &BTreeSet<String>,
    english: bool,
) -> Vec<LineageSuggestion> {
    let snapshot = &snapshots[index];
    let Some(eco) = snapshot.economy.as_ref() else {
        return Vec::new();
    };
    let prev = index.checked_sub(1).map(|i| &snapshots[i]);
    let next = snapshots.get(index + 1);
    let snapshot_player = snapshot.player.trim().to_ascii_uppercase();
    let next_player = next
        .map(|s| s.player.trim().to_ascii_uppercase())
        .unwrap_or_default();
    let prev_player = prev
        .map(|s| s.player.trim().to_ascii_uppercase())
        .unwrap_or_default();
    let anchor_ref = find_anchor_reference(snapshots, index, anchor);
    // Only snapshots with an analysed economy can show a country as absent.
    let next_tags = next.and_then(|s| s.economy.as_ref().map(|_| economy_tags(s)));

    let mut out: Vec<LineageSuggestion> = Vec::new();
    for c in &eco.countries {
        let tag = c.tag.as_str();
        if tag == anchor || excluded.contains(tag) {
            continue;
        }
        let mut score = 0.0f64;
        let mut reasons: Vec<String> = Vec::new();

        // 1. Player tag changes between consecutive saves / same player tag.
        if snapshot_player == tag {
            score += 60.0;
            let prev_differs = prev.is_some() && prev_player != snapshot_player;
            let next_differs = next.is_some() && next_player != snapshot_player;
            if next.is_some() && next_player == anchor {
                score += 40.0;
                reasons.push(localize(
                    english,
                    format!(
                        "Era el país jugado en esta save y el tag jugado pasa a {anchor} en la siguiente ({})",
                        next.map(|s| s.game_date.as_str()).unwrap_or("")
                    ),
                    format!(
                        "Was the played country in this save and the played tag becomes {anchor} in the next one ({})",
                        next.map(|s| s.game_date.as_str()).unwrap_or("")
                    ),
                ));
            } else if prev_differs || next_differs {
                score += 15.0;
                let mut parts = Vec::new();
                if let Some(p) = prev {
                    parts.push(format!("{} ({})", p.player, p.game_date));
                }
                parts.push(format!("{tag} ({})", snapshot.game_date));
                if let Some(n) = next {
                    parts.push(format!("{} ({})", n.player, n.game_date));
                }
                reasons.push(localize(
                    english,
                    format!(
                        "El tag del país jugado cambia entre saves consecutivas: {}",
                        parts.join(" → ")
                    ),
                    format!(
                        "The played country tag changes between consecutive saves: {}",
                        parts.join(" → ")
                    ),
                ));
            } else {
                reasons.push(localize(
                    english,
                    format!("Era el país jugado en esta save ({tag})"),
                    format!("Was the played country in this save ({tag})"),
                ));
            }
        }

        // 2. Present in this save, absent in the next one.
        if let Some(next_tags) = &next_tags {
            if !next_tags.contains(tag) {
                score += 25.0;
                reasons.push(localize(
                    english,
                    format!(
                        "Presente en esta save y ausente en la siguiente ({})",
                        next.map(|s| s.game_date.as_str()).unwrap_or("")
                    ),
                    format!(
                        "Present in this save and absent in the next one ({})",
                        next.map(|s| s.game_date.as_str()).unwrap_or("")
                    ),
                ));
            }
        }

        // 3. Name similarity with the current country.
        let candidate_names = provider_names(raw_aliases, tag);
        let sim = best_name_similarity(&candidate_names, anchor_names);
        if sim >= 0.45 {
            score += sim * 35.0;
            let anchor_display = anchor_names.first().map(String::as_str).unwrap_or(anchor);
            reasons.push(localize(
                english,
                format!("Nombre parecido al actual: {} ~ {}", c.name, anchor_display),
                format!(
                    "Similar name to the current one: {} ~ {}",
                    c.name, anchor_display
                ),
            ));
        }

        // 4. Size continuity with the anchor country on its nearest save.
        if let Some((ref_index, reference)) = anchor_ref {
            let mut sims = Vec::new();
            if let Some(sim) = ratio_sim(c.gdp, reference.gdp) {
                sims.push(sim);
            }
            if let Some(sim) = ratio_sim(c.population as f64, reference.population as f64) {
                sims.push(sim);
            }
            let has_army = snapshot.has_evolution && snapshots[ref_index].has_evolution;
            if has_army {
                if let Some(sim) =
                    ratio_sim(c.military.army_strength, reference.military.army_strength)
                {
                    sims.push(sim);
                }
            }
            if !sims.is_empty() {
                let avg = sims.iter().sum::<f64>() / sims.len() as f64;
                if avg >= 0.5 {
                    score += avg * 30.0;
                    let date = snapshots[ref_index].game_date.as_str();
                    let pct = avg * 100.0;
                    reasons.push(localize(
                        english,
                        format!(
                            "Tamaño continuo respecto a {anchor} en {date} (PIB/población/ejército, {pct:.0} % de similitud)"
                        ),
                        format!(
                            "Continuity in size with {anchor} in {date} (GDP/population/army, {pct:.0}% similarity)"
                        ),
                    ));
                }
            }
        }

        if score > 0.0 && !reasons.is_empty() {
            out.push(LineageSuggestion {
                tag: tag.to_string(),
                name: if c.name.trim().is_empty() {
                    tag.to_string()
                } else {
                    c.name.clone()
                },
                score,
                reasons,
                gdp: c.gdp,
                population: c.population,
            });
        }
    }

    out.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                b.gdp
                    .partial_cmp(&a.gdp)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| a.tag.cmp(&b.tag))
    });
    out.truncate(5);
    out
}

/// Builds the per-save lineage editor view (state, suggestions and every
/// country present in each save for the free selector).
pub fn lineage_view(
    history: &HistoryStore,
    lineages: &LineageData,
    anchor_tag: Option<&str>,
) -> io::Result<LineageView> {
    lineage_view_localized(history, lineages, anchor_tag, None)
}

/// Localized variant of [`lineage_view`] for the UI.
pub fn lineage_view_localized(
    history: &HistoryStore,
    lineages: &LineageData,
    anchor_tag: Option<&str>,
    locale: Option<&str>,
) -> io::Result<LineageView> {
    let english = wants_english(locale);
    let (snapshots, _, _) = select_evolution_snapshots(history)?;
    if snapshots.is_empty() {
        return Err(invalid(localize(
            english,
            "No hay snapshots con análisis económico en el historial.",
            "There are no snapshots with economic analysis in history.",
        )));
    }
    let mut data = lineages.clone();
    data.normalize();

    let anchor = match anchor_tag.map(str::trim).filter(|s| !s.is_empty()) {
        Some(tag) => tag.to_ascii_uppercase(),
        None => {
            let latest = snapshots.last().ok_or_else(|| {
                invalid(localize(
                    english,
                    "No hay snapshots con análisis económico en el historial.",
                    "There are no snapshots with economic analysis in history.",
                ))
            })?;
            let raw_player = latest.player.trim().to_ascii_uppercase();
            if raw_player.is_empty() {
                return Err(invalid(localize(
                    english,
                    "No se pudo determinar el país actual del linaje.",
                    "Could not determine the lineage's current country.",
                )));
            }
            effective_tag_of_raw(latest, &data, &raw_player)
        }
    };

    // Historical names per raw tag across the timeline.
    let mut raw_aliases: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for snapshot in &snapshots {
        if let Some(eco) = &snapshot.economy {
            for c in &eco.countries {
                push_name(&mut raw_aliases, &c.tag, &c.name);
            }
        }
    }
    let anchor_names = provider_names(&raw_aliases, &anchor);
    let anchor_name = latest_name(&raw_aliases, &anchor);
    let anchor_aliases = raw_aliases.get(&anchor).cloned().unwrap_or_default();

    let mut previous_tags: BTreeSet<String> = BTreeSet::new();
    if let Some(lineage) = data.lineage(&anchor) {
        for tag in lineage.predecessors.values() {
            if tag != &anchor {
                previous_tags.insert(tag.clone());
            }
        }
    }
    let previous_tags: Vec<String> = previous_tags.into_iter().collect();
    let has_links = !previous_tags.is_empty();
    let stored_missing = data.lineage(&anchor).cloned().unwrap_or_default();

    let mut warnings = Vec::new();
    let mut anchor_present_anywhere = false;
    let mut snapshot_views = Vec::with_capacity(snapshots.len());

    for (index, snapshot) in snapshots.iter().enumerate() {
        let Some(eco) = snapshot.economy.as_ref() else {
            continue;
        };
        let raw_tags = economy_tags(snapshot);
        let anchor_present = raw_tags.contains(&anchor);
        if anchor_present {
            anchor_present_anywhere = true;
        }
        let anchor_country_name = country_by_tag(snapshot, &anchor)
            .map(|c| c.name.clone())
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| anchor.clone());

        let stored = stored_missing.predecessors.get(&snapshot.id).cloned();
        let mut assigned = None;
        let mut ignored = None;
        if let Some(tag) = stored {
            if anchor_present {
                warnings.push(localize(
                    english,
                    format!(
                        "{}: el tag actual {anchor} ya existe en esta save; no se permite elegir predecesor y el vínculo guardado {tag} se ignora.",
                        snapshot.game_date
                    ),
                    format!(
                        "{}: the current tag {anchor} already exists in this save; choosing a predecessor is not allowed and the stored link {tag} is ignored.",
                        snapshot.game_date
                    ),
                ));
                ignored = Some(tag);
            } else if tag == anchor || !raw_tags.contains(&tag) {
                warnings.push(localize(
                    english,
                    format!(
                        "{}: el predecesor guardado {tag} no existe en esa save; se ignora.",
                        snapshot.game_date
                    ),
                    format!(
                        "{}: the stored predecessor {tag} does not exist in that save; it is ignored.",
                        snapshot.game_date
                    ),
                ));
                ignored = Some(tag);
            } else {
                assigned = Some(tag);
            }
        }
        let can_assign = !anchor_present;
        let effective = effective_tag_for(snapshot, &data, &anchor);

        // Raw tags claimed by other lineages cannot be picked for this one.
        let mut excluded: BTreeSet<String> = BTreeSet::new();
        if let Some(tag) = &assigned {
            excluded.insert(tag.clone());
        }
        let resolved_here = resolve_snapshot(snapshot, Some(&data));
        for entry in &resolved_here {
            if let Some(owner) = &entry.lineage {
                if owner != &anchor {
                    excluded.insert(entry.original_tag.clone());
                }
            }
        }

        let mut countries: Vec<LineageCountryOption> = eco
            .countries
            .iter()
            .map(|c| LineageCountryOption {
                tag: c.tag.clone(),
                name: if c.name.trim().is_empty() {
                    c.tag.clone()
                } else {
                    c.name.clone()
                },
                rank: c.rank,
                gdp: c.gdp,
                population: c.population,
            })
            .collect();
        countries.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.tag.cmp(&b.tag))
        });

        let suggestions = if can_assign {
            suggestions_for(
                &snapshots,
                index,
                &anchor,
                &anchor_names,
                &raw_aliases,
                &excluded,
                english,
            )
        } else {
            Vec::new()
        };

        snapshot_views.push(LineageSnapshotView {
            snapshot_id: snapshot.id.clone(),
            game_date: snapshot.game_date.clone(),
            player: snapshot.player.clone(),
            player_name: snapshot.player_name.clone(),
            anchor_present,
            anchor_name: anchor_country_name,
            assigned_predecessor: assigned,
            ignored_predecessor: ignored,
            effective_tag: effective,
            can_assign,
            suggestions,
            countries,
        });
    }

    Ok(LineageView {
        anchor_tag: anchor,
        anchor_name,
        anchor_aliases,
        anchor_present_anywhere,
        previous_tags,
        has_links,
        snapshots: snapshot_views,
        warnings,
        aliases: raw_aliases,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::{CountryInfo, WarContext};
    use crate::economy::{
        EconomyContext, EconomyCountry, EconomySummary, MilitaryStats, SocietyStats,
    };
    use crate::evolution::{
        build_evolution_with_lineages, evolution_countries_csv,
        evolution_country_breakdown_with_lineages,
    };
    use crate::history::{build_snapshot, compare_snapshots_with_lineages, unix_ms_now};
    use crate::model::SaveMetadata;
    use std::path::Path;

    fn temp_root(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "vic2_lineage_{name}_{}_{}",
            std::process::id(),
            unix_ms_now()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn country(tag: &str, name: &str, gdp: f64, population: i64, army: i64) -> EconomyCountry {
        EconomyCountry {
            tag: tag.to_string(),
            name: name.to_string(),
            gdp,
            gdp_per_capita: if population > 0 {
                gdp / population as f64 * 100000.0
            } else {
                0.0
            },
            population,
            exported: 1.0,
            imported: 1.0,
            gold_income: 2,
            society: SocietyStats::default(),
            military: MilitaryStats {
                army_brigades: army,
                army_strength: army as f64 * 3000.0,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    fn snapshot(id: &str, date: &str, player: &str, countries: Vec<EconomyCountry>) -> Snapshot {
        let total_gdp: f64 = countries.iter().map(|c| c.gdp).sum();
        let total_population: i64 = countries.iter().map(|c| c.population).sum();
        let mut names = BTreeMap::new();
        for c in &countries {
            names.insert(c.tag.clone(), c.name.clone());
        }
        let war = WarContext {
            metadata: SaveMetadata {
                date: date.to_string(),
                player: player.to_string(),
                start_date: "1836.1.1".to_string(),
            },
            wars: Vec::new(),
            countries: BTreeMap::from([(
                player.to_string(),
                CountryInfo {
                    tag: player.to_string(),
                    name: names.get(player).cloned().unwrap_or_default(),
                    government: "monarchy".to_string(),
                    has_flag: true,
                },
            )]),
            mods: vec!["TestMod".to_string()],
            save_mod: Some("TestMod".to_string()),
        };
        let eco = EconomyContext {
            metadata: war.metadata.clone(),
            pop_count: 10,
            summary: EconomySummary {
                total_gdp,
                total_population,
                ..Default::default()
            },
            countries,
            products: Vec::new(),
            spheres: Vec::new(),
            mods: war.mods.clone(),
            save_mod: war.save_mod.clone(),
            culture_names: BTreeMap::new(),
            religion_names: BTreeMap::new(),
        };
        build_snapshot(id.into(), 1000, Path::new("test.v2"), &war, Some(&eco))
    }

    fn store_with_snapshots(name: &str, snaps: Vec<Snapshot>) -> (PathBuf, HistoryStore) {
        let root = temp_root(name);
        let history = HistoryStore::new(root.join("history"));
        for s in snaps {
            history.save(&s).unwrap();
        }
        (root, history)
    }

    #[test]
    fn store_persists_and_cleans_links() {
        let (root, history) = store_with_snapshots(
            "persist",
            vec![
                snapshot(
                    "s1",
                    "1840.1.1",
                    "PRU",
                    vec![country("PRU", "Prusia", 100.0, 100, 2)],
                ),
                snapshot(
                    "s2",
                    "1850.1.1",
                    "GER",
                    vec![country("GER", "Alemania", 200.0, 200, 4)],
                ),
            ],
        );
        let path = root.join("lineages.json");
        let store = LineageStore::new(&path);
        assert!(store.load().unwrap().lineages.is_empty());

        // Predecessor must exist, differ from anchor and not clash.
        assert!(store
            .set_predecessor(&history, "GER", "s1", Some("GER"))
            .is_err());
        assert!(store
            .set_predecessor(&history, "GER", "s1", Some("NOPE"))
            .is_err());
        let data = store
            .set_predecessor(&history, "GER", "s1", Some("PRU"))
            .unwrap();
        assert_eq!(data.lineage("GER").unwrap().predecessors["s1"], "PRU");
        assert_eq!(
            store.load().unwrap().lineage("GER").unwrap().predecessors["s1"],
            "PRU"
        );

        // Another lineage cannot claim PRU in the same snapshot.
        assert!(store
            .set_predecessor(&history, "OTHER", "s1", Some("PRU"))
            .is_err());

        // Clearing one snapshot keeps the rest consistent.
        let cleared = store.set_predecessor(&history, "GER", "s1", None).unwrap();
        assert!(cleared.lineages.is_empty());

        // Snapshot deletion removes orphan links.
        store
            .set_predecessor(&history, "GER", "s1", Some("PRU"))
            .unwrap();
        assert!(store.remove_snapshot("s1").unwrap());
        assert!(store.load().unwrap().lineages.is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn anchor_present_blocks_predecessors_and_ignores_stored_links() {
        let (root, history) = store_with_snapshots(
            "anchor_present",
            vec![
                snapshot(
                    "s1",
                    "1840.1.1",
                    "PRU",
                    vec![
                        country("PRU", "Prusia", 100.0, 100, 2),
                        country("GER", "Alemania", 50.0, 50, 1),
                    ],
                ),
                snapshot(
                    "s2",
                    "1850.1.1",
                    "GER",
                    vec![country("GER", "Alemania", 200.0, 200, 4)],
                ),
            ],
        );
        let lineages = LineageData {
            lineages: vec![Lineage {
                anchor_tag: "GER".to_string(),
                predecessors: BTreeMap::from([("s1".to_string(), "PRU".to_string())]),
            }],
        };
        let s1 = history.get("s1").unwrap();
        let resolved = resolve_snapshot(&s1, Some(&lineages));
        // GER exists in s1, so it self-represents and PRU stays independent.
        assert_eq!(resolved.len(), 2);
        let ger = resolved.iter().find(|r| r.tag == "GER").unwrap();
        assert_eq!(ger.original_tag, "GER");
        assert_eq!(ger.country.gdp, 50.0);
        let pru = resolved.iter().find(|r| r.tag == "PRU").unwrap();
        assert_eq!(pru.original_tag, "PRU");

        let store = LineageStore::new(root.join("lineages.json"));
        let err = store
            .set_predecessor(&history, "GER", "s1", Some("PRU"))
            .unwrap_err();
        assert!(err.to_string().contains("ya existe"));

        let view = lineage_view(&history, &lineages, Some("GER")).unwrap();
        assert!(view.has_links);
        assert_eq!(view.previous_tags, vec!["PRU".to_string()]);
        let first = &view.snapshots[0];
        assert!(first.anchor_present);
        assert!(!first.can_assign);
        assert_eq!(first.assigned_predecessor, None);
        assert_eq!(first.ignored_predecessor.as_deref(), Some("PRU"));
        assert_eq!(first.effective_tag.as_deref(), Some("GER"));
        assert!(first.suggestions.is_empty());
        assert!(view
            .warnings
            .iter()
            .any(|w| w.contains("ya existe") && w.contains("ignora")));
        assert!(!view.snapshots[1].can_assign);
        assert_eq!(view.snapshots[1].effective_tag.as_deref(), Some("GER"));
        // Free selector still lists every country of the save.
        assert!(first.countries.iter().any(|c| c.tag == "GER"));
        assert!(first.countries.iter().any(|c| c.tag == "PRU"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn suggests_player_change_absence_name_and_size() {
        let (root, history) = store_with_snapshots(
            "suggest",
            vec![
                snapshot(
                    "s1",
                    "1840.1.1",
                    "PRU",
                    vec![
                        country("PRU", "Prusia", 100.0, 100, 2),
                        country("BAV", "Baviera", 10.0, 20, 1),
                    ],
                ),
                snapshot(
                    "s2",
                    "1850.1.1",
                    "GER",
                    vec![country("GER", "Alemania", 110.0, 105, 2)],
                ),
            ],
        );
        let view = lineage_view(&history, &LineageData::default(), Some("GER")).unwrap();
        let first = &view.snapshots[0];
        let pru = first
            .suggestions
            .iter()
            .find(|s| s.tag == "PRU")
            .expect("PRU suggested");
        assert!(pru.reasons.iter().any(|r| r.contains("país jugado")));
        assert!(pru
            .reasons
            .iter()
            .any(|r| r.contains("ausente en la siguiente")));
        assert!(pru.reasons.iter().any(|r| r.contains("Tamaño continuo")));
        assert!(pru.score > 100.0);
        assert!(first.can_assign);
        assert!(first.suggestions.iter().all(|s| s.tag != "GER"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn assigning_predecessor_auto_fills_earlier_and_later_compatible_saves() {
        let (root, history) = store_with_snapshots(
            "fill",
            vec![
                snapshot(
                    "s0",
                    "1830.1.1",
                    "PRU",
                    vec![
                        country("PRU", "Prusia", 80.0, 80, 2),
                        country("BAV", "Baviera", 8.0, 10, 1),
                    ],
                ),
                snapshot(
                    "s1",
                    "1840.1.1",
                    "PRU",
                    vec![
                        country("PRU", "Prusia", 100.0, 100, 2),
                        country("BAV", "Baviera", 10.0, 20, 1),
                    ],
                ),
                snapshot(
                    "s2",
                    "1850.1.1",
                    "PRU",
                    vec![
                        country("PRU", "Prusia", 120.0, 110, 2),
                        country("BAV", "Baviera", 12.0, 22, 1),
                    ],
                ),
                snapshot(
                    "s3",
                    "1860.1.1",
                    "GER",
                    vec![
                        country("GER", "Alemania", 200.0, 200, 4),
                        country("PRU", "Prusia", 30.0, 40, 1),
                    ],
                ),
                snapshot(
                    "s4",
                    "1870.1.1",
                    "PRU",
                    vec![
                        country("PRU", "Prusia", 35.0, 45, 1),
                        country("BAV", "Baviera", 14.0, 24, 1),
                    ],
                ),
            ],
        );
        let store = LineageStore::new(root.join("lineages.json"));
        // An explicit different predecessor must be preserved.
        store
            .set_predecessor(&history, "GER", "s2", Some("BAV"))
            .unwrap();

        let (data, applied) = store
            .set_predecessor_and_fill(&history, "GER", "s1", Some("PRU"))
            .unwrap();
        assert_eq!(applied, 2);
        let links = &data.lineage("GER").unwrap().predecessors;
        assert_eq!(links.get("s0").map(String::as_str), Some("PRU"));
        assert_eq!(links.get("s1").map(String::as_str), Some("PRU"));
        assert_eq!(links.get("s2").map(String::as_str), Some("BAV"));
        assert!(!links.contains_key("s3"));
        assert_eq!(links.get("s4").map(String::as_str), Some("PRU"));

        let view = store.view(&history, Some("GER")).unwrap();
        let assigned: Vec<_> = view
            .snapshots
            .iter()
            .map(|s| (s.game_date.as_str(), s.assigned_predecessor.as_deref()))
            .collect();
        assert_eq!(
            assigned,
            vec![
                ("1830.1.1", Some("PRU")),
                ("1840.1.1", Some("PRU")),
                ("1850.1.1", Some("BAV")),
                ("1860.1.1", None),
                ("1870.1.1", Some("PRU")),
            ]
        );
        // The save where the anchor tag exists is never assigned a predecessor.
        assert!(!view.snapshots[3].can_assign);
        assert_eq!(store.fill_predecessor(&history, "GER", "PRU").unwrap(), 0);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn comparison_uses_predecessor_delta() {
        let s1 = snapshot(
            "s1",
            "1840.1.1",
            "PRU",
            vec![
                country("PRU", "Prusia", 100.0, 100, 2),
                country("FRA", "Francia", 80.0, 90, 2),
            ],
        );
        let s2 = snapshot(
            "s2",
            "1850.1.1",
            "GER",
            vec![
                country("GER", "Alemania", 200.0, 200, 4),
                country("PRU", "Prusia", 30.0, 20, 1),
                country("FRA", "Francia", 100.0, 100, 3),
            ],
        );
        let lineages = LineageData {
            lineages: vec![Lineage {
                anchor_tag: "GER".to_string(),
                predecessors: BTreeMap::from([("s1".to_string(), "PRU".to_string())]),
            }],
        };
        let cmp = compare_snapshots_with_lineages(&s1, &s2, &lineages);
        let ger = cmp
            .countries
            .iter()
            .find(|c| c.tag == "GER")
            .expect("GER lineage row");
        assert_eq!(ger.from_tag.as_deref(), Some("PRU"));
        assert_eq!(ger.to_tag.as_deref(), Some("GER"));
        assert_eq!(ger.lineage.as_deref(), Some("GER"));
        assert_eq!(ger.gdp_from, 100.0);
        assert_eq!(ger.gdp_to, 200.0);
        assert_eq!(ger.gdp_delta, 100.0);
        // PRU is still present in the later save, so it keeps its own row there.
        let pru = cmp.countries.iter().find(|c| c.tag == "PRU").unwrap();
        assert!(!pru.present_from);
        assert!(pru.present_to);
        assert!(cmp.applied_lineages.contains(&"GER".to_string()));
    }

    #[test]
    fn evolution_applies_lineage_and_keeps_names_and_tags() {
        let (root, history) = store_with_snapshots(
            "evolution",
            vec![
                snapshot(
                    "s1",
                    "1840.1.1",
                    "PRU",
                    vec![
                        country("PRU", "Prusia", 100.0, 100, 2),
                        country("FRA", "Francia", 80.0, 90, 2),
                    ],
                ),
                snapshot(
                    "s2",
                    "1850.1.1",
                    "GER",
                    vec![
                        country("GER", "Alemania", 200.0, 200, 4),
                        country("FRA", "Francia", 100.0, 100, 3),
                    ],
                ),
            ],
        );
        let lineages = LineageData {
            lineages: vec![Lineage {
                anchor_tag: "GER".to_string(),
                predecessors: BTreeMap::from([("s1".to_string(), "PRU".to_string())]),
            }],
        };
        let ctx = build_evolution_with_lineages(&history, &lineages).unwrap();
        let ger = ctx.countries.iter().find(|c| c.tag == "GER").unwrap();
        assert!(ctx.countries.iter().all(|c| c.tag != "PRU"));
        assert_eq!(ger.gdp, vec![Some(100.0), Some(200.0)]);
        assert_eq!(ger.population, vec![Some(100.0), Some(200.0)]);
        assert_eq!(ger.original_tags[0].as_deref(), Some("PRU"));
        assert_eq!(ger.original_tags[1].as_deref(), Some("GER"));
        assert_eq!(ger.lineage.as_deref(), Some("GER"));
        assert_eq!(ger.name, "Alemania");
        assert!(ger.aliases.iter().any(|n| n == "Prusia"));
        assert!(ger.aliases.iter().any(|n| n == "Alemania"));
        // World totals count only the chosen predecessor, never both tags.
        assert_eq!(ctx.world.gdp, vec![Some(180.0), Some(300.0)]);
        assert_eq!(ctx.world.population, vec![Some(190.0), Some(300.0)]);
        assert_eq!(ctx.points[0].player_effective, "GER");
        assert_eq!(ctx.points[1].player_effective, "GER");

        let breakdown =
            evolution_country_breakdown_with_lineages(&history, "GER", &lineages).unwrap();
        assert_eq!(breakdown.population, vec![Some(100.0), Some(200.0)]);
        assert_eq!(breakdown.name, "Alemania");

        let csv = evolution_countries_csv(&ctx);
        assert!(csv.contains("1840.1.1,Alemania,GER,PRU,GER,100,"));
        assert!(csv.contains("1850.1.1,Alemania,GER,GER,GER,200,"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_duplicate_predecessor_claims_and_clears_links() {
        let (root, history) = store_with_snapshots(
            "clear",
            vec![snapshot(
                "s1",
                "1840.1.1",
                "PRU",
                vec![
                    country("PRU", "Prusia", 100.0, 100, 2),
                    country("BAV", "Baviera", 10.0, 20, 1),
                ],
            )],
        );
        let store = LineageStore::new(root.join("lineages.json"));
        store
            .set_predecessor(&history, "GER", "s1", Some("PRU"))
            .unwrap();
        let err = store
            .set_predecessor(&history, "XYZ", "s1", Some("PRU"))
            .unwrap_err();
        assert!(err.to_string().contains("predecesor de GER"));
        let cleared = store.set_predecessor(&history, "GER", "s1", None).unwrap();
        assert!(cleared.lineages.is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn present_other_anchor_ignores_its_link_but_blocks_stealing_its_tag() {
        let (root, history) = store_with_snapshots(
            "conflict_rules",
            vec![
                snapshot(
                    "s0",
                    "1830.1.1",
                    "XXX",
                    vec![country("XXX", "Equis", 10.0, 10, 1)],
                ),
                snapshot(
                    "s1",
                    "1840.1.1",
                    "PRU",
                    vec![
                        country("PRU", "Prusia", 100.0, 100, 2),
                        country("BAV", "Baviera", 10.0, 20, 1),
                    ],
                ),
            ],
        );
        // BAV lineage has a stored predecessor PRU, but BAV itself is present
        // in s1, so that stored link is ignored and PRU is free there.
        let mut data = LineageData::default();
        data.lineages.push(Lineage {
            anchor_tag: "BAV".to_string(),
            predecessors: BTreeMap::from([("s1".to_string(), "PRU".to_string())]),
        });
        let store = LineageStore::new(root.join("lineages.json"));
        store.save(&data).unwrap();
        store
            .set_predecessor(&history, "GER", "s1", Some("PRU"))
            .unwrap();
        let resolved = resolve_snapshot(&history.get("s1").unwrap(), Some(&store.load().unwrap()));
        let ger = resolved
            .iter()
            .find(|r| r.tag == "GER")
            .expect("GER resolved");
        assert_eq!(ger.original_tag, "PRU");
        let bav = resolved.iter().find(|r| r.tag == "BAV").expect("BAV self");
        assert_eq!(bav.original_tag, "BAV");

        // A lineage anchored at PRU itself is active (it has a link in s0);
        // in s1 PRU exists, so it self-represents and cannot be stolen.
        store.clear_lineage("GER").unwrap();
        store.clear_lineage("BAV").unwrap();
        store
            .set_predecessor(&history, "PRU", "s0", Some("XXX"))
            .unwrap();
        let err = store
            .set_predecessor(&history, "GER", "s1", Some("PRU"))
            .unwrap_err();
        assert!(err.to_string().contains("pertenece al linaje de PRU"));
        let _ = fs::remove_dir_all(&root);
    }
}
