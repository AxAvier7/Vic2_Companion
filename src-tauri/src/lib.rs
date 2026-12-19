use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Instant;

use vic2_core::{
    analyze_economy_with, analyze_wars_with, EconomyContext, FlagProvider, GameConfig, WarContext,
};

/// State that survives between Tauri commands. The flag index is expensive to
/// build (mods can ship thousands of flag files), so it is cached after every
/// successful save load. The sequence number makes sure an older background
/// economy pass can never replace the flags of a newer save.
struct FlagState {
    seq: u64,
    provider: Option<FlagProvider>,
}

impl Default for FlagState {
    fn default() -> Self {
        Self {
            seq: 0,
            provider: None,
        }
    }
}

#[derive(Default)]
struct AppState {
    flags: Mutex<FlagState>,
    request_seq: AtomicU64,
}

impl AppState {
    fn next_request_seq(&self) -> u64 {
        self.request_seq.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn install_flags(&self, seq: u64, provider: FlagProvider) {
        if let Ok(mut guard) = self.flags.lock() {
            if seq > guard.seq {
                guard.seq = seq;
                guard.provider = Some(provider);
            }
        }
    }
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
    let (context, resolution) = analyze_wars_with(std::path::Path::new(&path), &config)
        .map_err(|e| format!("No se pudo abrir el save: {e}"))?;
    let provider = FlagProvider::new(&resolution.mods, resolution.game_dir.as_deref());
    state.install_flags(seq, provider);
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
) -> Result<EconomyContext, String> {
    let seq = state.next_request_seq();
    let started = Instant::now();
    let config = config.unwrap_or_default();
    // Parsing a 50 MB save takes a while; do it off the UI thread.
    let task_path = path.clone();
    let (context, resolution) = tauri::async_runtime::spawn_blocking(move || {
        analyze_economy_with(std::path::Path::new(&task_path), &config)
    })
    .await
    .map_err(|e| format!("El análisis de economía falló: {e}"))?
    .map_err(|e| format!("No se pudo analizar la economía: {e}"))?;
    // Keep flags available even if this command is invoked without `load_save`.
    let provider = FlagProvider::new(&resolution.mods, resolution.game_dir.as_deref());
    state.install_flags(seq, provider);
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
/// base game flags; TGA files are converted to PNG on the fly). `None` lets
/// the frontend fall back to the bundled vanilla flags.
#[tauri::command]
fn get_flag(tag: String, state: tauri::State<'_, AppState>) -> Option<String> {
    let guard = state.flags.lock().ok()?;
    let provider = guard.provider.as_ref()?;
    provider.load(&tag).map(|image| image.data_url())
}

#[tauri::command]
fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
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
            app_version
        ])
        .run(tauri::generate_context!())
        .expect("error while running Victoria II Companion");
}
