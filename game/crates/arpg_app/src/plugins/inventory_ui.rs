//! Minimal functional Bevy UI for Phase 4 inventory, equipment, comparison, and save/load.

use arpg_domain::crafting::CraftingTarget;
use arpg_domain::equipment::compare_item_with_equipped;
use arpg_domain::ids::RecipeId;
use arpg_domain::inventory::INVENTORY_CAPACITY;
use arpg_domain::item::{EquipmentSlot, ItemRarity};
use arpg_domain::progression::xp_required_for_next_level;
use bevy::ecs::system::SystemParam;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::Pressed;
use bevy::ui_widgets::Button;

use crate::plugins::GameplaySet;
use crate::plugins::campaign::{CampaignRuntime, GameCampaignCatalog};
use crate::plugins::combat::CombatantHealth;
use crate::plugins::items::{
    CraftingRequest, EquipmentCommandRequest, GameItemCatalog, InventoryPanelState,
    PlayerEffectiveStats, PlayerEquipment, PlayerInventory, SaveLoadRequest, SelectedItemTarget,
    UiInputCapture,
};
use crate::plugins::player::Player;
use crate::plugins::progression::{PlayerProgression, ProgressionPanelState};
use crate::states::AppState;

/// Registers the minimal Phase 4 Bevy UI overlay and pointer-capture systems.
#[derive(Debug, Clone, Copy)]
pub struct InventoryUiPlugin {
    /// Spawns Bevy UI nodes when `true`; set to `false` in headless ECS tests.
    pub enable_ui: bool,
}

impl Default for InventoryUiPlugin {
    fn default() -> Self {
        Self { enable_ui: true }
    }
}

impl InventoryUiPlugin {
    /// Creates a headless-compatible [`InventoryUiPlugin`] skipping Bevy UI node spawning.
    #[must_use]
    pub const fn headless() -> Self {
        Self { enable_ui: false }
    }
}

impl Plugin for InventoryUiPlugin {
    fn build(&self, app: &mut App) {
        if self.enable_ui {
            app.add_systems(OnEnter(AppState::InWorld), spawn_inventory_ui)
                .add_systems(
                    Update,
                    handle_ui_button_interactions.in_set(GameplaySet::UiCapture),
                )
                .add_systems(Update, sync_inventory_ui.in_set(GameplaySet::VisualSync));
        }
    }
}

/// Interactive button commands emitted by the Phase 4 UI overlay.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum UiActionButton {
    ToggleInventory,
    ToggleProgression,
    CloseInventory,
    SelectInventorySlot(usize),
    SelectEquipmentSlot(EquipmentSlot),
    EquipOrUnequipSelected,
    TemperSelected,
    SaveGame,
    LoadGame,
}

/// Marker on UI containers that block world pointer input when hovered.
#[derive(Component, Debug)]
pub(crate) struct UiBlockerNode;

/// Marker on the toggleable Inventory/Equipment modal panel root.
#[derive(Component, Debug)]
struct InventoryModalRoot;

/// Marker on the top-left compact HUD bar status text.
#[derive(Component, Debug)]
struct HudBarText;

/// Marker on the modal header stat summary text.
#[derive(Component, Debug)]
struct PanelStatsSummaryText;

/// Marker on the modal inspector/comparison detail text.
#[derive(Component, Debug)]
struct InspectorDetailText;

/// Marker on the Equip/Unequip primary action button label text.
#[derive(Component, Debug)]
struct EquipActionButtonText;

/// Marker on the modal footer status/feedback text.
#[derive(Component, Debug)]
struct PanelStatusFooterText;

/// Marker on an inventory slot button and its child text label.
#[derive(Component, Debug, Clone, Copy)]
struct InventorySlotView(usize);

#[derive(Component, Debug, Clone, Copy)]
struct InventorySlotLabel(usize);

/// Marker on an equipment slot button and its child text label.
#[derive(Component, Debug, Clone, Copy)]
struct EquipmentSlotView(EquipmentSlot);

#[derive(Component, Debug, Clone, Copy)]
struct EquipmentSlotLabel(EquipmentSlot);

fn spawn_inventory_ui(mut commands: Commands) {
    // Top-left compact HUD bar (always visible).
    commands
        .spawn((
            UiBlockerNode,
            Hovered::default(),
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(12.0),
                left: Val::Px(12.0),
                padding: UiRect::all(Val::Px(8.0)),
                column_gap: Val::Px(8.0),
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.08, 0.09, 0.12, 0.92)),
            BorderColor::all(Color::srgb(0.30, 0.28, 0.24)),
        ))
        .with_children(|bar| {
            bar.spawn((
                HudBarText,
                Text::new("HP 100/100"),
                TextFont::from_font_size(14.0),
                TextColor(Color::srgb(0.92, 0.90, 0.85)),
            ));
            spawn_ui_button(bar, "Bag [I]", UiActionButton::ToggleInventory, 76.0, 28.0);
            spawn_ui_button(
                bar,
                "Char [P]",
                UiActionButton::ToggleProgression,
                82.0,
                28.0,
            );
            spawn_ui_button(bar, "Save [F5]", UiActionButton::SaveGame, 82.0, 28.0);
            spawn_ui_button(bar, "Load [F9]", UiActionButton::LoadGame, 82.0, 28.0);
        });

    // Toggleable Inventory / Equipment / Comparison overlay panel.
    commands
        .spawn((
            InventoryModalRoot,
            UiBlockerNode,
            Hovered::default(),
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(64.0),
                left: Val::Px(24.0),
                width: Val::Px(860.0),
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
                        PanelStatsSummaryText,
                        Text::new("Equipment & Inventory"),
                        TextFont::from_font_size(15.0),
                        TextColor(Color::srgb(0.96, 0.82, 0.45)),
                    ));
                    spawn_ui_button(hdr, "Close [I]", UiActionButton::CloseInventory, 82.0, 28.0);
                });

            // Main 3-column body
            modal
                .spawn(Node {
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(14.0),
                    width: Val::Percent(100.0),
                    ..default()
                })
                .with_children(|body| {
                    // Column 1: Equipped slots
                    body.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(8.0),
                        width: Val::Px(200.0),
                        ..default()
                    })
                    .with_children(|eq_col| {
                        eq_col.spawn((
                            Text::new("EQUIPPED"),
                            TextFont::from_font_size(13.0),
                            TextColor(Color::srgb(0.75, 0.72, 0.66)),
                        ));
                        for slot in EquipmentSlot::all() {
                            eq_col
                                .spawn((
                                    Button::default(),
                                    Hovered::default(),
                                    EquipmentSlotView(slot),
                                    UiActionButton::SelectEquipmentSlot(slot),
                                    Node {
                                        width: Val::Px(196.0),
                                        height: Val::Px(54.0),
                                        padding: UiRect::all(Val::Px(6.0)),
                                        align_items: AlignItems::Center,
                                        border: UiRect::all(Val::Px(1.5)),
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgb(0.13, 0.14, 0.18)),
                                    BorderColor::all(Color::srgb(0.32, 0.30, 0.28)),
                                ))
                                .with_children(|btn| {
                                    btn.spawn((
                                        EquipmentSlotLabel(slot),
                                        Text::new(format!("{}: Empty", slot.label())),
                                        TextFont::from_font_size(12.0),
                                        TextColor(Color::srgb(0.88, 0.86, 0.82)),
                                    ));
                                });
                        }
                    });

                    // Column 2: 20-slot inventory grid (4x5)
                    body.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(6.0),
                        width: Val::Px(372.0),
                        ..default()
                    })
                    .with_children(|inv_col| {
                        inv_col.spawn((
                            Text::new("INVENTORY (20 SLOTS)"),
                            TextFont::from_font_size(13.0),
                            TextColor(Color::srgb(0.75, 0.72, 0.66)),
                        ));
                        inv_col
                            .spawn(Node {
                                flex_direction: FlexDirection::Row,
                                flex_wrap: FlexWrap::Wrap,
                                column_gap: Val::Px(6.0),
                                row_gap: Val::Px(6.0),
                                width: Val::Px(372.0),
                                ..default()
                            })
                            .with_children(|grid| {
                                for slot_idx in 0..INVENTORY_CAPACITY {
                                    grid.spawn((
                                        Button::default(),
                                        Hovered::default(),
                                        InventorySlotView(slot_idx),
                                        UiActionButton::SelectInventorySlot(slot_idx),
                                        Node {
                                            width: Val::Px(86.0),
                                            height: Val::Px(52.0),
                                            padding: UiRect::all(Val::Px(4.0)),
                                            justify_content: JustifyContent::Center,
                                            align_items: AlignItems::Center,
                                            border: UiRect::all(Val::Px(1.5)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgb(0.12, 0.13, 0.16)),
                                        BorderColor::all(Color::srgb(0.26, 0.26, 0.30)),
                                    ))
                                    .with_children(
                                        |slot_btn| {
                                            slot_btn.spawn((
                                                InventorySlotLabel(slot_idx),
                                                Text::new(format!("[{}]", slot_idx + 1)),
                                                TextFont::from_font_size(11.0),
                                                TextColor(Color::srgb(0.82, 0.82, 0.82)),
                                            ));
                                        },
                                    );
                                }
                            });
                    });

                    // Column 3: Inspector, Stat Comparison & Actions
                    body.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::SpaceBetween,
                        row_gap: Val::Px(8.0),
                        width: Val::Px(240.0),
                        padding: UiRect::all(Val::Px(8.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    })
                    .with_children(|ins_col| {
                        ins_col.spawn((
                            InspectorDetailText,
                            Text::new("Select an inventory or equipped item to inspect."),
                            TextFont::from_font_size(12.5),
                            TextColor(Color::srgb(0.88, 0.86, 0.82)),
                        ));
                        ins_col
                            .spawn(Node {
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(6.0),
                                ..default()
                            })
                            .with_children(|actions| {
                                actions
                                    .spawn((
                                        Button::default(),
                                        Hovered::default(),
                                        UiActionButton::EquipOrUnequipSelected,
                                        Node {
                                            width: Val::Px(220.0),
                                            height: Val::Px(32.0),
                                            justify_content: JustifyContent::Center,
                                            align_items: AlignItems::Center,
                                            border: UiRect::all(Val::Px(1.0)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgb(0.24, 0.20, 0.14)),
                                        BorderColor::all(Color::srgb(0.68, 0.52, 0.24)),
                                    ))
                                    .with_children(|btn| {
                                        btn.spawn((
                                            EquipActionButtonText,
                                            Text::new("Equip / Unequip"),
                                            TextFont::from_font_size(13.0),
                                            TextColor(Color::srgb(0.98, 0.90, 0.70)),
                                        ));
                                    });
                                spawn_ui_button(
                                    actions,
                                    "Temper Selected [at Anvil]",
                                    UiActionButton::TemperSelected,
                                    220.0,
                                    32.0,
                                );
                            });
                    });
                });

            // Footer status bar
            modal.spawn((
                PanelStatusFooterText,
                Text::new("Ready."),
                TextFont::from_font_size(12.5),
                TextColor(Color::srgb(0.85, 0.78, 0.58)),
            ));
        });
}

fn spawn_ui_button(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    action: UiActionButton,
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
struct UiButtonEvents<'w> {
    panel_state: ResMut<'w, InventoryPanelState>,
    progression_panel: ResMut<'w, ProgressionPanelState>,
    ui_capture: ResMut<'w, UiInputCapture>,
    eq_commands: MessageWriter<'w, EquipmentCommandRequest>,
    save_requests: MessageWriter<'w, SaveLoadRequest>,
    crafting_requests: MessageWriter<'w, CraftingRequest>,
}

fn handle_ui_button_interactions(
    mut events: UiButtonEvents,
    buttons: Query<&Hovered, With<Button>>,
    changed_buttons: Query<(Has<Pressed>, &UiActionButton), (Changed<Pressed>, With<Button>)>,
    blockers: Query<&Hovered, With<UiBlockerNode>>,
    keyboard: Res<ButtonInput<KeyCode>>,
    campaign: Res<CampaignRuntime>,
    campaign_catalog: Res<GameCampaignCatalog>,
    player_query: Query<(&Transform, &PlayerInventory, &PlayerEquipment), With<Player>>,
) {
    let at_station = player_query.single().ok().is_some_and(|(transform, _, _)| {
        is_at_crafting_station(transform, &campaign, &campaign_catalog)
    });
    if keyboard.just_pressed(KeyCode::KeyC) && !events.ui_capture.pointer_over_ui {
        if at_station {
            events.panel_state.is_open = !events.panel_state.is_open;
            if events.panel_state.is_open {
                events.progression_panel.is_open = false;
                events.progression_panel.confirm_respec = false;
            }
        } else {
            events.panel_state.status_message =
                "The crafting station is unavailable. Use [C] beside the Wayfarer's Anvil after clearing the courtyard.".to_owned();
        }
    }
    let mut hovering_ui = false;
    for hovered in &blockers {
        if hovered.get() {
            hovering_ui = true;
            break;
        }
    }
    if !hovering_ui {
        for hovered in &buttons {
            if hovered.get() {
                hovering_ui = true;
                break;
            }
        }
    }
    events.ui_capture.pointer_over_ui = hovering_ui;

    for (pressed, action) in &changed_buttons {
        if !pressed {
            continue;
        }
        match *action {
            UiActionButton::ToggleInventory => {
                events.panel_state.is_open = !events.panel_state.is_open;
                if events.panel_state.is_open {
                    events.progression_panel.is_open = false;
                    events.progression_panel.confirm_respec = false;
                }
            }
            UiActionButton::ToggleProgression => {
                events.progression_panel.is_open = !events.progression_panel.is_open;
                if events.progression_panel.is_open {
                    events.panel_state.is_open = false;
                } else {
                    events.progression_panel.confirm_respec = false;
                }
            }
            UiActionButton::CloseInventory => {
                events.panel_state.is_open = false;
            }
            UiActionButton::SelectInventorySlot(slot) => {
                events.panel_state.selected = SelectedItemTarget::InventorySlot(slot);
            }
            UiActionButton::SelectEquipmentSlot(slot) => {
                events.panel_state.selected = SelectedItemTarget::EquipmentSlot(slot);
            }
            UiActionButton::EquipOrUnequipSelected => match events.panel_state.selected {
                SelectedItemTarget::InventorySlot(slot) => {
                    events
                        .eq_commands
                        .write(EquipmentCommandRequest::EquipFromInventory {
                            inventory_slot: slot,
                        });
                }
                SelectedItemTarget::EquipmentSlot(slot) => {
                    events
                        .eq_commands
                        .write(EquipmentCommandRequest::UnequipToInventory { slot });
                }
                SelectedItemTarget::None => {
                    events.panel_state.status_message =
                        "Select an inventory or equipped item first.".to_owned();
                }
            },
            UiActionButton::TemperSelected => {
                if !at_station {
                    events.panel_state.status_message =
                        "Crafting requires proximity to the Wayfarer's Anvil.".to_owned();
                    continue;
                }
                let Ok((_, inventory, equipment)) = player_query.single() else {
                    events.panel_state.status_message =
                        "Crafting unavailable: player state is missing.".to_owned();
                    continue;
                };
                let target = match events.panel_state.selected {
                    SelectedItemTarget::InventorySlot(slot) => inventory
                        .inventory
                        .get(slot)
                        .map(|item| (CraftingTarget::InventorySlot(slot), item.instance_id)),
                    SelectedItemTarget::EquipmentSlot(slot) => equipment
                        .equipment
                        .get(slot)
                        .map(|item| (CraftingTarget::EquipmentSlot(slot), item.instance_id)),
                    SelectedItemTarget::None => None,
                };
                if let Some((target, item_instance_id)) = target {
                    if let Ok(recipe_id) = RecipeId::parse("recipe.temper_equipment") {
                        events.crafting_requests.write(CraftingRequest {
                            recipe_id,
                            target,
                            item_instance_id,
                        });
                    } else {
                        events.panel_state.status_message =
                            "Crafting recipe identity is invalid.".to_owned();
                    }
                } else {
                    events.panel_state.status_message =
                        "Select an occupied equipment slot or inventory equipment item first."
                            .to_owned();
                }
            }
            UiActionButton::SaveGame => {
                events.save_requests.write(SaveLoadRequest::Save);
            }
            UiActionButton::LoadGame => {
                events.save_requests.write(SaveLoadRequest::Load);
            }
        }
    }
}

fn is_at_crafting_station(
    transform: &Transform,
    campaign: &CampaignRuntime,
    catalog: &GameCampaignCatalog,
) -> bool {
    if !catalog.is_valid()
        || campaign.state.current_zone.as_str() != "zone.phase0_test_ground"
        || !campaign
            .state
            .completed_objectives
            .iter()
            .any(|id| id.as_str() == "obj.clear_courtyard")
    {
        return false;
    }
    let Some(zone) = catalog.catalog.zone(&campaign.state.current_zone) else {
        return false;
    };
    let player =
        arpg_domain::navigation::PlanarPoint::new(transform.translation.x, transform.translation.z);
    zone.location_triggers
        .iter()
        .find(|trigger| trigger.id.as_str() == "loc.crafting_anvil")
        .is_some_and(|station| player.distance(station.position) <= station.trigger_radius)
}

#[derive(SystemParam)]
struct UiSyncQueries<'w, 's> {
    modal_query: Query<'w, 's, &'static mut Node, With<InventoryModalRoot>>,
    hud_text: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<HudBarText>,
            Without<PanelStatsSummaryText>,
            Without<InspectorDetailText>,
            Without<EquipActionButtonText>,
            Without<PanelStatusFooterText>,
            Without<InventorySlotLabel>,
            Without<EquipmentSlotLabel>,
        ),
    >,
    stats_text: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<PanelStatsSummaryText>,
            Without<HudBarText>,
            Without<InspectorDetailText>,
            Without<EquipActionButtonText>,
            Without<PanelStatusFooterText>,
            Without<InventorySlotLabel>,
            Without<EquipmentSlotLabel>,
        ),
    >,
    inspector_text: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<InspectorDetailText>,
            Without<HudBarText>,
            Without<PanelStatsSummaryText>,
            Without<EquipActionButtonText>,
            Without<PanelStatusFooterText>,
            Without<InventorySlotLabel>,
            Without<EquipmentSlotLabel>,
        ),
    >,
    action_btn_text: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<EquipActionButtonText>,
            Without<HudBarText>,
            Without<PanelStatsSummaryText>,
            Without<InspectorDetailText>,
            Without<PanelStatusFooterText>,
            Without<InventorySlotLabel>,
            Without<EquipmentSlotLabel>,
        ),
    >,
    footer_text: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<PanelStatusFooterText>,
            Without<HudBarText>,
            Without<PanelStatsSummaryText>,
            Without<InspectorDetailText>,
            Without<EquipActionButtonText>,
            Without<InventorySlotLabel>,
            Without<EquipmentSlotLabel>,
        ),
    >,
}

#[derive(SystemParam)]
struct UiSlotQueries<'w, 's> {
    inv_views: Query<
        'w,
        's,
        (
            &'static InventorySlotView,
            &'static mut BackgroundColor,
            &'static mut BorderColor,
        ),
        Without<EquipmentSlotView>,
    >,
    inv_labels: Query<
        'w,
        's,
        (&'static InventorySlotLabel, &'static mut Text),
        (
            Without<HudBarText>,
            Without<PanelStatsSummaryText>,
            Without<InspectorDetailText>,
            Without<EquipActionButtonText>,
            Without<PanelStatusFooterText>,
            Without<EquipmentSlotLabel>,
        ),
    >,
    eq_views: Query<
        'w,
        's,
        (
            &'static EquipmentSlotView,
            &'static mut BackgroundColor,
            &'static mut BorderColor,
        ),
        Without<InventorySlotView>,
    >,
    eq_labels: Query<
        'w,
        's,
        (&'static EquipmentSlotLabel, &'static mut Text),
        (
            Without<HudBarText>,
            Without<PanelStatsSummaryText>,
            Without<InspectorDetailText>,
            Without<EquipActionButtonText>,
            Without<PanelStatusFooterText>,
            Without<InventorySlotLabel>,
        ),
    >,
}

fn sync_inventory_ui(
    panel_state: Res<InventoryPanelState>,
    item_catalog: Res<GameItemCatalog>,
    player_query: Query<
        (
            &CombatantHealth,
            &PlayerInventory,
            &PlayerEquipment,
            &PlayerEffectiveStats,
            &PlayerProgression,
        ),
        With<Player>,
    >,
    mut text_queries: UiSyncQueries,
    mut slot_queries: UiSlotQueries,
) {
    let Ok((health, inventory, equipment, effective, progression)) = player_query.single() else {
        return;
    };

    for mut modal_node in &mut text_queries.modal_query {
        let desired = if panel_state.is_open {
            Display::Flex
        } else {
            Display::None
        };
        if modal_node.display != desired {
            modal_node.display = desired;
        }
    }

    let prog = &progression.progression;
    let xp_readout = match xp_required_for_next_level(prog.level()) {
        Some(next) => format!("{}/{next}", prog.xp()),
        None => "MAX".to_owned(),
    };
    let hud_str = format!(
        "Lv.{} ({}) | HP {:.0}/{:.0} | Pts {}A/{}P | Bag {}/{} | {}",
        prog.level(),
        xp_readout,
        health.health.current(),
        health.health.maximum(),
        prog.available_attribute_points(),
        prog.available_passive_points(),
        inventory.inventory.used_slots(),
        inventory.inventory.capacity(),
        panel_state.status_message
    );
    for mut text in &mut text_queries.hud_text {
        if text.as_str() != hud_str {
            *text = Text::new(hud_str.clone());
        }
    }

    if !panel_state.is_open {
        return;
    }

    let b = effective.breakdown;
    let attrs = prog.attributes();
    let stats_str = format!(
        "Lv.{} (M:{} V:{} A:{}) | HP {:.0}/{:.0} | +Flat {:.1} | Dmg x{:.2} | Move x{:.2} | Action x{:.2}",
        prog.level(),
        attrs.might,
        attrs.vitality,
        attrs.agility,
        health.health.current(),
        b.max_health,
        b.flat_strike_damage,
        b.damage_multiplier,
        b.movement_speed_multiplier,
        b.action_speed_multiplier
    );
    for mut text in &mut text_queries.stats_text {
        if text.as_str() != stats_str {
            *text = Text::new(stats_str.clone());
        }
    }

    for mut text in &mut text_queries.footer_text {
        if text.as_str() != panel_state.status_message {
            *text = Text::new(panel_state.status_message.clone());
        }
    }

    // Update equipment slot views & labels
    for (view, mut bg, mut border) in &mut slot_queries.eq_views {
        let selected = panel_state.selected == SelectedItemTarget::EquipmentSlot(view.0);
        let item_opt = equipment.equipment.get(view.0);
        *bg = BackgroundColor(rarity_bg(item_opt.map(|i| i.rarity)));
        *border = BorderColor::all(if selected {
            Color::srgb(0.98, 0.78, 0.24)
        } else {
            Color::srgb(0.32, 0.30, 0.28)
        });
    }
    for (label, mut text) in &mut slot_queries.eq_labels {
        let next = match equipment.equipment.get(label.0) {
            Some(item) => {
                let name = item_catalog.items.item(&item.definition_id).map_or_else(
                    || item.definition_id.as_str().to_owned(),
                    |d| item.display_name(d),
                );
                format!("{}: {name}", label.0.label())
            }
            None => format!("{}: Empty", label.0.label()),
        };
        if text.as_str() != next {
            *text = Text::new(next);
        }
    }

    // Update inventory slot views & labels
    for (view, mut bg, mut border) in &mut slot_queries.inv_views {
        let selected = panel_state.selected == SelectedItemTarget::InventorySlot(view.0);
        let item_opt = inventory.inventory.get(view.0);
        *bg = BackgroundColor(rarity_bg(item_opt.map(|i| i.rarity)));
        *border = BorderColor::all(if selected {
            Color::srgb(0.98, 0.78, 0.24)
        } else {
            Color::srgb(0.26, 0.26, 0.30)
        });
    }
    for (label, mut text) in &mut slot_queries.inv_labels {
        let next = match inventory.inventory.get(label.0) {
            Some(item) => {
                let base_name = item_catalog.items.item(&item.definition_id).map_or_else(
                    || item.definition_id.as_str().to_owned(),
                    |d| d.display_name.clone(),
                );
                if item.quantity > 1 {
                    format!("{base_name} x{}", item.quantity)
                } else {
                    base_name
                }
            }
            None => format!("[{}]", label.0 + 1),
        };
        if text.as_str() != next {
            *text = Text::new(next);
        }
    }

    // Update inspector & comparison readout
    let (inspect_str, action_label) = match panel_state.selected {
        SelectedItemTarget::InventorySlot(slot) => match inventory.inventory.get(slot) {
            Some(item) => (
                format_item_inspector(item, Some(&equipment.equipment), &item_catalog),
                if item_catalog
                    .items
                    .item(&item.definition_id)
                    .is_some_and(|d| d.category.is_equippable())
                {
                    "Equip / Replace Selected"
                } else {
                    "Not Equippable"
                },
            ),
            None => (
                format!("Inventory slot {} is empty.", slot + 1),
                "Equip / Unequip",
            ),
        },
        SelectedItemTarget::EquipmentSlot(slot) => match equipment.equipment.get(slot) {
            Some(item) => (
                format_item_inspector(item, None, &item_catalog),
                "Unequip to Bag",
            ),
            None => (
                format!("{} slot is empty.", slot.label()),
                "Equip / Unequip",
            ),
        },
        SelectedItemTarget::None => (
            "Select an inventory or equipped item to inspect & compare.".to_owned(),
            "Equip / Unequip",
        ),
    };
    for mut text in &mut text_queries.inspector_text {
        if text.as_str() != inspect_str {
            *text = Text::new(inspect_str.clone());
        }
    }
    for mut text in &mut text_queries.action_btn_text {
        if text.as_str() != action_label {
            *text = Text::new(action_label);
        }
    }
}

fn rarity_bg(rarity: Option<ItemRarity>) -> Color {
    match rarity {
        None => Color::srgb(0.11, 0.12, 0.15),
        Some(ItemRarity::Normal) => Color::srgb(0.19, 0.20, 0.23),
        Some(ItemRarity::Magic) => Color::srgb(0.14, 0.20, 0.34),
        Some(ItemRarity::Rare) => Color::srgb(0.30, 0.23, 0.11),
    }
}

fn format_item_inspector(
    item: &arpg_domain::item::ItemInstance,
    compare_against: Option<&arpg_domain::equipment::EquipmentState>,
    catalog: &GameItemCatalog,
) -> String {
    let Some(def) = catalog.items.item(&item.definition_id) else {
        return format!("Unknown item ({})", item.definition_id);
    };

    let mut lines = vec![
        item.display_name(def),
        format!(
            "Rarity: {} | Slot: {}",
            item.rarity.label(),
            def.equipment_slot().map_or("Supply", |s| s.label())
        ),
    ];
    if item.quantity > 1 {
        lines.push(format!("Quantity: {}", item.quantity));
    }
    for imp in &def.implicit_modifiers {
        lines.push(format!(
            "Implicit: {}",
            imp.stat.format_signed_value(imp.value)
        ));
    }
    for rolled in &item.rolled_modifiers {
        lines.push(format!(
            "Mod: {}",
            rolled
                .modifier
                .stat
                .format_signed_value(rolled.modifier.value)
        ));
    }

    if let Some(eq_state) = compare_against {
        let cmp = compare_item_with_equipped(item, eq_state, &catalog.items);
        if let Some(target_slot) = cmp.target_slot {
            let vs_label = cmp
                .currently_equipped_name
                .unwrap_or_else(|| format!("Empty {}", target_slot.label()));
            lines.push(format!("--- vs {vs_label} ---"));
            for delta in cmp.deltas {
                if delta.delta.abs() > 1e-4 {
                    lines.push(format!(
                        "Delta: {}",
                        delta.stat.format_signed_value(delta.delta)
                    ));
                }
            }
        }
    }

    lines.join("\n")
}
