use std::path::PathBuf;
use std::process::ExitCode;

use vic2_core::SaveFile;

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(cmd) = args.next() else {
        eprintln!("Usage: vic2-cli <summary|wars-json> <save.v2> [--output file]");
        return ExitCode::from(2);
    };
    let Some(path) = args.next() else {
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

    match cmd.as_str() {
        "summary" => {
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
        }
        "wars-json" => {
            let json = match serde_json::to_string_pretty(&report) {
                Ok(j) => j,
                Err(e) => {
                    eprintln!("Serialization failed: {e}");
                    return ExitCode::from(1);
                }
            };
            if let Some(pos) = args.position(|a| a == "--output") {
                if let Some(out) = args.nth(pos) {
                    if let Err(e) = std::fs::write(&out, json) {
                        eprintln!("Could not write {out}: {e}");
                        return ExitCode::from(1);
                    }
                    println!("Wrote {out} ({:.1} ms)", elapsed.as_secs_f64() * 1000.0);
                    return ExitCode::SUCCESS;
                }
            }
            println!("{json}");
        }
        _ => {
            eprintln!("Unknown command: {cmd}");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}
