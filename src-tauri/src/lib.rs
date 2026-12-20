use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use vic2_core::{
    analyze_economy_with, analyze_wars_with, build_evolution_with_lineages,
    compare_snapshots_with_lineages, evolution_country_breakdown_with_lineages,
    export_analysis, export_comparison, export_evolution_with_lineages, export_snapshot_json,
    lineage_view, list_folder_saves_for_store, read_governments_from_path, scan_folder_saves_with,
    scan_save_files_with, unix_ms_now, world_breakdown, BreakdownSeries, EvolutionContext,
    EvolutionExportKind, ExportKind, FlagProvider, FolderSaveListing, FolderScanReport, GameConfig,
    HistoryExportKind, HistoryStore, LineageStore, LineageView, ProductIconProvider, RecordOutcome,
    SnapshotComparison, SnapshotSummary, WarContext,
};

/// State that survives between Tauri commands. The flag index is expensive to
/// build (mods can ship thousands of flag files), so it is cached after every
/// successful save load. The sequence number makes sure an older background
/// economy pass can never replace the flags of a newer save.
struct FlagState {
    seq: u64,
    provider: Option<FlagProvider>,
    /// tag -> government of the currently loaded save. Together with the
    /// provider's `common/governments.txt` mapping this picks `TAG_<flagType>`.
    governments: HashMap<String, String>,
}

impl Default for FlagState {
    fn default() -> Self {
        Self {
            seq: 0,
            provider: None,
            governments: HashMap::new(),
        }
    }
}

/// Product icon provider for the active save/mod resolution. Like flags, it
/// is cached and replaced atomically when a newer save/economy load arrives.
#[derive(Default)]
struct IconState {
    seq: u64,
    provider: Option<ProductIconProvider>,
}

/// Last analysed contexts, used by snapshot recording and export commands
/// without resending (potentially huge) payloads over the IPC bridge.
#[derive(Default)]
struct AnalysisCache {
    seq: u64,
    war_path: Option<String>,
    war: Option<WarContext>,
    eco_path: Option<String>,
    eco: Option<vic2_core::EconomyContext>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct WatchEvent {
    path: String,
    modified_ms: u64,
    size: u64,
    detected_at_ms: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct WatchStatus {
    running: bool,
    folder: String,
    interval_ms: u64,
    last_event: Option<WatchEvent>,
}

struct WatcherRuntime {
    stop: Arc<AtomicBool>,
    folder: String,
    interval_ms: u64,
    last_event: Arc<Mutex<Option<WatchEvent>>>,
    join: Option<JoinHandle<()>>,
}

impl WatcherRuntime {
    fn shutdown(mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

#[derive(Default)]
struct AppState {
    flags: Mutex<FlagState>,
    icons: Mutex<IconState>,
    request_seq: AtomicU64,
    analysis: Mutex<AnalysisCache>,
    watcher: Mutex<Option<WatcherRuntime>>,
    /// Serialises history mutations (record/upgrade/delete/export reads) so
    /// the index cannot lose an update when two commands overlap. Shared via
    /// `Arc` so blocking folder scans can lock per recorded file.
    history: Arc<Mutex<()>>,
}

impl AppState {
    fn next_request_seq(&self) -> u64 {
        self.request_seq.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn install_flags(
        &self,
        seq: u64,
        provider: FlagProvider,
        governments: HashMap<String, String>,
    ) {
        if let Ok(mut guard) = self.flags.lock() {
            if seq > guard.seq {
                guard.seq = seq;
                guard.provider = Some(provider);
                guard.governments = governments;
            }
        }
    }

    fn install_icons(&self, seq: u64, provider: ProductIconProvider) {
        if let Ok(mut guard) = self.icons.lock() {
            if seq > guard.seq {
                guard.seq = seq;
                guard.provider = Some(provider);
            }
        }
    }

    /// Stores the war context of the newest load. Older in-flight requests
    /// are ignored; installing a new save clears the previous economy so an
    /// export or snapshot can never mix two different saves.
    fn install_war(&self, seq: u64, path: &str, context: WarContext) {
        if let Ok(mut cache) = self.analysis.lock() {
            if seq > cache.seq {
                cache.seq = seq;
                cache.war_path = Some(path.to_string());
                cache.war = Some(context);
                cache.eco_path = None;
                cache.eco = None;
            }
        }
    }

    fn install_economy(&self, seq: u64, path: &str, context: vic2_core::EconomyContext) {
        if let Ok(mut cache) = self.analysis.lock() {
            if seq > cache.seq {
                cache.seq = seq;
                cache.eco_path = Some(path.to_string());
                cache.eco = Some(context);
            }
        }
    }

    fn history_guard(&self) -> Result<std::sync::MutexGuard<'_, ()>, String> {
        self.history
            .lock()
            .map_err(|_| "El estado del historial está bloqueado.".to_string())
    }

    fn history_arc(&self) -> Arc<Mutex<()>> {
        Arc::clone(&self.history)
    }

    fn stop_watcher(&self) {
        let runtime = self.watcher.lock().ok().and_then(|mut guard| guard.take());
        if let Some(runtime) = runtime {
            runtime.shutdown();
        }
    }
}

fn history_store(app: &AppHandle) -> Result<HistoryStore, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("No se pudo obtener la carpeta de datos de la app: {e}"))?;
    Ok(HistoryStore::new(dir.join("history")))
}

fn lineage_store(app: &AppHandle) -> Result<LineageStore, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("No se pudo obtener la carpeta de datos de la app: {e}"))?;
    Ok(LineageStore::new(dir.join("history").join("lineages.json")))
}

/// Reads a Victoria II save file and returns metadata, wars and the localised
/// country info (names, government, flag availability) for the active mods.
#[tauri::command]
fn load_save(
    path: String,
    config: Option<GameConfig>,
    state: tauri::State<'_, AppState>,
) -> Result<WarContext, String> {
    let seq = state.next_request_seq();
    let started = Instant::now();
    let config = config.unwrap_or_default();
    let (context, resolution) = analyze_wars_with(Path::new(&path), &config)
        .map_err(|e| format!("No se pudo abrir el save: {e}"))?;
    let provider = FlagProvider::new(&resolution.mods, resolution.game_dir.as_deref());
    let icons = ProductIconProvider::new(&resolution.mods, resolution.game_dir.as_deref());
    let governments = read_governments_from_path(Path::new(&path)).unwrap_or_default();
    state.install_flags(seq, provider, governments);
    state.install_icons(seq, icons);
    state.install_war(seq, &path, context.clone());
    eprintln!(
        "Loaded {} ({} wars, {} countries, mods: {:?}) in {:.1} ms",
        path,
        context.wars.len(),
        context.countries.len(),
        context.mods,
        started.elapsed().as_secs_f64() * 1000.0
    );
    Ok(context)
}

/// Reads the economy section of a Victoria II save: world market, country
/// markets, factories, RGOs and POPs. Hero of this module: `vic2_economy_analyzer`.
#[tauri::command]
async fn load_economy(
    path: String,
    config: Option<GameConfig>,
    state: tauri::State<'_, AppState>,
) -> Result<vic2_core::EconomyContext, String> {
    let seq = state.next_request_seq();
    let started = Instant::now();
    let config = config.unwrap_or_default();
    // Parsing a 50 MB save takes a while; do it off the UI thread.
    let task_path = path.clone();
    let (context, resolution, governments) = tauri::async_runtime::spawn_blocking(move || {
        let (context, resolution) = analyze_economy_with(Path::new(&task_path), &config)?;
        let governments = read_governments_from_path(Path::new(&task_path)).unwrap_or_default();
        Ok::<_, std::io::Error>((context, resolution, governments))
    })
    .await
    .map_err(|e| format!("El análisis de economía falló: {e}"))?
    .map_err(|e| format!("No se pudo analizar la economía: {e}"))?;
    // Keep flags and product icons available even if this command is invoked
    // without `load_save`.
    let provider = FlagProvider::new(&resolution.mods, resolution.game_dir.as_deref());
    let icons = ProductIconProvider::new(&resolution.mods, resolution.game_dir.as_deref());
    state.install_flags(seq, provider, governments);
    state.install_icons(seq, icons);
    state.install_economy(seq, &path, context.clone());
    eprintln!(
        "Economy: {} countries, {} products, {} goods in {:.1} ms",
        context.countries.len(),
        context.products.len(),
        context.summary.goods_count,
        started.elapsed().as_secs_f64() * 1000.0
    );
    Ok(context)
}

/// Returns the flag for a country tag as a `data:` URL (mod flags win over
/// base game flags; the government of the loaded save selects the variant,
/// e.g. `ARG_republic`; TGA files are converted to PNG on the fly). `None`
/// lets the frontend fall back to the bundled vanilla flags.
#[tauri::command]
fn get_flag(tag: String, state: tauri::State<'_, AppState>) -> Option<String> {
    let guard = state.flags.lock().ok()?;
    let provider = guard.provider.as_ref()?;
    let key = tag.trim().to_ascii_uppercase();
    let government = guard
        .governments
        .get(&key)
        .map(String::as_str)
        .unwrap_or("");
    provider
        .load_for_government(&tag, government)
        .map(|image| image.data_url())
}

/// Returns the icon of a product as a `data:` URL (sprite sheet extracted
/// from the active mods/game). `None` lets the UI keep the colour swatch.
#[tauri::command]
fn get_product_icon(name: String, state: tauri::State<'_, AppState>) -> Option<String> {
    let guard = state.icons.lock().ok()?;
    let provider = guard.provider.as_ref()?;
    provider.load_icon(&name).map(|image| image.data_url())
}

#[tauri::command]
fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

// ---------------------------------------------------------------------------
// History snapshots
// ---------------------------------------------------------------------------

/// Records the currently cached war + economy analysis as a history snapshot
/// (deduplicating the same save file and game date).
#[tauri::command]
fn record_snapshot(
    path: String,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<RecordOutcome, String> {
    let store = history_store(&app)?;
    let _history = state.history_guard()?;
    let cache = state
        .analysis
        .lock()
        .map_err(|_| "El estado de análisis está bloqueado.".to_string())?;
    let war = cache
        .war
        .as_ref()
        .filter(|_| cache.war_path.as_deref() == Some(path.as_str()))
        .ok_or_else(|| "No hay un análisis de guerras cargado para este save.".to_string())?;
    let economy = cache
        .eco
        .as_ref()
        .filter(|_| cache.eco_path.as_deref() == Some(path.as_str()));
    store
        .record(Path::new(&path), war, economy)
        .map_err(|e| format!("No se pudo guardar el snapshot en el historial: {e}"))
}

#[tauri::command]
fn history_list(app: AppHandle) -> Result<Vec<SnapshotSummary>, String> {
    history_store(&app)?
        .list()
        .map_err(|e| format!("No se pudo leer el historial: {e}"))
}

#[tauri::command]
fn history_get(id: String, app: AppHandle) -> Result<vic2_core::Snapshot, String> {
    history_store(&app)?
        .get(&id)
        .map_err(|e| format!("No se pudo leer el snapshot {id}: {e}"))
}

#[tauri::command]
fn history_delete(
    id: String,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<bool, String> {
    let _history = state.history_guard()?;
    let store = history_store(&app)?;
    let deleted = store
        .delete(&id)
        .map_err(|e| format!("No se pudo borrar el snapshot {id}: {e}"))?;
    if deleted {
        lineage_store(&app)?
            .remove_snapshot(&id)
            .map_err(|e| format!("No se pudieron limpiar los linajes del snapshot {id}: {e}"))?;
    }
    Ok(deleted)
}

#[tauri::command]
fn history_dir(app: AppHandle) -> Result<String, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("No se pudo obtener la carpeta de datos de la app: {e}"))?;
    Ok(dir.join("history").to_string_lossy().to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn compare_history(
    from_id: String,
    to_id: String,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<SnapshotComparison, String> {
    let _history = state.history_guard()?;
    let store = history_store(&app)?;
    let from = store
        .get(&from_id)
        .map_err(|e| format!("No se pudo leer el snapshot {from_id}: {e}"))?;
    let to = store
        .get(&to_id)
        .map_err(|e| format!("No se pudo leer el snapshot {to_id}: {e}"))?;
    let lineages = lineage_store(&app)?
        .load()
        .map_err(|e| format!("No se pudieron leer los linajes: {e}"))?;
    Ok(compare_snapshots_with_lineages(&from, &to, &lineages))
}

#[tauri::command(rename_all = "camelCase")]
async fn lineage_get(
    anchor_tag: Option<String>,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<LineageView, String> {
    let store = history_store(&app)?;
    let lineage_store = lineage_store(&app)?;
    let history = state.history_arc();
    let anchor = anchor_tag
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty());
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = history
            .lock()
            .map_err(|_| "El estado del historial está bloqueado.".to_string())?;
        let lineages = lineage_store
            .load()
            .map_err(|e| format!("No se pudieron leer los linajes: {e}"))?;
        lineage_view(&store, &lineages, anchor.as_deref())
            .map_err(|e| format!("No se pudo construir el linaje: {e}"))
    })
    .await
    .map_err(|e| format!("La lectura del linaje falló: {e}"))?
}

/// Assigns (`predecessorTag`) or clears (`null`) the predecessor of one
/// snapshot inside a lineage and returns the refreshed editor view.
#[tauri::command(rename_all = "camelCase")]
async fn lineage_set(
    anchor_tag: String,
    snapshot_id: String,
    predecessor_tag: Option<String>,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<LineageView, String> {
    let store = history_store(&app)?;
    let lineage_store = lineage_store(&app)?;
    let history = state.history_arc();
    let predecessor = predecessor_tag
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty());
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = history
            .lock()
            .map_err(|_| "El estado del historial está bloqueado.".to_string())?;
        lineage_store
            .set_predecessor(
                &store,
                &anchor_tag,
                &snapshot_id,
                predecessor.as_deref(),
            )
            .map_err(|e| format!("No se pudo guardar el predecesor: {e}"))?;
        let lineages = lineage_store
            .load()
            .map_err(|e| format!("No se pudieron leer los linajes: {e}"))?;
        lineage_view(&store, &lineages, Some(&anchor_tag))
            .map_err(|e| format!("No se pudo actualizar el linaje: {e}"))
    })
    .await
    .map_err(|e| format!("El guardado del linaje falló: {e}"))?
}

/// Clears every predecessor link of one lineage anchor.
#[tauri::command(rename_all = "camelCase")]
async fn lineage_clear(
    anchor_tag: String,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<LineageView, String> {
    let store = history_store(&app)?;
    let lineage_store = lineage_store(&app)?;
    let history = state.history_arc();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = history
            .lock()
            .map_err(|_| "El estado del historial está bloqueado.".to_string())?;
        lineage_store
            .clear_lineage(&anchor_tag)
            .map_err(|e| format!("No se pudo limpiar el linaje: {e}"))?;
        let lineages = lineage_store
            .load()
            .map_err(|e| format!("No se pudieron leer los linajes: {e}"))?;
        lineage_view(&store, &lineages, Some(&anchor_tag))
            .map_err(|e| format!("No se pudo actualizar el linaje: {e}"))
    })
    .await
    .map_err(|e| format!("La limpieza del linaje falló: {e}"))?
}

/// Extends an already used predecessor tag to every other compatible save
/// lacking the current anchor tag, returning how many snapshots changed.
#[tauri::command(rename_all = "camelCase")]
async fn lineage_fill(
    anchor_tag: String,
    predecessor_tag: String,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<LineageFillResult, String> {
    let store = history_store(&app)?;
    let lineage_store = lineage_store(&app)?;
    let history = state.history_arc();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = history
            .lock()
            .map_err(|_| "El estado del historial está bloqueado.".to_string())?;
        let applied = lineage_store
            .fill_predecessor(&store, &anchor_tag, &predecessor_tag)
            .map_err(|e| format!("No se pudo extender el predecesor: {e}"))?;
        let lineages = lineage_store
            .load()
            .map_err(|e| format!("No se pudieron leer los linajes: {e}"))?;
        let view = lineage_view(&store, &lineages, Some(&anchor_tag))
            .map_err(|e| format!("No se pudo actualizar el linaje: {e}"))?;
        Ok(LineageFillResult { applied, view })
    })
    .await
    .map_err(|e| format!("La extensión del linaje falló: {e}"))?
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LineageFillResult {
    applied: usize,
    view: LineageView,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ExportResult {
    path: String,
    bytes: usize,
    kind: String,
}

fn write_export_file(output_path: &str, text: &str, bom: bool) -> Result<usize, String> {
    let path = Path::new(output_path);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                format!("No se pudo crear la carpeta {}: {e}", parent.display())
            })?;
        }
    }
    let payload = if bom {
        vic2_core::with_utf8_bom(text)
    } else {
        text.to_string()
    };
    fs::write(path, payload.as_bytes())
        .map_err(|e| format!("No se pudo escribir {output_path}: {e}"))?;
    Ok(payload.len())
}

/// Exports the currently loaded analysis (wars or economy) as JSON/CSV to the
/// path chosen by the user in a save dialog.
#[tauri::command(rename_all = "camelCase")]
fn export_analysis_file(
    kind: String,
    output_path: String,
    state: tauri::State<'_, AppState>,
) -> Result<ExportResult, String> {
    let parsed = ExportKind::parse(&kind)
        .ok_or_else(|| format!("Tipo de exportación desconocido: {kind}"))?;
    let text = {
        let cache = state
            .analysis
            .lock()
            .map_err(|_| "El estado de análisis está bloqueado.".to_string())?;
        let wars = if parsed.requires_economy() {
            None
        } else {
            cache.war.as_ref()
        };
        let economy = if parsed.requires_economy() {
            cache.eco.as_ref()
        } else {
            None
        };
        export_analysis(parsed, wars, economy)?
    };
    let bytes = write_export_file(&output_path, &text, parsed.is_csv())?;
    Ok(ExportResult {
        path: output_path,
        bytes,
        kind: parsed.as_str().to_string(),
    })
}

/// Exports a single stored snapshot as JSON.
#[tauri::command(rename_all = "camelCase")]
fn export_snapshot_file(
    id: String,
    kind: String,
    output_path: String,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<ExportResult, String> {
    let parsed = HistoryExportKind::parse(&kind)
        .ok_or_else(|| format!("Tipo de exportación desconocido: {kind}"))?;
    if parsed.needs_comparison() {
        return Err("Para comparaciones usa export_comparison_file.".to_string());
    }
    let _history = state.history_guard()?;
    let snapshot = history_store(&app)?
        .get(&id)
        .map_err(|e| format!("No se pudo leer el snapshot {id}: {e}"))?;
    let text = export_snapshot_json(&snapshot)?;
    let bytes = write_export_file(&output_path, &text, false)?;
    Ok(ExportResult {
        path: output_path,
        bytes,
        kind: parsed.as_str().to_string(),
    })
}

/// Exports the comparison of two snapshots as JSON or CSV.
#[tauri::command(rename_all = "camelCase")]
fn export_comparison_file(
    from_id: String,
    to_id: String,
    kind: String,
    output_path: String,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<ExportResult, String> {
    let parsed = HistoryExportKind::parse(&kind)
        .ok_or_else(|| format!("Tipo de exportación desconocido: {kind}"))?;
    if !parsed.needs_comparison() {
        return Err("snapshot-json se exporta con export_snapshot_file.".to_string());
    }
    let _history = state.history_guard()?;
    let store = history_store(&app)?;
    let from = store
        .get(&from_id)
        .map_err(|e| format!("No se pudo leer el snapshot {from_id}: {e}"))?;
    let to = store
        .get(&to_id)
        .map_err(|e| format!("No se pudo leer el snapshot {to_id}: {e}"))?;
    let lineages = lineage_store(&app)?
        .load()
        .map_err(|e| format!("No se pudieron leer los linajes: {e}"))?;
    let comparison = compare_snapshots_with_lineages(&from, &to, &lineages);
    let text = export_comparison(parsed, &comparison)?;
    let bytes = write_export_file(&output_path, &text, parsed.is_csv())?;
    Ok(ExportResult {
        path: output_path,
        bytes,
        kind: parsed.as_str().to_string(),
    })
}

/// Analyses every `.v2` file directly inside `folder` with the active game/mod
/// configuration and records each one in the history. Emits
/// `evolution-scan-progress` events with a `FolderSaveOutcome` per file.
#[tauri::command(rename_all = "camelCase")]
async fn scan_saves_folder(
    folder: String,
    config: Option<GameConfig>,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<FolderScanReport, String> {
    let trimmed = folder.trim().to_string();
    if trimmed.is_empty() {
        return Err("Indica una carpeta que contenga saves (.v2).".to_string());
    }
    let task_folder = PathBuf::from(&trimmed);
    if !task_folder.is_dir() {
        return Err(format!(
            "La carpeta no existe o no es un directorio: {trimmed}"
        ));
    }
    let config = config.unwrap_or_default();
    let store = history_store(&app)?;
    let history = state.history_arc();
    let emit_app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        scan_folder_saves_with(
            &task_folder,
            &config,
            |path, war, economy| {
                let _guard = history.lock().map_err(|_| {
                    std::io::Error::new(
                        std::io::ErrorKind::Other,
                        "El estado del historial está bloqueado.",
                    )
                })?;
                store.record(path, war, economy)
            },
            |outcome| {
                let _ = emit_app.emit("evolution-scan-progress", outcome.clone());
            },
        )
    })
    .await
    .map_err(|e| format!("El escaneo de la carpeta falló: {e}"))?
    .map_err(|e| format!("No se pudo analizar la carpeta: {e}"))
}

/// Lists the `.v2` files directly inside `folder` (without analysing them) so
/// the user can choose which saves belong to the same playthrough.
#[tauri::command(rename_all = "camelCase")]
async fn list_folder_saves(
    folder: String,
    config: Option<GameConfig>,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<FolderSaveListing, String> {
    let trimmed = folder.trim().to_string();
    if trimmed.is_empty() {
        return Err("Indica una carpeta que contenga saves (.v2).".to_string());
    }
    let task_folder = PathBuf::from(&trimmed);
    if !task_folder.is_dir() {
        return Err(format!(
            "La carpeta no existe o no es un directorio: {trimmed}"
        ));
    }
    let config = config.unwrap_or_default();
    let store = history_store(&app)?;
    let history = state.history_arc();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = history
            .lock()
            .map_err(|_| "El estado del historial está bloqueado.".to_string())?;
        list_folder_saves_for_store(&task_folder, &config, &store)
            .map_err(|e| format!("No se pudo listar la carpeta: {e}"))
    })
    .await
    .map_err(|e| format!("El listado de la carpeta falló: {e}"))?
}

/// Analyses only the selected `.v2` files and records each one in the history.
/// Emits `evolution-scan-progress` events with a `FolderSaveOutcome` per file.
#[tauri::command(rename_all = "camelCase")]
async fn scan_save_files(
    paths: Vec<String>,
    config: Option<GameConfig>,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<FolderScanReport, String> {
    let selected: Vec<PathBuf> = paths
        .into_iter()
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .collect();
    if selected.is_empty() {
        return Err("Selecciona al menos una save (.v2) para analizar.".to_string());
    }
    if let Some(bad) = selected.iter().find(|p| {
        !p.is_file()
            || p.extension()
                .and_then(|e| e.to_str())
                .map(|e| !e.eq_ignore_ascii_case("v2"))
                .unwrap_or(true)
    }) {
        return Err(format!(
            "La ruta seleccionada no es un archivo .v2 válido: {}",
            bad.display()
        ));
    }
    let config = config.unwrap_or_default();
    let store = history_store(&app)?;
    let history = state.history_arc();
    let emit_app = app.clone();
    let report = tauri::async_runtime::spawn_blocking(move || {
        scan_save_files_with(
            &selected,
            &config,
            |path, war, economy| {
                let _guard = history.lock().map_err(|_| {
                    std::io::Error::new(
                        std::io::ErrorKind::Other,
                        "El estado del historial está bloqueado.",
                    )
                })?;
                store.record(path, war, economy)
            },
            |outcome| {
                let _ = emit_app.emit("evolution-scan-progress", outcome.clone());
            },
        )
    })
    .await
    .map_err(|e| format!("El análisis de los saves falló: {e}"))?;
    Ok(report)
}

/// Builds the evolution timeline from every eligible snapshot in the history.
#[tauri::command]
async fn evolution_get(
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<EvolutionContext, String> {
    let store = history_store(&app)?;
    let lineage_store = lineage_store(&app)?;
    let history = state.history_arc();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = history
            .lock()
            .map_err(|_| "El estado del historial está bloqueado.".to_string())?;
        let lineages = lineage_store
            .load()
            .map_err(|e| format!("No se pudieron leer los linajes: {e}"))?;
        build_evolution_with_lineages(&store, &lineages)
            .map_err(|e| format!("No se pudo construir la evolución: {e}"))
    })
    .await
    .map_err(|e| format!("La lectura de la evolución falló: {e}"))?
}

/// Population breakdown (POP types, cultures, religions) across the evolution
/// timeline for one country, or for the whole world when `tag` is empty.
#[tauri::command]
async fn evolution_breakdown(
    tag: Option<String>,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<BreakdownSeries, String> {
    let store = history_store(&app)?;
    let lineage_store = lineage_store(&app)?;
    let history = state.history_arc();
    let tag = tag
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty());
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = history
            .lock()
            .map_err(|_| "El estado del historial está bloqueado.".to_string())?;
        let lineages = lineage_store
            .load()
            .map_err(|e| format!("No se pudieron leer los linajes: {e}"))?;
        match tag.as_deref() {
            Some(tag) => evolution_country_breakdown_with_lineages(&store, tag, &lineages)
                .map_err(|e| format!("No se pudo leer el desglose de {tag}: {e}")),
            None => {
                let ctx = build_evolution_with_lineages(&store, &lineages)
                    .map_err(|e| format!("No se pudo construir la evolución: {e}"))?;
                Ok(world_breakdown(&ctx))
            }
        }
    })
    .await
    .map_err(|e| format!("La lectura del desglose falló: {e}"))?
}

/// Exports the evolution timeline as JSON or CSV (world, countries or a
/// population breakdown for the world/one country).
#[tauri::command(rename_all = "camelCase")]
async fn export_evolution_file(
    kind: String,
    tag: Option<String>,
    output_path: String,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<ExportResult, String> {
    let parsed = EvolutionExportKind::parse(&kind)
        .ok_or_else(|| format!("Tipo de exportación de evolución desconocido: {kind}"))?;
    let store = history_store(&app)?;
    let lineage_store = lineage_store(&app)?;
    let history = state.history_arc();
    let tag = tag
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty());
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = history
            .lock()
            .map_err(|_| "El estado del historial está bloqueado.".to_string())?;
        let lineages = lineage_store
            .load()
            .map_err(|e| format!("No se pudieron leer los linajes: {e}"))?;
        let text = export_evolution_with_lineages(&store, parsed, tag.as_deref(), &lineages)
            .map_err(|e| format!("No se pudo exportar la evolución: {e}"))?;
        let bytes = write_export_file(&output_path, &text, parsed.is_csv())?;
        Ok(ExportResult {
            path: output_path,
            bytes,
            kind: parsed.as_str().to_string(),
        })
    })
    .await
    .map_err(|e| format!("La exportación de la evolución falló: {e}"))?
}

/// Minimal base64 decoder for PNG data URLs produced by the chart canvases.
fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    for byte in input.bytes() {
        if byte.is_ascii_whitespace() {
            continue;
        }
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => return Err("La imagen PNG no es un base64 válido.".to_string()),
        };
        buf = (buf << 6) | value as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Ok(out)
}

/// Writes a PNG (sent as a `data:image/png;base64,...` URL) to disk.
#[tauri::command(rename_all = "camelCase")]
fn save_png_file(output_path: String, data_url: String) -> Result<ExportResult, String> {
    let payload = data_url
        .split_once(',')
        .map(|(_, b)| b)
        .unwrap_or(data_url.as_str());
    let bytes = decode_base64(payload)?;
    if bytes.is_empty() {
        return Err("La imagen PNG está vacía.".to_string());
    }
    let path = Path::new(&output_path);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("No se pudo crear la carpeta {}: {e}", parent.display()))?;
        }
    }
    fs::write(path, &bytes).map_err(|e| format!("No se pudo escribir {output_path}: {e}"))?;
    Ok(ExportResult {
        path: output_path,
        bytes: bytes.len(),
        kind: "png".to_string(),
    })
}

// ---------------------------------------------------------------------------
// Save folder watcher
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
struct FileStamp {
    path: String,
    modified_ms: u64,
    size: u64,
}

fn scan_latest_v2(folder: &Path) -> Option<FileStamp> {
    let entries = fs::read_dir(folder).ok()?;
    let mut best: Option<FileStamp> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        let is_v2 = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("v2"));
        if !is_v2 {
            continue;
        }
        let Ok(meta) = fs::metadata(&path) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let modified_ms = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let stamp = FileStamp {
            path: path.to_string_lossy().to_string(),
            modified_ms,
            size: meta.len(),
        };
        let is_newer = match &best {
            None => true,
            Some(current) => {
                (stamp.modified_ms, &stamp.path) > (current.modified_ms, &current.path)
            }
        };
        if is_newer {
            best = Some(stamp);
        }
    }
    best
}

fn spawn_watcher(
    app: AppHandle,
    folder: PathBuf,
    interval_ms: u64,
    stop: Arc<AtomicBool>,
    last_event: Arc<Mutex<Option<WatchEvent>>>,
) -> Result<JoinHandle<()>, String> {
    std::thread::Builder::new()
        .name("vic2-save-watcher".to_string())
        .spawn(move || {
            // Existing files at start are the baseline: only files saved after
            // the watcher is running trigger an event.
            let mut seen = scan_latest_v2(&folder);
            let mut pending: Option<FileStamp> = None;
            let chunks = (interval_ms / 200).max(1);
            while !stop.load(Ordering::SeqCst) {
                for _ in 0..chunks {
                    if stop.load(Ordering::SeqCst) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(200));
                }
                if stop.load(Ordering::SeqCst) {
                    return;
                }
                let Some(latest) = scan_latest_v2(&folder) else {
                    pending = None;
                    continue;
                };
                if seen.as_ref() == Some(&latest) {
                    pending = None;
                    continue;
                }
                // Require the same size/mtime for a full poll interval so a
                // save that is still being written is not read half-way.
                if pending.as_ref() == Some(&latest) {
                    let event = WatchEvent {
                        path: latest.path.clone(),
                        modified_ms: latest.modified_ms,
                        size: latest.size,
                        detected_at_ms: unix_ms_now(),
                    };
                    if let Ok(mut guard) = last_event.lock() {
                        *guard = Some(event.clone());
                    }
                    seen = Some(latest);
                    pending = None;
                    let _ = app.emit("save-changed", event);
                } else {
                    pending = Some(latest);
                }
            }
        })
        .map_err(|e| format!("No se pudo iniciar el vigilante de saves: {e}"))
}

/// Starts watching a Victoria II save folder. When a new or updated `.v2` save
/// appears (and stays stable for one interval), the backend emits a
/// `save-changed` event with `{ path, modifiedMs, size, detectedAtMs }`.
#[tauri::command(rename_all = "camelCase")]
fn start_save_watch(
    folder: String,
    interval_ms: Option<u64>,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<WatchStatus, String> {
    let trimmed = folder.trim().to_string();
    if trimmed.is_empty() {
        return Err("Indica una carpeta de saves para vigilar.".to_string());
    }
    let path = PathBuf::from(&trimmed);
    if !path.is_dir() {
        return Err(format!(
            "La carpeta de saves no existe o no es un directorio: {trimmed}"
        ));
    }
    let interval = interval_ms.unwrap_or(2000).clamp(500, 30_000);
    state.stop_watcher();
    let stop = Arc::new(AtomicBool::new(false));
    let last_event: Arc<Mutex<Option<WatchEvent>>> = Arc::new(Mutex::new(None));
    let join = spawn_watcher(
        app,
        path,
        interval,
        stop.clone(),
        last_event.clone(),
    )?;
    let status = WatchStatus {
        running: true,
        folder: trimmed.clone(),
        interval_ms: interval,
        last_event: None,
    };
    let runtime = WatcherRuntime {
        stop,
        folder: trimmed,
        interval_ms: interval,
        last_event,
        join: Some(join),
    };
    *state
        .watcher
        .lock()
        .map_err(|_| "El estado del vigilante está bloqueado.".to_string())? = Some(runtime);
    Ok(status)
}

#[tauri::command]
fn stop_save_watch(state: tauri::State<'_, AppState>) -> WatchStatus {
    state.stop_watcher();
    WatchStatus {
        running: false,
        folder: String::new(),
        interval_ms: 2000,
        last_event: None,
    }
}

#[tauri::command]
fn watch_status(state: tauri::State<'_, AppState>) -> WatchStatus {
    let guard = match state.watcher.lock() {
        Ok(g) => g,
        Err(_) => {
            return WatchStatus {
                running: false,
                folder: String::new(),
                interval_ms: 2000,
                last_event: None,
            }
        }
    };
    match guard.as_ref() {
        Some(rt) => WatchStatus {
            running: true,
            folder: rt.folder.clone(),
            interval_ms: rt.interval_ms,
            last_event: rt.last_event.lock().ok().and_then(|g| g.clone()),
        },
        None => WatchStatus {
            running: false,
            folder: String::new(),
            interval_ms: 2000,
            last_event: None,
        },
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            load_save,
            load_economy,
            get_flag,
            get_product_icon,
            app_version,
            record_snapshot,
            history_list,
            history_get,
            history_delete,
            history_dir,
            compare_history,
            export_analysis_file,
            export_snapshot_file,
            export_comparison_file,
            scan_saves_folder,
            list_folder_saves,
            scan_save_files,
            evolution_get,
            evolution_breakdown,
            export_evolution_file,
            lineage_get,
            lineage_set,
            lineage_clear,
            lineage_fill,
            save_png_file,
            start_save_watch,
            stop_save_watch,
            watch_status
        ])
        .run(tauri::generate_context!())
        .expect("error while running Victoria II Companion");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_png_data_urls() {
        assert_eq!(decode_base64("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(
            decode_base64("AAEC").unwrap(),
            vec![0u8, 1, 2]
        );
        assert!(decode_base64("not base64 !").is_err());
    }

    #[test]
    fn scans_newest_v2_file() {
        let dir = std::env::temp_dir().join(format!("vic2_watch_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("old.v2"), b"a").unwrap();
        fs::write(dir.join("other.txt"), b"b").unwrap();
        fs::write(dir.join("new.V2"), b"cc").unwrap();
        // Make the modification times explicit so the assertion is stable.
        let old_time = UNIX_EPOCH + Duration::from_secs(1_000_000);
        fs::File::options()
            .write(true)
            .open(dir.join("old.v2"))
            .unwrap()
            .set_modified(old_time)
            .unwrap();
        let new_time = UNIX_EPOCH + Duration::from_secs(2_000_000);
        fs::File::options()
            .write(true)
            .open(dir.join("new.V2"))
            .unwrap()
            .set_modified(new_time)
            .unwrap();
        let stamp = scan_latest_v2(&dir).unwrap();
        assert!(stamp.path.ends_with("new.V2"));
        assert_eq!(stamp.size, 2);
        assert_eq!(stamp.modified_ms, 2_000_000_000);
        let _ = fs::remove_dir_all(&dir);
    }
}
