//! Core (headless) library for the Victoria II Companion.
//!
//! Everything here is independent from any UI so it can be reused by the
//! Tauri backend, the CLI and the test suite.

pub mod compare;
pub mod config;
pub mod context;
pub mod dds;
pub mod economy;
pub mod evolution;
pub mod export;
pub mod flags;
pub mod history;
pub mod lexer;
pub mod lineage;
pub mod localisation;
pub mod map;
pub mod model;
pub mod mods;
pub mod product_icons;
pub mod save;
pub mod scan;
pub mod tga;
pub mod value;
pub mod wars;

pub use compare::{
    compare_country_options, compare_free_sides, export_free_comparison,
    free_comparison_metrics_csv, free_comparison_products_csv, free_comparison_society_csv,
    CompareBreakdownRow, CompareCountryOption, CompareMetric, CompareProductRow, CompareSide,
    FreeCompareExportKind, FreeComparison, WORLD_TAG,
};
pub use config::GameConfig;
pub use context::{
    analyze_wars, analyze_wars_with, enrich_report, enrich_with_resolution, CountryInfo, WarContext,
};
pub use economy::{
    analyze_economy, analyze_economy_with, EconomyContext, EconomyCountry, EconomyProduct,
    EconomySummary, GdpSectorValue, GdpSectors, MilitaryStats, ProductStorageInfo, SocietyStats,
};
pub use evolution::{
    build_evolution, build_evolution_with_lineages, evolution_breakdown_csv,
    evolution_countries_csv, evolution_country_breakdown,
    evolution_country_breakdown_with_lineages, evolution_world_csv, export_evolution,
    export_evolution_with_lineages, pop_type_label, select_evolution_snapshots, world_breakdown,
    BreakdownSeries, EvolutionContext, EvolutionCountrySeries, EvolutionExportKind, EvolutionPoint,
    EvolutionWorldSeries,
};
pub use export::{
    battles_csv, comparison_countries_csv, comparison_products_csv, comparison_summary_csv,
    comparison_wars_csv, countries_csv, economy_countries_csv, economy_products_csv,
    economy_summary_csv, export_analysis, export_analysis_localized, export_comparison,
    export_snapshot_json, wars_csv, with_utf8_bom, ExportKind, HistoryExportKind,
};
pub use flags::{base64_encode, FlagImage, FlagKind, FlagProvider};
pub use history::{
    build_snapshot, compare_snapshots, compare_snapshots_with_lineages, game_date_to_days,
    game_days_between, unix_ms_now, HistoryStore, RecordOutcome, Snapshot, SnapshotComparison,
    SnapshotCountry, SnapshotEconomy, SnapshotProduct, SnapshotSummary, SnapshotWar,
};
pub use lineage::{
    apply_predecessor, effective_tag_for, effective_tag_of_raw, lineage_view,
    lineage_view_localized, resolve_snapshot, Lineage, LineageCountryOption, LineageData,
    LineageSnapshotView, LineageStore, LineageSuggestion, LineageView, ResolvedCountry,
};
pub use localisation::read_governments_from_path;
pub use map::{
    analyze_map, analyze_map_cached, fallback_country_color, MapCache, MapCountry, MapData,
    MapError, MapProvince, MapState, MapStats,
};
pub use model::*;
pub use mods::{resolve_mods, ModResolution};
pub use product_icons::{IconImage, ProductIconProvider};
pub use save::{SaveData, SaveFile};
pub use scan::{
    list_folder_saves, list_folder_saves_for_store, list_folder_saves_for_store_localized,
    scan_folder_saves, scan_folder_saves_with, scan_folder_saves_with_localized, scan_save_files,
    scan_save_files_with, scan_save_files_with_localized, FolderSaveCandidate, FolderSaveListing,
    FolderSaveOutcome, FolderScanReport,
};
