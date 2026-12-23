//! `sim-cli content queue|claims|lint` handlers (content-workflow spec §5). Kept out of
//! `main.rs`, which only wires the subcommands, so parallel CLI work merges cleanly.

use content::types::LevelId;
use std::path::Path;
use std::process::ExitCode;

fn load(dir: &Path) -> Result<content::ContentTree, ExitCode> {
    content::load_dir(dir).map_err(|e| {
        eprintln!("{e}");
        ExitCode::from(2)
    })
}

fn parse_level(s: &str) -> Option<LevelId> {
    serde_json::from_value(serde_json::Value::String(s.to_string())).ok()
}

/// Exit codes: 0 printed, 1 the curriculum cannot be built (the validation report is printed),
/// 2 bad arguments or an unusable directory.
pub fn queue(dir: &Path, level: Option<&str>, batch_size: Option<usize>, json: bool) -> ExitCode {
    let level = match level.map(|l| (l, parse_level(l))) {
        None => None,
        Some((_, Some(l))) => Some(l),
        Some((l, None)) => {
            eprintln!("unknown level {l} (expected L0 to L6)");
            return ExitCode::from(2);
        }
    };
    if batch_size == Some(0) {
        eprintln!("--batch-size must be at least 1");
        return ExitCode::from(2);
    }
    let tree = match load(dir) {
        Ok(t) => t,
        Err(code) => return code,
    };
    match content::queue::queue(&tree, level, batch_size) {
        Err(report) => {
            crate::print_report(&report, json);
            ExitCode::from(1)
        }
        Ok(q) => {
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&q).expect("serializable")
                );
            } else {
                print!("{}", q.to_text());
            }
            ExitCode::SUCCESS
        }
    }
}
