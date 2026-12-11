//! Phase 4 runtime items, deterministic loot drops, world pickups, equipment stat sync, and versioned save/load.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use arpg_content::{load_content_directory, validate_bundle};
use arpg_domain::boss::BossDefinition;
use arpg_domain::crafting::{CraftingRecipe, CraftingTarget, temper_equipment};
use arpg_domain::equipment::{EquipmentState, equip_from_inventory, unequip_to_inventory};
use arpg_domain::ids::{BossId, ItemInstanceIdGenerator, LootTableId, RecipeId};
use arpg_domain::inventory::Inventory;
use arpg_domain::item::{EquipmentSlot, ItemCatalog, ItemInstance, ItemRarity};
use arpg_domain::loot::{DeterministicRng, LootTableCatalog, roll_loot_table};
use arpg_domain::navigation::PlanarPoint;
use arpg_domain::replay::ReplayState;
use arpg_domain::save::{restore_from_save_ron, to_save_file_v5};
use arpg_domain::stats::{
    BaseCharacterStats, CharacterStatsBreakdown, ExternalStatModifiers,
    aggregate_character_stats_with_progression,
};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::plugins::GameplaySet;
use crate::plugins::campaign::{
    CampaignRuntime, GameCampaignCatalog, PendingZoneReload, ZoneReloadPlan,
};
use crate::plugins::combat::{CombatantDead, CombatantHealth, Enemy};
use crate::plugins::enemy::EnemyCombatConfigComponent;
use crate::plugins::player::{
    Player, PlayerActionState, PlayerMovementModifiers, PlayerMovementState, resolve_player_combat,
};
use crate::plugins::progression::{
    GamePassiveCatalog, PaidEnemyXpLedger, PlayerProgression, ProgressionPanelState,
};
use crate::plugins::world::{NavWorld, ZoneScopedEntity};
use crate::states::AppState;

/// Next deterministic crafting operation sequence, persisted in SaveFileV5.
#[derive(Resource, Debug, Clone, Copy)]
pub struct CraftingSequence {
    pub next: u64,
}

impl Default for CraftingSequence {
    fn default() -> Self {
        Self { next: 1 }
    }
}

/// Persistent Echo replay lifecycle, persisted in SaveFileV5.
#[derive(Resource, Debug, Clone, Default)]
pub struct ReplayRuntime {
    pub state: ReplayState,
}

/// Writes a save through a same-directory temporary file before replacing the destination.
///
/// The staged file is flushed and synced before rename. On platforms that do not replace an
/// existing destination with rename, the old file is first moved to a sibling backup and restored
/// if promotion of the new file fails.
fn write_save_atomically(path: &Path, contents: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let file_name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "save path has no file name"))?;

    let mut temp_path = None;
    let mut temp_file = None;
    for attempt in 0..32_u32 {
        let mut name = file_name.to_os_string();
        name.push(format!(".tmp-{}-{attempt}", std::process::id()));
        let candidate = parent.join(name);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => {
                temp_path = Some(candidate);
                temp_file = Some(file);
                break;
            }
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        }
    }
    let temp_path = temp_path.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::AlreadyExists,
            "could not allocate a unique save temporary file",
        )
    })?;
    let write_result = (|| {
        let mut file =
            temp_file.ok_or_else(|| io::Error::other("save temporary file handle was lost"))?;
        file.write_all(contents)?;
        file.flush()?;
        file.sync_all()?;
        drop(file);

        match fs::rename(&temp_path, path) {
            Ok(()) => Ok(()),
            Err(_) if path.exists() => {
                let mut backup = None;
                for attempt in 0..32_u32 {
                    let mut name = file_name.to_os_string();
                    name.push(format!(".backup-{}-{attempt}", std::process::id()));
                    let candidate = parent.join(name);
                    if !candidate.exists() {
                        backup = Some(candidate);
                        break;
                    }
                }
                let backup = backup.ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        "could not allocate save backup path",
                    )
                })?;
                fs::rename(path, &backup)?;
                match fs::rename(&temp_path, path) {
                    Ok(()) => {
                        let _ = fs::remove_file(backup);
                        Ok(())
                    }
                    Err(promote_error) => {
                        let restore_result = fs::rename(&backup, path);
                        match restore_result {
                            Ok(()) => Err(promote_error),
                            Err(restore_error) => Err(io::Error::new(
                                restore_error.kind(),
                                format!(
                                    "save promotion failed ({promote_error}); restoring prior save also failed ({restore_error}); prior save remains at '{}'",
                                    backup.display()
                                ),
                            )),
                        }
                    }
                }
            }
            Err(err) => Err(err),
        }
    })();
    if temp_path.exists() {
        let _ = fs::remove_file(&temp_path);
    }
    write_result
}

/// Maximum planar distance in metres within which a player may collect a world pickup.
pub const PICKUP_INTERACT_RANGE: f32 = 2.5;

/// Default save file path relative to the workspace runtime working directory.
pub const DEFAULT_SAVE_FILE_PATH: &str = "saves/player_save.ron";

/// Authoritative Phase 4 item, modifier, and loot table catalog resource.
#[derive(Resource, Debug, Clone)]
pub struct GameItemCatalog {
    /// Registered item bases and rolled affixes.
    pub items: ItemCatalog,
    /// Registered deterministic enemy loot tables.
    pub loot_tables: LootTableCatalog,
    /// Authored Phase 7 boss definitions; empty when Phase 7 content is unavailable.
    pub bosses: BTreeMap<BossId, BossDefinition>,
    /// Authored Phase 7 crafting recipes; empty when Phase 7 content is unavailable.
    pub recipes: BTreeMap<RecipeId, CraftingRecipe>,
    /// Missing/invalid Phase 7 content disables boss, crafting, and replay gameplay.
    pub phase7_load_error: Option<String>,
}

impl Default for GameItemCatalog {
    fn default() -> Self {
        Self::load_or_default()
    }
}

impl GameItemCatalog {
    /// Constructs the validated Phase 4 fallback catalogs; Phase 7 remains disabled.
    #[must_use]
    pub fn phase4_default() -> Self {
        let items = ItemCatalog::baseline_phase4();
        let loot_tables = LootTableCatalog::baseline_phase4(&items);
        Self {
            items,
            loot_tables,
            bosses: BTreeMap::new(),
            recipes: BTreeMap::new(),
            phase7_load_error: Some("Phase 7 boss/recipe content is not loaded".to_owned()),
        }
    }

    /// Loads and validates item, loot, boss, and crafting definitions from `root`.
    pub fn load_from_directory(root: &Path) -> Result<Self, String> {
        let bundle = load_content_directory(root).map_err(|err| err.to_string())?;
        let issues = validate_bundle(&bundle);
        if !issues.is_empty() {
            let summary = issues
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ");
            return Err(format!("content validation issues: {summary}"));
        }

        let item_defs: Vec<_> = bundle.items.iter().map(|r| r.data.to_domain()).collect();
        let mod_defs: Vec<_> = bundle
            .modifiers
            .iter()
            .map(|r| r.data.to_domain())
            .collect();
        let items = if item_defs.is_empty() && mod_defs.is_empty() {
            ItemCatalog::baseline_phase4()
        } else {
            ItemCatalog::new(item_defs, mod_defs).map_err(|err| err.to_string())?
        };

        let table_defs: Vec<_> = bundle
            .loot_tables
            .iter()
            .map(|r| r.data.to_domain())
            .collect();
        let loot_tables = if table_defs.is_empty() {
            LootTableCatalog::baseline_phase4(&items)
        } else {
            LootTableCatalog::new(table_defs, &items).map_err(|err| err.to_string())?
        };

        let boss_defs: Vec<_> = bundle
            .bosses
            .iter()
            .map(|record| record.data.to_domain())
            .collect();
        let recipe_defs: Vec<_> = bundle
            .recipes
            .iter()
            .map(|record| record.data.to_domain())
            .collect();
        let bosses: BTreeMap<_, _> = boss_defs
            .into_iter()
            .map(|boss| (boss.id.clone(), boss))
            .collect();
        let recipes: BTreeMap<_, _> = recipe_defs
            .into_iter()
            .map(|recipe| (recipe.id.clone(), recipe))
            .collect();
        let echo_table = LootTableId::parse("loot.obsidian_echo").map_err(|err| err.to_string())?;
        let phase7_load_error = if bosses.is_empty()
            || recipes.is_empty()
            || loot_tables.table(&echo_table).is_none()
        {
            Some(
                "Phase 7 requires an authored boss, crafting recipe, and obsidian_echo loot table"
                    .to_owned(),
            )
        } else {
            None
        };

        Ok(Self {
            items,
            loot_tables,
            bosses,
            recipes,
            phase7_load_error,
        })
    }

    /// Loads `assets/data` (or manifest fallback), falling back cleanly to [`Self::phase4_default`].
    #[must_use]
    pub fn load_or_default() -> Self {
        let candidates = [
            Path::new("assets/data"),
            Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")),
        ];
        for candidate in candidates {
            if candidate.is_dir() {
                match Self::load_from_directory(candidate) {
                    Ok(catalog) => return catalog,
                    Err(err) => {
                        error!(
                            "Failed loading item/loot catalog from '{}': {err}; falling back to Phase 4 defaults",
                            candidate.display()
                        );
                        return Self::phase4_default();
                    }
                }
            }
        }
        Self::phase4_default()
    }
}

/// Deterministic encounter-level loot seed resource.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct EncounterLootSeed {
    /// Base seed combined with [`EnemyDropMeta::spawn_index`] on enemy defeat.
    pub seed: u64,
}

impl Default for EncounterLootSeed {
    fn default() -> Self {
        Self {
            seed: 0x4152_5047_0004,
        }
    }
}

/// Monotonic runtime item instance ID allocator resource (persisted in saves).
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ItemIdCounter {
    /// Pure-domain monotonic non-zero instance ID generator.
    pub generator: ItemInstanceIdGenerator,
}

/// Configured save file path resource (overridable in headless persistence tests).
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct SaveFileConfig {
    /// Path on disk where current-version RON save snapshots are written/read.
    pub path: PathBuf,
}

impl Default for SaveFileConfig {
    fn default() -> Self {
        Self {
            path: PathBuf::from(DEFAULT_SAVE_FILE_PATH),
        }
    }
}

/// Active inspection selection inside the Inventory & Equipment panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SelectedItemTarget {
    /// No item currently selected in UI.
    #[default]
    None,
    /// Selected slot in [`PlayerInventory`].
    InventorySlot(usize),
    /// Selected equipped slot in [`PlayerEquipment`].
    EquipmentSlot(EquipmentSlot),
}

/// Minimal UI overlay visibility, selection, and status readout resource.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct InventoryPanelState {
    /// Whether the Inventory & Equipment panel is currently open.
    pub is_open: bool,
    /// Currently inspected inventory or equipment slot.
    pub selected: SelectedItemTarget,
    /// Latest player-facing status or validation diagnostic message.
    pub status_message: String,
}

impl Default for InventoryPanelState {
    fn default() -> Self {
        Self {
            is_open: false,
            selected: SelectedItemTarget::None,
            status_message: "Press [I] for Inventory, [F] to Pick Up, [F5] Save, [F9] Load."
                .to_owned(),
        }
    }
}

/// Tracks whether Bevy UI currently captures pointer interaction to block world actions.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct UiInputCapture {
    /// `true` while cursor hovers or presses any interactive UI control/panel.
    pub pointer_over_ui: bool,
}

impl UiInputCapture {
    /// Returns `true` when world movement, targeting, and cursor-aimed skills must be blocked.
    #[must_use]
    pub const fn blocks_world_input(self, panel_open: bool) -> bool {
        self.pointer_over_ui || panel_open
    }
}

/// Fixed-capacity player inventory component.
#[derive(Component, Debug, Default, Clone, PartialEq)]
pub struct PlayerInventory {
    /// Pure-domain slot inventory (`INVENTORY_CAPACITY = 20`).
    pub inventory: Inventory,
}

/// Player equipment slots component.
#[derive(Component, Debug, Default, Clone, PartialEq)]
pub struct PlayerEquipment {
    /// Pure-domain 3-slot equipment container (`Weapon`, `Armor`, `Trinket`).
    pub equipment: EquipmentState,
}

/// Player baseline and progression-independent external stat modifiers component.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct PlayerBaseStats {
    /// Baseline stats prior to gear.
    pub base: BaseCharacterStats,
    /// Progression-independent temporary/environmental modifiers.
    pub external: ExternalStatModifiers,
}

/// Cached effective character stats aggregated from base + external + equipped gear.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct PlayerEffectiveStats {
    /// Aggregated pure-domain character stat breakdown.
    pub breakdown: CharacterStatsBreakdown,
}

/// Active pickup approach target set when clicking a distant world drop.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PlayerPickupApproach {
    /// Target world pickup entity currently being approached, if any.
    pub target: Option<Entity>,
}

/// Marker inserted on a defeated enemy once its loot table has been rolled.
#[derive(Component, Debug)]
pub struct EnemyLootDropped;

/// World pickup entity dropped onto walkable courtyard ground.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct WorldPickup {
    /// Concrete item instance held by this ground drop.
    pub instance: ItemInstance,
}

/// Clickable spherical ray-intersection proxy on a [`WorldPickup`] entity.
#[derive(Component, Debug, Clone, Copy)]
pub struct WorldPickupProxy {
    /// Local offset from pickup root transform.
    pub local_offset: Vec3,
    /// Proxy radius in metres.
    pub radius: f32,
}

/// Request emitted when the player intentionally clicks a world pickup or presses the pickup key.
#[derive(Message, Debug, Clone, Copy)]
pub struct PickupInteractRequest {
    /// Explicit clicked pickup entity, or `None` to collect the nearest pickup in range.
    pub target: Option<Entity>,
    /// If `true` and `target` is out of range, navigate toward it until within [`PICKUP_INTERACT_RANGE`].
    pub approach_if_far: bool,
}

/// Explicit player request to temper one selected inventory/equipment item.
#[derive(Message, Debug, Clone)]
pub struct CraftingRequest {
    pub recipe_id: RecipeId,
    pub target: CraftingTarget,
    pub item_instance_id: arpg_domain::ids::ItemInstanceId,
}

/// Explicit player command for equipping or unequipping an item via UI or tests.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub enum EquipmentCommandRequest {
    /// Equip item at `inventory_slot` (swapping displaced gear atomically into `inventory_slot`).
    EquipFromInventory {
        /// Zero-based inventory slot index.
        inventory_slot: usize,
    },
    /// Unequip item in `slot` into the first free inventory slot.
    UnequipToInventory {
        /// Equipment slot to empty.
        slot: EquipmentSlot,
    },
}

/// Explicit save/load trigger emitted by keybindings, UI buttons, or headless tests.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveLoadRequest {
    /// Persist current player inventory, equipment, ID counter, health, and position.
    Save,
    /// Load and atomically restore state from [`SaveFileConfig::path`].
    Load,
}

/// Registers Phase 4 item catalogs, loot drop spawning, pickups, equipment stat sync, and save/load.
pub struct ItemsPlugin;

impl Plugin for ItemsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GameItemCatalog>()
            .init_resource::<EncounterLootSeed>()
            .init_resource::<ItemIdCounter>()
            .init_resource::<CraftingSequence>()
            .init_resource::<ReplayRuntime>()
            .init_resource::<SaveFileConfig>()
            .init_resource::<InventoryPanelState>()
            .init_resource::<UiInputCapture>()
            .add_message::<PickupInteractRequest>()
            .add_message::<EquipmentCommandRequest>()
            .add_message::<CraftingRequest>()
            .add_message::<SaveLoadRequest>()
            .add_systems(
                Update,
                (
                    roll_loot_on_enemy_death.after(resolve_player_combat),
                    process_pickup_requests.after(roll_loot_on_enemy_death),
                    process_equipment_commands.after(process_pickup_requests),
                    process_crafting_requests.after(process_equipment_commands),
                    process_save_load_requests.after(process_crafting_requests),
                    sync_player_effective_stats.after(process_save_load_requests),
                )
                    .in_set(GameplaySet::Combat),
            );
    }
}

/// Computes a deterministic walkable ground position for a dropped item near `origin`.
#[must_use]
pub fn find_walkable_drop_position(
    origin: PlanarPoint,
    drop_index: usize,
    nav_world: &NavWorld,
) -> PlanarPoint {
    let angle = (drop_index as f32) * 2.1;
    let radius = 0.55 + ((drop_index % 3) as f32) * 0.25;
    let candidate = PlanarPoint::new(
        origin.x + angle.cos() * radius,
        origin.z + angle.sin() * radius,
    );
    if nav_world.grid().is_world_point_clear(candidate) {
        return candidate;
    }
    if let Some(clamped) = nav_world.grid().clamp_or_find_nearest_walkable(candidate) {
        return clamped;
    }
    nav_world
        .grid()
        .clamp_or_find_nearest_walkable(origin)
        .unwrap_or_else(|| {
            PlanarPoint::new(nav_world.spawn_position().x, nav_world.spawn_position().z)
        })
}

/// Spawns a visible clickable [`WorldPickup`] entity at `pos` on the courtyard floor.
pub fn spawn_world_pickup(
    commands: &mut Commands,
    meshes: Option<&mut Assets<Mesh>>,
    materials: Option<&mut Assets<StandardMaterial>>,
    pos: PlanarPoint,
    instance: ItemInstance,
) -> Entity {
    let transform = Transform::from_xyz(pos.x, 0.0, pos.z);
    let rarity = instance.rarity;
    let entity = commands
        .spawn((
            WorldPickup { instance },
            ZoneScopedEntity,
            WorldPickupProxy {
                local_offset: Vec3::new(0.0, 0.28, 0.0),
                radius: 0.55,
            },
            transform,
            GlobalTransform::from(transform),
            Visibility::Visible,
        ))
        .id();

    if let (Some(meshes), Some(materials)) = (meshes, materials) {
        let (base_color, emissive) = match rarity {
            ItemRarity::Normal => (
                Color::srgb(0.76, 0.78, 0.82),
                LinearRgba::rgb(0.28, 0.30, 0.34),
            ),
            ItemRarity::Magic => (
                Color::srgb(0.32, 0.58, 0.98),
                LinearRgba::rgb(0.24, 0.52, 1.35),
            ),
            ItemRarity::Rare => (
                Color::srgb(0.98, 0.76, 0.20),
                LinearRgba::rgb(1.45, 0.92, 0.16),
            ),
        };
        let mat = materials.add(StandardMaterial {
            base_color,
            emissive,
            metallic: 0.45,
            perceptual_roughness: 0.3,
            ..default()
        });
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(0.40, 0.28, 0.40))),
            MeshMaterial3d(mat),
            Transform::from_xyz(0.0, 0.18, 0.0)
                .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_4)),
            ChildOf(entity),
        ));
    }

    entity
}

#[derive(SystemParam)]
struct LootSpawnParams<'w> {
    commands: Commands<'w, 'static>,
    nav_world: Res<'w, NavWorld>,
    item_catalog: Res<'w, GameItemCatalog>,
    encounter_seed: Res<'w, EncounterLootSeed>,
    id_counter: ResMut<'w, ItemIdCounter>,
    panel_state: ResMut<'w, InventoryPanelState>,
    meshes: Option<ResMut<'w, Assets<Mesh>>>,
    materials: Option<ResMut<'w, Assets<StandardMaterial>>>,
}

fn roll_loot_on_enemy_death(
    mut params: LootSpawnParams,
    newly_dead_enemies: Query<
        (
            Entity,
            &Transform,
            &EnemyCombatConfigComponent,
            Option<&EnemyDropMeta>,
        ),
        (With<Enemy>, Added<CombatantDead>, Without<EnemyLootDropped>),
    >,
) {
    let mut dropped_total = 0usize;
    for (enemy_entity, enemy_tf, cfg, drop_meta) in &newly_dead_enemies {
        params
            .commands
            .entity(enemy_entity)
            .insert(EnemyLootDropped);

        let Some(table_id) = &cfg.config.loot_table_id else {
            continue;
        };
        let Some(table) = params.item_catalog.loot_tables.table(table_id) else {
            warn!(
                "Enemy '{}' references missing loot table '{}'",
                cfg.config.archetype_id, table_id
            );
            continue;
        };

        let spawn_index = drop_meta.map_or(0, |meta| meta.spawn_index);
        let seed = DeterministicRng::encounter_drop_seed(params.encounter_seed.seed, spawn_index);
        let mut rng = DeterministicRng::from_seed(seed);

        let drops = match roll_loot_table(
            table,
            &params.item_catalog.items,
            &mut params.id_counter.generator,
            &mut rng,
        ) {
            Ok(items) => items,
            Err(err) => {
                error!("Failed generating loot for '{}': {err}", table_id);
                continue;
            }
        };

        let origin = PlanarPoint::new(enemy_tf.translation.x, enemy_tf.translation.z);
        for (drop_idx, instance) in drops.into_iter().enumerate() {
            let drop_pos = find_walkable_drop_position(origin, drop_idx, &params.nav_world);
            spawn_world_pickup(
                &mut params.commands,
                params.meshes.as_deref_mut(),
                params.materials.as_deref_mut(),
                drop_pos,
                instance,
            );
            dropped_total += 1;
        }
    }

    if dropped_total > 0 {
        params.panel_state.status_message =
            format!("Dropped {dropped_total} item(s). Click drop or press [F] nearby to pick up.");
    }
}

#[derive(SystemParam)]
struct PickupParams<'w, 's> {
    commands: Commands<'w, 'static>,
    pickup_requests: MessageReader<'w, 's, PickupInteractRequest>,
    item_catalog: Res<'w, GameItemCatalog>,
    panel_state: ResMut<'w, InventoryPanelState>,
}

fn process_pickup_requests(
    mut params: PickupParams,
    mut player_query: Query<
        (
            &Transform,
            &CombatantHealth,
            &mut PlayerInventory,
            &mut PlayerPickupApproach,
        ),
        With<Player>,
    >,
    pickup_query: Query<(Entity, &Transform, &WorldPickup)>,
) {
    let Ok((player_tf, player_health, mut player_inv, mut approach)) = player_query.single_mut()
    else {
        params.pickup_requests.clear();
        return;
    };

    if player_health.health.is_dead() {
        params.pickup_requests.clear();
        approach.target = None;
        return;
    }

    let player_pos = PlanarPoint::new(player_tf.translation.x, player_tf.translation.z);
    let mut candidate_to_collect: Option<Entity> = None;

    for request in params.pickup_requests.read() {
        if let Some(target_entity) = request.target {
            if let Ok((_, pickup_tf, _)) = pickup_query.get(target_entity) {
                let pickup_pos = PlanarPoint::new(pickup_tf.translation.x, pickup_tf.translation.z);
                if player_pos.distance(pickup_pos) <= PICKUP_INTERACT_RANGE {
                    candidate_to_collect = Some(target_entity);
                    approach.target = None;
                } else if request.approach_if_far {
                    approach.target = Some(target_entity);
                }
            }
        } else {
            // [F] key: find nearest pickup within interaction range.
            let mut nearest: Option<(Entity, f32)> = None;
            for (entity, pickup_tf, _) in &pickup_query {
                let pickup_pos = PlanarPoint::new(pickup_tf.translation.x, pickup_tf.translation.z);
                let dist = player_pos.distance(pickup_pos);
                if dist <= PICKUP_INTERACT_RANGE {
                    match nearest {
                        None => nearest = Some((entity, dist)),
                        Some((best_e, best_d)) => {
                            if dist + 1e-4 < best_d
                                || ((dist - best_d).abs() <= 1e-4
                                    && entity.to_bits() < best_e.to_bits())
                            {
                                nearest = Some((entity, dist));
                            }
                        }
                    }
                }
            }
            candidate_to_collect = nearest.map(|(entity, _)| entity);
            if candidate_to_collect.is_none() {
                params.panel_state.status_message = "No world drop within pickup range.".to_owned();
            }
        }
    }

    // Complete pending click-approach pickup when entering range.
    if candidate_to_collect.is_none()
        && let Some(target_entity) = approach.target
    {
        if let Ok((_, pickup_tf, _)) = pickup_query.get(target_entity) {
            let pickup_pos = PlanarPoint::new(pickup_tf.translation.x, pickup_tf.translation.z);
            if player_pos.distance(pickup_pos) <= PICKUP_INTERACT_RANGE {
                candidate_to_collect = Some(target_entity);
                approach.target = None;
            }
        } else {
            approach.target = None;
        }
    }

    let Some(collect_entity) = candidate_to_collect else {
        return;
    };
    let Ok((_, _, pickup)) = pickup_query.get(collect_entity) else {
        return;
    };

    let item_name = params
        .item_catalog
        .items
        .item(&pickup.instance.definition_id)
        .map_or_else(
            || pickup.instance.definition_id.as_str().to_owned(),
            |def| pickup.instance.display_name(def),
        );

    match player_inv
        .inventory
        .add_item(pickup.instance.clone(), &params.item_catalog.items)
    {
        Ok(slot) => {
            params.commands.entity(collect_entity).despawn();
            params.panel_state.selected = SelectedItemTarget::InventorySlot(slot);
            params.panel_state.status_message = format!("Picked up {item_name}.");
        }
        Err(err) => {
            // Intentionally leave the WorldPickup untouched on failure (e.g. Inventory full).
            params.panel_state.status_message = format!("Cannot pick up {item_name}: {err}.");
        }
    }
}

fn process_equipment_commands(
    mut commands_reader: MessageReader<EquipmentCommandRequest>,
    item_catalog: Res<GameItemCatalog>,
    mut panel_state: ResMut<InventoryPanelState>,
    mut player_query: Query<
        (&CombatantHealth, &mut PlayerInventory, &mut PlayerEquipment),
        With<Player>,
    >,
) {
    let Ok((health, mut player_inv, mut player_eq)) = player_query.single_mut() else {
        commands_reader.clear();
        return;
    };
    if health.health.is_dead() {
        commands_reader.clear();
        return;
    }

    for cmd in commands_reader.read() {
        match *cmd {
            EquipmentCommandRequest::EquipFromInventory { inventory_slot } => {
                match equip_from_inventory(
                    &mut player_inv.inventory,
                    &mut player_eq.equipment,
                    &item_catalog.items,
                    inventory_slot,
                ) {
                    Ok(outcome) => {
                        panel_state.selected = SelectedItemTarget::EquipmentSlot(outcome.slot);
                        panel_state.status_message = if outcome.displaced_item.is_some() {
                            format!("Replaced {} item.", outcome.slot.label())
                        } else {
                            format!("Equipped item in {} slot.", outcome.slot.label())
                        };
                    }
                    Err(err) => {
                        panel_state.status_message = format!("Equip failed: {err}.");
                    }
                }
            }
            EquipmentCommandRequest::UnequipToInventory { slot } => {
                match unequip_to_inventory(
                    &mut player_inv.inventory,
                    &mut player_eq.equipment,
                    &item_catalog.items,
                    slot,
                ) {
                    Ok(item) => {
                        let name = item_catalog.items.item(&item.definition_id).map_or_else(
                            || item.definition_id.as_str().to_owned(),
                            |def| item.display_name(def),
                        );
                        panel_state.selected = SelectedItemTarget::None;
                        panel_state.status_message = format!("Unequipped {name}.");
                    }
                    Err(err) => {
                        panel_state.status_message = format!("Unequip failed: {err}.");
                    }
                }
            }
        }
    }
}

#[derive(SystemParam)]
pub(crate) struct SaveLoadParams<'w, 's> {
    commands: Commands<'w, 'static>,
    requests: MessageReader<'w, 's, SaveLoadRequest>,
    save_config: Res<'w, SaveFileConfig>,
    item_catalog: Res<'w, GameItemCatalog>,
    passive_catalog: Res<'w, GamePassiveCatalog>,
    campaign_catalog: Res<'w, GameCampaignCatalog>,
    campaign: ResMut<'w, CampaignRuntime>,
    pending_reload: ResMut<'w, PendingZoneReload>,
    id_counter: ResMut<'w, ItemIdCounter>,
    panel_state: ResMut<'w, InventoryPanelState>,
    progression_panel: ResMut<'w, ProgressionPanelState>,
    paid_enemy_xp: ResMut<'w, PaidEnemyXpLedger>,
    crafting_sequence: ResMut<'w, CraftingSequence>,
    replay_runtime: ResMut<'w, ReplayRuntime>,
}

pub(crate) fn process_save_load_requests(
    mut params: SaveLoadParams,
    mut player_query: Query<
        (
            Entity,
            &mut PlayerInventory,
            &mut PlayerEquipment,
            &mut PlayerProgression,
            &PlayerBaseStats,
            &mut PlayerEffectiveStats,
            &mut PlayerMovementModifiers,
            &mut PlayerMovementState,
            &mut PlayerActionState,
            &mut PlayerPickupApproach,
            &mut CombatantHealth,
            &mut Transform,
        ),
        With<Player>,
    >,
    world_pickups: Query<Entity, With<WorldPickup>>,
) {
    let Ok((
        player_entity,
        mut player_inv,
        mut player_eq,
        mut player_prog,
        base_stats,
        mut effective_stats,
        mut movement_mods,
        mut movement_state,
        mut action_state,
        mut pickup_approach,
        mut player_health,
        mut player_tf,
    )) = player_query.single_mut()
    else {
        params.requests.clear();
        return;
    };

    for request in params.requests.read() {
        if let Some(load_err) = &params.campaign_catalog.load_error {
            let msg = format!("Save/load rejected: campaign content unavailable ({load_err})");
            params.panel_state.status_message = msg.clone();
            params.progression_panel.status_message = msg.clone();
            params.campaign.status_message = msg;
            continue;
        }
        if params.replay_runtime.state.active_run.is_some() {
            params.panel_state.status_message =
                "Save/load unavailable during an active Echo run until boss reconstruction is implemented.".to_owned();
            continue;
        }
        match request {
            SaveLoadRequest::Save => {
                if params.crafting_sequence.next == 0 {
                    params.panel_state.status_message =
                        "Save rejected: crafting sequence is invalid.".to_owned();
                    continue;
                }
                if let Err(err) = params.replay_runtime.state.validate() {
                    params.panel_state.status_message =
                        format!("Save rejected: invalid replay state ({err}).");
                    continue;
                }
                // Progression/equipment commands and F5 can arrive in the same frame.
                // Reconcile against the authoritative aggregate before capturing health so
                // a max-HP reduction cannot produce a save whose current HP exceeds its max.
                let progression_mods = player_prog
                    .progression
                    .stat_modifiers(&params.passive_catalog.catalog);
                let current_breakdown = aggregate_character_stats_with_progression(
                    &base_stats.base,
                    &progression_mods,
                    &base_stats.external,
                    &player_eq.equipment,
                    &params.item_catalog.items,
                );
                if let Err(err) = player_health
                    .health
                    .reconcile_max_health(current_breakdown.max_health)
                {
                    let msg = format!("Save rejected while reconciling effective health: {err}");
                    params.panel_state.status_message = msg.clone();
                    params.progression_panel.status_message = msg.clone();
                    params.campaign.status_message = msg;
                    continue;
                }
                effective_stats.breakdown = current_breakdown;
                movement_mods.modifiers.movement_speed_multiplier =
                    current_breakdown.movement_speed_multiplier;
                movement_mods.modifiers.action_speed_multiplier =
                    current_breakdown.action_speed_multiplier;

                let unclaimed_drops_not_saved = !world_pickups.is_empty();
                let dto = to_save_file_v5(
                    params.id_counter.generator,
                    &player_inv.inventory,
                    &player_eq.equipment,
                    &player_prog.progression,
                    &params.paid_enemy_xp.paid_spawn_ids,
                    &params.campaign.state,
                    &player_health.health,
                    movement_state.state.position,
                    params.crafting_sequence.next,
                    &params.replay_runtime.state,
                );
                let encoded =
                    match ron::ser::to_string_pretty(&dto, ron::ser::PrettyConfig::default()) {
                        Ok(text) => text,
                        Err(err) => {
                            let msg = format!("Save serialization failed: {err}");
                            params.panel_state.status_message = msg.clone();
                            params.progression_panel.status_message = msg.clone();
                            params.campaign.status_message = msg;
                            continue;
                        }
                    };
                if let Some(parent) = params.save_config.path.parent()
                    && !parent.as_os_str().is_empty()
                    && let Err(err) = fs::create_dir_all(parent)
                {
                    let msg = format!("Save failed creating directory: {err}");
                    params.panel_state.status_message = msg.clone();
                    params.progression_panel.status_message = msg.clone();
                    params.campaign.status_message = msg;
                    continue;
                }
                match write_save_atomically(&params.save_config.path, encoded.as_bytes()) {
                    Ok(()) => {
                        let drop_notice = if unclaimed_drops_not_saved {
                            " Unclaimed ground drops are not included in this save."
                        } else {
                            ""
                        };
                        let msg = format!(
                            "Saved to '{}'.{drop_notice}",
                            params.save_config.path.display()
                        );
                        params.panel_state.status_message = msg.clone();
                        params.progression_panel.status_message = msg.clone();
                        params.campaign.status_message = msg;
                    }
                    Err(err) => {
                        let msg = format!("Save write failed: {err}");
                        params.panel_state.status_message = msg.clone();
                        params.progression_panel.status_message = msg.clone();
                        params.campaign.status_message = msg;
                    }
                }
            }
            SaveLoadRequest::Load => {
                if let Some(load_err) = &params.passive_catalog.load_error {
                    let msg = format!("Load rejected: passive catalog unavailable ({load_err})");
                    params.panel_state.status_message = msg.clone();
                    params.progression_panel.status_message = msg.clone();
                    params.campaign.status_message = msg;
                    continue;
                }
                if let Some(load_err) = &params.campaign_catalog.load_error {
                    let msg = format!("Load rejected: campaign catalog unavailable ({load_err})");
                    params.panel_state.status_message = msg.clone();
                    params.progression_panel.status_message = msg.clone();
                    params.campaign.status_message = msg;
                    continue;
                }
                let raw = match fs::read_to_string(&params.save_config.path) {
                    Ok(content) => content,
                    Err(err) => {
                        let msg = format!(
                            "Load failed reading '{}': {err}",
                            params.save_config.path.display()
                        );
                        params.panel_state.status_message = msg.clone();
                        params.progression_panel.status_message = msg.clone();
                        params.campaign.status_message = msg;
                        continue;
                    }
                };
                let restored = match restore_from_save_ron(
                    &raw,
                    &params.item_catalog.items,
                    &params.passive_catalog.catalog,
                    Some(&params.campaign_catalog.catalog),
                    &base_stats.base,
                    &base_stats.external,
                    None,
                ) {
                    Ok(state) => state,
                    Err(err) => {
                        let msg = format!("Load rejected invalid save: {err}");
                        params.panel_state.status_message = msg.clone();
                        params.progression_panel.status_message = msg.clone();
                        params.campaign.status_message = msg;
                        continue;
                    }
                };
                if restored.replay.active_run.is_some() {
                    params.panel_state.status_message =
                        "Load rejected: this build cannot reconstruct an active Echo boss run yet."
                            .to_owned();
                    continue;
                }

                // Apply restored state atomically once full validation passes.
                params.id_counter.generator = restored.id_generator;
                params.paid_enemy_xp.paid_spawn_ids = restored.paid_enemy_xp;
                params.crafting_sequence.next = restored.crafting_sequence;
                params.replay_runtime.state = restored.replay;
                params.campaign.state = restored.campaign;
                player_inv.inventory = restored.inventory;
                player_eq.equipment = restored.equipment;
                player_prog.progression = restored.progression;
                player_health.health = restored.health;
                if player_health.health.is_alive() {
                    params
                        .commands
                        .entity(player_entity)
                        .remove::<CombatantDead>();
                } else {
                    params.commands.entity(player_entity).insert(CombatantDead);
                }
                movement_state.state =
                    arpg_domain::movement::PlanarMovementState::new(restored.position, 0.0);
                player_tf.translation = Vec3::new(restored.position.x, 0.0, restored.position.z);
                action_state.runtime.reset_all();
                action_state.pending_active_resolution = false;
                action_state.active_evade = None;
                pickup_approach.target = None;

                let prog_mods = player_prog
                    .progression
                    .stat_modifiers(&params.passive_catalog.catalog);
                let breakdown = aggregate_character_stats_with_progression(
                    &base_stats.base,
                    &prog_mods,
                    &base_stats.external,
                    &player_eq.equipment,
                    &params.item_catalog.items,
                );
                effective_stats.breakdown = breakdown;
                movement_mods.modifiers.movement_speed_multiplier =
                    breakdown.movement_speed_multiplier;
                movement_mods.modifiers.action_speed_multiplier = breakdown.action_speed_multiplier;

                // Clear transient world pickups when restoring a save snapshot. These are deliberately
                // zone-instance scoped: loading a save starts with no unclaimed ground drops.
                let forfeited_unclaimed_drops = !world_pickups.is_empty();
                for entity in &world_pickups {
                    params.commands.entity(entity).despawn();
                }

                params.panel_state.selected = SelectedItemTarget::None;
                params.progression_panel.confirm_respec = false;
                let drop_notice = if forfeited_unclaimed_drops {
                    " Unclaimed ground drops were forfeited when loading."
                } else {
                    ""
                };
                let msg = format!(
                    "Loaded save from '{}'.{drop_notice}",
                    params.save_config.path.display()
                );
                params.panel_state.status_message = msg.clone();
                params.progression_panel.status_message = msg.clone();
                params.pending_reload.request = Some(ZoneReloadPlan {
                    zone_id: params.campaign.state.current_zone.clone(),
                    position: restored.position,
                    status_message: msg,
                });
            }
        }
    }
}

fn process_crafting_requests(
    mut requests: MessageReader<CraftingRequest>,
    catalog: Res<GameItemCatalog>,
    campaign_catalog: Res<GameCampaignCatalog>,
    campaign: Res<CampaignRuntime>,
    mut sequence: ResMut<CraftingSequence>,
    mut panel_state: ResMut<InventoryPanelState>,
    mut player_query: Query<
        (
            &Transform,
            &mut PlayerInventory,
            &mut PlayerEquipment,
            &CombatantHealth,
        ),
        With<Player>,
    >,
) {
    let Ok((player_transform, mut inventory, mut equipment, health)) = player_query.single_mut()
    else {
        requests.clear();
        return;
    };
    for request in requests.read() {
        if !campaign_catalog.is_valid()
            || campaign.state.current_zone.as_str() != "zone.phase0_test_ground"
            || !campaign
                .state
                .completed_objectives
                .iter()
                .any(|id| id.as_str() == "obj.clear_courtyard")
        {
            panel_state.status_message =
                "Crafting is locked until the courtyard objective is complete.".to_owned();
            continue;
        }
        let station = campaign_catalog
            .catalog
            .zone(&campaign.state.current_zone)
            .and_then(|zone| {
                zone.location_triggers
                    .iter()
                    .find(|trigger| trigger.id.as_str() == "loc.crafting_anvil")
            });
        let player_pos = PlanarPoint::new(
            player_transform.translation.x,
            player_transform.translation.z,
        );
        if !station
            .is_some_and(|station| player_pos.distance(station.position) <= station.trigger_radius)
        {
            panel_state.status_message =
                "Crafting request rejected: move within the Wayfarer's Anvil interaction radius."
                    .to_owned();
            continue;
        }
        if health.health.is_dead() {
            panel_state.status_message = "Crafting unavailable while dead.".to_owned();
            continue;
        }
        if let Some(reason) = &catalog.phase7_load_error {
            panel_state.status_message = format!("Crafting unavailable: {reason}.");
            continue;
        }
        let Some(recipe) = catalog.recipes.get(&request.recipe_id) else {
            panel_state.status_message =
                format!("Unknown crafting recipe '{}'.", request.recipe_id);
            continue;
        };
        if sequence.next == 0 {
            panel_state.status_message = "Crafting sequence invalid; no changes made.".to_owned();
            continue;
        }
        let Some(next_sequence) = sequence.next.checked_add(1) else {
            panel_state.status_message = "Crafting sequence exhausted; no changes made.".to_owned();
            continue;
        };
        match temper_equipment(
            &mut inventory.inventory,
            &mut equipment.equipment,
            &catalog.items,
            recipe,
            request.target,
            request.item_instance_id,
            sequence.next,
        ) {
            Ok(outcome) => {
                sequence.next = next_sequence;
                panel_state.status_message = format!(
                    "Tempered item to {}: added {} (cost {} Ashen Shard(s)).",
                    outcome.new_rarity.label(),
                    outcome.added_modifier.display_name,
                    outcome.material_cost
                );
            }
            Err(err) => {
                panel_state.status_message = format!("Crafting failed: {err}.");
            }
        }
    }
}

fn sync_player_effective_stats(
    item_catalog: Res<GameItemCatalog>,
    passive_catalog: Res<GamePassiveCatalog>,
    mut player_query: Query<
        (
            &PlayerEquipment,
            &PlayerBaseStats,
            &PlayerProgression,
            &mut PlayerEffectiveStats,
            &mut PlayerMovementModifiers,
            &mut CombatantHealth,
        ),
        (
            With<Player>,
            Or<(
                Changed<PlayerEquipment>,
                Changed<PlayerBaseStats>,
                Changed<PlayerProgression>,
                Added<PlayerEffectiveStats>,
            )>,
        ),
    >,
) {
    for (equipment, base, progression, mut effective, mut move_mods, mut health) in
        &mut player_query
    {
        let prog_mods = progression
            .progression
            .stat_modifiers(&passive_catalog.catalog);
        let breakdown = aggregate_character_stats_with_progression(
            &base.base,
            &prog_mods,
            &base.external,
            &equipment.equipment,
            &item_catalog.items,
        );
        effective.breakdown = breakdown;
        move_mods.modifiers.movement_speed_multiplier = breakdown.movement_speed_multiplier;
        move_mods.modifiers.action_speed_multiplier = breakdown.action_speed_multiplier;
        if let Err(err) = health.health.reconcile_max_health(breakdown.max_health) {
            error!("Failed reconciling player max health after stat change: {err}");
        }
    }
}

#[cfg(test)]
mod save_writer_tests {
    use super::*;

    #[test]
    fn staged_save_replaces_existing_file_without_truncating_it_first() -> io::Result<()> {
        let path = std::env::temp_dir().join(format!(
            "project-arpg-save-writer-{}-{:?}.ron",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_file(&path);
        write_save_atomically(&path, b"first snapshot")?;
        write_save_atomically(&path, b"second snapshot")?;
        let saved = fs::read(&path)?;
        assert_eq!(saved, b"second snapshot");
        fs::remove_file(path)?;
        Ok(())
    }
}
