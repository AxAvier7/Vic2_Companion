use std::path::PathBuf;
use std::process::ExitCode;

use vic2_core::{
    analyze_economy, analyze_economy_with, analyze_wars, analyze_wars_with, build_evolution,
    compare_snapshots, export_analysis, export_comparison, export_evolution, export_snapshot_json,
    resolve_mods, scan_folder_saves_with, with_utf8_bom, EvolutionExportKind, ExportKind,
    FlagProvider, GameConfig, HistoryExportKind, HistoryStore, ProductIconProvider, SaveFile,
};

fn print_usage() {
    eprintln!(
        "Usage:\n  vic2-cli summary <save.v2>\n  vic2-cli wars-json <save.v2> [--output file]\n  vic2-cli context-json <save.v2> [--game-dir dir] [--mod path]... [--output file]\n  vic2-cli economy-json <save.v2> [--game-dir dir] [--mod path]... [--output file]\n  vic2-cli flag <TAG> [--government name] [--game-dir dir] [--mod path]... [--output file.png]\n  vic2-cli product-icon <good> [--game-dir dir] [--mod path]... [--output file.png]\n  vic2-cli export <save.v2> --kind <kind> [--game-dir dir] [--mod path]... [--output file]\n      kinds: wars-json, wars-csv, battles-csv, countries-csv, economy-json,\n             economy-summary-csv, economy-countries-csv, economy-products-csv\n  vic2-cli history-record <save.v2> --data-dir <dir> [--game-dir dir] [--mod path]... [--no-economy] [--output file]\n  vic2-cli history-scan <folder> --data-dir <dir> [--game-dir dir] [--mod path]... [--output file]\n  vic2-cli history-list --data-dir <dir> [--output file]\n  vic2-cli history-compare <from-id> <to-id> --data-dir <dir> [--kind <kind>] [--output file]\n      kinds: comparison-json, comparison-summary-csv, comparison-countries-csv,\n             comparison-products-csv, comparison-wars-csv\n  vic2-cli history-export <id> --data-dir <dir> [--kind snapshot-json] [--output file]\n  vic2-cli history-delete <id> --data-dir <dir>\n  vic2-cli evolution-json --data-dir <dir> [--output file]\n  vic2-cli evolution-export --kind <kind> --data-dir <dir> [--tag TAG] [--output file]\n      kinds: evolution-json, evolution-world-csv, evolution-countries-csv,\n             evolution-cultures-csv, evolution-religions-csv, evolution-pop-types-csv"
    );
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(cmd) = args.next() else {
        print_usage();
        return ExitCode::from(2);
    };
    let rest: Vec<String> = args.collect();

    match cmd.as_str() {
        "summary" => run_summary(&rest),
        "wars-json" => run_wars_json(&rest),
        "context-json" => run_context_json(&rest),
        "economy-json" => run_economy_json(&rest),
        "flag" => run_flag(&rest),
        "product-icon" => run_product_icon(&rest),
        "export" => run_export(&rest),
        "history-record" => run_history_record(&rest),
        "history-scan" => run_history_scan(&rest),
        "history-list" => run_history_list(&rest),
        "history-compare" => run_history_compare(&rest),
        "history-export" => run_history_export(&rest),
        "history-delete" => run_history_delete(&rest),
        "evolution-json" => run_evolution_json(&rest),
        "evolution-export" => run_evolution_export(&rest),
        _ => {
            eprintln!("Unknown command: {cmd}");
            print_usage();
            ExitCode::from(2)
        }
    }
}

struct Options {
    positional: Vec<String>,
    output: Option<String>,
    data_dir: Option<String>,
    kind: Option<String>,
    government: Option<String>,
    tag: Option<String>,
    no_economy: bool,
    config: GameConfig,
}

fn parse_options(args: &[String]) -> Options {
    let mut opts = Options {
        positional: Vec::new(),
        output: None,
        data_dir: None,
        kind: None,
        government: None,
        tag: None,
        no_economy: false,
        config: GameConfig::default(),
    };
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--output" | "-o" => {
                i += 1;
                if i < args.len() {
                    opts.output = Some(args[i].clone());
                }
            }
            "--data-dir" => {
                i += 1;
                if i < args.len() {
                    opts.data_dir = Some(args[i].clone());
                }
            }
            "--kind" => {
                i += 1;
                if i < args.len() {
                    opts.kind = Some(args[i].clone());
                }
            }
            "--government" => {
                i += 1;
                if i < args.len() {
                    opts.government = Some(args[i].clone());
                }
            }
            "--tag" => {
                i += 1;
                if i < args.len() {
                    opts.tag = Some(args[i].clone());
                }
            }
            "--no-economy" => opts.no_economy = true,
            "--game-dir" => {
                i += 1;
                if i < args.len() {
                    opts.config.game_dir = Some(args[i].clone());
                }
            }
            "--mod" => {
                i += 1;
                if i < args.len() {
                    opts.config.mod_paths.push(args[i].clone());
                }
            }
            other => opts.positional.push(other.to_string()),
        }
        i += 1;
    }
    opts
}

fn write_or_print(text: &str, output: Option<&str>, label: &str, elapsed_ms: f64) -> ExitCode {
    if let Some(out) = output {
        if let Err(e) = std::fs::write(out, text) {
            eprintln!("Could not write {out}: {e}");
            return ExitCode::from(1);
        }
        println!("Wrote {out} ({label}, {elapsed_ms:.1} ms)");
    } else {
        println!("{text}");
    }
    ExitCode::SUCCESS
}

fn run_summary(args: &[String]) -> ExitCode {
    let opts = parse_options(args);
    let Some(path) = opts.positional.first() else {
        eprintln!("Missing save file path");
        return ExitCode::from(2);
    };
    let path = PathBuf::from(path);
    let file = match SaveFile::open(&path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("Could not open {}: {e}", path.display());
            return ExitCode::from(1);
        }
    };
    let started = std::time::Instant::now();
    let report = file.parse_wars();
    let elapsed = started.elapsed();

    println!("Save: {}", path.display());
    println!("Size: {} bytes", file.bytes().len());
    println!(
        "Date: {}  Start: {}  Player: {}",
        report.metadata.date, report.metadata.start_date, report.metadata.player
    );
    println!("Wars: {}", report.wars.len());
    let active = report.wars.iter().filter(|w| w.active).count();
    let battles: usize = report.wars.iter().map(|w| w.battles.len()).sum();
    let losses: i64 = report
        .wars
        .iter()
        .flat_map(|w| &w.battles)
        .map(|b| b.total_losses)
        .sum();
    println!("Active wars: {active}  Battles: {battles}  Battle losses: {losses}");
    for w in report.wars.iter().take(10) {
        println!(
            "  [{}] {} | {} vs {} | {} -> {} | b={} wg={} | cb={}",
            if w.active { "A" } else { "P" },
            w.name,
            w.original_attacker,
            w.original_defender,
            w.start_date,
            w.end_date,
            w.battles.len(),
            w.war_goals.len(),
            w.casus_belli
        );
    }
    println!("Parsed in {:.1} ms", elapsed.as_secs_f64() * 1000.0);
    ExitCode::SUCCESS
}

fn run_wars_json(args: &[String]) -> ExitCode {
    let opts = parse_options(args);
    let Some(path) = opts.positional.first() else {
        eprintln!("Missing save file path");
        return ExitCode::from(2);
    };
    let file = match SaveFile::open(path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("Could not open {path}: {e}");
            return ExitCode::from(1);
        }
    };
    let started = std::time::Instant::now();
    let report = file.parse_wars();
    let elapsed = started.elapsed().as_secs_f64() * 1000.0;
    let json = match serde_json::to_string_pretty(&report) {
        Ok(j) => j,
        Err(e) => {
            eprintln!("Serialization failed: {e}");
            return ExitCode::from(1);
        }
    };
    write_or_print(&json, opts.output.as_deref(), "json", elapsed)
}

fn run_context_json(args: &[String]) -> ExitCode {
    let opts = parse_options(args);
    let Some(path) = opts.positional.first() else {
        eprintln!("Missing save file path");
        return ExitCode::from(2);
    };
    let started = std::time::Instant::now();
    let context = match analyze_wars(&PathBuf::from(path), &opts.config) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Could not analyze {path}: {e}");
            return ExitCode::from(1);
        }
    };
    let elapsed = started.elapsed().as_secs_f64() * 1000.0;
    let json = match serde_json::to_string_pretty(&context) {
        Ok(j) => j,
        Err(e) => {
            eprintln!("Serialization failed: {e}");
            return ExitCode::from(1);
        }
    };
    write_or_print(&json, opts.output.as_deref(), "json", elapsed)
}

fn run_economy_json(args: &[String]) -> ExitCode {
    let opts = parse_options(args);
    let Some(path) = opts.positional.first() else {
        eprintln!("Missing save file path");
        return ExitCode::from(2);
    };
    let started = std::time::Instant::now();
    let context = match analyze_economy(&PathBuf::from(path), &opts.config) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Could not analyze {path}: {e}");
            return ExitCode::from(1);
        }
    };
    let elapsed = started.elapsed().as_secs_f64() * 1000.0;
    let json = match serde_json::to_string(&context) {
        Ok(j) => j,
        Err(e) => {
            eprintln!("Serialization failed: {e}");
            return ExitCode::from(1);
        }
    };
    write_or_print(&json, opts.output.as_deref(), "json", elapsed)
}

fn run_flag(args: &[String]) -> ExitCode {
    let opts = parse_options(args);
    let Some(tag) = opts.positional.first() else {
        eprintln!("Missing country tag");
        return ExitCode::from(2);
    };
    let game_dir = opts.config.game_dir_path();
    let mods = opts.config.mod_path_bufs();
    // Mod resolution only needs a save path for vanilla/mod-name detection.
    let placeholder_save = PathBuf::new();
    let resolution = resolve_mods(game_dir.as_deref(), &mods, &placeholder_save);
    let provider = FlagProvider::new(&resolution.mods, resolution.game_dir.as_deref());
    let image = match opts.government.as_deref() {
        Some(government) => provider.load_for_government(tag, government),
        None => provider.load(tag),
    };
    let Some(image) = image else {
        eprintln!(
            "No flag found for {tag} (mods: {:?})",
            resolution.mod_names()
        );
        return ExitCode::from(1);
    };
    if let Some(out) = opts.output.as_deref() {
        if let Err(e) = std::fs::write(out, &image.bytes) {
            eprintln!("Could not write {out}: {e}");
            return ExitCode::from(1);
        }
        println!("Wrote {out} ({}, {} bytes)", image.mime, image.bytes.len());
    } else {
        println!("{}", image.data_url());
    }
    ExitCode::SUCCESS
}

fn run_product_icon(args: &[String]) -> ExitCode {
    let opts = parse_options(args);
    let Some(good) = opts.positional.first() else {
        eprintln!("Missing product name");
        return ExitCode::from(2);
    };
    let game_dir = opts.config.game_dir_path();
    let mods = opts.config.mod_path_bufs();
    // Mod resolution only needs a save path for vanilla/mod-name detection.
    let placeholder_save = PathBuf::new();
    let resolution = resolve_mods(game_dir.as_deref(), &mods, &placeholder_save);
    let provider = ProductIconProvider::new(&resolution.mods, resolution.game_dir.as_deref());
    let Some(image) = provider.load_icon(good) else {
        eprintln!(
            "No icon found for {good} (mods: {:?})",
            resolution.mod_names()
        );
        return ExitCode::from(1);
    };
    if let Some(out) = opts.output.as_deref() {
        if let Err(e) = std::fs::write(out, &image.bytes) {
            eprintln!("Could not write {out}: {e}");
            return ExitCode::from(1);
        }
        println!("Wrote {out} ({}, {} bytes)", image.mime, image.bytes.len());
    } else {
        println!("{}", image.data_url());
    }
    ExitCode::SUCCESS
}

fn write_text(
    text: &str,
    output: Option<&str>,
    bom: bool,
    label: &str,
    elapsed_ms: f64,
) -> ExitCode {
    if let Some(out) = output {
        let path = PathBuf::from(out);
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                if let Err(e) = std::fs::create_dir_all(parent) {
                    eprintln!("Could not create {}: {e}", parent.display());
                    return ExitCode::from(1);
                }
            }
        }
        let payload = if bom {
            with_utf8_bom(text)
        } else {
            text.to_string()
        };
        if let Err(e) = std::fs::write(&path, payload.as_bytes()) {
            eprintln!("Could not write {out}: {e}");
            return ExitCode::from(1);
        }
        println!(
            "Wrote {out} ({label}, {} bytes, {elapsed_ms:.1} ms)",
            payload.len()
        );
    } else {
        print!("{text}");
        if !text.ends_with('\n') {
            println!();
        }
        let _ = elapsed_ms;
    }
    ExitCode::SUCCESS
}

fn run_export(args: &[String]) -> ExitCode {
    let opts = parse_options(args);
    let Some(path) = opts.positional.first() else {
        eprintln!("Missing save file path");
        return ExitCode::from(2);
    };
    let Some(kind_text) = opts.kind.as_deref() else {
        eprintln!("Missing --kind (see usage for the available export kinds)");
        return ExitCode::from(2);
    };
    let Some(kind) = ExportKind::parse(kind_text) else {
        eprintln!("Unknown export kind: {kind_text}");
        return ExitCode::from(2);
    };
    let started = std::time::Instant::now();
    let save = PathBuf::from(path);
    let text = if kind.requires_economy() {
        match analyze_economy_with(&save, &opts.config) {
            Ok((economy, _)) => export_analysis(kind, None, Some(&economy)),
            Err(e) => {
                eprintln!("Could not analyze economy of {path}: {e}");
                return ExitCode::from(1);
            }
        }
    } else {
        match analyze_wars_with(&save, &opts.config) {
            Ok((wars, _)) => export_analysis(kind, Some(&wars), None),
            Err(e) => {
                eprintln!("Could not analyze {path}: {e}");
                return ExitCode::from(1);
            }
        }
    };
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    let text = match text {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    write_text(
        &text,
        opts.output.as_deref(),
        kind.is_csv(),
        kind.as_str(),
        elapsed_ms,
    )
}

fn require_data_dir(opts: &Options) -> Result<PathBuf, ExitCode> {
    match opts.data_dir.as_deref() {
        Some(dir) if !dir.trim().is_empty() => Ok(PathBuf::from(dir)),
        _ => {
            eprintln!("Missing --data-dir");
            Err(ExitCode::from(2))
        }
    }
}

fn run_history_record(args: &[String]) -> ExitCode {
    let opts = parse_options(args);
    let Some(path) = opts.positional.first() else {
        eprintln!("Missing save file path");
        return ExitCode::from(2);
    };
    let data_dir = match require_data_dir(&opts) {
        Ok(d) => d,
        Err(code) => return code,
    };
    let save = PathBuf::from(path);
    let started = std::time::Instant::now();
    let (war, _) = match analyze_wars_with(&save, &opts.config) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("Could not analyze {path}: {e}");
            return ExitCode::from(1);
        }
    };
    let economy = if opts.no_economy {
        None
    } else {
        match analyze_economy_with(&save, &opts.config) {
            Ok((eco, _)) => Some(eco),
            Err(e) => {
                eprintln!("Could not analyze economy of {path}: {e}");
                return ExitCode::from(1);
            }
        }
    };
    let store = HistoryStore::new(&data_dir);
    let outcome = match store.record(&save, &war, economy.as_ref()) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("Could not record snapshot: {e}");
            return ExitCode::from(1);
        }
    };
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    let json = match serde_json::to_string_pretty(&outcome) {
        Ok(j) => j,
        Err(e) => {
            eprintln!("Serialization failed: {e}");
            return ExitCode::from(1);
        }
    };
    if let Some(out) = opts.output.as_deref() {
        write_text(&json, Some(out), false, "record", elapsed_ms)
    } else {
        eprintln!(
            "Snapshot {} ({}) en {:.1} ms",
            outcome.snapshot.id,
            if outcome.created {
                "nuevo"
            } else {
                "ya existía"
            },
            elapsed_ms
        );
        println!("{json}");
        ExitCode::SUCCESS
    }
}

fn run_history_scan(args: &[String]) -> ExitCode {
    let opts = parse_options(args);
    let Some(folder) = opts.positional.first() else {
        eprintln!("Missing saves folder path");
        return ExitCode::from(2);
    };
    let data_dir = match require_data_dir(&opts) {
        Ok(d) => d,
        Err(code) => return code,
    };
    let store = HistoryStore::new(&data_dir);
    let started = std::time::Instant::now();
    let report = match scan_folder_saves_with(
        &PathBuf::from(folder),
        &opts.config,
        |path, war, economy| store.record(path, war, economy),
        |outcome| {
            eprintln!(
                "[{}] {} {}{}",
                outcome.status,
                outcome.file_name,
                outcome.game_date,
                outcome
                    .error
                    .as_deref()
                    .map(|e| format!(": {e}"))
                    .unwrap_or_default()
            );
        },
    ) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("Could not scan {folder}: {e}");
            return ExitCode::from(1);
        }
    };
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    let json = match serde_json::to_string_pretty(&report) {
        Ok(j) => j,
        Err(e) => {
            eprintln!("Serialization failed: {e}");
            return ExitCode::from(1);
        }
    };
    eprintln!(
        "{} files: {} nuevos, {} actualizados, {} sin cambios, {} errores",
        report.files, report.created, report.updated, report.unchanged, report.failed
    );
    write_text(&json, opts.output.as_deref(), false, "scan", elapsed_ms)
}

fn run_evolution_json(args: &[String]) -> ExitCode {
    let opts = parse_options(args);
    let data_dir = match require_data_dir(&opts) {
        Ok(d) => d,
        Err(code) => return code,
    };
    let store = HistoryStore::new(&data_dir);
    let started = std::time::Instant::now();
    let ctx = match build_evolution(&store) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Could not build evolution: {e}");
            return ExitCode::from(1);
        }
    };
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    let json = match serde_json::to_string_pretty(&ctx) {
        Ok(j) => j,
        Err(e) => {
            eprintln!("Serialization failed: {e}");
            return ExitCode::from(1);
        }
    };
    write_text(
        &json,
        opts.output.as_deref(),
        false,
        "evolution",
        elapsed_ms,
    )
}

fn run_evolution_export(args: &[String]) -> ExitCode {
    let opts = parse_options(args);
    let data_dir = match require_data_dir(&opts) {
        Ok(d) => d,
        Err(code) => return code,
    };
    let kind = match opts.kind.as_deref() {
        Some(text) => match EvolutionExportKind::parse(text) {
            Some(k) => k,
            None => {
                eprintln!("Unknown evolution export kind: {text}");
                return ExitCode::from(2);
            }
        },
        None => EvolutionExportKind::Json,
    };
    let store = HistoryStore::new(&data_dir);
    let started = std::time::Instant::now();
    let text = match export_evolution(&store, kind, opts.tag.as_deref()) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("Could not export evolution: {e}");
            return ExitCode::from(1);
        }
    };
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    write_text(
        &text,
        opts.output.as_deref(),
        kind.is_csv(),
        kind.as_str(),
        elapsed_ms,
    )
}

fn run_history_list(args: &[String]) -> ExitCode {
    let opts = parse_options(args);
    let data_dir = match require_data_dir(&opts) {
        Ok(d) => d,
        Err(code) => return code,
    };
    let store = HistoryStore::new(&data_dir);
    let list = match store.list() {
        Ok(l) => l,
        Err(e) => {
            eprintln!("Could not read history: {e}");
            return ExitCode::from(1);
        }
    };
    if let Some(out) = opts.output.as_deref() {
        let json = match serde_json::to_string_pretty(&list) {
            Ok(j) => j,
            Err(e) => {
                eprintln!("Serialization failed: {e}");
                return ExitCode::from(1);
            }
        };
        return write_text(&json, Some(out), false, "list", 0.0);
    }
    if list.is_empty() {
        println!("No snapshots in {}", data_dir.display());
        return ExitCode::SUCCESS;
    }
    for s in &list {
        println!(
            "{} | {} | {} ({}) | PIB {:.2} | {} guerras ({} activas) | {} batallas / {} bajas | {} países, {} productos{} | {}",
            s.id,
            s.game_date,
            s.player_name,
            s.player,
            s.total_gdp,
            s.wars,
            s.active_wars,
            s.battles,
            s.battle_losses,
            s.countries,
            s.products,
            if s.has_economy { "" } else { " (sin economía)" },
            s.source_path
        );
    }
    println!("{} snapshots", list.len());
    ExitCode::SUCCESS
}

fn run_history_compare(args: &[String]) -> ExitCode {
    let opts = parse_options(args);
    if opts.positional.len() < 2 {
        eprintln!("Missing snapshot ids (from and to)");
        return ExitCode::from(2);
    }
    let data_dir = match require_data_dir(&opts) {
        Ok(d) => d,
        Err(code) => return code,
    };
    let store = HistoryStore::new(&data_dir);
    let from = match store.get(&opts.positional[0]) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Could not read {}: {e}", opts.positional[0]);
            return ExitCode::from(1);
        }
    };
    let to = match store.get(&opts.positional[1]) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Could not read {}: {e}", opts.positional[1]);
            return ExitCode::from(1);
        }
    };
    let kind = match opts.kind.as_deref() {
        Some(text) => match HistoryExportKind::parse(text) {
            Some(k) if k.needs_comparison() => k,
            _ => {
                eprintln!("Unknown comparison export kind: {text}");
                return ExitCode::from(2);
            }
        },
        None => HistoryExportKind::ComparisonJson,
    };
    let comparison = compare_snapshots(&from, &to);
    let text = match export_comparison(kind, &comparison) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    write_text(
        &text,
        opts.output.as_deref(),
        kind.is_csv(),
        kind.as_str(),
        0.0,
    )
}

fn run_history_export(args: &[String]) -> ExitCode {
    let opts = parse_options(args);
    let Some(id) = opts.positional.first() else {
        eprintln!("Missing snapshot id");
        return ExitCode::from(2);
    };
    let data_dir = match require_data_dir(&opts) {
        Ok(d) => d,
        Err(code) => return code,
    };
    let kind = match opts.kind.as_deref() {
        Some(text) => match HistoryExportKind::parse(text) {
            Some(HistoryExportKind::SnapshotJson) => HistoryExportKind::SnapshotJson,
            _ => {
                eprintln!(
                    "history-export only supports --kind snapshot-json (use history-compare for comparisons)"
                );
                return ExitCode::from(2);
            }
        },
        None => HistoryExportKind::SnapshotJson,
    };
    let store = HistoryStore::new(&data_dir);
    let snapshot = match store.get(id) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Could not read {id}: {e}");
            return ExitCode::from(1);
        }
    };
    let text = match export_snapshot_json(&snapshot) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::from(1);
        }
    };
    write_text(
        &text,
        opts.output.as_deref(),
        kind.is_csv(),
        kind.as_str(),
        0.0,
    )
}

fn run_history_delete(args: &[String]) -> ExitCode {
    let opts = parse_options(args);
    let Some(id) = opts.positional.first() else {
        eprintln!("Missing snapshot id");
        return ExitCode::from(2);
    };
    let data_dir = match require_data_dir(&opts) {
        Ok(d) => d,
        Err(code) => return code,
    };
    let store = HistoryStore::new(&data_dir);
    match store.delete(id) {
        Ok(true) => {
            println!("Deleted snapshot {id}");
            ExitCode::SUCCESS
        }
        Ok(false) => {
            eprintln!("Snapshot not found: {id}");
            ExitCode::from(1)
        }
        Err(e) => {
            eprintln!("Could not delete {id}: {e}");
            ExitCode::from(1)
        }
    }
}
