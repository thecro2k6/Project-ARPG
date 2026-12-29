extends SceneTree

var _failures: int = 0

func _initialize() -> void:
	call_deferred("_run")

func _run() -> void:
	var packed: PackedScene = load("res://scenes/main/main.tscn") as PackedScene
	_check(packed != null, "main scene should load for M9 integration smoke")
	if packed == null:
		quit(1)
		return
	var world: Node = packed.instantiate()
	root.add_child(world)
	await process_frame
	await process_frame
	var campaign: CampaignRuntime = world.get("_campaign_runtime") as CampaignRuntime
	var player: CharacterBody3D = world.get_node_or_null("Player") as CharacterBody3D
	_check(campaign != null and player != null, "campaign runtime and player should initialize")
	if campaign == null or player == null:
		quit(1)
		return

	# Load the authored boss zone directly; the M8 campaign transition itself is covered by benchmark_smoke.
	campaign.current_zone_id = "zone.obsidian_sanctum"
	if not campaign.visited_zone_ids.has("zone.obsidian_sanctum"):
		campaign.visited_zone_ids.append("zone.obsidian_sanctum")
		campaign.visited_zone_ids.sort()
	world.call("_load_campaign_zone", "zone.obsidian_sanctum", Vector2(-12, 0))
	var boss: BossRuntime = world.get("_boss_runtime") as BossRuntime
	var boss_node: Node3D = world.get("_boss_node") as Node3D
	_check(boss != null and boss_node != null, "Obsidian Sanctum should spawn the authored Obsidian Warden")
	if boss == null or boss_node == null:
		quit(1)
		return
	_check(boss.phase == BossRuntime.Phase.DORMANT and is_equal_approx(boss.current_health, 4200.0), "campaign boss should begin dormant at authored health")
	player.global_position = boss_node.global_position
	world.call("_update_boss", 0.016)
	_check(boss.phase == BossRuntime.Phase.PHASE_ONE, "boss should engage when the player enters its arena")
	_check(bool(world.call("_select_boss")), "boss should be explicitly target-selectable")
	var boss_position: Vector2 = Vector2(boss_node.global_position.x, boss_node.global_position.z)
	_check(bool(world.call("_begin_skill", "skill.basic_strike", boss_position)), "player skill lifecycle should accept the selected boss target")
	await create_timer(0.36).timeout
	_check(is_equal_approx(boss.current_health, 4188.0), "committed Basic Strike should damage the boss exactly once")

	# Force a large deterministic hit through both phase transitions to verify first-clear campaign integration.
	world.call("_apply_boss_damage", 10000.0)
	_check(boss.phase == BossRuntime.Phase.PHASE_TRANSITION, "boss threshold crossing should enter an explicit phase transition")
	boss.complete_phase_transition()
	_check(boss.phase == BossRuntime.Phase.PHASE_TRANSITION, "deferred overkill should require a second transition")
	boss.complete_phase_transition()
	_check(boss.phase == BossRuntime.Phase.DEFEATED, "boss should be defeated only after the final phase transition")
	world.call("_update_boss", 0.016)
	_check(campaign.is_boss_cleared("boss.obsidian_warden"), "first boss defeat should persist campaign clear state")
	_check(int(world.get("_progression_runtime").progression.level) >= 3, "500 first-clear XP should advance character progression through multiple levels")
	_check(campaign.consumed_reward_ids.has("rew.obsidian_warden_first_clear"), "first clear should consume its authored campaign reward ID")
	_check(world.get("_inventory").quantity_of("item.ashen_shard") == 5, "first clear should grant the authored Ashen Shard reward")

	# The Wayfarer's Anvil unlocks after the first campaign objective and tempers selected gear.
	if campaign.active_objective_ids.has("obj.clear_meadow_vanguard"):
		campaign.active_objective_ids.remove_at(campaign.active_objective_ids.find("obj.clear_meadow_vanguard"))
	if not campaign.completed_objective_ids.has("obj.clear_meadow_vanguard"):
		campaign.completed_objective_ids.append("obj.clear_meadow_vanguard")
		campaign.completed_objective_ids.sort()
	var generated: Dictionary = world.get("_item_id_generator").allocate()
	var weapon: Dictionary = ItemInstance.create(generated["instance_id_u64"], "item.iron_cleaver", ItemInstance.Rarity.NORMAL, 1, [], world.get("_item_catalog"))
	var inserted: Dictionary = world.get("_inventory").add_item(weapon["item"], world.get("_item_catalog"))
	_check(bool(inserted.get("ok", false)), "crafting smoke should insert a valid inventory target")
	player.global_position = world.call("_ground_point", -8, 8)
	world.call("_toggle_crafting_panel", true)
	_check(world.get("_crafting_panel").visible, "C crafting interface should open at the unlocked Wayfarer's Anvil")
	world.call("_on_inventory_slot_pressed", int(inserted["slot"]))
	var before_sequence: String = str(world.get("_crafting_sequence_u64"))
	world.call("_temper_selected_inventory_item")
	var tempered: ItemInstance = world.get("_inventory").get_item(int(inserted["slot"]))
	_check(tempered != null and tempered.rarity == ItemInstance.Rarity.MAGIC and tempered.rolled_modifiers.size() == 1, "crafting UI should temper a Normal item to Magic")
	_check(world.get("_inventory").quantity_of("item.ashen_shard") == 3 and str(world.get("_crafting_sequence_u64")) != before_sequence, "crafting should consume two shards and advance its deterministic sequence")
	world.call("_toggle_crafting_panel")

	# Echo replay consumes one shard, saves the run identity/seed, and resumes without another charge.
	player.global_position = world.call("_ground_point", 10, 10)
	world.call("_start_echo_run")
	var replay: ReplayRuntime = world.get("_replay_runtime") as ReplayRuntime
	_check(replay.active_run != null and bool(world.get("_is_echo_run")), "cleared boss should be replayable from the Echo altar")
	var run_id: String = replay.active_run.id_u64
	var run_seed: String = replay.active_run.seed_u64
	var saved_crafting_sequence: String = str(world.get("_crafting_sequence_u64"))
	_check(world.get("_inventory").quantity_of("item.ashen_shard") == 2, "Echo entry should consume exactly one shard")
	_check(is_equal_approx((world.get("_boss_runtime") as BossRuntime).current_health, 6300.0), "Echo boss should apply the authored 1.5x health modifier")
	world.call("_save_game")
	var save_path: String = "user://saves/project_arpg_slot1.json"
	_check(FileAccess.file_exists(save_path), "F5 should persist an active Echo run")
	world.call("_load_game")
	campaign = world.get("_campaign_runtime") as CampaignRuntime
	replay = world.get("_replay_runtime") as ReplayRuntime
	boss = world.get("_boss_runtime") as BossRuntime
	_check(replay.active_run != null and replay.active_run.id_u64 == run_id and replay.active_run.seed_u64 == run_seed, "F9 should reconstruct the same active Echo run identity and seed")
	_check(world.get("_inventory").quantity_of("item.ashen_shard") == 2 and is_equal_approx(boss.current_health, 6300.0), "Echo resume must not charge again and must reconstruct boss start state")
	_check(str(world.get("_crafting_sequence_u64")) == saved_crafting_sequence, "F9 should restore the deterministic crafting sequence")
	var xp_before_echo: int = world.get("_progression_runtime").progression.xp
	var campaign_rewards_before: int = world.get("_campaign_runtime").consumed_reward_ids.size()
	world.call("_apply_boss_damage", 10000.0)
	boss.complete_phase_transition()
	boss.complete_phase_transition()
	_check(boss.phase == BossRuntime.Phase.DEFEATED, "replay boss should defeat through the same multi-phase state machine")
	world.call("_update_boss", 0.016)
	replay = world.get("_replay_runtime") as ReplayRuntime
	_check(replay.active_run == null and replay.completed_runs_u64 == "0000000000000001" and replay.rewarded_run_ids_u64.has(run_id), "Echo completion should close and reward the run exactly once")
	_check(world.get("_progression_runtime").progression.xp == xp_before_echo and world.get("_campaign_runtime").consumed_reward_ids.size() == campaign_rewards_before, "Echo replay should grant no XP or campaign first-clear rewards")
	_check(str(world.get("_status").text).contains("no campaign XP"), "Echo reward presentation should explicitly exclude XP and first-clear rewards")
	if FileAccess.file_exists(save_path): DirAccess.remove_absolute(ProjectSettings.globalize_path(save_path))
	print("Godot M9 scene integration smoke: boss first clear, anvil tempering, Echo save/resume and replay completion passed")
	quit(1 if _failures > 0 else 0)

func _check(condition: bool, message: String) -> void:
	if not condition:
		_failures += 1
		push_error("M9 scene smoke failure: " + message)
