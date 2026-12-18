use std::time::Instant;

use vic2_core::{SaveFile, WarReport};

/// Reads a Victoria II save file and returns metadata + all wars.
/// Phase 1 only covers the war module; economy is added in Phase 2.
#[tauri::command]
fn load_save(path: String) -> Result<WarReport, String> {
    let started = Instant::now();
    let file = SaveFile::open(&path).map_err(|e| format!("No se pudo abrir el save: {e}"))?;
    let report = file.parse_wars();
    eprintln!(
        "Loaded {} ({} wars) in {:.1} ms",
        path,
        report.wars.len(),
        started.elapsed().as_secs_f64() * 1000.0
    );
    Ok(report)
}

#[tauri::command]
fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![load_save, app_version])
        .run(tauri::generate_context!())
        .expect("error while running Victoria II Companion");
}
