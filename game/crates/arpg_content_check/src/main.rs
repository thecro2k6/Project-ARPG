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
    modifiers: usize,
    items: usize,
    loot_tables: usize,
    passives: usize,
    objectives: usize,
    campaigns: usize,
    bosses: usize,
    recipes: usize,
}

fn run_check(root: &Path) -> Result<CheckSummary, String> {
    let bundle = load_content_directory(root).map_err(|err| err.to_string())?;
    let issues = validate_bundle(&bundle);

    if issues.is_empty() {
        return Ok(CheckSummary {
            zones: bundle.zones.len(),
            skills: bundle.skills.len(),
            enemies: bundle.enemies.len(),
            modifiers: bundle.modifiers.len(),
            items: bundle.items.len(),
            loot_tables: bundle.loot_tables.len(),
            passives: bundle.passives.len(),
            objectives: bundle.objectives.len(),
            campaigns: bundle.campaigns.len(),
            bosses: bundle.bosses.len(),
            recipes: bundle.recipes.len(),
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
                "Content validation succeeded ({} zone(s), {} skill(s), {} enemy archetype(s), {} modifier(s), {} item(s), {} loot table(s), {} passive node(s), {} objective(s), {} campaign(s), {} boss(es), {} crafting recipe(s) checked in '{}').",
                summary.zones,
                summary.skills,
                summary.enemies,
                summary.modifiers,
                summary.items,
                summary.loot_tables,
                summary.passives,
                summary.objectives,
                summary.campaigns,
                summary.bosses,
                summary.recipes,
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
        let Ok(fixture_summary) = run_check(&fixture) else {
            panic!("valid fixture must validate cleanly");
        };
        assert!(fixture_summary.items >= 1);
        assert!(fixture_summary.loot_tables >= 1);
        assert!(fixture_summary.passives >= 1);
        assert!(fixture_summary.objectives >= 1);
        assert_eq!(fixture_summary.campaigns, 1);
        assert_eq!(fixture_summary.bosses, 1);
        assert_eq!(fixture_summary.recipes, 1);

        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/data");
        let Ok(summary) = run_check(&assets) else {
            panic!("assets/data must validate cleanly");
        };
        assert_eq!(summary.zones, 3);
        assert_eq!(summary.skills, 4);
        assert_eq!(summary.enemies, 2);
        assert_eq!(summary.modifiers, 5);
        assert_eq!(summary.items, 6);
        assert_eq!(summary.loot_tables, 3);
        assert_eq!(summary.passives, 7);
        assert_eq!(summary.objectives, 4);
        assert_eq!(summary.campaigns, 1);
        assert_eq!(summary.bosses, 1);
        assert_eq!(summary.recipes, 1);
    }

    #[test]
    fn fails_on_invalid_fixtures() {
        for invalid_dir in [
            "invalid_duplicate",
            "invalid_skill",
            "invalid_enemy",
            "invalid_item",
            "invalid_loot",
            "invalid_passive",
            "invalid_campaign",
            "invalid_objective",
            "invalid_transition",
            "invalid_boss",
            "invalid_recipe",
        ] {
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
