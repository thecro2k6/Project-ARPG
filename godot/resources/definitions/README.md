# Authored Definitions

Godot-native authored content is stored as typed `.tres` or `.res` Resources and loaded through `ContentResourceLoader`. The loader reads files directly from the following namespace directories; filenames and Resource UIDs are not game identity.

| Content namespace | Directory | Resource class |
|---|---|---|
| `item` | `items/` | `ItemDefinitionResource` |
| `mod` | `modifiers/` | `ModifierDefinition` |
| `skill` | `skills/` | `SkillDefinitionResource` |
| `passive` | `passives/` | `PassiveDefinitionResource` |
| `enemy` | `enemies/` | `EnemyDefinitionResource` |
| `zone` | `zones/` | `ZoneDefinitionResource` |
| `enc` | `encounters/` | `EncounterDefinitionResource` |
| `obj` | `objectives/` | `ObjectiveDefinitionResource` |
| `rew` | `rewards/` | `RewardDefinitionResource` |
| `campaign` | `campaigns/` | `CampaignDefinitionResource` |
| `loot` | `loot_tables/` | `LootTableDefinitionResource` |
| `recipe` | `recipes/` | `CraftingRecipeDefinitionResource` |
| `boss` | `bosses/` | `BossDefinitionResource` |
| `boss_attack` | `boss_attacks/` | `BossAttackDefinitionResource` |
| `tr` | `transitions/` | `ZoneTransitionDefinitionResource` |
| `chk` | `checkpoints/` | `CheckpointDefinitionResource` |
| `loc` | `location_triggers/` | `LocationTriggerDefinitionResource` |

Directory scans are non-recursive and filename-sorted. Only `.tres` and `.res` files are loaded. Missing optional directories are treated as empty; callers can supply required namespaces to make missing directories fail closed. Resource load failures, unknown required namespaces, invalid resource classes, duplicate IDs and cross-reference failures prevent registry publication.

Use stable explicit `content_id` values independent of display names, Resource UIDs, NodePaths, filenames or array positions. All content must pass `ContentGraphValidator` before it is made available to gameplay. Add focused positive and negative tests for new definition fields and cross-references.
