//! Batch analysis of a folder of Victoria II saves into the history store.
//!
//! Each `.v2` directly inside the folder is analysed with the active game/mod
//! configuration and recorded as a history snapshot. Failures are reported per
//! file and never abort the rest of the folder.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::config::GameConfig;
use crate::context::analyze_wars_with;
use crate::context::WarContext;
use crate::economy::{analyze_economy_with, EconomyContext};
use crate::history::{game_date_to_days, HistoryStore, RecordOutcome, SnapshotSummary};
use crate::localisation::load_country_names;
use crate::mods::resolve_mods;
use crate::save::SaveFile;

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

/// Result for one save file found during a folder scan.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderSaveOutcome {
    pub path: String,
    pub file_name: String,
    /// `created`, `updated`, `unchanged` or `error`.
    pub status: String,
    pub game_date: String,
    pub player: String,
    pub player_name: String,
    pub snapshot_id: Option<String>,
    pub error: Option<String>,
}

/// Summary of a folder scan, with one outcome per `.v2` file found.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderScanReport {
    pub folder: String,
    pub files: usize,
    pub created: usize,
    pub updated: usize,
    pub unchanged: usize,
    pub failed: usize,
    pub snapshots: Vec<FolderSaveOutcome>,
}

/// One `.v2` file found in a folder before choosing which saves to analyse.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderSaveCandidate {
    pub path: String,
    pub file_name: String,
    pub modified_ms: Option<u64>,
    pub size: u64,
    pub game_date: String,
    pub start_date: String,
    pub player: String,
    pub player_name: String,
    pub mods: Vec<String>,
    pub save_mod: Option<String>,
    /// True when an up-to-date snapshot (with economy and evolution data)
    /// already exists for this file in the history.
    pub recorded: bool,
    pub snapshot_id: Option<String>,
    pub error: Option<String>,
}

/// Listing of the `.v2` files directly inside a folder.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderSaveListing {
    pub folder: String,
    pub files: usize,
    pub saves: Vec<FolderSaveCandidate>,
}

fn file_meta(path: &Path) -> (u64, Option<u64>) {
    match fs::metadata(path) {
        Ok(meta) => (
            meta.len(),
            meta.modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as u64),
        ),
        Err(_) => (0, None),
    }
}

const HEADER_READ_LIMIT: u64 = 512 * 1024;

fn read_save_metadata(path: &Path, english: bool) -> io::Result<crate::model::SaveMetadata> {
    let mut head = Vec::new();
    File::open(path)?
        .take(HEADER_READ_LIMIT)
        .read_to_end(&mut head)?;
    let meta = SaveFile::from_bytes(head).parse_metadata();
    if !meta.date.is_empty() && !meta.player.is_empty() && !meta.start_date.is_empty() {
        return Ok(meta);
    }
    let full = SaveFile::open(path)?;
    let meta = full.parse_metadata();
    if meta.date.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            localize(
                english,
                "el archivo no parece un save de Victoria II (falta date)",
                "the file does not look like a Victoria II save (missing date)",
            ),
        ));
    }
    Ok(meta)
}

fn is_recorded_snapshot(snapshot: &SnapshotSummary, candidate: &FolderSaveCandidate) -> bool {
    snapshot.source_path == candidate.path
        && snapshot.save_size == candidate.size
        && snapshot.save_modified_ms == candidate.modified_ms
        && snapshot.game_date == candidate.game_date
        && snapshot.has_economy
        && snapshot.has_evolution
}

/// Lists the `.v2` files directly inside `folder`, reading only their header
/// metadata so the caller can choose which saves to analyse.
pub fn list_folder_saves(folder: &Path, config: &GameConfig) -> io::Result<FolderSaveListing> {
    list_folder_saves_inner(folder, config, None, false)
}

/// Same as [`list_folder_saves`] but marks files that already have an
/// up-to-date snapshot in `store`.
pub fn list_folder_saves_for_store(
    folder: &Path,
    config: &GameConfig,
    store: &HistoryStore,
) -> io::Result<FolderSaveListing> {
    let recorded = store.list()?;
    list_folder_saves_inner(folder, config, Some(&recorded), false)
}

/// Localized variant of [`list_folder_saves_for_store`] for the UI.
pub fn list_folder_saves_for_store_localized(
    folder: &Path,
    config: &GameConfig,
    store: &HistoryStore,
    locale: Option<&str>,
) -> io::Result<FolderSaveListing> {
    let recorded = store.list()?;
    list_folder_saves_inner(folder, config, Some(&recorded), wants_english(locale))
}

fn list_folder_saves_inner(
    folder: &Path,
    config: &GameConfig,
    recorded: Option<&[SnapshotSummary]>,
    english: bool,
) -> io::Result<FolderSaveListing> {
    let files = list_v2_files(folder, english)?;
    let folder_text = folder.to_string_lossy().to_string();
    let mut saves: Vec<FolderSaveCandidate> = Vec::with_capacity(files.len());

    for path in &files {
        let path_text = path.to_string_lossy().to_string();
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path_text.clone());
        let (size, modified_ms) = file_meta(path);
        match read_save_metadata(path, english) {
            Ok(meta) => saves.push(FolderSaveCandidate {
                path: path_text,
                file_name,
                modified_ms,
                size,
                game_date: meta.date,
                start_date: meta.start_date,
                player: meta.player,
                ..Default::default()
            }),
            Err(error) => saves.push(FolderSaveCandidate {
                path: path_text,
                file_name,
                modified_ms,
                size,
                error: Some(localize(
                    english,
                    format!("No se pudo leer la cabecera del save: {error}"),
                    format!("Could not read the save header: {error}"),
                )),
                ..Default::default()
            }),
        }
    }

    if let Some(first) = files.first() {
        let game_dir = config.game_dir_path();
        let user_mods = config.mod_path_bufs();
        let resolution = resolve_mods(game_dir.as_deref(), &user_mods, first);
        let mods = resolution.mod_names();

        // Localisation is loaded once for every player country in the folder.
        let mut players: Vec<(String, String)> = Vec::new();
        for candidate in &saves {
            let tag = candidate.player.trim();
            if candidate.error.is_none()
                && !tag.is_empty()
                && !players.iter().any(|(existing, _)| existing == tag)
            {
                players.push((tag.to_string(), String::new()));
            }
        }
        let names = if players.is_empty() {
            HashMap::new()
        } else {
            load_country_names(&resolution.mods, resolution.game_dir.as_deref(), &players)
        };

        for candidate in &mut saves {
            if candidate.player.trim().is_empty() {
                continue;
            }
            candidate.player_name = names
                .get(candidate.player.trim())
                .cloned()
                .unwrap_or_default();
            candidate.mods = mods.clone();
            candidate.save_mod = resolution.save_mod_name.clone();
        }
    }

    if let Some(history) = recorded {
        for candidate in &mut saves {
            if candidate.error.is_some() {
                continue;
            }
            if let Some(snapshot) = history
                .iter()
                .find(|snapshot| is_recorded_snapshot(snapshot, candidate))
            {
                candidate.recorded = true;
                candidate.snapshot_id = Some(snapshot.id.clone());
            }
        }
    }

    // Group by player country first so files from the same campaign sit next
    // to each other, then order chronologically. Unreadable files go last.
    saves.sort_by(|a, b| {
        let key = |c: &FolderSaveCandidate| {
            let name = if !c.player_name.is_empty() {
                c.player_name.to_lowercase()
            } else {
                c.player.to_lowercase()
            };
            let date = game_date_to_days(&c.game_date).unwrap_or(i64::MAX);
            (
                c.error.is_some(),
                name,
                c.player.to_lowercase(),
                date,
                c.file_name.to_lowercase(),
            )
        };
        key(a).cmp(&key(b))
    });

    Ok(FolderSaveListing {
        folder: folder_text,
        files: files.len(),
        saves,
    })
}

fn is_v2_file(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("v2"))
}

fn list_v2_files(folder: &Path, english: bool) -> io::Result<Vec<PathBuf>> {
    if !folder.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            localize(
                english,
                format!(
                    "La carpeta no existe o no es un directorio: {}",
                    folder.display()
                ),
                format!(
                    "The folder does not exist or is not a directory: {}",
                    folder.display()
                ),
            ),
        ));
    }
    let mut files: Vec<PathBuf> = fs::read_dir(folder)?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| is_v2_file(path))
        .collect();
    files.sort_by(|a, b| {
        a.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase()
            .cmp(
                &b.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase(),
            )
            .then_with(|| a.cmp(b))
    });
    Ok(files)
}

/// Analyses every `.v2` file directly inside `folder` and records it through
/// `record`. `on_progress` is called once per file once it has been processed.
pub fn scan_folder_saves_with<R, F>(
    folder: &Path,
    config: &GameConfig,
    record: R,
    on_progress: F,
) -> io::Result<FolderScanReport>
where
    R: FnMut(&Path, &WarContext, Option<&EconomyContext>) -> io::Result<RecordOutcome>,
    F: FnMut(&FolderSaveOutcome),
{
    scan_folder_saves_with_localized(folder, config, record, on_progress, None)
}

/// Localized variant of [`scan_folder_saves_with`] for the UI.
pub fn scan_folder_saves_with_localized<R, F>(
    folder: &Path,
    config: &GameConfig,
    record: R,
    on_progress: F,
    locale: Option<&str>,
) -> io::Result<FolderScanReport>
where
    R: FnMut(&Path, &WarContext, Option<&EconomyContext>) -> io::Result<RecordOutcome>,
    F: FnMut(&FolderSaveOutcome),
{
    let english = wants_english(locale);
    let files = list_v2_files(folder, english)?;
    Ok(scan_paths_with(
        &files,
        &folder.to_string_lossy(),
        config,
        record,
        on_progress,
        english,
    ))
}

/// Analyses only the selected `.v2` files (for example the saves picked by the
/// user in a folder listing) and records them through `record`.
pub fn scan_save_files_with<R, F>(
    files: &[PathBuf],
    config: &GameConfig,
    record: R,
    on_progress: F,
) -> FolderScanReport
where
    R: FnMut(&Path, &WarContext, Option<&EconomyContext>) -> io::Result<RecordOutcome>,
    F: FnMut(&FolderSaveOutcome),
{
    scan_save_files_with_localized(files, config, record, on_progress, None)
}

/// Localized variant of [`scan_save_files_with`] for the UI.
pub fn scan_save_files_with_localized<R, F>(
    files: &[PathBuf],
    config: &GameConfig,
    record: R,
    on_progress: F,
    locale: Option<&str>,
) -> FolderScanReport
where
    R: FnMut(&Path, &WarContext, Option<&EconomyContext>) -> io::Result<RecordOutcome>,
    F: FnMut(&FolderSaveOutcome),
{
    let folder = files
        .first()
        .and_then(|path| path.parent())
        .map(|path| path.to_string_lossy().to_string())
        .unwrap_or_default();
    scan_paths_with(
        files,
        &folder,
        config,
        record,
        on_progress,
        wants_english(locale),
    )
}

fn scan_paths_with<R, F>(
    files: &[PathBuf],
    folder: &str,
    config: &GameConfig,
    mut record: R,
    mut on_progress: F,
    english: bool,
) -> FolderScanReport
where
    R: FnMut(&Path, &WarContext, Option<&EconomyContext>) -> io::Result<RecordOutcome>,
    F: FnMut(&FolderSaveOutcome),
{
    let mut report = FolderScanReport {
        folder: folder.to_string(),
        files: files.len(),
        ..Default::default()
    };

    for path in files {
        let path_text = path.to_string_lossy().to_string();
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path_text.clone());

        let outcome = match analyze_save(path, config, &mut record, english) {
            Ok((created, updated, snapshot)) => {
                let status = if created {
                    report.created += 1;
                    "created"
                } else if updated {
                    report.updated += 1;
                    "updated"
                } else {
                    report.unchanged += 1;
                    "unchanged"
                };
                FolderSaveOutcome {
                    path: path_text,
                    file_name,
                    status: status.to_string(),
                    game_date: snapshot.snapshot.game_date,
                    player: snapshot.snapshot.player,
                    player_name: snapshot.snapshot.player_name,
                    snapshot_id: Some(snapshot.snapshot.id),
                    error: None,
                }
            }
            Err(error) => {
                report.failed += 1;
                FolderSaveOutcome {
                    path: path_text,
                    file_name,
                    status: "error".to_string(),
                    error: Some(error),
                    ..Default::default()
                }
            }
        };
        on_progress(&outcome);
        report.snapshots.push(outcome);
    }

    // Oldest game date first so the result mirrors the evolution timeline;
    // files without a parseable date (errors) stay at the end.
    report.snapshots.sort_by(|a, b| {
        let key = |o: &FolderSaveOutcome| {
            let parsed = game_date_to_days(&o.game_date);
            match parsed {
                Some(days) => (0u8, days, String::new(), o.file_name.to_lowercase()),
                None => (
                    if o.status == "error" { 2 } else { 1 },
                    i64::MAX,
                    o.game_date.clone(),
                    o.file_name.to_lowercase(),
                ),
            }
        };
        key(a).cmp(&key(b))
    });

    report
}

fn analyze_save<R>(
    path: &Path,
    config: &GameConfig,
    record: &mut R,
    english: bool,
) -> Result<(bool, bool, RecordOutcome), String>
where
    R: FnMut(&Path, &WarContext, Option<&EconomyContext>) -> io::Result<RecordOutcome>,
{
    let (war, _resolution) = analyze_wars_with(path, config).map_err(|e| {
        localize(
            english,
            format!("No se pudieron leer las guerras: {e}"),
            format!("Could not read the wars: {e}"),
        )
    })?;
    let (economy, _economy_resolution) = analyze_economy_with(path, config).map_err(|e| {
        localize(
            english,
            format!("No se pudo analizar la economía: {e}"),
            format!("Could not analyse the economy: {e}"),
        )
    })?;
    let outcome = record(path, &war, Some(&economy)).map_err(|e| {
        localize(
            english,
            format!("No se pudo guardar el snapshot: {e}"),
            format!("Could not save the snapshot: {e}"),
        )
    })?;
    Ok((outcome.created, outcome.updated, outcome))
}

/// Analyses every `.v2` file directly inside `folder` and records it in
/// `store`. Files are returned sorted by game date (oldest first).
pub fn scan_folder_saves(
    folder: &Path,
    config: &GameConfig,
    store: &HistoryStore,
) -> io::Result<FolderScanReport> {
    scan_folder_saves_with(
        folder,
        config,
        |path, war, economy| store.record(path, war, economy),
        |_| {},
    )
}

/// Analyses the selected `.v2` files and records them in `store`.
pub fn scan_save_files(
    files: &[PathBuf],
    config: &GameConfig,
    store: &HistoryStore,
) -> FolderScanReport {
    scan_save_files_with(
        files,
        config,
        |path, war, economy| store.record(path, war, economy),
        |_| {},
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::CountryInfo;
    use crate::economy::{EconomySummary, MilitaryStats, SocietyStats};
    use crate::model::SaveMetadata;
    use std::collections::BTreeMap;

    fn temp_root(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "vic2_scan_{name}_{}_{}",
            std::process::id(),
            crate::history::unix_ms_now()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample_war(date: &str) -> WarContext {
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
            mods: Vec::new(),
            save_mod: None,
        }
    }

    fn sample_eco(date: &str) -> EconomyContext {
        EconomyContext {
            metadata: SaveMetadata {
                date: date.to_string(),
                player: "MEX".to_string(),
                start_date: "1836.1.1".to_string(),
            },
            summary: EconomySummary {
                total_gdp: 10.0,
                total_population: 40,
                ..Default::default()
            },
            countries: vec![crate::economy::EconomyCountry {
                tag: "MEX".to_string(),
                name: "México".to_string(),
                gdp: 10.0,
                gdp_per_capita: 25000.0,
                population: 40,
                society: SocietyStats {
                    literacy: 0.5,
                    pop_types: BTreeMap::from([("farmers".to_string(), 40)]),
                    cultures: BTreeMap::from([("mexican".to_string(), 40)]),
                    religions: BTreeMap::from([("catholic".to_string(), 40)]),
                    ..Default::default()
                },
                military: MilitaryStats::default(),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn scans_folder_records_dedupes_and_sorts_by_game_date() {
        let root = temp_root("folder");
        let saves = root.join("saves");
        fs::create_dir_all(&saves).unwrap();
        fs::write(saves.join("later.v2"), b"later").unwrap();
        fs::write(saves.join("earlier.V2"), b"earlier").unwrap();
        fs::write(saves.join("notes.txt"), b"ignore").unwrap();
        fs::write(saves.join("broken.v2"), b"broken").unwrap();

        let store = HistoryStore::new(root.join("history"));
        let mut progress = Vec::new();
        let report = scan_folder_saves_with(
            &saves,
            &GameConfig::default(),
            |path, _war, economy| {
                let file = path.file_name().unwrap().to_string_lossy().to_string();
                let date = match file.as_str() {
                    "earlier.V2" => "1840.1.1",
                    "later.v2" => "1850.1.1",
                    _ => return Err(io::Error::new(io::ErrorKind::InvalidData, "broken save")),
                };
                let war = sample_war(date);
                let mut eco = sample_eco(date);
                eco.metadata.date = date.to_string();
                // The sample economy is only used when the caller provides it.
                let _ = economy;
                store.record(path, &war, Some(&eco))
            },
            |outcome| progress.push(outcome.file_name.clone()),
        )
        .unwrap();

        assert_eq!(report.files, 3);
        assert_eq!(report.created, 2);
        assert_eq!(report.failed, 1);
        assert_eq!(progress.len(), 3);
        let names: Vec<&str> = report
            .snapshots
            .iter()
            .map(|o| o.file_name.as_str())
            .collect();
        assert_eq!(names, vec!["earlier.V2", "later.v2", "broken.v2"]);
        assert_eq!(report.snapshots[2].status, "error");
        assert!(report.snapshots[2]
            .error
            .as_deref()
            .unwrap()
            .contains("broken"));

        // A second pass leaves the same snapshots unchanged.
        let again = scan_folder_saves_with(
            &saves,
            &GameConfig::default(),
            |path, _war, _eco| {
                let file = path.file_name().unwrap().to_string_lossy().to_string();
                let date = match file.as_str() {
                    "earlier.V2" => "1840.1.1",
                    "later.v2" => "1850.1.1",
                    _ => return Err(io::Error::new(io::ErrorKind::InvalidData, "broken save")),
                };
                let war = sample_war(date);
                let mut eco = sample_eco(date);
                eco.metadata.date = date.to_string();
                store.record(path, &war, Some(&eco))
            },
            |_| {},
        )
        .unwrap();
        assert_eq!(again.created, 0);
        assert_eq!(again.unchanged, 2);
        assert_eq!(again.failed, 1);
        assert_eq!(store.list().unwrap().len(), 2);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn lists_folder_saves_with_headers_and_records_only_selected_files() {
        let root = temp_root("listing");
        let saves = root.join("saves");
        fs::create_dir_all(&saves).unwrap();
        let mex = saves.join("mexico1850.v2");
        let usa = saves.join("usa1840.V2");
        let broken = saves.join("broken.v2");
        fs::write(
            &mex,
            b"date=\"1850.1.1\"\nplayer=\"MEX\"\nflags=\n{\n\tdate=\"9999.1.1\"\n}\nstart_date=\"1836.1.1\"\n",
        )
        .unwrap();
        fs::write(
            &usa,
            b"date=\"1840.1.1\"\nplayer=\"USA\"\nstart_date=\"1836.1.1\"\n",
        )
        .unwrap();
        fs::write(&broken, b"not a save").unwrap();
        fs::write(saves.join("notes.txt"), b"ignore").unwrap();

        let store = HistoryStore::new(root.join("history"));
        let listing = list_folder_saves_for_store(&saves, &GameConfig::default(), &store).unwrap();
        assert_eq!(listing.files, 3);
        let names: Vec<&str> = listing.saves.iter().map(|c| c.file_name.as_str()).collect();
        assert_eq!(names, vec!["mexico1850.v2", "usa1840.V2", "broken.v2"]);
        assert_eq!(listing.saves[0].game_date, "1850.1.1");
        assert_eq!(listing.saves[0].player, "MEX");
        assert_eq!(listing.saves[0].start_date, "1836.1.1");
        assert!(!listing.saves[0].recorded);
        assert_eq!(listing.saves[1].player, "USA");
        assert!(listing.saves[2].error.is_some());

        // Only the selected save is analysed and recorded.
        let mut progress = Vec::new();
        let report = scan_save_files_with(
            std::slice::from_ref(&mex),
            &GameConfig::default(),
            |path, _war, _eco| {
                let war = sample_war("1850.1.1");
                let mut eco = sample_eco("1850.1.1");
                eco.metadata.date = "1850.1.1".to_string();
                store.record(path, &war, Some(&eco))
            },
            |outcome| progress.push(outcome.file_name.clone()),
        );
        assert_eq!(report.files, 1);
        assert_eq!(report.created, 1);
        assert_eq!(progress, vec!["mexico1850.v2"]);

        let after = list_folder_saves_for_store(&saves, &GameConfig::default(), &store).unwrap();
        let mex_entry = after
            .saves
            .iter()
            .find(|c| c.file_name == "mexico1850.v2")
            .unwrap();
        let usa_entry = after
            .saves
            .iter()
            .find(|c| c.file_name == "usa1840.V2")
            .unwrap();
        assert!(mex_entry.recorded);
        assert!(mex_entry.snapshot_id.is_some());
        assert!(!usa_entry.recorded);
        assert!(after
            .saves
            .iter()
            .find(|c| c.file_name == "broken.v2")
            .unwrap()
            .error
            .is_some());
        let _ = fs::remove_dir_all(&root);
    }
}
