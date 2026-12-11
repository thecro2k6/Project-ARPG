//! Phase 5 character progression runtime, XP awards, attribute/passive allocation, and `[P]` UI.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use arpg_content::{load_content_directory, validate_bundle};
use arpg_domain::attributes::{AttributeId, BASE_ATTRIBUTE_VALUE, MAX_ATTRIBUTE_VALUE};
use arpg_domain::ids::{EnemySpawnId, PassiveNodeId};
use arpg_domain::passives::PassiveCatalog;
use arpg_domain::progression::{
    CharacterProgression, MAX_CHARACTER_LEVEL, ProgressionError, xp_required_for_next_level,
};
use arpg_domain::save::parse_and_migrate_save_ron;
use bevy::ecs::system::SystemParam;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::Pressed;
use bevy::ui_widgets::Button;

use crate::plugins::combat::{CombatantDead, CombatantHealth, Enemy};
use crate::plugins::enemy::{EnemyCombatConfigComponent, EnemyDropMeta, spawn_enemies};
use crate::plugins::input::handle_ground_click;
use crate::plugins::inventory_ui::UiBlockerNode;
use crate::plugins::items::{
    InventoryPanelState, PlayerEffectiveStats, SaveFileConfig, process_save_load_requests,
};
use crate::plugins::player::{Player, resolve_player_combat};
use crate::plugins::{GameplaySet, SpawnSet};
use crate::states::AppState;

/// Authoritative Phase 5 passive graph catalog loaded from `assets/data/passives/*.ron`.
///
/// Unlike fallback convenience defaults used when no `assets/data` folder exists on disk,
/// any parse or validation failure inside a present `assets/data` directory is preserved
/// explicitly in [`Self::load_error`] with an empty catalog so invalid authored progression
/// content is never masked silently.
#[derive(Resource, Debug, Clone)]
pub struct GamePassiveCatalog {
    /// Validated connected passive DAG definitions.
    pub catalog: PassiveCatalog,
    /// Non-`None` when loading or validating on-disk `assets/data/passives` failed.
    pub load_error: Option<String>,
}

impl Default for GamePassiveCatalog {
    fn default() -> Self {
        Self::load_or_report()
    }
}

impl GamePassiveCatalog {
    /// Loads and validates passive graph definitions from `data_root`.
    ///
    /// Returns an explicit error if `data_root` fails loading, schema validation, or DAG checks.
    pub fn load_from_directory(data_root: &Path) -> Result<PassiveCatalog, String> {
        let bundle = load_content_directory(data_root).map_err(|err| err.to_string())?;
        let issues = validate_bundle(&bundle);
        if !issues.is_empty() {
            let summary = issues
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ");
            return Err(format!("content validation issues: {summary}"));
        }

        let passive_defs: Vec<_> = bundle
            .passives
            .iter()
            .map(|record| record.data.to_domain())
            .collect();
        PassiveCatalog::new(passive_defs).map_err(|err| err.to_string())
    }

    /// Loads `assets/data/passives` when a data directory is present, preserving errors explicitly.
    #[must_use]
    pub fn load_or_report() -> Self {
        let candidates = [
            Path::new("assets/data"),
            Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")),
        ];
        for candidate in candidates {
            if candidate.is_dir() {
                return match Self::load_from_directory(candidate) {
                    Ok(catalog) => Self {
                        catalog,
                        load_error: None,
                    },
                    Err(err) => {
                        error!(
                            "Failed loading passive graph catalog from '{}': {err}",
                            candidate.display()
                        );
                        Self {
                            catalog: PassiveCatalog::default(),
                            load_error: Some(err),
                        }
                    }
                };
            }
        }
        Self {
            catalog: PassiveCatalog::baseline_phase5(),
            load_error: None,
        }
    }
}

/// Player component owning pure-domain XP, level, attributes, and passive allocations.
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub struct PlayerProgression {
    /// Underlying invariant-enforcing pure-domain progression aggregate.
    pub progression: CharacterProgression,
}

/// Guard marker attached once to a defeated enemy after awarding its XP so it can never pay twice.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct EnemyXpAwarded;

/// Persistent idempotency ledger for enemy XP rewards already granted to this character.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct PaidEnemyXpLedger {
    /// Stable authored enemy spawn identities whose XP reward has been consumed.
    pub paid_spawn_ids: BTreeSet<EnemySpawnId>,
}

/// Message emitted whenever the player gains one or more character levels from combat XP.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerLevelUpMessage {
    /// Character level prior to this XP award.
    pub previous_level: u32,
    /// Resulting character level after this XP award.
    pub new_level: u32,
    /// Number of levels gained (`>= 1`).
    pub levels_gained: u32,
    /// Total unspent attribute points now available.
    pub available_attribute_points: u32,
    /// Total unspent passive graph points now available.
    pub available_passive_points: u32,
}

/// Interactive or scripted progression command applied atomically in [`GameplaySet::Combat`].
#[derive(Message, Debug, Clone, PartialEq, Eq)]
pub enum ProgressionCommandRequest {
    /// Spend 1 unspent attribute point to increase `attribute` by `1`.
    AllocateAttribute(AttributeId),
    /// Refund 1 allocated point from `attribute` (down to [`BASE_ATTRIBUTE_VALUE`]).
    RefundAttribute(AttributeId),
    /// Spend passive skill point(s) to allocate `node_id` after verifying prerequisites.
    AllocatePassive(PassiveNodeId),
    /// Refund an allocated passive leaf node `node_id` with no allocated dependents.
    RefundPassive(PassiveNodeId),
    /// Refund all allocated attribute points and passive nodes back into unspent pools.
    RespecAll,
}

/// Toggle state and player-facing diagnostics for the `[P]` Character Progression overlay.
#[derive(Resource, Debug, Clone)]
pub struct ProgressionPanelState {
    /// Whether the `[P]` progression panel is open (blocks world LMB/skill capture).
    pub is_open: bool,
    /// Two-click confirmation state for full progression respec.
    pub confirm_respec: bool,
    /// Latest progression status or validation feedback line.
    pub status_message: String,
}

impl Default for ProgressionPanelState {
    fn default() -> Self {
        Self {
            is_open: false,
            confirm_respec: false,
            status_message: "Defeat enemies for XP. Press [P] for Character Progression."
                .to_owned(),
        }
    }
}

/// Registers Phase 5 XP awards, attribute/passive allocation, and optional `[P]` Bevy UI overlay.
#[derive(Debug, Clone, Copy)]
pub struct ProgressionPlugin {
    /// Spawns Bevy UI nodes when `true`; set to `false` in headless ECS tests.
    pub enable_ui: bool,
}

impl Default for ProgressionPlugin {
    fn default() -> Self {
        Self { enable_ui: true }
    }
}

impl ProgressionPlugin {
    /// Creates a headless-compatible [`ProgressionPlugin`] skipping Bevy UI node spawning.
    #[must_use]
    pub const fn headless() -> Self {
        Self { enable_ui: false }
    }
}

impl Plugin for ProgressionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PaidEnemyXpLedger>()
            .init_resource::<GamePassiveCatalog>()
            .init_resource::<ProgressionPanelState>()
            .add_message::<PlayerLevelUpMessage>()
            .add_message::<ProgressionCommandRequest>()
            .add_systems(
                Update,
                award_xp_on_enemy_death.in_set(GameplaySet::CombatRewards),
            )
            .add_systems(
                Update,
                process_progression_commands.in_set(GameplaySet::ProgressionCommands),
            );

        app.add_systems(
            OnEnter(AppState::InWorld),
            restore_paid_enemy_xp_ledger_on_enter.in_set(SpawnSet::ProgressionRestore),
        );

        if self.enable_ui {
            app.add_systems(OnEnter(AppState::InWorld), spawn_progression_ui)
                .add_systems(
                    Update,
                    handle_progression_button_interactions
                        .in_set(GameplaySet::Input)
                        .before(handle_ground_click),
                )
                .add_systems(Update, sync_progression_ui.in_set(GameplaySet::VisualSync));
        }
    }
}

/// Restores reward idempotency before authored enemies are spawned for this session.
///
/// This reads only the versioned save envelope; the full character snapshot remains explicitly
/// user-loaded through F9. V1/V2 migrations have an empty ledger because those schemas did not
/// record reward history.
fn restore_paid_enemy_xp_ledger_on_enter(
    save_config: Res<SaveFileConfig>,
    mut ledger: ResMut<PaidEnemyXpLedger>,
) {
    match fs::read_to_string(&save_config.path) {
        Ok(raw) => match parse_and_migrate_save_ron(&raw) {
            Ok(save) => ledger.paid_spawn_ids = save.paid_enemy_xp,
            Err(err) => warn!("Could not restore enemy XP reward ledger: {err}"),
        },
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => warn!("Could not read save for enemy XP reward ledger: {err}"),
    }
}

#[derive(SystemParam)]
struct XpAwardParams<'w, 's> {
    commands: Commands<'w, 's>,
    panel_state: ResMut<'w, ProgressionPanelState>,
    level_ups: MessageWriter<'w, PlayerLevelUpMessage>,
    ledger: ResMut<'w, PaidEnemyXpLedger>,
}

pub(crate) fn award_xp_on_enemy_death(
    mut params: XpAwardParams,
    mut player_query: Query<&mut PlayerProgression, With<Player>>,
    newly_dead_enemies: Query<
        (Entity, &EnemyCombatConfigComponent, &EnemyDropMeta),
        (With<Enemy>, Added<CombatantDead>, Without<EnemyXpAwarded>),
    >,
) {
    let Ok(mut player_prog) = player_query.single_mut() else {
        return;
    };

    for (enemy_entity, enemy_cfg, drop_meta) in &newly_dead_enemies {
        params.commands.entity(enemy_entity).insert(EnemyXpAwarded);
        if !params
            .ledger
            .paid_spawn_ids
            .insert(drop_meta.spawn_id.clone())
        {
            continue;
        }
        // A confirmed enemy kill pays XP even if the player is also killed in this frame.
        let xp_amount = u64::from(enemy_cfg.config.xp_reward);
        if xp_amount == 0 {
            continue;
        }
        match player_prog.progression.award_xp(xp_amount) {
            Ok(outcome) => {
                if outcome.levels_gained > 0 {
                    params.level_ups.write(PlayerLevelUpMessage {
                        previous_level: outcome.previous_level,
                        new_level: outcome.new_level,
                        levels_gained: outcome.levels_gained,
                        available_attribute_points: player_prog
                            .progression
                            .available_attribute_points(),
                        available_passive_points: player_prog
                            .progression
                            .available_passive_points(),
                    });
                    params.panel_state.status_message = format!(
                        "Level {} reached (+{} XP from {})! {} Attr / {} Passive pts available.",
                        outcome.new_level,
                        outcome.awarded_xp,
                        enemy_cfg.config.display_name,
                        player_prog.progression.available_attribute_points(),
                        player_prog.progression.available_passive_points()
                    );
                } else if outcome.clamped_at_max {
                    params.panel_state.status_message = format!(
                        "Max Level {} reached ({} XP clamped).",
                        outcome.new_level, enemy_cfg.config.display_name
                    );
                } else {
                    params.panel_state.status_message = format!(
                        "+{} XP from {} ({}/{}).",
                        outcome.awarded_xp,
                        enemy_cfg.config.display_name,
                        outcome.current_xp,
                        outcome.next_level_xp.unwrap_or(0)
                    );
                }
            }
            Err(err) => {
                error!("Failed awarding combat XP on enemy death: {err}");
            }
        }
    }
}

#[derive(SystemParam)]
struct ProgressionCommandParams<'w, 's> {
    requests: MessageReader<'w, 's, ProgressionCommandRequest>,
    passive_catalog: Res<'w, GamePassiveCatalog>,
    panel_state: ResMut<'w, ProgressionPanelState>,
}

pub(crate) fn process_progression_commands(
    mut params: ProgressionCommandParams,
    mut player_query: Query<(&CombatantHealth, &mut PlayerProgression), With<Player>>,
) {
    let Ok((player_health, mut player_prog)) = player_query.single_mut() else {
        params.requests.clear();
        return;
    };

    for request in params.requests.read() {
        if player_health.health.is_dead() {
            params.panel_state.confirm_respec = false;
            params.panel_state.status_message = "Cannot modify progression while dead.".to_owned();
            continue;
        }
        if let Some(load_err) = &params.passive_catalog.load_error {
            params.panel_state.confirm_respec = false;
            params.panel_state.status_message = format!("Passive catalog error: {load_err}");
            continue;
        }

        params.panel_state.confirm_respec = false;
        match request {
            ProgressionCommandRequest::AllocateAttribute(attr) => {
                match player_prog.progression.allocate_attribute(*attr) {
                    Ok(()) => {
                        params.panel_state.status_message = format!(
                            "Allocated +1 {} (now {}).",
                            attr.label(),
                            player_prog.progression.attributes().get(*attr)
                        );
                    }
                    Err(err) => {
                        params.panel_state.status_message = err.to_string();
                    }
                }
            }
            ProgressionCommandRequest::RefundAttribute(attr) => {
                match player_prog.progression.refund_attribute(*attr) {
                    Ok(()) => {
                        params.panel_state.status_message = format!(
                            "Refunded -1 {} (now {}).",
                            attr.label(),
                            player_prog.progression.attributes().get(*attr)
                        );
                    }
                    Err(err) => {
                        params.panel_state.status_message = err.to_string();
                    }
                }
            }
            ProgressionCommandRequest::AllocatePassive(node_id) => {
                match player_prog
                    .progression
                    .allocate_passive(node_id, &params.passive_catalog.catalog)
                {
                    Ok(()) => {
                        let name = params
                            .passive_catalog
                            .catalog
                            .get(node_id)
                            .map_or(node_id.as_str(), |n| n.display_name.as_str());
                        params.panel_state.status_message = format!("Allocated passive: {name}.");
                    }
                    Err(err) => {
                        params.panel_state.status_message = err.to_string();
                    }
                }
            }
            ProgressionCommandRequest::RefundPassive(node_id) => {
                match player_prog
                    .progression
                    .refund_passive(node_id, &params.passive_catalog.catalog)
                {
                    Ok(()) => {
                        let name = params
                            .passive_catalog
                            .catalog
                            .get(node_id)
                            .map_or(node_id.as_str(), |n| n.display_name.as_str());
                        params.panel_state.status_message = format!("Refunded passive: {name}.");
                    }
                    Err(err) => {
                        params.panel_state.status_message = err.to_string();
                    }
                }
            }
            ProgressionCommandRequest::RespecAll => {
                player_prog
                    .progression
                    .respec_all(&params.passive_catalog.catalog);
                params.panel_state.status_message = format!(
                    "Respecced all points ({} Attr / {} Passive available).",
                    player_prog.progression.available_attribute_points(),
                    player_prog.progression.available_passive_points()
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Minimal `[P]` Character Progression Bevy UI Overlay
// ---------------------------------------------------------------------------

#[derive(Component, Debug, Clone, PartialEq, Eq)]
enum ProgressionUiButton {
    ClosePanel,
    AllocateAttribute(AttributeId),
    RefundAttribute(AttributeId),
    TogglePassive(PassiveNodeId),
    RequestRespec,
}

#[derive(Component, Debug)]
struct ProgressionModalRoot;

#[derive(Component, Debug)]
struct ProgressionHeaderText;

#[derive(Component, Debug)]
struct ProgressionAttributesText;

#[derive(Component, Debug)]
struct ProgressionStatusText;

#[derive(Component, Debug)]
struct RespecButtonText;

#[derive(Component, Debug, Clone)]
struct PassiveNodeButtonView(PassiveNodeId);

#[derive(Component, Debug, Clone)]
struct PassiveNodeButtonLabel(PassiveNodeId);

fn spawn_progression_ui(mut commands: Commands, passive_catalog: Res<GamePassiveCatalog>) {
    commands
        .spawn((
            ProgressionModalRoot,
            UiBlockerNode,
            Hovered::default(),
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(64.0),
                left: Val::Px(24.0),
                width: Val::Px(880.0),
                padding: UiRect::all(Val::Px(14.0)),
                display: Display::None,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                border: UiRect::all(Val::Px(2.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.07, 0.08, 0.11, 0.96)),
            BorderColor::all(Color::srgb(0.42, 0.36, 0.26)),
        ))
        .with_children(|modal| {
            // Header row
            modal
                .spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    width: Val::Percent(100.0),
                    ..default()
                })
                .with_children(|hdr| {
                    hdr.spawn((
                        ProgressionHeaderText,
                        Text::new("Character Progression — Level 1"),
                        TextFont::from_font_size(15.0),
                        TextColor(Color::srgb(0.96, 0.82, 0.45)),
                    ));
                    hdr.spawn(Node {
                        column_gap: Val::Px(8.0),
                        align_items: AlignItems::Center,
                        ..default()
                    })
                    .with_children(|actions| {
                        actions
                            .spawn((
                                Button::default(),
                                Hovered::default(),
                                ProgressionUiButton::RequestRespec,
                                Node {
                                    width: Val::Px(136.0),
                                    height: Val::Px(28.0),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    border: UiRect::all(Val::Px(1.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.24, 0.16, 0.14)),
                                BorderColor::all(Color::srgb(0.58, 0.38, 0.28)),
                            ))
                            .with_children(|btn| {
                                btn.spawn((
                                    RespecButtonText,
                                    Text::new("Respec All"),
                                    TextFont::from_font_size(12.5),
                                    TextColor(Color::srgb(0.95, 0.86, 0.78)),
                                ));
                            });
                        spawn_prog_button(
                            actions,
                            "Close [P]",
                            ProgressionUiButton::ClosePanel,
                            82.0,
                            28.0,
                        );
                    });
                });

            // 2-column body: Attributes + Summary on left, Passive DAG on right
            modal
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(16.0),
                    width: Val::Percent(100.0),
                    ..default()
                })
                .with_children(|body| {
                    // Left column: Attributes & derived summary
                    body.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(8.0),
                        width: Val::Px(290.0),
                        padding: UiRect::all(Val::Px(10.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    })
                    .insert(BackgroundColor(Color::srgb(0.10, 0.11, 0.14)))
                    .insert(BorderColor::all(Color::srgb(0.28, 0.27, 0.25)))
                    .with_children(|attr_col| {
                        attr_col.spawn((
                            Text::new("CORE ATTRIBUTES"),
                            TextFont::from_font_size(13.0),
                            TextColor(Color::srgb(0.75, 0.72, 0.66)),
                        ));
                        for attr in AttributeId::all() {
                            attr_col
                                .spawn(Node {
                                    flex_direction: FlexDirection::Row,
                                    column_gap: Val::Px(6.0),
                                    align_items: AlignItems::Center,
                                    ..default()
                                })
                                .with_children(|row| {
                                    spawn_prog_button(
                                        row,
                                        &format!("- {}", attr.label()),
                                        ProgressionUiButton::RefundAttribute(attr),
                                        118.0,
                                        28.0,
                                    );
                                    spawn_prog_button(
                                        row,
                                        &format!("+ {}", attr.label()),
                                        ProgressionUiButton::AllocateAttribute(attr),
                                        118.0,
                                        28.0,
                                    );
                                });
                        }
                        attr_col.spawn((
                            ProgressionAttributesText,
                            Text::new("Might 5 | Vitality 5 | Agility 5"),
                            TextFont::from_font_size(12.5),
                            TextColor(Color::srgb(0.88, 0.87, 0.83)),
                        ));
                    });

                    // Right column: Connected Passive DAG
                    body.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(6.0),
                        width: Val::Px(540.0),
                        padding: UiRect::all(Val::Px(10.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    })
                    .insert(BackgroundColor(Color::srgb(0.10, 0.11, 0.14)))
                    .insert(BorderColor::all(Color::srgb(0.28, 0.27, 0.25)))
                    .with_children(|tree_col| {
                        tree_col.spawn((
                            Text::new("PASSIVE SKILL GRAPH (Click node to allocate / refund)"),
                            TextFont::from_font_size(13.0),
                            TextColor(Color::srgb(0.75, 0.72, 0.66)),
                        ));
                        for node in passive_catalog.catalog.iter_ordered() {
                            tree_col
                                .spawn((
                                    Button::default(),
                                    Hovered::default(),
                                    PassiveNodeButtonView(node.id.clone()),
                                    ProgressionUiButton::TogglePassive(node.id.clone()),
                                    Node {
                                        width: Val::Px(516.0),
                                        min_height: Val::Px(42.0),
                                        padding: UiRect::axes(Val::Px(8.0), Val::Px(5.0)),
                                        align_items: AlignItems::Center,
                                        border: UiRect::all(Val::Px(1.5)),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgb(0.13, 0.14, 0.18)),
                                    BorderColor::all(Color::srgb(0.32, 0.30, 0.28)),
                                ))
                                .with_children(|btn| {
                                    btn.spawn((
                                        PassiveNodeButtonLabel(node.id.clone()),
                                        Text::new(node.display_name.clone()),
                                        TextFont::from_font_size(12.0),
                                        TextColor(Color::srgb(0.90, 0.88, 0.84)),
                                    ));
                                });
                        }
                    });
                });

            // Footer status bar
            modal.spawn((
                ProgressionStatusText,
                Text::new("Press [P] to close."),
                TextFont::from_font_size(12.5),
                TextColor(Color::srgb(0.85, 0.78, 0.58)),
            ));
        });
}

fn spawn_prog_button(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    action: ProgressionUiButton,
    width: f32,
    height: f32,
) {
    parent
        .spawn((
            Button::default(),
            Hovered::default(),
            action,
            Node {
                width: Val::Px(width),
                height: Val::Px(height),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(Color::srgb(0.18, 0.19, 0.24)),
            BorderColor::all(Color::srgb(0.45, 0.42, 0.36)),
        ))
        .with_children(|btn| {
            btn.spawn((
                Text::new(label),
                TextFont::from_font_size(12.5),
                TextColor(Color::srgb(0.92, 0.90, 0.85)),
            ));
        });
}

#[derive(SystemParam)]
struct ProgressionUiEvents<'w> {
    panel_state: ResMut<'w, ProgressionPanelState>,
    _inventory_panel: Res<'w, InventoryPanelState>,
    commands: MessageWriter<'w, ProgressionCommandRequest>,
}

fn handle_progression_button_interactions(
    mut events: ProgressionUiEvents,
    player_query: Query<&PlayerProgression, With<Player>>,
    changed_buttons: Query<(Has<Pressed>, &ProgressionUiButton), (Changed<Pressed>, With<Button>)>,
) {
    let allocated = player_query
        .single()
        .ok()
        .map(|prog| prog.progression.allocated_passives().clone());

    for (pressed, action) in &changed_buttons {
        if !pressed {
            continue;
        }
        match action {
            ProgressionUiButton::ClosePanel => {
                events.panel_state.is_open = false;
                events.panel_state.confirm_respec = false;
            }
            ProgressionUiButton::AllocateAttribute(attr) => {
                events.panel_state.confirm_respec = false;
                events
                    .commands
                    .write(ProgressionCommandRequest::AllocateAttribute(*attr));
            }
            ProgressionUiButton::RefundAttribute(attr) => {
                events.panel_state.confirm_respec = false;
                events
                    .commands
                    .write(ProgressionCommandRequest::RefundAttribute(*attr));
            }
            ProgressionUiButton::TogglePassive(node_id) => {
                events.panel_state.confirm_respec = false;
                let is_allocated = allocated.as_ref().is_some_and(|set| set.contains(node_id));
                if is_allocated {
                    events
                        .commands
                        .write(ProgressionCommandRequest::RefundPassive(node_id.clone()));
                } else {
                    events
                        .commands
                        .write(ProgressionCommandRequest::AllocatePassive(node_id.clone()));
                }
            }
            ProgressionUiButton::RequestRespec => {
                if events.panel_state.confirm_respec {
                    events.panel_state.confirm_respec = false;
                    events.commands.write(ProgressionCommandRequest::RespecAll);
                } else {
                    events.panel_state.confirm_respec = true;
                    events.panel_state.status_message =
                        "Click 'Confirm Respec?' again to refund all attributes and passives."
                            .to_owned();
                }
            }
        }
    }
}

#[derive(SystemParam)]
struct ProgressionUiQueries<'w, 's> {
    modal_query: Query<'w, 's, &'static mut Node, With<ProgressionModalRoot>>,
    header_text: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<ProgressionHeaderText>,
            Without<ProgressionAttributesText>,
            Without<ProgressionStatusText>,
            Without<RespecButtonText>,
            Without<PassiveNodeButtonLabel>,
        ),
    >,
    attributes_text: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<ProgressionAttributesText>,
            Without<ProgressionHeaderText>,
            Without<ProgressionStatusText>,
            Without<RespecButtonText>,
            Without<PassiveNodeButtonLabel>,
        ),
    >,
    status_text: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<ProgressionStatusText>,
            Without<ProgressionHeaderText>,
            Without<ProgressionAttributesText>,
            Without<RespecButtonText>,
            Without<PassiveNodeButtonLabel>,
        ),
    >,
    respec_text: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<RespecButtonText>,
            Without<ProgressionHeaderText>,
            Without<ProgressionAttributesText>,
            Without<ProgressionStatusText>,
            Without<PassiveNodeButtonLabel>,
        ),
    >,
    passive_views: Query<
        'w,
        's,
        (
            &'static PassiveNodeButtonView,
            &'static mut BackgroundColor,
            &'static mut BorderColor,
        ),
    >,
    passive_labels: Query<
        'w,
        's,
        (&'static PassiveNodeButtonLabel, &'static mut Text),
        (
            Without<ProgressionHeaderText>,
            Without<ProgressionAttributesText>,
            Without<ProgressionStatusText>,
            Without<RespecButtonText>,
        ),
    >,
}

fn sync_progression_ui(
    panel_state: Res<ProgressionPanelState>,
    passive_catalog: Res<GamePassiveCatalog>,
    player_query: Query<
        (&PlayerProgression, &PlayerEffectiveStats, &CombatantHealth),
        With<Player>,
    >,
    mut ui: ProgressionUiQueries,
) {
    for mut modal_node in &mut ui.modal_query {
        let desired = if panel_state.is_open {
            Display::Flex
        } else {
            Display::None
        };
        if modal_node.display != desired {
            modal_node.display = desired;
        }
    }

    if !panel_state.is_open {
        return;
    }

    let Ok((player_prog, effective, health)) = player_query.single() else {
        return;
    };
    let prog = &player_prog.progression;
    let xp_text = match xp_required_for_next_level(prog.level()) {
        Some(next) => format!("XP {}/{next}", prog.xp()),
        None => format!("MAX LEVEL ({MAX_CHARACTER_LEVEL})"),
    };
    let header_str = format!(
        "Character Progression — Level {} | {} | Unspent: {} Attr / {} Passive",
        prog.level(),
        xp_text,
        prog.available_attribute_points(),
        prog.available_passive_points()
    );
    for mut text in &mut ui.header_text {
        if text.as_str() != header_str {
            *text = Text::new(header_str.clone());
        }
    }

    let respec_str = if panel_state.confirm_respec {
        "Confirm Respec?"
    } else {
        "Respec All"
    };
    for mut text in &mut ui.respec_text {
        if text.as_str() != respec_str {
            *text = Text::new(respec_str);
        }
    }

    let attrs = prog.attributes();
    let b = &effective.breakdown;
    let attr_str = format!(
        "Might: {} (base {BASE_ATTRIBUTE_VALUE}, max {MAX_ATTRIBUTE_VALUE})\n  +1.5 Flat Strike & +3% Strike Dmg / pt\n\
         Vitality: {}\n  +8.0 Max Health / pt\n\
         Agility: {}\n  +2% Action Speed & +1.5% Move Speed / pt\n\n\
         EFFECTIVE TOTALS:\n\
         HP: {:.0}/{:.0}\n\
         Strike: +{:.1} flat | x{:.2} dmg\n\
         Speed: x{:.2} atk | x{:.2} move",
        attrs.might,
        attrs.vitality,
        attrs.agility,
        health.health.current(),
        health.health.maximum(),
        b.flat_strike_damage,
        b.damage_multiplier,
        b.action_speed_multiplier,
        b.movement_speed_multiplier,
    );
    for mut text in &mut ui.attributes_text {
        if text.as_str() != attr_str {
            *text = Text::new(attr_str.clone());
        }
    }

    let status_str = if let Some(err) = &passive_catalog.load_error {
        format!("Catalog Error: {err}")
    } else {
        panel_state.status_message.clone()
    };
    for mut text in &mut ui.status_text {
        if text.as_str() != status_str {
            *text = Text::new(status_str.clone());
        }
    }

    for (view, mut bg, mut border) in &mut ui.passive_views {
        let is_alloc = prog.allocated_passives().contains(&view.0);
        let is_avail = !is_alloc
            && prog
                .can_allocate_passive(&view.0, &passive_catalog.catalog)
                .is_ok();
        if is_alloc {
            bg.0 = Color::srgb(0.14, 0.28, 0.20);
            *border = BorderColor::all(Color::srgb(0.38, 0.85, 0.52));
        } else if is_avail {
            bg.0 = Color::srgb(0.20, 0.18, 0.12);
            *border = BorderColor::all(Color::srgb(0.88, 0.72, 0.30));
        } else {
            bg.0 = Color::srgb(0.12, 0.13, 0.16);
            *border = BorderColor::all(Color::srgb(0.28, 0.28, 0.30));
        }
    }

    for (label_marker, mut text) in &mut ui.passive_labels {
        let Some(node) = passive_catalog.catalog.get(&label_marker.0) else {
            continue;
        };
        let state_tag = if prog.allocated_passives().contains(&node.id) {
            "ALLOCATED"
        } else {
            match prog.can_allocate_passive(&node.id, &passive_catalog.catalog) {
                Ok(()) => "AVAILABLE",
                Err(ProgressionError::InsufficientPassivePoints { .. }) => "NEED PTS",
                Err(_) => "LOCKED",
            }
        };
        let prereq_text = if node.prerequisites.is_empty() {
            "Root".to_owned()
        } else {
            let names: Vec<_> = node
                .prerequisites
                .iter()
                .map(|id| {
                    passive_catalog
                        .catalog
                        .get(id)
                        .map_or(id.as_str(), |p| p.display_name.as_str())
                })
                .collect();
            format!("Req: {}", names.join(" + "))
        };
        let line = format!(
            "[{}] {} ({} pt) — {} | {}",
            state_tag, node.display_name, node.point_cost, node.description, prereq_text
        );
        if text.as_str() != line {
            *text = Text::new(line);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "project_arpg_prog_test_{}_{}",
            name,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn loading_invalid_passive_directory_fails_explicitly_without_default_fallback() {
        let root = temp_dir("invalid_passive");
        let zones_dir = root.join("zones");
        let passives_dir = root.join("passives");
        let Ok(()) = fs::create_dir_all(&zones_dir) else {
            panic!("failed creating temp zones dir");
        };
        let Ok(()) = fs::create_dir_all(&passives_dir) else {
            panic!("failed creating temp passives dir");
        };

        let Ok(()) = fs::write(
            zones_dir.join("test_zone.ron"),
            r#"(
    content_version: 1,
    id: "zone.test",
    display_name: "Test Zone",
)"#,
        ) else {
            panic!("failed writing zone");
        };
        let Ok(()) = fs::write(
            passives_dir.join("broken_cycle.ron"),
            r#"(
    id: PassiveNodeId("passive.broken_cycle"),
    display_name: "Broken Cycle",
    description: "Invalid missing prerequisite",
    point_cost: 1,
    prerequisites: ["passive.missing_node"],
    modifiers: [(stat: MaxHealthBonus, value: 5.0)],
)"#,
        ) else {
            panic!("failed writing broken passive");
        };

        let result = GamePassiveCatalog::load_from_directory(&root);
        let _ = fs::remove_dir_all(&root);
        assert!(
            result.is_err(),
            "invalid authored passive RON must fail explicitly instead of falling back to defaults"
        );
    }
}
