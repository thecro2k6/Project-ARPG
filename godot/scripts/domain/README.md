# Domain Layer

Place deterministic gameplay rules, value models, transactions and validation here.

- Prefer typed GDScript classes extending RefCounted or Resource when appropriate.
- Do not require a live scene tree for domain calculations.
- Do not derive outcomes from Node iteration order, physics callback order, wall-clock time or transient instance IDs.
- Use stable authored IDs for persistent identity.
- Keep random generation explicit and seedable where replay or deterministic outcomes require it. `DeterministicRng` ports the legacy SplitMix64 sequence; its signed GDScript integers carry u64 two's-complement bit patterns.
- Save data uses explicit DTOs, never direct Node/ECS serialization. `SaveDocument` is the versioned envelope; `SaveGameState` is the typed gameplay payload v1. `SavedItem`, `SavedModifier`, `SavedProgression`, `SavedInventorySlot`, `SavedEquipmentState`, `SavedCampaignState`, `SavedReplayState` and `SavedReplayRun` are typed nested DTOs. Each nested JSON object has an explicit required/allowed field contract and rejects unknown or malformed fields before a candidate can be returned.
- `SaveStore` writes only under `user://`, stages and verifies a sibling temporary file, then replaces the destination by same-directory rename. Treat atomicity as filesystem-dependent, not as a universal power-loss guarantee.
- Encode unsigned 64-bit identifiers/counters as canonical 16-character lowercase hex strings with `Unsigned64Codec`; do not store them as JSON numbers.
- `SaveMigrator` applies explicit one-version steps to a deep-copied Godot envelope candidate. Missing, invalid, skipped and future migrations fail closed. Godot begins a new save lineage; Rust RON V1–V5 import is explicitly out of scope. `SaveStore.write_game_state` and `load_game_state` provide typed payload serialization and validation; `SaveRestoreBuilder` creates a detached candidate; `SaveRuntimeState` revalidates it against the current registry and expected revision, then commits by one state-reference swap. Scene-tree projection is a separate integration boundary.

- `ContentResourceLoader` discovers `.tres`/`.res` files in namespace-specific definition directories in deterministic filename order, then delegates to `ContentRegistry` and `ContentGraphValidator`. Callers may require specific namespaces; missing required directories and any load/validation/cross-reference error fail closed. The graph covers item, modifier, skill, passive, enemy, zone, encounter, objective, reward, campaign, loot, recipe, boss, boss-attack, transition, checkpoint and location-trigger Resources.

- `NavGrid2D` is a deterministic planar grid domain service: authored zone bounds/cell size, obstacle inflation, connected components, stable integer-cost A*, no diagonal corner cutting, click clamping, supercover line-of-sight and path smoothing. It has no SceneTree or physics dependency.
- `PlanarMovementState` owns cursor-directed movement intent and scalar-speed kinematics. Its active speed is aligned to the current route segment; direction reversals discard opposing momentum, frame delta is bounded, and every candidate segment is checked against the grid.
- `ZoneNavigationDefinitionResource` carries authored X/Z bounds, grid resolution, agent clearance, click-clamp radius and validated static obstacle footprints. `ZoneDefinitionResource.navigation` is optional for existing M2 content until a zone is given a concrete navigation layout.

- `CombatHealth` is a validated health pool with explicit damage outcome statuses, non-finite/negative damage rejection, bounded current/max health, no implicit healing on max-health reconciliation, and a single alive-to-dead transition.
- `CombatTargeting` resolves planar cursor/target aim and deterministic circle, sector and capsule hit geometry. Yaw zero faces Godot negative Z.
- `EnemyCombatRuntime` owns deterministic idle/chase/telegraph/attack/recovery/return/dead transitions. Attack origin, yaw and geometry are committed when telegraphing begins and do not home after commitment.
- `CombatTargetSelection` stores an explicit stable enemy ID only; selection does not dispatch attacks.

- `ActionRuntime` owns the explicit skill phase machine, committed action target, per-phase cancellation rules and independent real-time cooldowns. It is scene-tree independent.
- `SkillCatalog` provides the validated baseline Basic Strike, Heavy Strike, Area Burst and Evade definitions.
- `EvadeRuntime` computes a continuous grid-validated displacement plan and advances it only through clear world segments; invulnerability is explicit and disabled in the baseline skill.

- `ItemCatalog` builds a detached validated snapshot from authored item/modifier Resources; `ItemInstance` carries stable u64 hex identity, rarity, stack quantity and concrete affix values.
- `InventoryState` provides atomic fixed-capacity stack/add/remove/move/split/consume operations. `EquipmentState` owns weapon/armor/trinket slots, atomic swaps, unequip and stat comparison.
- `LootRuntime` uses deterministic weighted item/no-drop/quantity/rarity/affix rolls. `PickupRuntime` owns roll-once encounter drops, deterministic walkable placement, approach and inventory-safe collection.
- `InventoryPersistence` projects item ownership into the typed M2 `SaveGameState` DTO and restores detached inventory/equipment candidates with duplicate-ID checks.

- `PassiveCatalog` validates the authored passive DAG and supplies stable topological order, prerequisite dependents and modifier aggregation. `CharacterProgression` owns XP/level, attribute and passive point conservation, allocation/refund and respec.
- `ProgressionRuntime` pays enemy XP once per stable spawn ID. `CharacterStatsRuntime` aggregates progression, equipment and external modifiers for health, damage, movement and action timing; `ProgressionPersistence` projects/restores typed M2 progression DTOs.
