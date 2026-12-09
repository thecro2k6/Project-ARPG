//! Command-line content validation utility for Project ARPG.
//!
//! Usage:
//! ```text
//! cargo run -p arpg_content_check -- assets/data
//! ```

use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use arpg_content::{load_content_directory, validate_bundle};

struct CheckSummary {
    zones: usize,
    skills: usize,
    enemies: usize,
}

fn run_check(root: &Path) -> Result<CheckSummary, String> {
    let bundle = load_content_directory(root).map_err(|err| err.to_string())?;
    let issues = validate_bundle(&bundle);

    if issues.is_empty() {
        return Ok(CheckSummary {
            zones: bundle.zones.len(),
            skills: bundle.skills.len(),
            enemies: bundle.enemies.len(),
        });
    }

    let formatted = issues
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    Err(formatted)
}

fn main() -> ExitCode {
    let target = env::args_os()
        .nth(1)
        .map_or_else(|| PathBuf::from("assets/data"), PathBuf::from);

    match run_check(&target) {
        Ok(summary) => {
            println!(
                "Content validation succeeded ({} zone(s), {} skill(s), {} enemy archetype(s) checked in '{}').",
                summary.zones,
                summary.skills,
                summary.enemies,
                target.display()
            );
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("Content validation failed:\n{message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passes_on_valid_fixture_and_assets_directories() {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/valid");
        assert!(run_check(&fixture).is_ok());

        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/data");
        let Ok(summary) = run_check(&assets) else {
            panic!("assets/data must validate cleanly");
        };
        assert_eq!(summary.zones, 2);
        assert_eq!(summary.skills, 4);
        assert_eq!(summary.enemies, 2);
    }

    #[test]
    fn fails_on_invalid_fixtures() {
        for invalid_dir in ["invalid_duplicate", "invalid_skill", "invalid_enemy"] {
            let path = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../tests/fixtures")
                .join(invalid_dir);
            assert!(
                run_check(&path).is_err(),
                "expected fixture '{invalid_dir}' to fail validation"
            );
        }
    }
}
