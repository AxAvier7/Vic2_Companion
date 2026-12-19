use std::path::PathBuf;
use std::process::ExitCode;

use vic2_core::{
    analyze_economy, analyze_wars, resolve_mods, FlagProvider, GameConfig, SaveFile,
};

fn print_usage() {
    eprintln!(
        "Usage:\n  vic2-cli summary <save.v2>\n  vic2-cli wars-json <save.v2> [--output file]\n  vic2-cli context-json <save.v2> [--game-dir dir] [--mod path]... [--output file]\n  vic2-cli economy-json <save.v2> [--game-dir dir] [--mod path]... [--output file]\n  vic2-cli flag <TAG> [--game-dir dir] [--mod path]... [--output file.png]"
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
    config: GameConfig,
}

fn parse_options(args: &[String]) -> Options {
    let mut opts = Options {
        positional: Vec::new(),
        output: None,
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
    let Some(image) = provider.load(tag) else {
        eprintln!("No flag found for {tag} (mods: {:?})", resolution.mod_names());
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
