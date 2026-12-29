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
    analyze_economy_with, analyze_map_cached, analyze_wars_with, build_evolution_with_lineages,
    compare_country_options, compare_free_sides, compare_snapshots_with_lineages,
    evolution_country_breakdown_with_lineages, export_analysis_localized, export_comparison,
    export_evolution_with_lineages, export_free_comparison, export_snapshot_json,
    lineage_view_localized, list_folder_saves_for_store_localized, read_governments_from_path,
    scan_folder_saves_with_localized, scan_save_files_with_localized, unix_ms_now, world_breakdown,
    BreakdownSeries, CompareCountryOption, EvolutionContext, EvolutionExportKind, ExportKind,
    FlagProvider, FolderSaveListing, FolderScanReport, FreeCompareExportKind, FreeComparison,
    GameConfig, HistoryExportKind, HistoryStore, LineageStore, LineageView, MapCache, MapCountry,
    MapError, MapProvince, MapState as CoreMapState, MapStats, ProductIconProvider, RecordOutcome,
    SaveMetadata, Snapshot, SnapshotComparison, SnapshotSummary, WarContext,
};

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

/// State that survives between Tauri commands. The flag index is expensive to
/// build (mods can ship thousands of flag files), so it is cached after every
/// successful save load. The sequence number makes sure an older background
/// economy pass can never replace the flags of a newer save.
#[derive(Default)]
struct FlagState {
    seq: u64,
    provider: Option<FlagProvider>,
    /// tag -> government of the currently loaded save. Together with the
    /// provider's `common/governments.txt` mapping this picks `TAG_<flagType>`.
    governments: HashMap<String, String>,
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

/// Cached decoded map raster for the active mods plus the raster of the last
/// successful `load_map` call. `token` protects against fetching a raster that
/// belongs to a different save than the metadata the UI is showing.
#[derive(Default)]
struct MapState {
    cache: MapCache,
    token: u64,
    width: u32,
    height: u32,
    raster: Vec<u16>,
}

#[derive(Default)]
struct AppState {
    flags: Mutex<FlagState>,
    icons: Mutex<IconState>,
    request_seq: AtomicU64,
    analysis: Mutex<AnalysisCache>,
    map: Arc<Mutex<MapState>>,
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

    fn history_guard(&self, english: bool) -> Result<std::sync::MutexGuard<'_, ()>, String> {
        self.history.lock().map_err(|_| {
            localize(
                english,
                "El estado del historial está bloqueado.",
                "The history state is locked.",
            )
        })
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

fn history_store(app: &AppHandle, english: bool) -> Result<HistoryStore, String> {
    let dir = app.path().app_data_dir().map_err(|e| {
        localize(
            english,
            format!("No se pudo obtener la carpeta de datos de la app: {e}"),
            format!("Could not get the app data folder: {e}"),
        )
    })?;
    let locale = if english { Some("en") } else { Some("es") };
    Ok(HistoryStore::new(dir.join("history")).localized(locale))
}

fn lineage_store(app: &AppHandle, english: bool) -> Result<LineageStore, String> {
    let dir = app.path().app_data_dir().map_err(|e| {
        localize(
            english,
            format!("No se pudo obtener la carpeta de datos de la app: {e}"),
            format!("Could not get the app data folder: {e}"),
        )
    })?;
    let locale = if english { Some("en") } else { Some("es") };
    Ok(LineageStore::new(dir.join("history").join("lineages.json")).localized(locale))
}

/// Reads a Victoria II save file and returns metadata, wars and the localised
/// country info (names, government, flag availability) for the active mods.
#[tauri::command]
fn load_save(
    path: String,
    config: Option<GameConfig>,
    locale: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<WarContext, String> {
    let english = wants_english(locale.as_deref());
    let seq = state.next_request_seq();
    let started = Instant::now();
    let config = config.unwrap_or_default();
    let (context, resolution) = analyze_wars_with(Path::new(&path), &config).map_err(|e| {
        localize(
            english,
            format!("No se pudo abrir el save: {e}"),
            format!("Could not open the save: {e}"),
        )
    })?;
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
    locale: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<vic2_core::EconomyContext, String> {
    let english = wants_english(locale.as_deref());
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
    .map_err(|e| {
        localize(
            english,
            format!("El análisis de economía falló: {e}"),
            format!("The economy analysis failed: {e}"),
        )
    })?
    .map_err(|e| {
        localize(
            english,
            format!("No se pudo analizar la economía: {e}"),
            format!("Could not analyse the economy: {e}"),
        )
    })?;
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

// ---------------------------------------------------------------------------
// Political world map
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct MapMetadataResponse {
    metadata: SaveMetadata,
    width: u32,
    height: u32,
    provinces: Vec<MapProvince>,
    countries: Vec<MapCountry>,
    states: Vec<CoreMapState>,
    mods: Vec<String>,
    save_mod: Option<String>,
    warnings: Vec<String>,
    raster_token: u64,
    raster_bytes: usize,
}

fn map_error_message(english: bool, error: &MapError) -> String {
    match error {
        MapError::MissingGameDir => localize(
            english,
            "No se encontró la carpeta de Victoria II. Configúrala en Ajustes para ver el mapa.",
            "The Victoria II game folder was not found. Set it in Settings to display the map.",
        ),
        MapError::MissingProvincesBmp => localize(
            english,
            "No se encontró map/provinces.bmp en el juego ni en los mods activos.",
            "map/provinces.bmp was not found in the game or the active mods.",
        ),
        MapError::MissingDefinitionCsv => localize(
            english,
            "No se encontró map/definition.csv en el juego ni en los mods activos.",
            "map/definition.csv was not found in the game or the active mods.",
        ),
        MapError::InvalidBmp(detail) => localize(
            english,
            format!("provinces.bmp no es válido: {detail}"),
            format!("provinces.bmp is not valid: {detail}"),
        ),
        MapError::InvalidDefinitionCsv(detail) => localize(
            english,
            format!("definition.csv no es válido: {detail}"),
            format!("definition.csv is not valid: {detail}"),
        ),
        MapError::Save(error) => localize(
            english,
            format!("No se pudo leer el save: {error}"),
            format!("Could not read the savegame: {error}"),
        ),
        MapError::Io(error) => localize(
            english,
            format!("No se pudo leer el mapa: {error}"),
            format!("Could not read the map: {error}"),
        ),
    }
}

fn map_warnings(english: bool, stats: &MapStats) -> Vec<String> {
    let mut warnings = Vec::new();
    if stats.no_owned_provinces {
        warnings.push(localize(
            english,
            "El save no contiene provincias con dueño; puede estar vacío o ser de otro juego.",
            "The save has no owned provinces; it may be empty or from another game.",
        ));
    }
    if stats.owned_provinces_not_on_map > 0 {
        warnings.push(localize(
            english,
            format!(
                "{} provincias con dueño del save no aparecen en provinces.bmp (revisa el mod activo).",
                stats.owned_provinces_not_on_map
            ),
            format!(
                "{} owned provinces from the save do not appear in provinces.bmp (check the active mod).",
                stats.owned_provinces_not_on_map
            ),
        ));
    }
    if stats.provinces_not_in_definition > 0 {
        warnings.push(localize(
            english,
            format!(
                "{} provincias del save no están en definition.csv.",
                stats.provinces_not_in_definition
            ),
            format!(
                "{} provinces from the save are missing from definition.csv.",
                stats.provinces_not_in_definition
            ),
        ));
    }
    if stats.missing_country_colors > 0 {
        warnings.push(localize(
            english,
            format!(
                "{} países no tienen color definido; se usa un color generado.",
                stats.missing_country_colors
            ),
            format!(
                "{} countries have no defined colour; a generated colour is used.",
                stats.missing_country_colors
            ),
        ));
    }
    warnings
}

/// Reads the map of the installed game/mods and the province ownership of a
/// save. The raster itself is not serialised as JSON: the UI fetches it as a
/// compact `Uint16` binary buffer through `load_map_raster` using the returned
/// token.
#[tauri::command]
async fn load_map(
    path: String,
    config: Option<GameConfig>,
    locale: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<MapMetadataResponse, String> {
    let english = wants_english(locale.as_deref());
    let seq = state.next_request_seq();
    let started = Instant::now();
    let config = config.unwrap_or_default();
    let map_state = Arc::clone(&state.map);
    let task_path = path.clone();
    let (response, raster_bytes) = tauri::async_runtime::spawn_blocking(move || {
        let mut cache = {
            let mut guard = map_state.lock().map_err(|_| {
                localize(
                    english,
                    "El estado del mapa está bloqueado.",
                    "The map state is locked.",
                )
            })?;
            std::mem::take(&mut guard.cache)
        };
        let result = analyze_map_cached(&mut cache, Path::new(&task_path), &config);
        let mut guard = map_state.lock().map_err(|_| {
            localize(
                english,
                "El estado del mapa está bloqueado.",
                "The map state is locked.",
            )
        })?;
        guard.cache = cache;
        let data = result.map_err(|e| map_error_message(english, &e))?;
        let warnings = map_warnings(english, &data.stats);
        let width = data.width;
        let height = data.height;
        let raster_bytes = data.raster.len() * 2;
        if seq >= guard.token {
            guard.token = seq;
            guard.width = width;
            guard.height = height;
            guard.raster = data.raster;
        }
        Ok::<_, String>((
            MapMetadataResponse {
                metadata: data.metadata,
                width,
                height,
                provinces: data.provinces,
                countries: data.countries,
                states: data.states,
                mods: data.mods,
                save_mod: data.save_mod,
                warnings,
                raster_token: seq,
                raster_bytes,
            },
            raster_bytes,
        ))
    })
    .await
    .map_err(|e| {
        localize(
            english,
            format!("La carga del mapa falló: {e}"),
            format!("The map load failed: {e}"),
        )
    })??;
    eprintln!(
        "Map: {}x{} ({} bytes) in {:.1} ms",
        response.width,
        response.height,
        raster_bytes,
        started.elapsed().as_secs_f64() * 1000.0
    );
    Ok(response)
}

/// Returns the raster of the map loaded by `load_map` as a raw little-endian
/// `Uint16` buffer (`width * height` entries; `0` = water/unmapped).
#[tauri::command]
fn load_map_raster(
    token: u64,
    locale: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<tauri::ipc::Response, String> {
    let english = wants_english(locale.as_deref());
    let guard = state.map.lock().map_err(|_| {
        localize(
            english,
            "El estado del mapa está bloqueado.",
            "The map state is locked.",
        )
    })?;
    if guard.token == 0 || guard.token != token {
        return Err(localize(
            english,
            "El mapa cambió antes de poder cargar la imagen. Vuelve a intentarlo.",
            "The map changed before the image could be loaded. Please try again.",
        ));
    }
    let expected = guard.width as usize * guard.height as usize;
    if guard.raster.len() != expected {
        return Err(localize(
            english,
            "El mapa no está disponible.",
            "The map is not available.",
        ));
    }
    let mut bytes = Vec::with_capacity(expected * 2);
    for id in &guard.raster {
        bytes.extend_from_slice(&id.to_le_bytes());
    }
    Ok(tauri::ipc::Response::new(bytes))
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
    locale: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<RecordOutcome, String> {
    let english = wants_english(locale.as_deref());
    let store = history_store(&app, english)?;
    let _history = state.history_guard(english)?;
    let cache = state.analysis.lock().map_err(|_| {
        localize(
            english,
            "El estado de análisis está bloqueado.",
            "The analysis state is locked.",
        )
    })?;
    let war = cache
        .war
        .as_ref()
        .filter(|_| cache.war_path.as_deref() == Some(path.as_str()))
        .ok_or_else(|| {
            localize(
                english,
                "No hay un análisis de guerras cargado para este save.",
                "No war analysis is loaded for this save.",
            )
        })?;
    let economy = cache
        .eco
        .as_ref()
        .filter(|_| cache.eco_path.as_deref() == Some(path.as_str()));
    store.record(Path::new(&path), war, economy).map_err(|e| {
        localize(
            english,
            format!("No se pudo guardar el snapshot en el historial: {e}"),
            format!("Could not save the snapshot to history: {e}"),
        )
    })
}

#[tauri::command]
fn history_list(app: AppHandle, locale: Option<String>) -> Result<Vec<SnapshotSummary>, String> {
    let english = wants_english(locale.as_deref());
    history_store(&app, english)?.list().map_err(|e| {
        localize(
            english,
            format!("No se pudo leer el historial: {e}"),
            format!("Could not read the history: {e}"),
        )
    })
}

#[tauri::command]
fn history_get(
    id: String,
    app: AppHandle,
    locale: Option<String>,
) -> Result<vic2_core::Snapshot, String> {
    let english = wants_english(locale.as_deref());
    history_store(&app, english)?.get(&id).map_err(|e| {
        localize(
            english,
            format!("No se pudo leer el snapshot {id}: {e}"),
            format!("Could not read snapshot {id}: {e}"),
        )
    })
}

#[tauri::command]
fn history_delete(
    id: String,
    app: AppHandle,
    locale: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<bool, String> {
    let english = wants_english(locale.as_deref());
    let _history = state.history_guard(english)?;
    let store = history_store(&app, english)?;
    let deleted = store.delete(&id).map_err(|e| {
        localize(
            english,
            format!("No se pudo borrar el snapshot {id}: {e}"),
            format!("Could not delete snapshot {id}: {e}"),
        )
    })?;
    if deleted {
        lineage_store(&app, english)?
            .remove_snapshot(&id)
            .map_err(|e| {
                localize(
                    english,
                    format!("No se pudieron limpiar los linajes del snapshot {id}: {e}"),
                    format!("Could not clean snapshot {id} from lineages: {e}"),
                )
            })?;
    }
    Ok(deleted)
}

#[tauri::command]
fn history_dir(app: AppHandle, locale: Option<String>) -> Result<String, String> {
    let english = wants_english(locale.as_deref());
    let dir = app.path().app_data_dir().map_err(|e| {
        localize(
            english,
            format!("No se pudo obtener la carpeta de datos de la app: {e}"),
            format!("Could not get the app data folder: {e}"),
        )
    })?;
    Ok(dir.join("history").to_string_lossy().to_string())
}

#[tauri::command(rename_all = "camelCase")]
fn compare_history(
    from_id: String,
    to_id: String,
    app: AppHandle,
    locale: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<SnapshotComparison, String> {
    let english = wants_english(locale.as_deref());
    let _history = state.history_guard(english)?;
    let store = history_store(&app, english)?;
    let from = store.get(&from_id).map_err(|e| {
        localize(
            english,
            format!("No se pudo leer el snapshot {from_id}: {e}"),
            format!("Could not read snapshot {from_id}: {e}"),
        )
    })?;
    let to = store.get(&to_id).map_err(|e| {
        localize(
            english,
            format!("No se pudo leer el snapshot {to_id}: {e}"),
            format!("Could not read snapshot {to_id}: {e}"),
        )
    })?;
    let lineages = lineage_store(&app, english)?.load().map_err(|e| {
        localize(
            english,
            format!("No se pudieron leer los linajes: {e}"),
            format!("Could not read lineages: {e}"),
        )
    })?;
    Ok(compare_snapshots_with_lineages(&from, &to, &lineages))
}

fn load_snapshot(store: &HistoryStore, id: &str, english: bool) -> Result<Snapshot, String> {
    store.get(id).map_err(|e| {
        localize(
            english,
            format!("No se pudo leer el snapshot {id}: {e}"),
            format!("Could not read snapshot {id}: {e}"),
        )
    })
}

fn load_lineages(app: &AppHandle, english: bool) -> Result<vic2_core::LineageData, String> {
    lineage_store(app, english)?.load().map_err(|e| {
        localize(
            english,
            format!("No se pudieron leer los linajes: {e}"),
            format!("Could not read lineages: {e}"),
        )
    })
}

/// Lists the countries available in one snapshot for the free comparator,
/// resolving lineage predecessors to their anchor tags.
#[tauri::command(rename_all = "camelCase")]
fn compare_options(
    snapshot_id: String,
    app: AppHandle,
    locale: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<Vec<CompareCountryOption>, String> {
    let english = wants_english(locale.as_deref());
    let _history = state.history_guard(english)?;
    let store = history_store(&app, english)?;
    let snapshot = load_snapshot(&store, &snapshot_id, english)?;
    let lineages = load_lineages(&app, english)?;
    Ok(compare_country_options(&snapshot, &lineages))
}

/// Compares two sides (country tags or the whole world) that may come from
/// the same snapshot or from two different dates.
#[tauri::command(rename_all = "camelCase")]
fn compare_free(
    snapshot_a: String,
    snapshot_b: String,
    tag_a: Option<String>,
    tag_b: Option<String>,
    app: AppHandle,
    locale: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<FreeComparison, String> {
    let english = wants_english(locale.as_deref());
    let _history = state.history_guard(english)?;
    let store = history_store(&app, english)?;
    let first = load_snapshot(&store, &snapshot_a, english)?;
    let second = if snapshot_b == snapshot_a {
        first.clone()
    } else {
        load_snapshot(&store, &snapshot_b, english)?
    };
    let lineages = load_lineages(&app, english)?;
    Ok(compare_free_sides(
        &first,
        tag_a.as_deref(),
        &second,
        tag_b.as_deref(),
        &lineages,
    ))
}

/// Exports a free comparison as JSON or CSV.
#[tauri::command(rename_all = "camelCase")]
#[allow(clippy::too_many_arguments)]
fn export_compare_file(
    snapshot_a: String,
    snapshot_b: String,
    tag_a: Option<String>,
    tag_b: Option<String>,
    kind: String,
    output_path: String,
    app: AppHandle,
    locale: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<ExportResult, String> {
    let english = wants_english(locale.as_deref());
    let parsed = FreeCompareExportKind::parse(&kind).ok_or_else(|| {
        localize(
            english,
            format!("Tipo de exportación desconocido: {kind}"),
            format!("Unknown export type: {kind}"),
        )
    })?;
    let _history = state.history_guard(english)?;
    let store = history_store(&app, english)?;
    let first = load_snapshot(&store, &snapshot_a, english)?;
    let second = if snapshot_b == snapshot_a {
        first.clone()
    } else {
        load_snapshot(&store, &snapshot_b, english)?
    };
    let lineages = load_lineages(&app, english)?;
    let comparison = compare_free_sides(
        &first,
        tag_a.as_deref(),
        &second,
        tag_b.as_deref(),
        &lineages,
    );
    let text = export_free_comparison(parsed, &comparison, locale.as_deref())?;
    let bytes = write_export_file(&output_path, &text, parsed.is_csv(), english)?;
    Ok(ExportResult {
        path: output_path,
        bytes,
        kind: parsed.as_str().to_string(),
    })
}

#[tauri::command(rename_all = "camelCase")]
async fn lineage_get(
    anchor_tag: Option<String>,
    app: AppHandle,
    locale: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<LineageView, String> {
    let english = wants_english(locale.as_deref());
    let view_locale = if english { Some("en") } else { Some("es") };
    let store = history_store(&app, english)?;
    let lineage_store = lineage_store(&app, english)?;
    let history = state.history_arc();
    let anchor = anchor_tag
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty());
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = history.lock().map_err(|_| {
            localize(
                english,
                "El estado del historial está bloqueado.",
                "The history state is locked.",
            )
        })?;
        let lineages = lineage_store.load().map_err(|e| {
            localize(
                english,
                format!("No se pudieron leer los linajes: {e}"),
                format!("Could not read lineages: {e}"),
            )
        })?;
        lineage_view_localized(&store, &lineages, anchor.as_deref(), view_locale).map_err(|e| {
            localize(
                english,
                format!("No se pudo construir el linaje: {e}"),
                format!("Could not build the lineage: {e}"),
            )
        })
    })
    .await
    .map_err(|e| {
        localize(
            english,
            format!("La lectura del linaje falló: {e}"),
            format!("Reading the lineage failed: {e}"),
        )
    })?
}

/// Assigns (`predecessorTag`) or clears (`null`) the predecessor of one
/// snapshot inside a lineage. When assigning, the tag is automatically applied
/// to every other compatible earlier/later save; returns how many extra saves
/// were filled and the refreshed editor view.
#[tauri::command(rename_all = "camelCase")]
async fn lineage_set(
    anchor_tag: String,
    snapshot_id: String,
    predecessor_tag: Option<String>,
    app: AppHandle,
    locale: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<LineageSetResult, String> {
    let english = wants_english(locale.as_deref());
    let view_locale = if english { Some("en") } else { Some("es") };
    let store = history_store(&app, english)?;
    let lineage_store = lineage_store(&app, english)?;
    let history = state.history_arc();
    let predecessor = predecessor_tag
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty());
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = history.lock().map_err(|_| {
            localize(
                english,
                "El estado del historial está bloqueado.",
                "The history state is locked.",
            )
        })?;
        let (_, applied) = lineage_store
            .set_predecessor_and_fill_localized(
                &store,
                &anchor_tag,
                &snapshot_id,
                predecessor.as_deref(),
                view_locale,
            )
            .map_err(|e| {
                localize(
                    english,
                    format!("No se pudo guardar el predecesor: {e}"),
                    format!("Could not save the predecessor: {e}"),
                )
            })?;
        let lineages = lineage_store.load().map_err(|e| {
            localize(
                english,
                format!("No se pudieron leer los linajes: {e}"),
                format!("Could not read lineages: {e}"),
            )
        })?;
        let view = lineage_view_localized(&store, &lineages, Some(&anchor_tag), view_locale)
            .map_err(|e| {
                localize(
                    english,
                    format!("No se pudo actualizar el linaje: {e}"),
                    format!("Could not refresh the lineage: {e}"),
                )
            })?;
        Ok(LineageSetResult { applied, view })
    })
    .await
    .map_err(|e| {
        localize(
            english,
            format!("El guardado del linaje falló: {e}"),
            format!("Saving the lineage failed: {e}"),
        )
    })?
}

/// Clears every predecessor link of one lineage anchor.
#[tauri::command(rename_all = "camelCase")]
async fn lineage_clear(
    anchor_tag: String,
    app: AppHandle,
    locale: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<LineageView, String> {
    let english = wants_english(locale.as_deref());
    let view_locale = if english { Some("en") } else { Some("es") };
    let store = history_store(&app, english)?;
    let lineage_store = lineage_store(&app, english)?;
    let history = state.history_arc();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = history.lock().map_err(|_| {
            localize(
                english,
                "El estado del historial está bloqueado.",
                "The history state is locked.",
            )
        })?;
        lineage_store.clear_lineage(&anchor_tag).map_err(|e| {
            localize(
                english,
                format!("No se pudo limpiar el linaje: {e}"),
                format!("Could not clear the lineage: {e}"),
            )
        })?;
        let lineages = lineage_store.load().map_err(|e| {
            localize(
                english,
                format!("No se pudieron leer los linajes: {e}"),
                format!("Could not read lineages: {e}"),
            )
        })?;
        lineage_view_localized(&store, &lineages, Some(&anchor_tag), view_locale).map_err(|e| {
            localize(
                english,
                format!("No se pudo actualizar el linaje: {e}"),
                format!("Could not refresh the lineage: {e}"),
            )
        })
    })
    .await
    .map_err(|e| {
        localize(
            english,
            format!("La limpieza del linaje falló: {e}"),
            format!("Clearing the lineage failed: {e}"),
        )
    })?
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LineageSetResult {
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

fn write_export_file(
    output_path: &str,
    text: &str,
    bom: bool,
    english: bool,
) -> Result<usize, String> {
    let path = Path::new(output_path);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                localize(
                    english,
                    format!("No se pudo crear la carpeta {}: {e}", parent.display()),
                    format!("Could not create the folder {}: {e}", parent.display()),
                )
            })?;
        }
    }
    let payload = if bom {
        vic2_core::with_utf8_bom(text)
    } else {
        text.to_string()
    };
    fs::write(path, payload.as_bytes()).map_err(|e| {
        localize(
            english,
            format!("No se pudo escribir {output_path}: {e}"),
            format!("Could not write {output_path}: {e}"),
        )
    })?;
    Ok(payload.len())
}

/// Exports the currently loaded analysis (wars or economy) as JSON/CSV to the
/// path chosen by the user in a save dialog.
#[tauri::command(rename_all = "camelCase")]
fn export_analysis_file(
    kind: String,
    output_path: String,
    locale: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<ExportResult, String> {
    let english = wants_english(locale.as_deref());
    let parsed = ExportKind::parse(&kind).ok_or_else(|| {
        localize(
            english,
            format!("Tipo de exportación desconocido: {kind}"),
            format!("Unknown export type: {kind}"),
        )
    })?;
    let text = {
        let cache = state.analysis.lock().map_err(|_| {
            localize(
                english,
                "El estado de análisis está bloqueado.",
                "The analysis state is locked.",
            )
        })?;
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
        export_analysis_localized(
            parsed,
            wars,
            economy,
            if english { Some("en") } else { Some("es") },
        )?
    };
    let bytes = write_export_file(&output_path, &text, parsed.is_csv(), english)?;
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
    locale: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<ExportResult, String> {
    let english = wants_english(locale.as_deref());
    let parsed = HistoryExportKind::parse(&kind).ok_or_else(|| {
        localize(
            english,
            format!("Tipo de exportación desconocido: {kind}"),
            format!("Unknown export type: {kind}"),
        )
    })?;
    if parsed.needs_comparison() {
        return Err(localize(
            english,
            "Para comparaciones usa export_comparison_file.",
            "Use export_comparison_file for comparisons.",
        ));
    }
    let _history = state.history_guard(english)?;
    let snapshot = history_store(&app, english)?.get(&id).map_err(|e| {
        localize(
            english,
            format!("No se pudo leer el snapshot {id}: {e}"),
            format!("Could not read snapshot {id}: {e}"),
        )
    })?;
    let text = export_snapshot_json(&snapshot)?;
    let bytes = write_export_file(&output_path, &text, false, english)?;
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
    locale: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<ExportResult, String> {
    let english = wants_english(locale.as_deref());
    let parsed = HistoryExportKind::parse(&kind).ok_or_else(|| {
        localize(
            english,
            format!("Tipo de exportación desconocido: {kind}"),
            format!("Unknown export type: {kind}"),
        )
    })?;
    if !parsed.needs_comparison() {
        return Err(localize(
            english,
            "snapshot-json se exporta con export_snapshot_file.",
            "snapshot-json is exported with export_snapshot_file.",
        ));
    }
    let _history = state.history_guard(english)?;
    let store = history_store(&app, english)?;
    let from = store.get(&from_id).map_err(|e| {
        localize(
            english,
            format!("No se pudo leer el snapshot {from_id}: {e}"),
            format!("Could not read snapshot {from_id}: {e}"),
        )
    })?;
    let to = store.get(&to_id).map_err(|e| {
        localize(
            english,
            format!("No se pudo leer el snapshot {to_id}: {e}"),
            format!("Could not read snapshot {to_id}: {e}"),
        )
    })?;
    let lineages = lineage_store(&app, english)?.load().map_err(|e| {
        localize(
            english,
            format!("No se pudieron leer los linajes: {e}"),
            format!("Could not read lineages: {e}"),
        )
    })?;
    let comparison = compare_snapshots_with_lineages(&from, &to, &lineages);
    let text = export_comparison(parsed, &comparison)?;
    let bytes = write_export_file(&output_path, &text, parsed.is_csv(), english)?;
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
    locale: Option<String>,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<FolderScanReport, String> {
    let english = wants_english(locale.as_deref());
    let trimmed = folder.trim().to_string();
    if trimmed.is_empty() {
        return Err(localize(
            english,
            "Indica una carpeta que contenga saves (.v2).",
            "Enter a folder containing saves (.v2).",
        ));
    }
    let task_folder = PathBuf::from(&trimmed);
    if !task_folder.is_dir() {
        return Err(localize(
            english,
            format!("La carpeta no existe o no es un directorio: {trimmed}"),
            format!("The folder does not exist or is not a directory: {trimmed}"),
        ));
    }
    let config = config.unwrap_or_default();
    let store = history_store(&app, english)?;
    let history = state.history_arc();
    let emit_app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        scan_folder_saves_with_localized(
            &task_folder,
            &config,
            |path, war, economy| {
                let _guard = history.lock().map_err(|_| {
                    std::io::Error::other(localize(
                        english,
                        "El estado del historial está bloqueado.",
                        "The history state is locked.",
                    ))
                })?;
                store.record(path, war, economy)
            },
            |outcome| {
                let _ = emit_app.emit("evolution-scan-progress", outcome.clone());
            },
            if english { Some("en") } else { Some("es") },
        )
    })
    .await
    .map_err(|e| {
        localize(
            english,
            format!("El escaneo de la carpeta falló: {e}"),
            format!("Scanning the folder failed: {e}"),
        )
    })?
    .map_err(|e| {
        localize(
            english,
            format!("No se pudo analizar la carpeta: {e}"),
            format!("Could not analyse the folder: {e}"),
        )
    })
}

/// Lists the `.v2` files directly inside `folder` (without analysing them) so
/// the user can choose which saves belong to the same playthrough.
#[tauri::command(rename_all = "camelCase")]
async fn list_folder_saves(
    folder: String,
    config: Option<GameConfig>,
    locale: Option<String>,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<FolderSaveListing, String> {
    let english = wants_english(locale.as_deref());
    let trimmed = folder.trim().to_string();
    if trimmed.is_empty() {
        return Err(localize(
            english,
            "Indica una carpeta que contenga saves (.v2).",
            "Enter a folder containing saves (.v2).",
        ));
    }
    let task_folder = PathBuf::from(&trimmed);
    if !task_folder.is_dir() {
        return Err(localize(
            english,
            format!("La carpeta no existe o no es un directorio: {trimmed}"),
            format!("The folder does not exist or is not a directory: {trimmed}"),
        ));
    }
    let config = config.unwrap_or_default();
    let store = history_store(&app, english)?;
    let history = state.history_arc();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = history.lock().map_err(|_| {
            localize(
                english,
                "El estado del historial está bloqueado.",
                "The history state is locked.",
            )
        })?;
        list_folder_saves_for_store_localized(
            &task_folder,
            &config,
            &store,
            if english { Some("en") } else { Some("es") },
        )
        .map_err(|e| {
            localize(
                english,
                format!("No se pudo listar la carpeta: {e}"),
                format!("Could not list the folder: {e}"),
            )
        })
    })
    .await
    .map_err(|e| {
        localize(
            english,
            format!("El listado de la carpeta falló: {e}"),
            format!("Listing the folder failed: {e}"),
        )
    })?
}

/// Analyses only the selected `.v2` files and records each one in the history.
/// Emits `evolution-scan-progress` events with a `FolderSaveOutcome` per file.
#[tauri::command(rename_all = "camelCase")]
async fn scan_save_files(
    paths: Vec<String>,
    config: Option<GameConfig>,
    locale: Option<String>,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<FolderScanReport, String> {
    let english = wants_english(locale.as_deref());
    let selected: Vec<PathBuf> = paths
        .into_iter()
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .map(PathBuf::from)
        .collect();
    if selected.is_empty() {
        return Err(localize(
            english,
            "Selecciona al menos una save (.v2) para analizar.",
            "Select at least one save (.v2) to analyse.",
        ));
    }
    if let Some(bad) = selected.iter().find(|p| {
        !p.is_file()
            || p.extension()
                .and_then(|e| e.to_str())
                .map(|e| !e.eq_ignore_ascii_case("v2"))
                .unwrap_or(true)
    }) {
        return Err(localize(
            english,
            format!(
                "La ruta seleccionada no es un archivo .v2 válido: {}",
                bad.display()
            ),
            format!(
                "The selected path is not a valid .v2 file: {}",
                bad.display()
            ),
        ));
    }
    let config = config.unwrap_or_default();
    let store = history_store(&app, english)?;
    let history = state.history_arc();
    let emit_app = app.clone();
    let report = tauri::async_runtime::spawn_blocking(move || {
        scan_save_files_with_localized(
            &selected,
            &config,
            |path, war, economy| {
                let _guard = history.lock().map_err(|_| {
                    std::io::Error::other(localize(
                        english,
                        "El estado del historial está bloqueado.",
                        "The history state is locked.",
                    ))
                })?;
                store.record(path, war, economy)
            },
            |outcome| {
                let _ = emit_app.emit("evolution-scan-progress", outcome.clone());
            },
            if english { Some("en") } else { Some("es") },
        )
    })
    .await
    .map_err(|e| {
        localize(
            english,
            format!("El análisis de los saves falló: {e}"),
            format!("Analysing the saves failed: {e}"),
        )
    })?;
    Ok(report)
}

/// Builds the evolution timeline from every eligible snapshot in the history.
#[tauri::command]
async fn evolution_get(
    app: AppHandle,
    locale: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<EvolutionContext, String> {
    let english = wants_english(locale.as_deref());
    let store = history_store(&app, english)?;
    let lineage_store = lineage_store(&app, english)?;
    let history = state.history_arc();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = history.lock().map_err(|_| {
            localize(
                english,
                "El estado del historial está bloqueado.",
                "The history state is locked.",
            )
        })?;
        let lineages = lineage_store.load().map_err(|e| {
            localize(
                english,
                format!("No se pudieron leer los linajes: {e}"),
                format!("Could not read lineages: {e}"),
            )
        })?;
        build_evolution_with_lineages(&store, &lineages).map_err(|e| {
            localize(
                english,
                format!("No se pudo construir la evolución: {e}"),
                format!("Could not build the evolution: {e}"),
            )
        })
    })
    .await
    .map_err(|e| {
        localize(
            english,
            format!("La lectura de la evolución falló: {e}"),
            format!("Reading the evolution failed: {e}"),
        )
    })?
}

/// Population breakdown (POP types, cultures, religions) across the evolution
/// timeline for one country, or for the whole world when `tag` is empty.
#[tauri::command]
async fn evolution_breakdown(
    tag: Option<String>,
    app: AppHandle,
    locale: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<BreakdownSeries, String> {
    let english = wants_english(locale.as_deref());
    let store = history_store(&app, english)?;
    let lineage_store = lineage_store(&app, english)?;
    let history = state.history_arc();
    let tag = tag.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = history.lock().map_err(|_| {
            localize(
                english,
                "El estado del historial está bloqueado.",
                "The history state is locked.",
            )
        })?;
        let lineages = lineage_store.load().map_err(|e| {
            localize(
                english,
                format!("No se pudieron leer los linajes: {e}"),
                format!("Could not read lineages: {e}"),
            )
        })?;
        match tag.as_deref() {
            Some(tag) => {
                evolution_country_breakdown_with_lineages(&store, tag, &lineages).map_err(|e| {
                    localize(
                        english,
                        format!("No se pudo leer el desglose de {tag}: {e}"),
                        format!("Could not read the breakdown for {tag}: {e}"),
                    )
                })
            }
            None => {
                let ctx = build_evolution_with_lineages(&store, &lineages).map_err(|e| {
                    localize(
                        english,
                        format!("No se pudo construir la evolución: {e}"),
                        format!("Could not build the evolution: {e}"),
                    )
                })?;
                Ok(world_breakdown(&ctx))
            }
        }
    })
    .await
    .map_err(|e| {
        localize(
            english,
            format!("La lectura del desglose falló: {e}"),
            format!("Reading the breakdown failed: {e}"),
        )
    })?
}

/// Exports the evolution timeline as JSON or CSV (world, countries or a
/// population breakdown for the world/one country).
#[tauri::command(rename_all = "camelCase")]
async fn export_evolution_file(
    kind: String,
    tag: Option<String>,
    output_path: String,
    app: AppHandle,
    locale: Option<String>,
    state: tauri::State<'_, AppState>,
) -> Result<ExportResult, String> {
    let english = wants_english(locale.as_deref());
    let parsed = EvolutionExportKind::parse(&kind).ok_or_else(|| {
        localize(
            english,
            format!("Tipo de exportación de evolución desconocido: {kind}"),
            format!("Unknown evolution export type: {kind}"),
        )
    })?;
    let store = history_store(&app, english)?;
    let lineage_store = lineage_store(&app, english)?;
    let history = state.history_arc();
    let tag = tag.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = history.lock().map_err(|_| {
            localize(
                english,
                "El estado del historial está bloqueado.",
                "The history state is locked.",
            )
        })?;
        let lineages = lineage_store.load().map_err(|e| {
            localize(
                english,
                format!("No se pudieron leer los linajes: {e}"),
                format!("Could not read lineages: {e}"),
            )
        })?;
        let text = export_evolution_with_lineages(&store, parsed, tag.as_deref(), &lineages)
            .map_err(|e| {
                localize(
                    english,
                    format!("No se pudo exportar la evolución: {e}"),
                    format!("Could not export the evolution: {e}"),
                )
            })?;
        let bytes = write_export_file(&output_path, &text, parsed.is_csv(), english)?;
        Ok(ExportResult {
            path: output_path,
            bytes,
            kind: parsed.as_str().to_string(),
        })
    })
    .await
    .map_err(|e| {
        localize(
            english,
            format!("La exportación de la evolución falló: {e}"),
            format!("The evolution export failed: {e}"),
        )
    })?
}

/// Minimal base64 decoder for PNG data URLs produced by the chart canvases.
fn decode_base64(input: &str, english: bool) -> Result<Vec<u8>, String> {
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
            _ => {
                return Err(localize(
                    english,
                    "La imagen PNG no es un base64 válido.",
                    "The PNG image is not valid base64.",
                ))
            }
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
fn save_png_file(
    output_path: String,
    data_url: String,
    locale: Option<String>,
) -> Result<ExportResult, String> {
    let english = wants_english(locale.as_deref());
    let payload = data_url
        .split_once(',')
        .map(|(_, b)| b)
        .unwrap_or(data_url.as_str());
    let bytes = decode_base64(payload, english)?;
    if bytes.is_empty() {
        return Err(localize(
            english,
            "La imagen PNG está vacía.",
            "The PNG image is empty.",
        ));
    }
    let path = Path::new(&output_path);
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                localize(
                    english,
                    format!("No se pudo crear la carpeta {}: {e}", parent.display()),
                    format!("Could not create the folder {}: {e}", parent.display()),
                )
            })?;
        }
    }
    fs::write(path, &bytes).map_err(|e| {
        localize(
            english,
            format!("No se pudo escribir {output_path}: {e}"),
            format!("Could not write {output_path}: {e}"),
        )
    })?;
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
    english: bool,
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
        .map_err(|e| {
            localize(
                english,
                format!("No se pudo iniciar el vigilante de saves: {e}"),
                format!("Could not start the save watcher: {e}"),
            )
        })
}

/// Starts watching a Victoria II save folder. When a new or updated `.v2` save
/// appears (and stays stable for one interval), the backend emits a
/// `save-changed` event with `{ path, modifiedMs, size, detectedAtMs }`.
#[tauri::command(rename_all = "camelCase")]
fn start_save_watch(
    folder: String,
    interval_ms: Option<u64>,
    locale: Option<String>,
    app: AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<WatchStatus, String> {
    let english = wants_english(locale.as_deref());
    let trimmed = folder.trim().to_string();
    if trimmed.is_empty() {
        return Err(localize(
            english,
            "Indica una carpeta de saves para vigilar.",
            "Enter a saves folder to watch.",
        ));
    }
    let path = PathBuf::from(&trimmed);
    if !path.is_dir() {
        return Err(localize(
            english,
            format!("La carpeta de saves no existe o no es un directorio: {trimmed}"),
            format!("The saves folder does not exist or is not a directory: {trimmed}"),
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
        english,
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
    *state.watcher.lock().map_err(|_| {
        localize(
            english,
            "El estado del vigilante está bloqueado.",
            "The watcher state is locked.",
        )
    })? = Some(runtime);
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
            load_map,
            load_map_raster,
            get_flag,
            get_product_icon,
            app_version,
            record_snapshot,
            history_list,
            history_get,
            history_delete,
            history_dir,
            compare_history,
            compare_options,
            compare_free,
            export_compare_file,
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
        assert_eq!(decode_base64("aGVsbG8=", false).unwrap(), b"hello");
        assert_eq!(decode_base64("AAEC", false).unwrap(), vec![0u8, 1, 2]);
        assert!(decode_base64("not base64 !", false).is_err());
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
