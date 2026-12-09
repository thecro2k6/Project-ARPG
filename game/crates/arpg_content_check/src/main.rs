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

fn run_check(root: &Path) -> Result<usize, String> {
    let bundle = load_content_directory(root).map_err(|err| err.to_string())?;
    let issues = validate_bundle(&bundle);

    if issues.is_empty() {
        return Ok(bundle.zones.len());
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
        Ok(zone_count) => {
            println!(
                "Content validation succeeded ({zone_count} zone(s) checked in '{}').",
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
    fn passes_on_valid_fixture_directory() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/valid");
        assert!(run_check(&path).is_ok());
    }

    #[test]
    fn fails_on_duplicate_id_fixture_directory() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/invalid_duplicate");
        assert!(run_check(&path).is_err());
    }
}
