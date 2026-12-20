//! Batch analysis of a folder of Victoria II saves into the history store.
//!
//! Each `.v2` directly inside the folder is analysed with the active game/mod
//! configuration and recorded as a history snapshot. Failures are reported per
//! file and never abort the rest of the folder.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config::GameConfig;
use crate::context::analyze_wars_with;
use crate::economy::{analyze_economy_with, EconomyContext};
use crate::history::{game_date_to_days, HistoryStore, RecordOutcome};
use crate::context::WarContext;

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

fn is_v2_file(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("v2"))
}

fn list_v2_files(folder: &Path) -> io::Result<Vec<PathBuf>> {
    if !folder.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("La carpeta no existe o no es un directorio: {}", folder.display()),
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
            .cmp(&b.file_name().unwrap_or_default().to_string_lossy().to_lowercase())
            .then_with(|| a.cmp(b))
    });
    Ok(files)
}

/// Analyses every `.v2` file directly inside `folder` and records it through
/// `record`. `on_progress` is called once per file once it has been processed.
pub fn scan_folder_saves_with<R, F>(
    folder: &Path,
    config: &GameConfig,
    mut record: R,
    mut on_progress: F,
) -> io::Result<FolderScanReport>
where
    R: FnMut(&Path, &WarContext, Option<&EconomyContext>) -> io::Result<RecordOutcome>,
    F: FnMut(&FolderSaveOutcome),
{
    let files = list_v2_files(folder)?;
    let mut report = FolderScanReport {
        folder: folder.to_string_lossy().to_string(),
        files: files.len(),
        ..Default::default()
    };

    for path in &files {
        let path_text = path.to_string_lossy().to_string();
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path_text.clone());

        let outcome = match analyze_save(path, config, &mut record) {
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

    Ok(report)
}

fn analyze_save<R>(
    path: &Path,
    config: &GameConfig,
    record: &mut R,
) -> Result<(bool, bool, RecordOutcome), String>
where
    R: FnMut(&Path, &WarContext, Option<&EconomyContext>) -> io::Result<RecordOutcome>,
{
    let (war, _resolution) = analyze_wars_with(path, config)
        .map_err(|e| format!("No se pudieron leer las guerras: {e}"))?;
    let (economy, _economy_resolution) = analyze_economy_with(path, config)
        .map_err(|e| format!("No se pudo analizar la economía: {e}"))?;
    let outcome = record(path, &war, Some(&economy))
        .map_err(|e| format!("No se pudo guardar el snapshot: {e}"))?;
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
        assert!(report.snapshots[2].error.as_deref().unwrap().contains("broken"));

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
}
