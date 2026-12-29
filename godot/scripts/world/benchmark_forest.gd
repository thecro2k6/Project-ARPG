extends Node3D
## M3 click-to-move navigation integrated into the accepted M1 visual benchmark.

const NavGrid2D = preload("res://scripts/domain/nav_grid_2d.gd")
const PlanarMovementState = preload("res://scripts/domain/planar_movement_state.gd")
const CombatHealth = preload("res://scripts/domain/combat_health.gd")
const CombatTargeting = preload("res://scripts/domain/combat_targeting.gd")
const EnemyCombatRuntime = preload("res://scripts/domain/enemy_combat_runtime.gd")
const CombatTargetSelection = preload("res://scripts/domain/combat_target_selection.gd")
const ActionRuntime = preload("res://scripts/domain/action_runtime.gd")
const EvadeRuntime = preload("res://scripts/domain/evade_runtime.gd")
const InventoryState = preload("res://scripts/domain/inventory_state.gd")
const EquipmentState = preload("res://scripts/domain/equipment_state.gd")
const ItemCatalog = preload("res://scripts/domain/item_catalog.gd")
const ItemInstanceIdGenerator = preload("res://scripts/domain/item_instance_id_generator.gd")
const PickupRuntime = preload("res://scripts/domain/pickup_runtime.gd")
const WorldItemDrop = preload("res://scripts/domain/world_item_drop.gd")
const LootRuntime = preload("res://scripts/domain/loot_runtime.gd")
const PassiveCatalog = preload("res://scripts/domain/passive_catalog.gd")
const ProgressionRuntime = preload("res://scripts/domain/progression_runtime.gd")
const CharacterProgression = preload("res://scripts/domain/character_progression.gd")
const CharacterStatsRuntime = preload("res://scripts/domain/character_stats_runtime.gd")
const CampaignCatalog = preload("res://scripts/domain/campaign_catalog.gd")
const CampaignRuntime = preload("res://scripts/domain/campaign_runtime.gd")
const GameSaveProjection = preload("res://scripts/domain/game_save_projection.gd")
const BossRuntime = preload("res://scripts/domain/boss_runtime.gd")
const CraftingRuntime = preload("res://scripts/domain/crafting_runtime.gd")
const ReplayRuntime = preload("res://scripts/domain/replay_runtime.gd")
const BENCHMARK_ZONE: ZoneDefinitionResource = preload("res://resources/zones/benchmark_meadow_zone.tres")
const CAMERA_EDGE_MARGIN: float = 8.0
const QUICK_SAVE_PATH: String = "user://saves/project_arpg_slot1.json"

const TREE_POSITIONS: Array[Vector3] = [
	Vector3(-10, 0, -7), Vector3(-7, 0, -11), Vector3(-2, 0, -12),
	Vector3(5, 0, -11), Vector3(10, 0, -7), Vector3(11, 0, 1),
	Vector3(-11, 0, 4), Vector3(-9, 0, 10)
]
var _rng: RandomNumberGenerator = RandomNumberGenerator.new()
var _m: Dictionary = {}
var _player: CharacterBody3D
var _enemy: Node3D
var _camera: Camera3D
var _telegraph: MeshInstance3D
var _hud: Label
var _status: Label
var _player_health: CombatHealth
var _enemy_health: CombatHealth
var _enemy_definition: EnemyDefinitionResource
var _enemy_runtime: EnemyCombatRuntime
var _enemy_movement: PlanarMovementState
var _target_selection: CombatTargetSelection
var _skill_catalog: Dictionary = {}
var _action_runtime: ActionRuntime
var _active_evade: EvadeRuntime
var _item_catalog: ItemCatalog
var _inventory: InventoryState
var _equipment: EquipmentState
var _item_id_generator: ItemInstanceIdGenerator
var _pickup_runtime: PickupRuntime
var _loot_tables: Array[Resource] = []
var _content_registry: ContentRegistry
var _recipe: CraftingRecipeDefinitionResource
var _crafting_sequence_u64: String = "0000000000000001"
var _replay_runtime: ReplayRuntime
var _crafting_panel: PanelContainer
var _crafting_info_label: Label
var _crafting_status_label: Label
var _crafting_buttons: Array[Button] = []
var _boss_definition: BossDefinitionResource
var _boss_runtime: BossRuntime
var _boss_node: Node3D
var _boss_telegraph: MeshInstance3D
var _boss_selection_ring: MeshInstance3D
var _boss_hud_label: Label
var _boss_attack_elapsed: float = 0.0
var _boss_phase_timer: float = 0.0
var _boss_attack_resolved: bool = false
var _is_echo_run: bool = false
var _pickup_visuals: Dictionary = {}
var _inventory_panel: PanelContainer
var _inventory_grid: GridContainer
var _inventory_equipment_label: Label
var _inventory_status: Label
var _inventory_slot_buttons: Array[Button] = []
var _selected_inventory_slot: int = -1
var _inventory_visible: bool = false
var _passive_catalog: PassiveCatalog
var _progression_runtime: ProgressionRuntime
var _character_stats: Dictionary = {}
var _character_panel: PanelContainer
var _character_info_label: Label
var _passive_panel: PanelContainer
var _passive_info_label: Label
var _passive_buttons: Dictionary = {}
var _campaign_catalog: CampaignCatalog
var _campaign_runtime: CampaignRuntime
var _current_zone_definition: ZoneDefinitionResource
var _campaign_label: Label
var _campaign_markers: Array[Node3D] = []
var _current_encounter_id: String = ""
var _current_encounter_definition: EncounterDefinitionResource
var _current_encounter_spawn_ids: PackedStringArray = []
var _current_encounter_spawn_index: int = -1
var _current_enemy_spawn_id: String = ""
var _enemy_death_time: float = 0.0
var _enemy_death_started: bool = false
var _selection_ring: MeshInstance3D
var _samples: Array[float] = []
var _nav_grid: NavGrid2D
var _movement: PlanarMovementState
var _move_marker: MeshInstance3D
var _move_button_held: bool = false
var _runtime_obstacles: Array[Dictionary] = []
var _last_navigation_result: String = "Ready"
var _camera_focus_min: Vector2 = Vector2(-8, -8)
var _camera_focus_max: Vector2 = Vector2(8, 8)

func _ready() -> void:
	_rng.seed = 731942
	_setup_input()
	_setup_materials()
	_setup_lighting()
	_setup_meadow_environment()
	_setup_player()
	_setup_navigation()
	_target_selection = CombatTargetSelection.new()
	_setup_inventory_runtime()
	_setup_progression_runtime()
	_setup_campaign_runtime()
	var skill_result: Dictionary = SkillCatalog.build_baseline()
	if not bool(skill_result.get("ok", false)):
		push_error("M5 baseline skill catalog failed: %s" % str(skill_result.get("issues", [])))
	else:
		_skill_catalog = skill_result["skills"]
	_action_runtime = ActionRuntime.new()
	_setup_enemy()
	_setup_boss()
	_setup_camera()
	_setup_hud()
	_sync_campaign_markers()
	_refresh_campaign_hud()
	print("M1–M9 warm-fantasy migration benchmark ready")

func _setup_meadow_environment() -> void:
	_runtime_obstacles.clear()
	var before: Array[Node] = get_children()
	_setup_terrain()
	_setup_stream()
	_setup_grass_and_flowers()
	_setup_trees()
	_setup_ruins_and_stones()
	for child: Node in get_children():
		if not before.has(child): child.add_to_group("zone_visual")

func _setup_input() -> void:
	_bind_key("primary_attack", KEY_1)
	_bind_key("heavy_strike", KEY_Q)
	_bind_key("area_burst", KEY_W)
	_bind_key("evade", KEY_SPACE)
	_bind_key("pickup", KEY_F)
	_bind_key("inventory_toggle", KEY_I)
	_bind_key("character_toggle", KEY_H)
	_bind_key("crafting_toggle", KEY_C)
	_bind_key("passive_toggle", KEY_P)
	_bind_key("world_interact", KEY_E)
	_bind_key("respawn", KEY_R)
	_bind_key("quick_save", KEY_F5)
	_bind_key("quick_load", KEY_F9)

func _bind_key(action: String, keycode: Key) -> void:
	if not InputMap.has_action(action):
		InputMap.add_action(action)
	var event: InputEventKey = InputEventKey.new()
	event.physical_keycode = keycode
	InputMap.action_add_event(action, event)

func _setup_materials() -> void:
	_m["earth"] = _material("#6d874f")
	_m["grass"] = _material("#a7bd76")
	(_m["grass"] as StandardMaterial3D).vertex_color_use_as_albedo = true
	_m["ground_detail"] = _material("#8fa66a")
	(_m["ground_detail"] as StandardMaterial3D).vertex_color_use_as_albedo = true
	_m["moss"] = _material("#66865a")
	_m["stone_trim"] = _material("#e0d0a8")
	_m["leaf"] = _material("#547b4c")
	_m["leaf2"] = _material("#7fa45b")
	_m["leaf3"] = _material("#b0b96c")
	_m["bark"] = _material("#76513a")
	_m["bark2"] = _material("#9a714b")
	_m["stone"] = _material("#b9ae8e")
	_m["stone2"] = _material("#d2c59e")
	_m["stone_dark"] = _material("#817d69")
	_m["water"] = _material("#4e9eaa", 0.35, true)
	_m["foam"] = _material("#b5e2d6", 0.2, true)
	_m["gold"] = _material("#edc45c")
	_m["blue"] = _material("#91ace0")
	_m["pink"] = _material("#d994a0")
	_m["player"] = _material("#39778b")
	_m["cloth"] = _material("#d7b77b")
	_m["metal"] = _material("#c5cbbd", 0.3, false, true)
	_m["enemy"] = _material("#965c4a")
	_m["enemy_light"] = _material("#c47b5b")
	_m["danger"] = _material("#e96e4e", 0.25, true, false, true)
	_m["magic"] = _material("#a48be9", 0.2, true, false, true)
	_m["glow"] = _material("#f8dc91", 0.2, true, false, true)

func _material(hex: String, rough: float = 0.9, transparent: bool = false, metallic: bool = false, glow: bool = false) -> StandardMaterial3D:
	var mat: StandardMaterial3D = StandardMaterial3D.new()
	mat.albedo_color = Color(hex)
	mat.roughness = rough
	mat.metallic = 0.25 if metallic else 0.0
	if transparent:
		mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	if glow:
		mat.emission_enabled = true
		mat.emission = Color(hex)
		mat.emission_energy_multiplier = 0.7
	return mat

func _setup_lighting() -> void:
	var world: WorldEnvironment = WorldEnvironment.new()
	var env: Environment = Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color("#b9c9b0")
	var sky: Sky = Sky.new()
	var sky_mat: ProceduralSkyMaterial = ProceduralSkyMaterial.new()
	sky_mat.sky_top_color = Color("#6b98ac")
	sky_mat.sky_horizon_color = Color("#d9cba8")
	sky_mat.ground_bottom_color = Color("#657454")
	sky_mat.ground_horizon_color = Color("#c4b88f")
	sky.sky_material = sky_mat
	env.sky = sky
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color("#c6d1b3")
	env.ambient_light_energy = 0.52
	env.tonemap_mode = Environment.TONE_MAPPER_FILMIC
	env.adjustment_enabled = true
	env.adjustment_saturation = 1.08
	world.environment = env
	add_child(world)
	var sun: DirectionalLight3D = DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-48, -32, 0)
	sun.light_color = Color("#ffe0aa")
	sun.light_energy = 1.05
	sun.shadow_enabled = false
	sun.directional_shadow_max_distance = 42.0
	add_child(sun)

func _setup_terrain() -> void:
	var base_mesh: PlaneMesh = PlaneMesh.new()
	base_mesh.size = Vector2(100.0, 100.0)
	var base_ground: MeshInstance3D = _instance(base_mesh, _m["earth"])
	base_ground.name = "MeadowBase"
	base_ground.position.y = -0.08
	add_child(base_ground)
	var st: SurfaceTool = SurfaceTool.new()
	st.begin(Mesh.PRIMITIVE_TRIANGLES)
	var divisions: int = 64
	var extent: float = 50.0
	for z: int in range(divisions):
		for x: int in range(divisions):
			var x0: float = -extent + 2.0 * extent * float(x) / divisions
			var x1: float = -extent + 2.0 * extent * float(x + 1) / divisions
			var z0: float = -extent + 2.0 * extent * float(z) / divisions
			var z1: float = -extent + 2.0 * extent * float(z + 1) / divisions
			var a: Vector3 = _ground_point(x0, z0)
			var b: Vector3 = _ground_point(x1, z0)
			var c: Vector3 = _ground_point(x1, z1)
			var d: Vector3 = _ground_point(x0, z1)
			st.add_vertex(a); st.add_vertex(c); st.add_vertex(b)
			st.add_vertex(a); st.add_vertex(d); st.add_vertex(c)
	st.generate_normals()
	var ground: MeshInstance3D = MeshInstance3D.new()
	ground.name = "RollingMeadow"
	ground.mesh = st.commit()
	ground.material_override = _m["earth"]
	add_child(ground)

	var patch_mesh: SphereMesh = _sphere(1.0, 7, 3)
	var patches: MultiMesh = MultiMesh.new()
	patches.transform_format = MultiMesh.TRANSFORM_3D
	patches.use_colors = true
	patches.mesh = patch_mesh
	patches.instance_count = 90
	var patch_colors: Array[Color] = [Color("#91a968"), Color("#78965c"), Color("#b0b879"), Color("#9ba96b")]
	for i: int in range(patches.instance_count):
		var p: Vector3 = _random_position()
		var scale_x: float = _rng.randf_range(0.55, 1.65)
		var scale_z: float = _rng.randf_range(0.45, 1.25)
		var patch_basis: Basis = Basis(Vector3.UP, _rng.randf_range(0, TAU)).scaled(Vector3(scale_x, 0.012, scale_z))
		patches.set_instance_transform(i, Transform3D(patch_basis, _ground_point(p.x, p.z) + Vector3(0, 0.025, 0)))
		patches.set_instance_color(i, patch_colors[_rng.randi_range(0, patch_colors.size() - 1)])
	var patch_instance: MultiMeshInstance3D = MultiMeshInstance3D.new()
	patch_instance.name = "MeadowDetailPatches"
	patch_instance.multimesh = patches
	patch_instance.material_override = _m["ground_detail"]
	add_child(patch_instance)

func _ground_point(x: float, z: float) -> Vector3:
	return Vector3(x, 0.12 * sin(x * 0.38) * cos(z * 0.31) + 0.07 * sin(z * 0.72 + x * 0.2), z)

func _setup_stream() -> void:
	var points: Array[Vector3] = [
		Vector3(-18, 0.01, 4.5), Vector3(-12, 0.01, 3.8), Vector3(-6, 0.01, 4.8),
		Vector3(0, 0.01, 4.0), Vector3(6, 0.01, 5.1), Vector3(12, 0.01, 4.1), Vector3(18, 0.01, 5.0)
	]
	var st: SurfaceTool = SurfaceTool.new()
	st.begin(Mesh.PRIMITIVE_TRIANGLES)
	for i: int in range(points.size() - 1):
		var a: Vector3 = points[i]
		var b: Vector3 = points[i + 1]
		var side: Vector3 = Vector3(-(b - a).z, 0, (b - a).x).normalized() * 0.58
		st.add_vertex(a - side); st.add_vertex(b - side); st.add_vertex(b + side)
		st.add_vertex(a - side); st.add_vertex(b + side); st.add_vertex(a + side)
	st.generate_normals()
	var stream: MeshInstance3D = MeshInstance3D.new()
	stream.name = "MeanderingStream"
	stream.mesh = st.commit()
	stream.material_override = _m["water"]
	add_child(stream)
	for i: int in range(18):
		var ripple: MeshInstance3D = _instance(_sphere(0.22, 8, 4), _m["foam"])
		var t: float = float(i) / 17.0
		ripple.position = Vector3(lerpf(-16, 16, t), 0.045, 4.5 + sin(t * TAU * 1.2) * 0.5)
		ripple.scale = Vector3(1.0, 0.035, 0.3)
		add_child(ripple)

func _setup_grass_and_flowers() -> void:
	var st: SurfaceTool = SurfaceTool.new()
	st.begin(Mesh.PRIMITIVE_TRIANGLES)
	var shades: Array[Color] = [Color("#a7bd76"), Color("#c0c77d"), Color("#829e60")]
	for i: int in range(3):
		var x: float = float(i - 1) * 0.09
		st.set_color(shades[i])
		st.add_vertex(Vector3(x, 0, 0))
		st.add_vertex(Vector3(x + float(i - 1) * 0.08, 0.34, 0.02))
		st.add_vertex(Vector3(x + 0.1, 0, 0))
	st.generate_normals()
	var blade: ArrayMesh = st.commit()
	var mm: MultiMesh = MultiMesh.new()
	mm.transform_format = MultiMesh.TRANSFORM_3D
	mm.mesh = blade
	mm.instance_count = 1500
	for i: int in range(1500):
		var p: Vector3 = _random_position()
		var basis: Basis = Basis(Vector3.UP, _rng.randf_range(0, TAU)).scaled(Vector3.ONE * _rng.randf_range(0.7, 1.35))
		mm.set_instance_transform(i, Transform3D(basis, p))
	var grass: MultiMeshInstance3D = MultiMeshInstance3D.new()
	grass.name = "GrassTufts"
	grass.multimesh = mm
	grass.material_override = _m["grass"]
	add_child(grass)
	var flower_mats: Array[Material] = [_m["gold"], _m["blue"], _m["pink"]]
	for i: int in range(95):
		var p: Vector3 = _random_position()
		var stem: MeshInstance3D = _instance(_cylinder(0.018, 0.34, 5), _m["leaf"])
		stem.position = p + Vector3(0, 0.17, 0)
		add_child(stem)
		var bloom: MeshInstance3D = _instance(_sphere(0.095, 7, 4), flower_mats[i % 3])
		bloom.position = p + Vector3(0, 0.37, 0)
		bloom.scale.y = 0.58
		add_child(bloom)

func _setup_trees() -> void:
	for i: int in range(TREE_POSITIONS.size()):
		var tree: Node3D = Node3D.new()
		tree.name = "Oak_%02d" % i
		tree.position = TREE_POSITIONS[i]
		add_child(tree)
		var h: float = _rng.randf_range(2.4, 3.5)
		var root_flare: MeshInstance3D = _instance(_cylinder(0.34, 0.48, 7), _m["bark2"])
		root_flare.position.y = 0.24
		tree.add_child(root_flare)
		var trunk: MeshInstance3D = _instance(_cylinder(0.2, h, 7), _m["bark"])
		trunk.position.y = h * 0.5
		tree.add_child(trunk)
		for branch_i: int in range(3):
			var branch: MeshInstance3D = _instance(_cylinder(0.07, 0.95, 6), _m["bark2"])
			branch.position = Vector3(_rng.randf_range(-0.4, 0.4), h * 0.65, 0)
			branch.rotation_degrees.z = _rng.randf_range(-48, 48)
			tree.add_child(branch)
		for crown_i: int in range(7):
			var foliage: MeshInstance3D = _instance(_sphere(1.0, 8, 4), [_m["leaf"], _m["leaf2"], _m["leaf3"]][crown_i % 3])
			foliage.position = Vector3(_rng.randf_range(-0.88, 0.88), h + _rng.randf_range(-0.35, 0.95), _rng.randf_range(-0.78, 0.78))
			foliage.scale = Vector3(_rng.randf_range(0.68, 1.12), _rng.randf_range(0.58, 0.9), _rng.randf_range(0.68, 1.08))
			tree.add_child(foliage)
		for highlight_i: int in range(3):
			var leaf_highlight: MeshInstance3D = _instance(_sphere(0.34, 7, 3), _m["leaf3"])
			leaf_highlight.position = Vector3(_rng.randf_range(-0.85, 0.85), h + _rng.randf_range(0.25, 1.05), _rng.randf_range(-0.75, 0.75))
			leaf_highlight.scale = Vector3(1.0, 0.72, 0.9)
			tree.add_child(leaf_highlight)

func _setup_ruins_and_stones() -> void:
	var ruin: Node3D = Node3D.new()
	ruin.name = "AncientWaygate"
	ruin.position = Vector3(1, 0, -7)
	add_child(ruin)
	for side: float in [-1.35, 1.35]:
		var footing: MeshInstance3D = _instance(_box(Vector3(0.82, 0.28, 0.9)), _m["stone_dark"])
		footing.position = Vector3(side, 0.14, 0)
		ruin.add_child(footing)
		var pillar: MeshInstance3D = _instance(_box(Vector3(0.55, 3.1, 0.62)), _m["stone"])
		pillar.position = Vector3(side, 1.55, 0)
		ruin.add_child(pillar)
		var inset: MeshInstance3D = _instance(_box(Vector3(0.59, 1.95, 0.08)), _m["stone_trim"])
		inset.position = Vector3(side, 1.55, -0.33)
		ruin.add_child(inset)
		var moss_patch: MeshInstance3D = _instance(_sphere(0.28, 7, 3), _m["moss"])
		moss_patch.position = Vector3(side * 0.88, 0.42, -0.34)
		moss_patch.scale = Vector3(1.3, 0.35, 0.5)
		ruin.add_child(moss_patch)
		var capital: MeshInstance3D = _instance(_box(Vector3(0.85, 0.28, 0.88)), _m["stone2"])
		capital.position = Vector3(side, 3.18, 0)
		ruin.add_child(capital)
	var lintel: MeshInstance3D = _instance(_box(Vector3(3.45, 0.5, 0.75)), _m["stone2"])
	lintel.position.y = 3.5
	ruin.add_child(lintel)
	var rune: MeshInstance3D = _instance(_sphere(0.48, 8, 5), _m["glow"])
	rune.position = Vector3(0, 3.48, -0.42)
	rune.scale = Vector3(0.48, 0.62, 0.25)
	ruin.add_child(rune)
	for i: int in range(5):
		var paving: MeshInstance3D = _instance(_box(Vector3(0.85, 0.12, 0.72)), _m["stone"] if i % 2 == 0 else _m["stone_dark"])
		paving.position = Vector3(-1.8 + i * 0.9, 0.08, 1.1)
		ruin.add_child(paving)
	for i: int in range(38):
		var p: Vector3 = _random_position()
		if absf(p.z - 4.5) < 1.8 or p.distance_to(Vector3(1, 0, -7)) < 3.0:
			continue
		var rock: MeshInstance3D = _instance(_sphere(0.5, 6, 3), _m["stone"] if i % 3 != 0 else _m["stone_dark"])
		rock.position = p + Vector3(0, 0.16, 0)
		rock.scale = Vector3(_rng.randf_range(0.25, 0.75), _rng.randf_range(0.18, 0.42), _rng.randf_range(0.28, 0.65))
		rock.rotation_degrees.y = _rng.randf_range(0, 180)
		add_child(rock)
		_runtime_obstacles.append({"kind": "circle", "center": Vector2(p.x, p.z), "radius": maxf(rock.scale.x, rock.scale.z) * 0.5})

func _setup_player() -> void:
	var health_result: Dictionary = CombatHealth.create(100.0)
	if not bool(health_result.get("ok", false)):
		push_error("M4 player health configuration is invalid")
		return
	_player_health = health_result["health"] as CombatHealth
	_player = CharacterBody3D.new()
	_player.name = "Player"
	_player.position = Vector3(-2, 0, 0)
	add_child(_player)
	var collision: CollisionShape3D = CollisionShape3D.new()
	var capsule_shape: CapsuleShape3D = CapsuleShape3D.new()
	capsule_shape.radius = 0.38
	capsule_shape.height = 1.55
	collision.shape = capsule_shape
	collision.position.y = 0.78
	_player.add_child(collision)
	var body: MeshInstance3D = _instance(_capsule(0.38, 1.1), _m["player"])
	body.position.y = 0.92
	_player.add_child(body)
	var tunic: MeshInstance3D = _instance(_sphere(0.4, 9, 5), _m["cloth"])
	tunic.position.y = 0.92
	tunic.scale = Vector3(1, 0.72, 0.8)
	_player.add_child(tunic)
	var head: MeshInstance3D = _instance(_sphere(0.27, 9, 5), _m["stone2"])
	head.position.y = 1.68
	_player.add_child(head)
	var cloak: MeshInstance3D = _instance(_box(Vector3(0.52, 0.72, 0.12)), _m["enemy_light"])
	cloak.position = Vector3(0, 0.98, 0.28)
	_player.add_child(cloak)
	var sword: MeshInstance3D = _instance(_box(Vector3(0.1, 0.78, 0.12)), _m["metal"])
	sword.position = Vector3(0.48, 0.92, -0.18)
	sword.rotation_degrees.z = -18
	_player.add_child(sword)

func _setup_enemy() -> void:
	_clear_enemy()
	if _campaign_runtime == null or _campaign_catalog == null: return
	var encounters: Array[EncounterDefinitionResource] = _campaign_runtime.encounters_for_current_zone()
	if encounters.is_empty():
		_current_encounter_id = ""
		_current_encounter_definition = null
		_current_encounter_spawn_ids.clear()
		return
	_current_encounter_definition = encounters[0]
	_current_encounter_id = _current_encounter_definition.content_id
	_current_encounter_spawn_ids = _campaign_catalog.spawn_ids_for_encounter(_current_encounter_id)
	_current_encounter_spawn_index = -1
	for index: int in range(_current_encounter_spawn_ids.size()):
		if not _progression_runtime.paid_enemy_xp_ids.has(_current_encounter_spawn_ids[index]):
			_current_encounter_spawn_index = index
			break
	if _current_encounter_spawn_index < 0:
		var reconciled: Dictionary = _campaign_runtime.reconcile_paid_enemy_xp(_progression_runtime.paid_enemy_xp_ids)
		_apply_campaign_outcome(reconciled)
		return
	_spawn_current_encounter_enemy()

func _spawn_current_encounter_enemy() -> void:
	_clear_enemy()
	if _current_encounter_definition == null or _current_encounter_spawn_index < 0 or _current_encounter_spawn_index >= _current_encounter_spawn_ids.size(): return
	_enemy_definition = _campaign_catalog.get_enemy(_current_encounter_definition.enemy_id)
	if _enemy_definition == null:
		push_error("M8 encounter enemy definition is missing: %s" % _current_encounter_definition.enemy_id)
		return
	var zone: ZoneDefinitionResource = _campaign_catalog.get_zone(_campaign_runtime.current_zone_id)
	var desired: Vector2 = zone.default_entry + Vector2(3.5 + float(_current_encounter_spawn_index) * 1.8, float(_current_encounter_spawn_index) * 1.2)
	var resolved: Dictionary = _nav_grid.resolve_destination(zone.default_entry, desired)
	if not bool(resolved.get("ok", false)):
		push_error("M8 encounter spawn position is not reachable: %s" % _current_enemy_spawn_id)
		return
	var spawn_position: Vector2 = resolved["point"]
	_current_enemy_spawn_id = _current_encounter_spawn_ids[_current_encounter_spawn_index]
	var health_result: Dictionary = CombatHealth.create(_enemy_definition.max_health)
	if not bool(health_result.get("ok", false)):
		push_error("M8 enemy health configuration is invalid: %s" % _enemy_definition.content_id)
		return
	_enemy_health = health_result["health"] as CombatHealth
	_enemy_runtime = EnemyCombatRuntime.new()
	_enemy_runtime.initialize(spawn_position, _enemy_definition.attack_shape, _enemy_definition.attack_range, _enemy_definition.attack_secondary)
	_enemy_movement = PlanarMovementState.new()
	_enemy_movement.initialize(spawn_position)
	_enemy_movement.movement_speed_multiplier = _enemy_definition.move_speed / PlanarMovementState.BASE_SPEED
	_enemy = Node3D.new()
	_enemy.name = "Enemy_%s" % _current_enemy_spawn_id.get_file()
	_enemy.position = _ground_point(spawn_position.x, spawn_position.y)
	add_child(_enemy)
	var body_material: Material = _m["enemy"]
	var shoulder_material: Material = _m["enemy_light"]
	var head_material: Material = _m["stone_dark"]
	if _enemy_definition.content_id == "enemy.ancient_warden":
		body_material = _m["stone_dark"]
		shoulder_material = _m["stone"]
		head_material = _m["gold"]
	elif _enemy_definition.content_id == "enemy.crystal_sentinel":
		body_material = _m["blue"]
		shoulder_material = _m["glow"]
		head_material = _m["stone2"]
	var body: MeshInstance3D = _instance(_capsule(0.55, 1.45), body_material)
	body.position.y = 1.05
	_enemy.add_child(body)
	var shoulders: MeshInstance3D = _instance(_sphere(0.66, 9, 5), shoulder_material)
	shoulders.position.y = 1.55
	shoulders.scale = Vector3(1, 0.55, 0.78)
	_enemy.add_child(shoulders)
	var head: MeshInstance3D = _instance(_sphere(0.34, 8, 5), head_material)
	head.position.y = 2
	_enemy.add_child(head)
	for side: float in [-0.22, 0.22]:
		var eye: MeshInstance3D = _instance(_sphere(0.07, 7, 4), _m["danger"] if _enemy_definition.content_id != "enemy.crystal_sentinel" else _m["glow"])
		eye.position = Vector3(side, 2.04, -0.29)
		_enemy.add_child(eye)
	_telegraph = _instance(_torus(maxf(_enemy_definition.attack_range * 0.58, 1.0), maxf(_enemy_definition.attack_range * 0.55, 0.9)), _m["danger"])
	_telegraph.position.y = 0.06
	_telegraph.visible = false
	_enemy.add_child(_telegraph)
	_selection_ring = _instance(_torus(0.78, 0.70), _m["gold"])
	_selection_ring.position.y = 0.025
	_selection_ring.visible = false
	_enemy.add_child(_selection_ring)
	_enemy_death_started = false
	_enemy_death_time = 0.0

func _clear_enemy() -> void:
	if is_instance_valid(_enemy): _enemy.queue_free()
	_enemy = null
	_enemy_health = null
	_enemy_runtime = null
	_enemy_movement = null
	_enemy_definition = null
	_telegraph = null
	_selection_ring = null
	_enemy_death_started = false
	_enemy_death_time = 0.0
	_current_enemy_spawn_id = ""
	if _target_selection != null: _target_selection.clear()

func _setup_camera() -> void:
	_camera = Camera3D.new()
	_camera.name = "IsometricCamera"
	_camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	_camera.size = 17.5
	_camera.position = Vector3(10, 26, 10)
	_camera.current = true
	add_child(_camera)
	_update_camera(0.0)

func _update_camera(delta: float) -> void:
	if _camera == null or _player == null:
		return
	var focus: Vector3 = _player.global_position + Vector3(0, 0.5, 0)
	var desired: Vector3 = focus + Vector3(10, 26, 10)
	var bounded_focus: Vector3 = focus
	bounded_focus.x = clampf(bounded_focus.x, _camera_focus_min.x, _camera_focus_max.x)
	bounded_focus.z = clampf(bounded_focus.z, _camera_focus_min.y, _camera_focus_max.y)
	desired = bounded_focus + Vector3(10, 26, 10)
	var safe_delta: float = clampf(delta, 0.0, 0.05) if is_finite(delta) else 0.0
	var alpha: float = 1.0 - exp(-10.0 * safe_delta)
	_camera.global_position = _camera.global_position.lerp(desired, alpha)
	_camera.look_at(bounded_focus, Vector3.UP)

func _setup_hud() -> void:
	var layer: CanvasLayer = CanvasLayer.new()
	layer.name = "BenchmarkHUD"
	add_child(layer)
	_hud = Label.new()
	_hud.position = Vector2(22, 18)
	_hud.add_theme_font_size_override("font_size", 17)
	_hud.add_theme_color_override("font_color", Color("#fff1ce"))
	_hud.add_theme_color_override("font_shadow_color", Color("#293c32"))
	_hud.add_theme_constant_override("shadow_offset_x", 2)
	_hud.add_theme_constant_override("shadow_offset_y", 2)
	layer.add_child(_hud)
	_status = Label.new()
	_status.position = Vector2(22, 92)
	_status.add_theme_font_size_override("font_size", 15)
	_status.add_theme_color_override("font_color", Color("#f6d98c"))
	layer.add_child(_status)
	_campaign_label = Label.new()
	_campaign_label.position = Vector2(22, 128)
	_campaign_label.add_theme_font_size_override("font_size", 15)
	_campaign_label.add_theme_color_override("font_color", Color("#e8d7aa"))
	layer.add_child(_campaign_label)
	_setup_inventory_panel(layer)
	_setup_progression_panels(layer)
	_setup_crafting_panel(layer)
	_boss_hud_label = Label.new()
	_boss_hud_label.position = Vector2(420, 18)
	_boss_hud_label.size = Vector2(520, 52)
	_boss_hud_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_boss_hud_label.add_theme_font_size_override("font_size", 17)
	_boss_hud_label.add_theme_color_override("font_color", Color("#f5d89b"))
	_boss_hud_label.visible = false
	layer.add_child(_boss_hud_label)

func _process(delta: float) -> void:
	_update_enemy(delta)
	_update_boss(delta)
	_update_camera(delta)
	_samples.append(delta)
	if _samples.size() > 120:
		_samples.pop_front()
	var average: float = 0
	for sample: float in _samples:
		average += sample
	average /= maxf(1.0, float(_samples.size()))
	_hud.text = "PROJECT ARPG  |  GODOT MIGRATION\nLMB Move / Select / Pickup    RMB/1 Basic    Q Heavy    W Burst    SPACE Evade    F Pickup    I Inventory    H Character    P Passives    C Craft (at Anvil)    E Interact    R Respawn"
	var player_hp: float = _player_health.current if _player_health != null else 0.0
	var player_max: float = _player_health.maximum if _player_health != null else 100.0
	var enemy_hp: float = _enemy_health.current if _enemy_health != null else 0.0
	var enemy_max: float = _enemy_health.maximum if _enemy_health != null else 0.0
	var enemy_name: String = _enemy_definition.display_name if _enemy_definition != null else "No active encounter"
	if _boss_runtime != null and _boss_definition != null:
		enemy_name = _boss_definition.display_name
		enemy_hp = _boss_runtime.current_health
		enemy_max = _boss_runtime.definition.max_health
	_status.text = "Player  %d / %d     %s  %d / %d     %.0f FPS\nTarget: %s   Navigation: %s" % [roundi(player_hp), roundi(player_max), enemy_name, roundi(enemy_hp), roundi(enemy_max), 1.0 / maxf(average, 0.0001), _target_selection.selected_target_id if _target_selection != null and _target_selection.has_selection() else "None", _last_navigation_result]
	if _enemy_health != null and _enemy_health.is_dead() and not _enemy_death_started and _current_encounter_spawn_index >= _current_encounter_spawn_ids.size() - 1:
		_status.text += "\nEncounter cleared."
	if _player_health != null and _player_health.is_dead():
		_status.text += "\nYou have fallen. Press R to return to checkpoint."
	_refresh_campaign_hud()


func _has_modal_ui() -> bool:
	return (_inventory_panel != null and _inventory_panel.visible) or (_character_panel != null and _character_panel.visible) or (_passive_panel != null and _passive_panel.visible) or (_crafting_panel != null and _crafting_panel.visible)

func _setup_navigation() -> void:
	_nav_grid = NavGrid2D.new()
	var navigation: ZoneNavigationDefinitionResource = BENCHMARK_ZONE.navigation
	if navigation == null or not navigation.validate().is_empty():
		push_error("M3 benchmark zone navigation definition is missing or invalid")
		_last_navigation_result = "Invalid zone navigation"
		return
	var obstacles: Array[Dictionary] = navigation.obstacles.duplicate(true)
	obstacles.append_array(_runtime_obstacles)
	var built: Dictionary = _nav_grid.build(navigation.bounds_min, navigation.bounds_max, navigation.cell_size, navigation.agent_radius, navigation.max_click_clamp_radius, obstacles)
	if not bool(built.get("ok", false)):
		push_error("M3 navigation grid failed: %s" % built.get("error", "unknown"))
		_last_navigation_result = "Grid error"
		return
	var margin: Vector2 = Vector2(
		minf(CAMERA_EDGE_MARGIN, (navigation.bounds_max.x - navigation.bounds_min.x) * 0.5),
		minf(CAMERA_EDGE_MARGIN, (navigation.bounds_max.y - navigation.bounds_min.y) * 0.5)
	)
	_camera_focus_min = navigation.bounds_min + margin
	_camera_focus_max = navigation.bounds_max - margin
	_movement = PlanarMovementState.new()
	_movement.initialize(Vector2(_player.position.x, _player.position.z))
	if not _nav_grid.is_world_point_clear(_movement.position):
		push_error("M3 player spawn is outside walkable zone navigation")
		_movement = null
		return
	_move_marker = _instance(_torus(0.48, 0.40), _m["gold"])
	_move_marker.name = "ClickMarker"
	_move_marker.position.y = 0.035
	_move_marker.visible = false
	add_child(_move_marker)
	_sync_navigation_visuals()
	_last_navigation_result = "%s · Grid %d x %d" % [BENCHMARK_ZONE.display_name, built["width"], built["height"]]

func _notification(what: int) -> void:
	if what == NOTIFICATION_WM_WINDOW_FOCUS_OUT:
		_move_button_held = false

func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventMouseButton:
		var mouse_event: InputEventMouseButton = event as InputEventMouseButton
		if mouse_event.button_index == MOUSE_BUTTON_LEFT:
			if mouse_event.pressed:
				_move_button_held = not _request_world_click()
			else:
				_move_button_held = false
		elif mouse_event.button_index == MOUSE_BUTTON_RIGHT and mouse_event.pressed:
			_begin_skill("skill.basic_strike")

func _request_world_click() -> bool:
	var point: Variant = _mouse_ground_point()
	if not point is Vector2:
		return true
	var world_point: Vector2 = point as Vector2
	if _pickup_runtime != null:
		var pickup_request: Dictionary = _pickup_runtime.request_click(world_point, Vector2(_player.global_position.x, _player.global_position.z), true, _campaign_runtime.current_zone_id if _campaign_runtime != null else "")
		if bool(pickup_request.get("ok", false)):
			if pickup_request.get("status", "") == "approaching":
				_movement.retarget(_nav_grid, pickup_request["destination"], false)
			return true
	if _boss_runtime != null and _boss_node != null and _boss_runtime.phase != BossRuntime.Phase.DEFEATED and world_point.distance_to(Vector2(_boss_node.global_position.x, _boss_node.global_position.z)) <= 1.8:
		_select_boss()
		return true
	if _enemy_health != null and _enemy_health.is_alive() and world_point.distance_to(Vector2(_enemy.global_position.x, _enemy.global_position.z)) <= 1.2:
		_select_enemy()
		return true
	if _target_selection != null:
		_target_selection.clear()
		if _selection_ring != null: _selection_ring.visible = false
	_request_move_to(world_point, false)
	return false

func _select_enemy() -> bool:
	if _enemy_health == null or _target_selection == null or _current_enemy_spawn_id.is_empty():
		return false
	var selected: bool = _target_selection.select(_enemy_definition.content_id, _enemy_health.is_alive(), _enemy.visible)
	if _selection_ring != null: _selection_ring.visible = selected
	if selected and _boss_selection_ring != null: _boss_selection_ring.visible = false
	return selected

func _select_boss() -> bool:
	if _boss_runtime == null or _boss_node == null or _boss_definition == null or _target_selection == null or _boss_runtime.phase == BossRuntime.Phase.DEFEATED:
		return false
	var selected: bool = _target_selection.select(_boss_definition.content_id, true, _boss_node.visible)
	if _boss_selection_ring != null: _boss_selection_ring.visible = selected
	if selected and _selection_ring != null: _selection_ring.visible = false
	return selected

func _request_mouse_move(held: bool) -> void:
	if _movement == null or _nav_grid == null:
		return
	var point: Variant = _mouse_ground_point()
	if point == null:
		return
	_request_move_to(point as Vector2, held)

func _request_move_to(point: Vector2, held: bool = false) -> void:
	if _movement == null or _nav_grid == null:
		return
	if _action_runtime != null and _action_runtime.is_busy():
		var active_spec: SkillDefinitionResource = _current_skill()
		if not _action_runtime.try_interrupt(active_spec, ActionRuntime.InterruptReason.PLAYER_MOVE):
			return
		_active_evade = null
	var outcome: String = _movement.retarget(_nav_grid, point, held)
	_last_navigation_result = outcome.capitalize()
	_sync_navigation_visuals()

func _mouse_ground_point() -> Variant:
	if _camera == null:
		return null
	var mouse_position: Vector2 = get_viewport().get_mouse_position()
	var ray_origin: Vector3 = _camera.project_ray_origin(mouse_position)
	var ray_direction: Vector3 = _camera.project_ray_normal(mouse_position)
	if not ray_origin.is_finite() or not ray_direction.is_finite() or absf(ray_direction.y) < 0.00001:
		return null
	var distance: float = -ray_origin.y / ray_direction.y
	if not is_finite(distance) or distance < 0.0:
		return null
	var hit: Vector3 = ray_origin + ray_direction * distance
	if not hit.is_finite():
		return null
	return Vector2(hit.x, hit.z)

func _sync_navigation_visuals() -> void:
	if _movement == null or _player == null:
		return
	_player.global_position = _ground_point(_movement.position.x, _movement.position.y)
	_player.rotation.y = _movement.facing_yaw
	if _move_marker != null:
		_move_marker.visible = _movement.phase == PlanarMovementState.Phase.MOVING and _movement.has_destination
		if _move_marker.visible:
			_move_marker.global_position = _ground_point(_movement.final_destination.x, _movement.final_destination.y) + Vector3(0, 0.04, 0)

func _physics_process(delta: float) -> void:
	if _player == null or _movement == null or _nav_grid == null or _action_runtime == null:
		return
	if _move_button_held:
		_request_mouse_move(true)
	if Input.is_action_just_pressed("primary_attack"):
		_begin_skill("skill.basic_strike")
	if Input.is_action_just_pressed("heavy_strike"):
		_begin_skill("skill.heavy_strike")
	if Input.is_action_just_pressed("area_burst"):
		_begin_skill("skill.area_burst")
	if Input.is_action_just_pressed("evade"):
		_begin_skill("skill.evade")
	if Input.is_action_just_pressed("pickup"):
		_request_nearest_pickup()
	if Input.is_action_just_pressed("inventory_toggle"):
		_toggle_inventory_panel()
	if Input.is_action_just_pressed("character_toggle"):
		_toggle_character_panel()
	if Input.is_action_just_pressed("crafting_toggle"):
		_toggle_crafting_panel()
	if Input.is_action_just_pressed("passive_toggle"):
		_toggle_passive_panel()
	if Input.is_action_just_pressed("world_interact") and _player_health != null and _player_health.is_alive():
		_interact_with_world()
	if Input.is_action_just_pressed("quick_save"):
		_save_game()
	if Input.is_action_just_pressed("quick_load"):
		_load_game()
	if Input.is_action_just_pressed("respawn") and _player_health != null and _player_health.is_dead():
		_respawn_player()
	if _has_modal_ui():
		_movement.stop()
		return
	if _player_health != null and _player_health.is_dead():
		_action_runtime.reset_all()
		_active_evade = null
		_movement.stop()
		return
	var active_spec: SkillDefinitionResource = _current_skill()
	var outcome: Dictionary = _action_runtime.tick(delta, float(_character_stats.get("action_speed_multiplier", 1.0)), active_spec)
	if bool(outcome.get("resolve_strike_window", false)):
		_resolve_skill_active(active_spec)
	if bool(outcome.get("entered_active", false)) and active_spec != null and active_spec.produces_evade_movement:
		var origin: Vector2 = Vector2(_player.global_position.x, _player.global_position.z)
		var committed_yaw: float = float(_action_runtime.committed_target.get("facing_yaw", _player.rotation.y))
		var plan: Dictionary = EvadeRuntime.compute_plan(_nav_grid, origin, CombatTargeting.yaw_to_direction(committed_yaw), active_spec.evade_distance)
		_active_evade = EvadeRuntime.new()
		if not _active_evade.initialize(plan, active_spec.active_seconds, active_spec.evade_grants_invulnerability):
			_active_evade = null
	if _action_runtime.phase == ActionRuntime.Phase.ACTIVE and _active_evade != null:
		_movement.position = _active_evade.step(_movement.position, delta, _nav_grid)
		_sync_navigation_visuals()
	elif _action_runtime.phase == ActionRuntime.Phase.RECOVERY or _action_runtime.phase == ActionRuntime.Phase.COMPLETED or _action_runtime.phase == ActionRuntime.Phase.IDLE:
		if _active_evade != null and _active_evade.elapsed < _active_evade.active_duration:
			var remaining_evade_time: float = _active_evade.active_duration - _active_evade.elapsed
			_movement.position = _active_evade.step(_movement.position, remaining_evade_time, _nav_grid)
			_sync_navigation_visuals()
		_active_evade = null
		var policy: Dictionary = _action_runtime.movement_policy_for_phase(active_spec)
		var movement_policy: int = int(policy["policy"])
		if movement_policy == SkillDefinitionResource.MovementPolicy.STATIONARY_COMMITTED or movement_policy == SkillDefinitionResource.MovementPolicy.MOVEMENT_PRODUCING:
			_movement.stop()
			_movement.action_speed_multiplier = 1.0
		elif movement_policy == SkillDefinitionResource.MovementPolicy.MOVEMENT_REDUCED:
			_movement.action_speed_multiplier = float(policy["speed_multiplier"])
		else:
			_movement.action_speed_multiplier = 1.0
		var move_outcome: String = _movement.step(delta, _nav_grid)
		if move_outcome == "blocked":
			_last_navigation_result = "Route blocked — awaiting new input"
		_sync_navigation_visuals()
		_check_location_triggers()
	_update_pickup_runtime()

func _begin_skill(skill_id: String, aim_override: Variant = null) -> bool:
	if _action_runtime == null or not _skill_catalog.has(skill_id):
		return false
	var skill: SkillDefinitionResource = _skill_catalog[skill_id] as SkillDefinitionResource
	var active_spec: SkillDefinitionResource = _current_skill()
	var reason: ActionRuntime.InterruptReason = ActionRuntime.InterruptReason.EVADE if skill.produces_evade_movement else ActionRuntime.InterruptReason.SKILL_REPLACE
	var player_position: Vector2 = Vector2(_player.global_position.x, _player.global_position.z)
	var cursor: Variant = aim_override if aim_override is Vector2 else _mouse_ground_point()
	var selected_position: Variant = null
	if _target_selection != null and _boss_definition != null and _target_selection.is_selected(_boss_definition.content_id) and _boss_runtime != null and _boss_runtime.phase != BossRuntime.Phase.DEFEATED and _boss_node != null:
		selected_position = Vector2(_boss_node.global_position.x, _boss_node.global_position.z)
	elif _target_selection != null and _enemy_definition != null and _target_selection.is_selected(_enemy_definition.content_id) and _enemy_health != null and _enemy_health.is_alive():
		selected_position = Vector2(_enemy.global_position.x, _enemy.global_position.z)
	var target_point: Vector2
	var aim_direction: Vector2
	if skill.targeting == SkillDefinitionResource.Targeting.GROUND_TARGETED:
		target_point = CombatTargeting.resolve_ground_target(player_position, cursor, skill.max_cast_range, _player.rotation.y)
		aim_direction = CombatTargeting.normalize_planar(target_point - player_position)
		if aim_direction == Vector2.ZERO:
			aim_direction = CombatTargeting.yaw_to_direction(_player.rotation.y)
	else:
		aim_direction = CombatTargeting.resolve_aim_direction(player_position, cursor, selected_position, _player.rotation.y)
		target_point = player_position + aim_direction * skill.max_cast_range
	var facing_yaw: float = CombatTargeting.direction_to_yaw(aim_direction, _player.rotation.y)
	var committed: Dictionary = {"origin": player_position, "facing_yaw": facing_yaw, "target_point": target_point, "target_id": _target_selection.selected_target_id if _target_selection != null else ""}
	var started: Dictionary = _action_runtime.try_begin_action(skill, active_spec, reason, committed)
	if not bool(started.get("ok", false)):
		_last_navigation_result = "Action unavailable: %s" % str(started.get("error", "unknown"))
		return false
	_player.rotation.y = facing_yaw
	_movement.facing_yaw = facing_yaw
	var policy: Dictionary = _action_runtime.movement_policy_for_phase(skill)
	if int(policy["policy"]) == SkillDefinitionResource.MovementPolicy.STATIONARY_COMMITTED or int(policy["policy"]) == SkillDefinitionResource.MovementPolicy.MOVEMENT_PRODUCING:
		_movement.stop()
	return true

func _current_skill() -> SkillDefinitionResource:
	if _action_runtime == null or _action_runtime.active_skill_id.is_empty():
		return null
	return _skill_catalog.get(_action_runtime.active_skill_id) as SkillDefinitionResource

func _resolve_skill_active(skill: SkillDefinitionResource) -> void:
	if skill == null: return
	var committed: Dictionary = _action_runtime.committed_target
	var origin: Vector2 = committed.get("origin", Vector2(_player.global_position.x, _player.global_position.z))
	var facing_yaw: float = float(committed.get("facing_yaw", _player.rotation.y))
	var strike_origin: Vector2 = committed.get("target_point", origin) if skill.targeting == SkillDefinitionResource.Targeting.GROUND_TARGETED else origin
	var hit: bool = false
	var target_label: String = ""
	if _boss_definition != null and _boss_runtime != null and _boss_node != null and _boss_runtime.phase != BossRuntime.Phase.DEFEATED and _target_selection != null and _target_selection.is_selected(_boss_definition.content_id):
		var boss_position: Vector2 = Vector2(_boss_node.global_position.x, _boss_node.global_position.z)
		hit = CombatTargeting.shape_hits_target(strike_origin, facing_yaw, boss_position, 0.8, skill.shape, skill.shape_range, skill.shape_secondary)
		target_label = _boss_definition.display_name
		if hit: _apply_boss_damage(CharacterStatsRuntime.compute_effective_skill_damage(skill.damage, _character_stats))
	elif _enemy_health != null and _enemy_health.is_alive() and _enemy != null:
		var enemy_position: Vector2 = Vector2(_enemy.global_position.x, _enemy.global_position.z)
		hit = CombatTargeting.shape_hits_target(strike_origin, facing_yaw, enemy_position, 0.35, skill.shape, skill.shape_range, skill.shape_secondary)
		target_label = _enemy_definition.display_name if _enemy_definition != null else "Enemy"
		if hit: _apply_enemy_damage(CharacterStatsRuntime.compute_effective_skill_damage(skill.damage, _character_stats))
	else:
		return
	if not hit: _status.text = "%s missed." % skill.display_name
	var cue_material: Material = _m["magic"] if skill.targeting == SkillDefinitionResource.Targeting.GROUND_TARGETED else _m["gold"]
	var cue: MeshInstance3D = _instance(_torus(maxf(skill.shape_range, 0.25), maxf(skill.shape_range - 0.08, 0.17)), cue_material)
	cue.position = _ground_point(strike_origin.x, strike_origin.y) + Vector3(0, 0.045, 0)
	cue.rotation.y = facing_yaw
	add_child(cue)
	var tween: Tween = create_tween()
	tween.tween_property(cue, "scale", Vector3(1.2, 1.0, 1.2), 0.16)
	tween.tween_callback(cue.queue_free)

func _setup_boss() -> void:
	_clear_boss()
	if _campaign_catalog == null or _campaign_runtime == null: return
	var bosses: Array[BossDefinitionResource] = _campaign_catalog.bosses_for_zone(_campaign_runtime.current_zone_id)
	if bosses.is_empty():
		if _boss_hud_label != null: _boss_hud_label.visible = false
		return
	_boss_definition = bosses[0]
	if _replay_runtime != null and _replay_runtime.active_run != null:
		var replay_boss: Dictionary = ReplayRuntime.build_active_boss(_boss_definition, _replay_runtime.active_run, _boss_definition.replay_health_multiplier, _boss_definition.replay_recovery_multiplier, _content_registry)
		if not bool(replay_boss.get("ok", false)):
			push_error("M9 active Echo boss reconstruction failed: %s" % str(replay_boss))
			return
		_boss_runtime = replay_boss["boss"] as BossRuntime
		_is_echo_run = true
	elif not _campaign_runtime.is_boss_cleared(_boss_definition.content_id):
		_boss_runtime = BossRuntime.new()
		var initialized: Dictionary = _boss_runtime.initialize(_boss_definition)
		if not bool(initialized.get("ok", false)):
			push_error("M9 boss runtime initialization failed: %s" % str(initialized))
			_boss_runtime = null
			return
		_is_echo_run = false
	else:
		_is_echo_run = false
		if _boss_hud_label != null:
			_boss_hud_label.text = "OBSIDIAN WARDEN DEFEATED  ·  ECHO ALTAR ACTIVE"
			_boss_hud_label.visible = true
			return
	_boss_node = Node3D.new()
	_boss_node.name = "Boss_%s" % _boss_definition.content_id.get_file()
	_boss_node.position = _ground_point(_boss_definition.spawn_position.x, _boss_definition.spawn_position.y)
	add_child(_boss_node)
	var body: MeshInstance3D = _instance(_capsule(0.86, 2.35), _m["stone_dark"])
	body.position.y = 1.2
	_boss_node.add_child(body)
	var mantle: MeshInstance3D = _instance(_sphere(1.08, 10, 6), _m["stone"])
	mantle.position = Vector3(0, 1.72, 0)
	mantle.scale = Vector3(1.08, 0.62, 0.92)
	_boss_node.add_child(mantle)
	var core: MeshInstance3D = _instance(_sphere(0.38, 9, 5), _m["danger"])
	core.position = Vector3(0, 1.25, -0.78)
	_boss_node.add_child(core)
	for side: float in [-0.48, 0.48]:
		var horn: MeshInstance3D = _instance(_cylinder(0.06, 1.0, 6), _m["stone2"])
		horn.position = Vector3(side, 2.45, 0.0)
		horn.rotation_degrees.z = -28.0 if side < 0.0 else 28.0
		_boss_node.add_child(horn)
		var eye: MeshInstance3D = _instance(_sphere(0.1, 7, 4), _m["glow"])
		eye.position = Vector3(side * 0.36, 2.0, -0.7)
		_boss_node.add_child(eye)
	_boss_selection_ring = _instance(_torus(1.25, 1.12), _m["gold"])
	_boss_selection_ring.position.y = 0.035
	_boss_selection_ring.visible = false
	_boss_node.add_child(_boss_selection_ring)
	if _boss_hud_label != null: _boss_hud_label.visible = true
	_refresh_boss_hud()

func _clear_boss(clear_definition: bool = true) -> void:
	if is_instance_valid(_boss_telegraph): _boss_telegraph.queue_free()
	if is_instance_valid(_boss_node): _boss_node.queue_free()
	_boss_telegraph = null
	_boss_node = null
	_boss_selection_ring = null
	_boss_runtime = null
	_boss_attack_elapsed = 0.0
	_boss_phase_timer = 0.0
	_boss_attack_resolved = false
	_is_echo_run = false
	if clear_definition: _boss_definition = null
	if _target_selection != null and _boss_definition != null and _target_selection.is_selected(_boss_definition.content_id): _target_selection.clear()
	if _boss_hud_label != null and clear_definition: _boss_hud_label.visible = false

func _update_boss(delta: float) -> void:
	if _boss_runtime == null or _boss_node == null or not _boss_node.visible: return
	if _boss_runtime.phase == BossRuntime.Phase.DEFEATED:
		_finalize_boss_defeat()
		return
	if _boss_runtime.phase == BossRuntime.Phase.DORMANT:
		if _player_health == null or _player_health.is_dead(): return
		var distance_to_player: float = Vector2(_boss_node.global_position.x, _boss_node.global_position.z).distance_to(Vector2(_player.global_position.x, _player.global_position.z))
		if distance_to_player > 9.0: return
		_boss_runtime.engage()
		_status.text = "The Obsidian Warden stirs."
	if _boss_runtime.phase == BossRuntime.Phase.PHASE_TRANSITION:
		if is_instance_valid(_boss_telegraph): _boss_telegraph.visible = false
		_boss_phase_timer += minf(maxf(delta, 0.0), 0.05)
		if _boss_phase_timer >= 1.2:
			var transition: Dictionary = _boss_runtime.complete_phase_transition()
			_boss_phase_timer = 0.0
			if not bool(transition.get("ok", false)):
				push_error("M9 boss phase transition failed: %s" % str(transition))
			elif _boss_runtime.phase == BossRuntime.Phase.PHASE_TRANSITION:
				_status.text = "The Warden's form fractures again."
			elif _boss_runtime.phase == BossRuntime.Phase.DEFEATED:
				_finalize_boss_defeat()
			else:
				_status.text = "The Warden enters phase %d." % int(_boss_runtime.phase)
			_refresh_boss_hud()
		return
	if _player_health == null or _player_health.is_dead(): return
	_boss_runtime.tick_cooldowns(minf(maxf(delta, 0.0), 0.05))
	if _boss_runtime.committed_attack.is_empty():
		var attack_id: String = _boss_runtime.select_next_attack(_content_registry)
		if attack_id.is_empty(): return
		var boss_position: Vector2 = Vector2(_boss_node.global_position.x, _boss_node.global_position.z)
		var player_position: Vector2 = Vector2(_player.global_position.x, _player.global_position.z)
		var facing: float = CombatTargeting.direction_to_yaw(player_position - boss_position, _boss_definition.spawn_facing_yaw)
		var committed: Dictionary = _boss_runtime.commit_attack(_content_registry, attack_id, boss_position, facing)
		if not bool(committed.get("ok", false)): return
		_boss_attack_elapsed = 0.0
		_boss_attack_resolved = false
		_spawn_boss_telegraph(committed["attack"])
		return
	_boss_attack_elapsed += minf(maxf(delta, 0.0), 0.05)
	var attack: Dictionary = _boss_runtime.committed_attack
	var windup: float = float(attack.get("windup_seconds", 0.0))
	if not _boss_attack_resolved and _boss_attack_elapsed >= windup:
		var resolution: Dictionary = _boss_runtime.resolve_committed_attack()
		if bool(resolution.get("ok", false)) and not bool(resolution.get("already_resolved", false)):
			var snapshot: Dictionary = resolution["attack"]
			var shape: Dictionary = snapshot["shape"]
			var player_position: Vector2 = Vector2(_player.global_position.x, _player.global_position.z)
			var hit: bool = CombatTargeting.shape_hits_target(snapshot["origin"], float(snapshot["facing_yaw"]), player_position, 0.38, int(shape["shape"]), float(shape["range"]), float(shape["half_angle_radians"] if int(shape["shape"]) == 1 else shape["half_width"] if int(shape["shape"]) == 2 else shape["radius"]))
			if hit: _player_health.apply_damage(float(snapshot["damage"]))
			if is_instance_valid(_boss_telegraph): _boss_telegraph.visible = false
		_boss_attack_resolved = true
	var total_duration: float = windup + float(attack.get("active_seconds", 0.0)) + float(attack.get("recovery_seconds", 0.0))
	if _boss_attack_elapsed >= total_duration:
		_boss_runtime.finish_attack()
		if is_instance_valid(_boss_telegraph): _boss_telegraph.queue_free()
		_boss_telegraph = null
		_boss_attack_elapsed = 0.0
		_boss_attack_resolved = false
	_refresh_boss_hud()

func _spawn_boss_telegraph(snapshot: Dictionary) -> void:
	if is_instance_valid(_boss_telegraph): _boss_telegraph.queue_free()
	var shape: Dictionary = snapshot.get("shape", {})
	var shape_kind: int = int(shape.get("shape", 0))
	var range_value: float = float(shape.get("range", 1.0))
	var secondary: float = float(shape.get("half_angle_radians", 0.8) if shape_kind == 1 else shape.get("half_width", 0.5) if shape_kind == 2 else shape.get("radius", 1.0))
	var mesh: Mesh
	if shape_kind == 0:
		var disc: CylinderMesh = CylinderMesh.new()
		disc.top_radius = float(shape.get("radius", 1.0)); disc.bottom_radius = disc.top_radius; disc.height = 0.045; disc.radial_segments = 28
		mesh = disc
	elif shape_kind == 1:
		var surface: SurfaceTool = SurfaceTool.new()
		surface.begin(Mesh.PRIMITIVE_TRIANGLES)
		var segments: int = 24
		for index: int in range(segments):
			var a0: float = -secondary + 2.0 * secondary * float(index) / segments
			var a1: float = -secondary + 2.0 * secondary * float(index + 1) / segments
			var p0: Vector3 = Vector3(sin(a0) * range_value, 0, -cos(a0) * range_value)
			var p1: Vector3 = Vector3(sin(a1) * range_value, 0, -cos(a1) * range_value)
			surface.add_vertex(Vector3.ZERO); surface.add_vertex(p1); surface.add_vertex(p0)
		surface.generate_normals()
		mesh = surface.commit()
	else:
		var capsule: CapsuleMesh = CapsuleMesh.new()
		capsule.radius = secondary; capsule.height = range_value + secondary * 2.0; capsule.radial_segments = 16; capsule.rings = 4
		mesh = capsule
	_boss_telegraph = MeshInstance3D.new()
	_boss_telegraph.name = "BossAttackTelegraph"
	_boss_telegraph.mesh = mesh
	_boss_telegraph.material_override = _material("#d95d42", 0.25, false, true, true)
	_boss_telegraph.position = _ground_point(float(snapshot["origin"].x), float(snapshot["origin"].y)) + Vector3(0, 0.065, 0)
	_boss_telegraph.rotation.y = float(snapshot["facing_yaw"])
	if shape_kind == 2: _boss_telegraph.rotation.x = PI * 0.5; _boss_telegraph.position.z -= range_value * 0.5
	add_child(_boss_telegraph)

func _apply_boss_damage(amount: float) -> void:
	if _boss_runtime == null or _boss_definition == null: return
	if _boss_runtime.phase == BossRuntime.Phase.DORMANT: _boss_runtime.engage()
	var result: Dictionary = _boss_runtime.apply_damage(amount)
	if not bool(result.get("ok", false)): return
	if bool(result.get("phase_transition", false)):
		_boss_phase_timer = 0.0
		if is_instance_valid(_boss_telegraph): _boss_telegraph.visible = false
		_status.text = "The Warden's armour fractures. Prepare for its next form."
	if bool(result.get("defeated", false)):
		_finalize_boss_defeat()
	_refresh_boss_hud()

func _finalize_boss_defeat() -> void:
	if _boss_definition == null or _boss_runtime == null: return
	if _is_echo_run:
		_complete_echo_run()
		return
	if not _campaign_runtime.is_boss_cleared(_boss_definition.content_id):
		var outcome: Dictionary = _campaign_runtime.apply_event("boss_defeated", _boss_definition.content_id)
		_apply_campaign_outcome(outcome)
		_status.text = "The Obsidian Warden is defeated. The Echo altar awakens."
	if _boss_node != null: _boss_node.visible = false
	_boss_runtime = null
	if _boss_hud_label != null:
		_boss_hud_label.text = "OBSIDIAN WARDEN DEFEATED  ·  ECHO ALTAR ACTIVE"
		_boss_hud_label.visible = true
	_sync_campaign_markers()

func _start_echo_run() -> void:
	if _boss_definition == null or _campaign_runtime == null or _replay_runtime == null: return
	if not _campaign_runtime.is_boss_cleared(_boss_definition.content_id):
		_status.text = "The Echo altar is sealed. Defeat the Warden first."
		return
	if _replay_runtime.active_run != null:
		_status.text = "An Echo challenge is already active."
		return
	var started: Dictionary = _replay_runtime.start_run(_inventory, _item_catalog, "item.ashen_shard", _boss_definition.echo_entry_cost, _campaign_catalog.replay_seed_u64())
	if not bool(started.get("ok", false)):
		_status.text = "Echo entry unavailable: %s" % str(started.get("error", "unknown"))
		return
	_setup_boss()
	if _boss_runtime == null:
		_replay_runtime.fail_run(_replay_runtime.active_run.id_u64)
		_status.text = "Echo challenge failed to initialize; entry cost was not refunded."
		return
	_status.text = "Echo challenge entered. The Warden returns stronger."
	_refresh_inventory_panel()

func _complete_echo_run() -> void:
	if _replay_runtime == null or _replay_runtime.active_run == null or _boss_definition == null or _pickup_runtime == null: return
	var run: SavedReplayRun = _replay_runtime.active_run
	var loot_table: LootTableDefinitionResource = _campaign_catalog.get_loot_table(_boss_definition.echo_loot_table_id)
	if loot_table == null:
		_status.text = "Echo reward unavailable: authored loot table missing."
		return
	var staged_ids: ItemInstanceIdGenerator = ItemInstanceIdGenerator.new()
	if not staged_ids.initialize(_item_id_generator.next_id_u64):
		_status.text = "Echo reward unavailable: item identity sequence invalid."
		return
	var seed_result: Dictionary = Unsigned64Codec.decode(run.seed_u64)
	if not bool(seed_result.get("ok", false)): return
	var rolled: Dictionary = LootRuntime.roll_table(loot_table, _item_catalog, staged_ids, int(seed_result["value"]))
	if not bool(rolled.get("ok", false)):
		_status.text = "Echo reward preparation failed: %s" % str(rolled.get("error", "unknown"))
		return
	var reward_drops: Array = rolled.get("drops", [])
	var origin: Vector2 = Vector2(_boss_node.global_position.x, _boss_node.global_position.z) if _boss_node != null else _boss_definition.spawn_position
	for item: ItemInstance in reward_drops:
		if item == null or not _item_catalog.validate_instance(item).is_empty() or _pickup_runtime.get_drop(item.instance_id_u64) != null or not _nav_grid.resolve_destination(origin, origin).get("ok", false):
			_status.text = "Echo reward preparation rejected an invalid drop."
			return
	var reward_plan: Dictionary = {"drops": reward_drops, "next_item_id_u64": staged_ids.next_id_u64}
	var completion: Dictionary = _replay_runtime.complete_run_transactionally(run.id_u64, func() -> Dictionary: return {"ok": true, "reward_plan": reward_plan})
	if not bool(completion.get("ok", false)) or not bool(completion.get("granted", false)):
		_status.text = "Echo completion failed: %s" % str(completion.get("error", "unknown"))
		return
	_item_id_generator.initialize(str(reward_plan["next_item_id_u64"]))
	for index: int in range(reward_drops.size()):
		var spawned: Dictionary = _pickup_runtime.spawn_drop(reward_drops[index], origin, _nav_grid, _item_catalog, index, _campaign_runtime.current_zone_id)
		if not bool(spawned.get("ok", false)): push_error("Committed Echo drop failed to materialize: %s" % str(spawned))
	_is_echo_run = false
	if _boss_node != null: _boss_node.visible = false
	_boss_runtime = null
	if is_instance_valid(_boss_telegraph): _boss_telegraph.queue_free()
	_boss_telegraph = null
	_status.text = "Echo challenge complete. %d loot item(s) dropped; no campaign XP or first-clear rewards." % reward_drops.size()
	_sync_pickup_visuals()
	_refresh_inventory_panel()
	if _boss_hud_label != null: _boss_hud_label.visible = false

func _refresh_boss_hud() -> void:
	if _boss_hud_label == null: return
	if _boss_runtime == null or _boss_definition == null:
		if _boss_definition == null: _boss_hud_label.visible = false
		return
	var phase_name: String = ["Dormant", "Engaging", "Phase I", "Transition", "Phase II", "Phase III", "Defeated"][_boss_runtime.phase]
	var replay_text: String = "  ·  ECHO" if _is_echo_run else ""
	_boss_hud_label.text = "%s%s  ·  %s  ·  %d / %d HP" % [_boss_definition.display_name, replay_text, phase_name, roundi(_boss_runtime.current_health), roundi(_boss_runtime.definition.max_health)]
	_boss_hud_label.visible = true

func _setup_inventory_runtime() -> void:
	var loader: ContentResourceLoader = ContentResourceLoader.new()
	var loaded: Dictionary = loader.load_registry("res://resources/definitions", PackedStringArray(["item", "mod", "loot", "recipe", "boss", "boss_attack"]))
	if not bool(loaded.get("ok", false)):
		push_error("M6 authored item content failed to load: %s" % str(loaded.get("issues", [])))
		return
	var registry: ContentRegistry = loaded["registry"] as ContentRegistry
	_recipe = registry.get_definition("recipe.temper_equipment") as CraftingRecipeDefinitionResource
	_replay_runtime = ReplayRuntime.new()
	_item_catalog = ItemCatalog.new()
	var catalog_result: Dictionary = _item_catalog.build_from_registry(registry)
	if not bool(catalog_result.get("ok", false)):
		push_error("M6 authored item catalog failed: %s" % str(catalog_result.get("issues", [])))
		return
	_inventory = InventoryState.new()
	_inventory.initialize(SaveGameState.INVENTORY_CAPACITY)
	_equipment = EquipmentState.new()
	_item_id_generator = ItemInstanceIdGenerator.new()
	_pickup_runtime = PickupRuntime.new()
	_loot_tables.clear()
	for loot_id: String in registry.get_ids("loot"):
		var loot_table: Resource = registry.get_definition(loot_id)
		if loot_table is LootTableDefinitionResource:
			_loot_tables.append(loot_table)
	_loot_tables.sort_custom(func(left: Resource, right: Resource) -> bool: return (left as LootTableDefinitionResource).content_id < (right as LootTableDefinitionResource).content_id)

func _setup_progression_runtime() -> void:
	var loader: ContentResourceLoader = ContentResourceLoader.new()
	var loaded: Dictionary = loader.load_registry("res://resources/definitions", PackedStringArray(["item", "mod", "loot", "passive"]))
	if not bool(loaded.get("ok", false)):
		push_error("M7 authored passive content failed to load: %s" % str(loaded.get("issues", [])))
		return
	_passive_catalog = PassiveCatalog.new()
	var catalog_result: Dictionary = _passive_catalog.build_from_registry(loaded["registry"] as ContentRegistry)
	if not bool(catalog_result.get("ok", false)):
		push_error("M7 passive graph failed to validate: %s" % str(catalog_result.get("issues", [])))
		return
	_progression_runtime = ProgressionRuntime.new()
	_recompute_character_stats()

func _setup_campaign_runtime() -> void:
	var loader: ContentResourceLoader = ContentResourceLoader.new()
	var loaded: Dictionary = loader.load_registry("res://resources/definitions", PackedStringArray(["campaign", "boss", "boss_attack", "recipe", "loot"]))
	if not bool(loaded.get("ok", false)):
		push_error("M8 authored campaign content failed to load: %s" % str(loaded.get("issues", [])))
		return
	_content_registry = loaded["registry"] as ContentRegistry
	_campaign_catalog = CampaignCatalog.new()
	var catalog_result: Dictionary = _campaign_catalog.build_from_registry(_content_registry)
	if not bool(catalog_result.get("ok", false)):
		push_error("M8 campaign topology failed validation: %s" % str(catalog_result.get("issues", [])))
		return
	_campaign_runtime = CampaignRuntime.new()
	var initialized: Dictionary = _campaign_runtime.initialize(_campaign_catalog)
	if not bool(initialized.get("ok", false)):
		push_error("M8 campaign runtime initialization failed: %s" % str(initialized.get("error", "unknown")))
		return
	_current_zone_definition = _campaign_catalog.get_zone(_campaign_runtime.current_zone_id)

func _apply_campaign_outcome(outcome: Dictionary) -> void:
	if not bool(outcome.get("ok", false)): return
	var granted_xp: int = int(outcome.get("granted_xp", 0))
	if granted_xp > 0 and _progression_runtime != null:
		var xp_result: Dictionary = _progression_runtime.progression.award_xp(granted_xp)
		if bool(xp_result.get("ok", false)) and int(xp_result.get("levels_gained", 0)) > 0:
			_recompute_character_stats()
			_status.text = "Campaign reward: +%d XP · Level %d" % [granted_xp, int(xp_result["new_level"])]
		else:
			_status.text = "Campaign reward: +%d XP" % granted_xp
	if not outcome.get("granted_items", []).is_empty():
		for item_reward: Dictionary in outcome["granted_items"]:
			var item_id: String = str(item_reward.get("item_id", ""))
			var quantity: int = int(item_reward.get("quantity", 1))
			var allocated: Dictionary = _item_id_generator.allocate()
			if not bool(allocated.get("ok", false)): continue
			var created: Dictionary = ItemInstance.create(allocated["instance_id_u64"], item_id, ItemInstance.Rarity.NORMAL, quantity, [], _item_catalog)
			if bool(created.get("ok", false)):
				var inserted: Dictionary = _inventory.add_item(created["item"], _item_catalog)
				if not bool(inserted.get("ok", false)):
					var drop_position: Vector2 = Vector2(_player.global_position.x, _player.global_position.z)
					var dropped: Dictionary = _pickup_runtime.spawn_drop(created["item"], drop_position, _nav_grid, _item_catalog, _pickup_runtime.get_drops_snapshot().size(), _campaign_runtime.current_zone_id)
					if bool(dropped.get("ok", false)):
						_inventory_status.text = "Campaign reward dropped nearby because inventory is full."
						_sync_pickup_visuals()
					else:
						_inventory_status.text = "Campaign reward could not fit or drop into the world."
	_refresh_progression_panels()
	_refresh_inventory_panel()
	_refresh_campaign_hud()

func _interact_with_world() -> void:
	if _campaign_runtime == null or _player == null: return
	var player_position: Vector2 = Vector2(_player.global_position.x, _player.global_position.z)
	var nearest_transition: ZoneTransitionDefinitionResource
	var transition_distance: float = INF
	for transition: ZoneTransitionDefinitionResource in _campaign_runtime.transitions_for_current_zone():
		var distance: float = player_position.distance_to(transition.position)
		if distance <= transition.interact_radius and distance < transition_distance:
			nearest_transition = transition
			transition_distance = distance
	if nearest_transition != null:
		var transition_result: Dictionary = _campaign_runtime.try_use_transition(nearest_transition.content_id, player_position)
		if not bool(transition_result.get("ok", false)):
			_status.text = "Passage unavailable: %s" % str(transition_result.get("error", "unknown"))
			return
		_apply_campaign_outcome(transition_result.get("outcome", {}))
		_load_campaign_zone(str(transition_result["destination_zone_id"]), transition_result["arrival_point"])
		return
	var nearest_checkpoint: CheckpointDefinitionResource
	var checkpoint_distance: float = INF
	for checkpoint: CheckpointDefinitionResource in _campaign_runtime.checkpoints_for_current_zone():
		var distance: float = player_position.distance_to(checkpoint.position)
		if distance <= checkpoint.interact_radius and distance < checkpoint_distance:
			nearest_checkpoint = checkpoint
			checkpoint_distance = distance
	if nearest_checkpoint != null:
		var checkpoint_result: Dictionary = _campaign_runtime.activate_checkpoint(nearest_checkpoint.content_id, player_position)
		if bool(checkpoint_result.get("ok", false)):
			_apply_campaign_outcome(checkpoint_result.get("outcome", {}))
			_sync_campaign_markers()
			_status.text = "Checkpoint secured: %s" % nearest_checkpoint.display_name
		else:
			_status.text = "Checkpoint unavailable: %s" % str(checkpoint_result.get("error", "unknown"))
		return
	var nearest_location: LocationTriggerDefinitionResource
	var location_distance: float = INF
	for location: LocationTriggerDefinitionResource in _campaign_runtime.locations_for_current_zone():
		var distance: float = player_position.distance_to(location.position)
		if distance <= maxf(location.trigger_radius, 2.0) and distance < location_distance:
			nearest_location = location
			location_distance = distance
	if nearest_location != null:
		if nearest_location.content_id == "loc.crafting_anvil":
			if not _campaign_runtime.completed_objective_ids.has("obj.clear_meadow_vanguard"):
				_status.text = "The Wayfarer's Anvil awakens after the first campaign objective."
			else:
				_status.text = "Wayfarer's Anvil ready. Press C to temper equipment."
				_toggle_crafting_panel(true)
			return
		if nearest_location.content_id == "loc.obsidian_echo_altar":
			_start_echo_run()
			return
		_status.text = "Discovered: %s" % nearest_location.display_name
		return
	_status.text = "Nothing to interact with nearby."

func _check_location_triggers() -> void:
	if _campaign_runtime == null or _player == null: return
	var player_position: Vector2 = Vector2(_player.global_position.x, _player.global_position.z)
	for location: LocationTriggerDefinitionResource in _campaign_runtime.locations_for_current_zone():
		if _campaign_runtime.reached_location_ids.has(location.content_id): continue
		if player_position.distance_to(location.position) <= location.trigger_radius:
			var outcome: Dictionary = _campaign_runtime.apply_event("location_reached", location.content_id)
			_apply_campaign_outcome(outcome)
			if bool(outcome.get("ok", false)):
				_status.text = "Discovered: %s" % location.display_name
				_sync_campaign_markers()

func _load_campaign_zone(zone_id: String, arrival_point: Vector2) -> void:
	if _campaign_catalog == null or _player == null or _movement == null: return
	if _replay_runtime != null and _replay_runtime.active_run != null and _campaign_runtime.current_zone_id != zone_id:
		_replay_runtime.abandon_run(_replay_runtime.active_run.id_u64)
		_is_echo_run = false
	_clear_boss()
	var zone: ZoneDefinitionResource = _campaign_catalog.get_zone(zone_id)
	if zone == null or zone.navigation == null:
		push_error("M8 cannot load zone without validated navigation: %s" % zone_id)
		return
	_clear_enemy()
	_clear_zone_visuals()
	_current_zone_definition = zone
	if zone_id == "zone.benchmark_meadow":
		_setup_meadow_environment()
	else:
		_build_zone_visuals(zone_id)
	_set_navigation_for_zone(zone)
	if not _nav_grid.is_world_point_clear(arrival_point):
		push_error("M8 zone arrival point is not walkable: %s" % zone_id)
		return
	_movement.initialize(arrival_point)
	_movement.movement_speed_multiplier = float(_character_stats.get("movement_speed_multiplier", 1.0))
	_player.global_position = _ground_point(arrival_point.x, arrival_point.y)
	_sync_navigation_visuals()
	_sync_pickup_visuals()
	_setup_enemy()
	_setup_boss()
	_sync_campaign_markers()
	_update_camera(0.0)
	_refresh_campaign_hud()
	_status.text = "Entered %s" % zone.display_name

func _set_navigation_for_zone(zone: ZoneDefinitionResource) -> void:
	if zone.content_id == "zone.benchmark_meadow":
		_nav_grid = NavGrid2D.new()
		var obstacles: Array[Dictionary] = zone.navigation.obstacles.duplicate(true)
		obstacles.append_array(_runtime_obstacles)
		var built: Dictionary = _nav_grid.build(zone.navigation.bounds_min, zone.navigation.bounds_max, zone.navigation.cell_size, zone.navigation.agent_radius, zone.navigation.max_click_clamp_radius, obstacles)
		if not bool(built.get("ok", false)):
			push_error("M8 meadow navigation rebuild failed: %s" % str(built.get("error", "unknown")))
			return
	else:
		_nav_grid = _campaign_catalog.get_nav_grid(zone.content_id)
	var margin: Vector2 = Vector2(minf(CAMERA_EDGE_MARGIN, (zone.navigation.bounds_max.x - zone.navigation.bounds_min.x) * 0.5), minf(CAMERA_EDGE_MARGIN, (zone.navigation.bounds_max.y - zone.navigation.bounds_min.y) * 0.5))
	_camera_focus_min = zone.navigation.bounds_min + margin
	_camera_focus_max = zone.navigation.bounds_max - margin
	_last_navigation_result = "%s · %d x %d" % [zone.display_name, _nav_grid.width, _nav_grid.height]

func _clear_zone_visuals() -> void:
	for child: Node in get_children():
		if child.is_in_group("zone_visual"):
			child.queue_free()
	for marker: Node3D in _campaign_markers:
		if is_instance_valid(marker): marker.queue_free()
	_campaign_markers.clear()
	_runtime_obstacles.clear()

func _build_zone_visuals(zone_id: String) -> void:
	var root: Node3D = Node3D.new()
	root.name = "ZoneVisual_%s" % zone_id.get_file()
	root.add_to_group("zone_visual")
	add_child(root)
	var ground: MeshInstance3D = _instance(PlaneMesh.new(), _m["earth"])
	var plane: PlaneMesh = ground.mesh as PlaneMesh
	plane.size = Vector2(32, 32)
	ground.position.y = -0.06
	root.add_child(ground)
	if zone_id == "zone.ancient_ruins":
		var floor_material: StandardMaterial3D = _material("#a99a79")
		ground.material_override = floor_material
		for index: int in range(8):
			var angle: float = TAU * float(index) / 8.0
			var position: Vector3 = Vector3(cos(angle) * 7.0, 0.0, sin(angle) * 7.0)
			var pillar: MeshInstance3D = _instance(_box(Vector3(0.72, 3.2 if index % 2 == 0 else 2.2, 0.72)), _m["stone"])
			pillar.position = position + Vector3(0, pillar.mesh.size.y * 0.5, 0)
			root.add_child(pillar)
		var altar: MeshInstance3D = _instance(_cylinder(2.2, 0.4, 8), _m["stone_dark"])
		altar.position = Vector3(0, 0.2, 0)
		root.add_child(altar)
		var rune: MeshInstance3D = _instance(_sphere(0.55, 8, 5), _m["glow"])
		rune.position = Vector3(0, 0.85, 0)
		root.add_child(rune)
		for index: int in range(12):
			var slab: MeshInstance3D = _instance(_box(Vector3(1.4, 0.35, 0.45)), _m["stone2"] if index % 2 == 0 else _m["stone_dark"])
			slab.position = Vector3(-7.0 + float(index) * 1.25, 0.25, 11.0 if index % 2 == 0 else -11.0)
			slab.rotation_degrees.y = 12.0 if index % 2 == 0 else -9.0
			root.add_child(slab)
	elif zone_id == "zone.obsidian_sanctum":
		ground.material_override = _material("#4b403d")
		var basalt: StandardMaterial3D = _material("#292a30", 0.62, false, true)
		var ember: StandardMaterial3D = _material("#c75d3d", 0.32, true, false, true)
		for index: int in range(10):
			var angle: float = TAU * float(index) / 10.0
			var pillar: MeshInstance3D = _instance(_box(Vector3(1.1, 3.2 + float(index % 3) * 0.45, 1.1)), basalt)
			pillar.position = Vector3(cos(angle) * 12.0, pillar.mesh.size.y * 0.5, sin(angle) * 12.0)
			pillar.rotation_degrees.y = float(index) * 13.0
			root.add_child(pillar)
		var dais: MeshInstance3D = _instance(_cylinder(3.1, 0.5, 10), _m["stone_dark"])
		dais.position = Vector3(5, 0.25, 0)
		root.add_child(dais)
		var core: MeshInstance3D = _instance(_sphere(0.8, 9, 5), ember)
		core.position = Vector3(5, 1.15, 0)
		root.add_child(core)
		var anvil_base: MeshInstance3D = _instance(_box(Vector3(1.6, 0.7, 1.2)), basalt)
		anvil_base.position = Vector3(-8, 0.35, 8)
		root.add_child(anvil_base)
		var anvil_top: MeshInstance3D = _instance(_box(Vector3(1.9, 0.28, 1.35)), _m["stone2"])
		anvil_top.position = Vector3(-8, 0.82, 8)
		root.add_child(anvil_top)
		var echo_pedestal: MeshInstance3D = _instance(_cylinder(1.5, 0.7, 8), basalt)
		echo_pedestal.position = Vector3(10, 0.35, 10)
		root.add_child(echo_pedestal)
		var echo_orb: MeshInstance3D = _instance(_sphere(0.42, 8, 5), _m["glow"])
		echo_orb.position = Vector3(10, 1.05, 10)
		root.add_child(echo_orb)
	else:
		var floor_material: StandardMaterial3D = _material("#879c7b")
		ground.material_override = floor_material
		var pool: MeshInstance3D = _instance(_cylinder(4.2, 0.18, 32), _m["water"])
		pool.position = Vector3(0, 0.02, 0)
		root.add_child(pool)
		for index: int in range(8):
			var angle: float = TAU * float(index) / 8.0
			var radius: float = 5.8
			var crystal: MeshInstance3D = _instance(_cylinder(0.55, 2.2 + float(index % 3) * 0.7, 5), _m["blue"] if index % 2 == 0 else _m["glow"])
			crystal.position = Vector3(cos(angle) * radius, 1.1, sin(angle) * radius)
			crystal.rotation_degrees.z = -8.0 if index % 2 == 0 else 8.0
			root.add_child(crystal)
		var sanctuary: MeshInstance3D = _instance(_cylinder(2.1, 0.35, 8), _m["stone2"])
		sanctuary.position = Vector3(0, 0.2, 0)
		root.add_child(sanctuary)

func _sync_campaign_markers() -> void:
	for marker: Node3D in _campaign_markers:
		if is_instance_valid(marker): marker.queue_free()
	_campaign_markers.clear()
	if _campaign_runtime == null or _nav_grid == null: return
	for transition: ZoneTransitionDefinitionResource in _campaign_runtime.transitions_for_current_zone():
		var unlocked: bool = _campaign_runtime.is_transition_unlocked(transition)
		var marker: MeshInstance3D = _instance(_torus(0.92, 0.78), _m["gold"] if unlocked else _m["danger"])
		marker.name = "Transition_%s" % transition.content_id
		marker.position = _ground_point(transition.position.x, transition.position.y) + Vector3(0, 0.08, 0)
		add_child(marker)
		_campaign_markers.append(marker)
	for checkpoint: CheckpointDefinitionResource in _campaign_runtime.checkpoints_for_current_zone():
		var marker: MeshInstance3D = _instance(_torus(0.68, 0.56), _m["glow"] if checkpoint.content_id == _campaign_runtime.active_checkpoint_id else _m["stone2"])
		marker.name = "Checkpoint_%s" % checkpoint.content_id
		marker.position = _ground_point(checkpoint.position.x, checkpoint.position.y) + Vector3(0, 0.06, 0)
		add_child(marker)
		_campaign_markers.append(marker)
	for location: LocationTriggerDefinitionResource in _campaign_runtime.locations_for_current_zone():
		var persistent_station: bool = location.content_id in ["loc.crafting_anvil", "loc.obsidian_echo_altar"]
		if _campaign_runtime.reached_location_ids.has(location.content_id) and not persistent_station: continue
		var marker_material: Material = _m["magic"]
		if location.content_id == "loc.crafting_anvil": marker_material = _m["gold"] if _campaign_runtime.completed_objective_ids.has("obj.clear_meadow_vanguard") else _m["stone2"]
		elif location.content_id == "loc.obsidian_echo_altar": marker_material = _m["glow"] if _campaign_runtime.is_boss_cleared("boss.obsidian_warden") else _m["danger"]
		var marker: MeshInstance3D = _instance(_torus(0.5, 0.42) if persistent_station else _sphere(0.24, 8, 5), marker_material)
		marker.name = "Location_%s" % location.content_id
		marker.position = _ground_point(location.position.x, location.position.y) + Vector3(0, 0.35, 0)
		add_child(marker)
		_campaign_markers.append(marker)

func _refresh_campaign_hud() -> void:
	if _campaign_label == null or _campaign_runtime == null or _campaign_catalog == null: return
	var zone: ZoneDefinitionResource = _campaign_catalog.get_zone(_campaign_runtime.current_zone_id)
	var objective_text: String = "Chapter complete"
	var active: Array[ObjectiveDefinitionResource] = _campaign_runtime.active_objectives()
	if not active.is_empty(): objective_text = active[0].display_name
	_campaign_label.text = "%s  ·  Objective: %s\nE Interact  R Respawn  F5 Save  F9 Load" % [zone.display_name if zone != null else _campaign_runtime.current_zone_id, objective_text]

func _respawn_player() -> void:
	if _player_health == null or not _player_health.is_dead() or _campaign_runtime == null: return
	if _replay_runtime != null and _replay_runtime.active_run != null:
		_replay_runtime.fail_run(_replay_runtime.active_run.id_u64)
		_is_echo_run = false
		_clear_boss(false)
		if _boss_hud_label != null: _boss_hud_label.visible = false
	var recovery: Dictionary = _campaign_runtime.compute_death_recovery()
	if not bool(recovery.get("ok", false)):
		_status.text = "Respawn unavailable: %s" % str(recovery.get("error", "unknown"))
		return
	_player_health.restore_full()
	if _action_runtime != null: _action_runtime.reset_all()
	_active_evade = null
	if str(recovery["zone_id"]) != _campaign_runtime.current_zone_id:
		_campaign_runtime.current_zone_id = str(recovery["zone_id"])
		if _replay_runtime != null and _replay_runtime.active_run != null:
			_replay_runtime.fail_run(_replay_runtime.active_run.id_u64)
			_is_echo_run = false
		_load_campaign_zone(str(recovery["zone_id"]), recovery["position"])
	else:
		_movement.initialize(recovery["position"])
		_movement.movement_speed_multiplier = float(_character_stats.get("movement_speed_multiplier", 1.0))
		_player.global_position = _ground_point(recovery["position"].x, recovery["position"].y)
		_clear_enemy()
		_setup_enemy()
	_status.text = "Returned to %s." % str(recovery.get("checkpoint_id", "starting area"))

func _save_game() -> void:
	if _campaign_runtime == null or _progression_runtime == null or _player_health == null: return
	var position: Vector2 = Vector2(_player.global_position.x, _player.global_position.z)
	var captured: Dictionary = GameSaveProjection.capture(_inventory, _equipment, _item_id_generator, _item_catalog, _progression_runtime, _passive_catalog, _campaign_runtime, _player_health, position, _crafting_sequence_u64, _replay_runtime)
	if not bool(captured.get("ok", false)):
		_status.text = "Save failed: %s" % str(captured.get("issues", captured.get("error", "unknown")))
		return
	var written: Dictionary = GameSaveProjection.write_slot(QUICK_SAVE_PATH, captured["state"])
	_status.text = "Quick save complete." if bool(written.get("ok", false)) else "Save failed: %s" % str(written.get("issues", []))

func _load_game() -> void:
	var loaded: Dictionary = GameSaveProjection.load_slot(QUICK_SAVE_PATH)
	if not bool(loaded.get("ok", false)):
		_status.text = "Load failed: %s" % str(loaded.get("issues", []))
		return
	var restored: Dictionary = GameSaveProjection.restore(loaded["state"], _item_catalog, _passive_catalog, _campaign_catalog)
	if not bool(restored.get("ok", false)):
		_status.text = "Load rejected: %s" % str(restored.get("details", restored.get("error", "unknown")))
		return
	_inventory = restored["inventory"]
	_equipment = restored["equipment"]
	_item_id_generator = restored["item_id_generator"]
	_progression_runtime = restored["progression_runtime"]
	_campaign_runtime = restored["campaign_runtime"]
	_player_health = restored["player_health"]
	_crafting_sequence_u64 = str(restored.get("crafting_sequence_u64", "0000000000000001"))
	_replay_runtime = restored["replay_runtime"] as ReplayRuntime
	_recompute_character_stats()
	_load_campaign_zone(_campaign_runtime.current_zone_id, restored["player_position"])
	_refresh_inventory_panel()
	_refresh_progression_panels()
	_status.text = "Quick load complete."

func _recompute_character_stats() -> void:
	if _progression_runtime == null or _passive_catalog == null or _equipment == null or _item_catalog == null:
		return
	_character_stats = CharacterStatsRuntime.aggregate(_progression_runtime.progression.stat_modifiers(_passive_catalog), {}, _equipment, _item_catalog)
	if _movement != null:
		_movement.movement_speed_multiplier = float(_character_stats.get("movement_speed_multiplier", 1.0))
	if _player_health != null:
		_player_health.reconcile_maximum(float(_character_stats.get("max_health", 100.0)))
	_refresh_progression_panels()

func _award_enemy_xp(spawn_id: String, amount: int) -> void:
	if _progression_runtime == null: return
	var result: Dictionary = _progression_runtime.award_enemy_xp(spawn_id, amount)
	if bool(result.get("ok", false)) and not bool(result.get("duplicate", false)):
		var outcome: Dictionary = result["outcome"]
		if int(outcome.get("levels_gained", 0)) > 0:
			_recompute_character_stats()
			_status.text = "Level %d reached! +%d attribute point(s), +%d passive point(s)." % [int(outcome["new_level"]), int(outcome["levels_gained"]) * CharacterProgression.ATTRIBUTE_POINTS_PER_LEVEL, int(outcome["levels_gained"]) * CharacterProgression.PASSIVE_POINTS_PER_LEVEL]
		else:
			_status.text = "+%d XP" % amount
		_refresh_progression_panels()

func _setup_progression_panels(layer: CanvasLayer) -> void:
	_character_panel = PanelContainer.new()
	_character_panel.position = Vector2(930, 82)
	_character_panel.custom_minimum_size = Vector2(330, 430)
	_character_panel.visible = false
	_character_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	layer.add_child(_character_panel)
	var character_layout: VBoxContainer = VBoxContainer.new()
	_character_panel.add_child(character_layout)
	var character_title: Label = Label.new()
	character_title.text = "CHARACTER  [H]"
	character_title.add_theme_font_size_override("font_size", 18)
	character_layout.add_child(character_title)
	_character_info_label = Label.new()
	character_layout.add_child(_character_info_label)
	for pair: Array in [["Might", CharacterProgression.Attribute.MIGHT], ["Vitality", CharacterProgression.Attribute.VITALITY], ["Agility", CharacterProgression.Attribute.AGILITY]]:
		var row: HBoxContainer = HBoxContainer.new()
		character_layout.add_child(row)
		var label: Label = Label.new()
		label.text = str(pair[0])
		label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		row.add_child(label)
		var minus: Button = Button.new()
		minus.text = "−"
		minus.pressed.connect(_on_attribute_refund_pressed.bind(int(pair[1])))
		row.add_child(minus)
		var plus: Button = Button.new()
		plus.text = "+"
		plus.pressed.connect(_on_attribute_allocate_pressed.bind(int(pair[1])))
		row.add_child(plus)
	var respec_button: Button = Button.new()
	respec_button.text = "Respec attributes and passives"
	respec_button.pressed.connect(_on_respec_pressed)
	character_layout.add_child(respec_button)

	_passive_panel = PanelContainer.new()
	_passive_panel.position = Vector2(930, 82)
	_passive_panel.custom_minimum_size = Vector2(330, 520)
	_passive_panel.visible = false
	_passive_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	layer.add_child(_passive_panel)
	var passive_layout: VBoxContainer = VBoxContainer.new()
	_passive_panel.add_child(passive_layout)
	var passive_title: Label = Label.new()
	passive_title.text = "PASSIVE PATH  [P]"
	passive_title.add_theme_font_size_override("font_size", 18)
	passive_layout.add_child(passive_title)
	_passive_info_label = Label.new()
	passive_layout.add_child(_passive_info_label)
	var scroll: ScrollContainer = ScrollContainer.new()
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	passive_layout.add_child(scroll)
	var passive_rows: VBoxContainer = VBoxContainer.new()
	passive_rows.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	scroll.add_child(passive_rows)
	if _passive_catalog != null:
		for passive_id: String in _passive_catalog.ordered_ids():
			var button: Button = Button.new()
			button.custom_minimum_size = Vector2(280, 48)
			button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
			button.pressed.connect(_on_passive_pressed.bind(passive_id))
			passive_rows.add_child(button)
			_passive_buttons[passive_id] = button
	_refresh_progression_panels()

func _toggle_character_panel() -> void:
	if _character_panel == null: return
	_character_panel.visible = not _character_panel.visible
	if _character_panel.visible:
		_inventory_panel.visible = false
		_passive_panel.visible = false
		if _crafting_panel != null: _crafting_panel.visible = false
		_refresh_progression_panels()

func _toggle_passive_panel() -> void:
	if _passive_panel == null: return
	_passive_panel.visible = not _passive_panel.visible
	if _passive_panel.visible:
		_inventory_panel.visible = false
		_character_panel.visible = false
		if _crafting_panel != null: _crafting_panel.visible = false
		_refresh_progression_panels()

func _on_attribute_allocate_pressed(attribute: int) -> void:
	var result: Dictionary = _progression_runtime.progression.allocate_attribute(attribute as CharacterProgression.Attribute)
	_status.text = "Attribute increased." if bool(result.get("ok", false)) else "Attribute allocation failed: %s" % str(result.get("error", "unknown"))
	_recompute_character_stats()

func _on_attribute_refund_pressed(attribute: int) -> void:
	var result: Dictionary = _progression_runtime.progression.refund_attribute(attribute as CharacterProgression.Attribute)
	_status.text = "Attribute refunded." if bool(result.get("ok", false)) else "Attribute refund failed: %s" % str(result.get("error", "unknown"))
	_recompute_character_stats()

func _on_respec_pressed() -> void:
	_progression_runtime.progression.respec_all()
	_status.text = "Attributes and passives reset."
	_recompute_character_stats()

func _on_passive_pressed(passive_id: String) -> void:
	var progression: CharacterProgression = _progression_runtime.progression
	var result: Dictionary
	if progression.allocated_passive_ids.has(passive_id):
		result = progression.refund_passive(passive_id, _passive_catalog)
	else:
		result = progression.allocate_passive(passive_id, _passive_catalog)
	_status.text = "Passive updated." if bool(result.get("ok", false)) else "Passive unavailable: %s" % str(result.get("error", "unknown"))
	_recompute_character_stats()

func _refresh_progression_panels() -> void:
	if _progression_runtime == null or _passive_catalog == null: return
	var progression: CharacterProgression = _progression_runtime.progression
	if _character_info_label != null:
		var stats_text: String = "HP %.0f   Damage ×%.2f   Move ×%.2f   Action ×%.2f" % [float(_character_stats.get("max_health", 100.0)), float(_character_stats.get("damage_multiplier", 1.0)), float(_character_stats.get("movement_speed_multiplier", 1.0)), float(_character_stats.get("action_speed_multiplier", 1.0))]
		_character_info_label.text = "Level %d  ·  XP %d / %d\nAttribute points: %d  ·  Passive points: %d\nMight %d  Vitality %d  Agility %d\n%s" % [progression.level, progression.xp, progression.xp_required_for_next_level(), progression.available_attribute_points, progression.available_passive_points, progression.might, progression.vitality, progression.agility, stats_text]
	if _passive_info_label != null:
		_passive_info_label.text = "Level %d  ·  Available passive points: %d" % [progression.level, progression.available_passive_points]
	for passive_id: String in _passive_buttons:
		var definition: PassiveDefinitionResource = _passive_catalog.get_definition(passive_id)
		var button: Button = _passive_buttons[passive_id]
		var allocated: bool = progression.allocated_passive_ids.has(passive_id)
		var status: String = "ALLOCATED" if allocated else "LOCKED"
		var action_check: Dictionary = progression.can_refund_passive(passive_id, _passive_catalog) if allocated else progression.can_allocate_passive(passive_id, _passive_catalog)
		if not allocated and bool(action_check.get("ok", false)): status = "AVAILABLE"
		button.text = "%s  ·  %s\n%s" % [definition.display_name, status, definition.description]
		button.disabled = not bool(action_check.get("ok", false))

func _setup_inventory_panel(layer: CanvasLayer) -> void:
	_inventory_panel = PanelContainer.new()
	_inventory_panel.name = "InventoryPanel"
	_inventory_panel.position = Vector2(930, 82)
	_inventory_panel.custom_minimum_size = Vector2(330, 520)
	_inventory_panel.size = Vector2(330, 520)
	_inventory_panel.visible = false
	_inventory_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	layer.add_child(_inventory_panel)
	var layout: VBoxContainer = VBoxContainer.new()
	_inventory_panel.add_child(layout)
	var title: Label = Label.new()
	title.text = "INVENTORY  [I]"
	title.add_theme_font_size_override("font_size", 18)
	layout.add_child(title)
	_inventory_equipment_label = Label.new()
	_inventory_equipment_label.text = "Weapon: —\nArmor: —\nTrinket: —"
	layout.add_child(_inventory_equipment_label)
	var grid: GridContainer = GridContainer.new()
	grid.columns = 4
	layout.add_child(grid)
	for index: int in range(SaveGameState.INVENTORY_CAPACITY):
		var button: Button = Button.new()
		button.custom_minimum_size = Vector2(70, 54)
		button.toggle_mode = true
		button.text = "%02d\n—" % index
		button.pressed.connect(_on_inventory_slot_pressed.bind(index))
		grid.add_child(button)
		_inventory_slot_buttons.append(button)
	var equip_button: Button = Button.new()
	equip_button.text = "Equip selected item"
	equip_button.pressed.connect(_on_equip_selected_pressed)
	layout.add_child(equip_button)
	var unequip_row: HBoxContainer = HBoxContainer.new()
	layout.add_child(unequip_row)
	for slot: String in ["weapon", "armor", "trinket"]:
		var button: Button = Button.new()
		button.text = "Unequip " + slot.capitalize()
		button.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		button.pressed.connect(_on_unequip_pressed.bind(slot))
		unequip_row.add_child(button)
	_inventory_status = Label.new()
	_inventory_status.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	layout.add_child(_inventory_status)
	_refresh_inventory_panel()

func _setup_crafting_panel(layer: CanvasLayer) -> void:
	_crafting_panel = PanelContainer.new()
	_crafting_panel.name = "CraftingPanel"
	_crafting_panel.position = Vector2(930, 82)
	_crafting_panel.custom_minimum_size = Vector2(330, 360)
	_crafting_panel.visible = false
	_crafting_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	layer.add_child(_crafting_panel)
	var layout: VBoxContainer = VBoxContainer.new()
	_crafting_panel.add_child(layout)
	var title: Label = Label.new()
	title.text = "WAYFARER'S ANVIL  [C]"
	title.add_theme_font_size_override("font_size", 18)
	layout.add_child(title)
	_crafting_info_label = Label.new()
	_crafting_info_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	layout.add_child(_crafting_info_label)
	var inventory_button: Button = Button.new()
	inventory_button.text = "Temper selected inventory item"
	inventory_button.pressed.connect(_temper_selected_inventory_item)
	layout.add_child(inventory_button)
	_crafting_buttons.append(inventory_button)
	for pair: Array in [["Temper equipped weapon", 0], ["Temper equipped armor", 1], ["Temper equipped trinket", 2]]:
		var button: Button = Button.new()
		button.text = str(pair[0])
		button.pressed.connect(_temper_equipped_item.bind(int(pair[1])))
		layout.add_child(button)
		_crafting_buttons.append(button)
	_crafting_status_label = Label.new()
	_crafting_status_label.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	layout.add_child(_crafting_status_label)
	var close_button: Button = Button.new()
	close_button.text = "Close"
	close_button.pressed.connect(func() -> void: _crafting_panel.visible = false)
	layout.add_child(close_button)
	_refresh_crafting_panel()

func _toggle_crafting_panel(force_open: bool = false) -> void:
	if _crafting_panel == null: return
	if _crafting_panel.visible and not force_open:
		_crafting_panel.visible = false
		return
	if _campaign_runtime == null or _campaign_runtime.current_zone_id != "zone.obsidian_sanctum":
		_status.text = "Crafting requires the Wayfarer's Anvil in the Obsidian Sanctum."
		return
	if not _campaign_runtime.completed_objective_ids.has("obj.clear_meadow_vanguard"):
		_status.text = "The Wayfarer's Anvil unlocks after the first campaign objective."
		return
	var anvil: LocationTriggerDefinitionResource = _campaign_catalog.get_location("loc.crafting_anvil")
	var player_position: Vector2 = Vector2(_player.global_position.x, _player.global_position.z)
	if anvil == null or player_position.distance_to(anvil.position) > 3.0:
		_status.text = "Move closer to the Wayfarer's Anvil to temper equipment."
		return
	_crafting_panel.visible = true
	_inventory_panel.visible = false
	_character_panel.visible = false
	_passive_panel.visible = false
	_refresh_crafting_panel()

func _refresh_crafting_panel() -> void:
	if _crafting_info_label == null or _inventory == null: return
	var shards: int = _inventory.quantity_of("item.ashen_shard")
	var selected_text: String = "No inventory item selected."
	if _selected_inventory_slot >= 0:
		var selected: ItemInstance = _inventory.get_item(_selected_inventory_slot)
		if selected != null:
			var item_definition: ItemDefinitionResource = _item_catalog.get_item(selected.definition_id)
			selected_text = "%s · %s · %d affix(es)" % [item_definition.display_name, ItemInstance.Rarity.keys()[selected.rarity], selected.rolled_modifiers.size()]
	_crafting_info_label.text = "Ashen Shards: %d\nNormal → Magic: 2 shards\nMagic → Rare: 3 shards\nSelected: %s\nCraft sequence: %s" % [shards, selected_text, _crafting_sequence_u64]
	if _crafting_status_label != null and _crafting_status_label.text.is_empty(): _crafting_status_label.text = "Each temper adds one deterministic, non-duplicate affix."
	for button: Button in _crafting_buttons: button.disabled = shards < 2

func _temper_selected_inventory_item() -> void:
	if _selected_inventory_slot < 0:
		if _crafting_status_label != null: _crafting_status_label.text = "Select an inventory item in the Inventory panel first."
		return
	var target: ItemInstance = _inventory.get_item(_selected_inventory_slot)
	if target == null:
		if _crafting_status_label != null: _crafting_status_label.text = "Selected inventory slot is empty."
		return
	_perform_temper("inventory", _selected_inventory_slot, target.instance_id_u64)

func _temper_equipped_item(slot_index: int) -> void:
	var slot_key: String = ["weapon", "armor", "trinket"][slot_index]
	var target: ItemInstance = _equipment.get_item(slot_key)
	if target == null:
		if _crafting_status_label != null: _crafting_status_label.text = "No %s is equipped." % slot_key
		return
	_perform_temper("equipment", slot_index, target.instance_id_u64)

func _perform_temper(target_kind: String, slot_index: int, instance_id: String) -> void:
	var next_sequence: String = ItemInstanceIdGenerator._increment_hex(_crafting_sequence_u64)
	if next_sequence.is_empty():
		if _crafting_status_label != null: _crafting_status_label.text = "Crafting sequence exhausted; refusing a non-deterministic temper."
		return
	var result: Dictionary = CraftingRuntime.temper_equipment(_inventory, _equipment, _item_catalog, _recipe, target_kind, slot_index, instance_id, _crafting_sequence_u64)
	if not bool(result.get("ok", false)):
		if _crafting_status_label != null: _crafting_status_label.text = "Temper failed: %s" % str(result.get("error", "unknown"))
		return
	_crafting_sequence_u64 = next_sequence
	if _crafting_status_label != null: _crafting_status_label.text = "Tempered to %s. Added %s (+%.2f)." % [ItemInstance.Rarity.keys()[int(result["new_rarity"])], str(result["added_modifier"]["modifier_id"]), float(result["added_modifier"]["value"])]
	_recompute_character_stats()
	_refresh_inventory_panel()
	_refresh_crafting_panel()

func _toggle_inventory_panel() -> void:
	_inventory_visible = not _inventory_visible
	if _inventory_panel != null: _inventory_panel.visible = _inventory_visible
	if _inventory_visible:
		if _character_panel != null: _character_panel.visible = false
		if _passive_panel != null: _passive_panel.visible = false
		if _crafting_panel != null: _crafting_panel.visible = false
		_refresh_inventory_panel()

func _on_inventory_slot_pressed(slot: int) -> void:
	_selected_inventory_slot = slot
	_refresh_inventory_panel()

func _on_equip_selected_pressed() -> void:
	if _selected_inventory_slot < 0 or _inventory == null or _equipment == null:
		_inventory_status.text = "Select an item first."
		return
	var result: Dictionary = _equipment.equip_from_inventory(_inventory, _selected_inventory_slot, _item_catalog)
	_inventory_status.text = "Equipped in %s." % str(result.get("slot", "")) if bool(result.get("ok", false)) else "Equip failed: %s" % str(result.get("error", "unknown"))
	_recompute_character_stats()
	_refresh_inventory_panel()

func _on_unequip_pressed(slot: String) -> void:
	var result: Dictionary = _equipment.unequip_to_inventory(_inventory, slot, _item_catalog)
	_inventory_status.text = "Unequipped %s." % slot if bool(result.get("ok", false)) else "Unequip failed: %s" % str(result.get("error", "unknown"))
	_recompute_character_stats()
	_refresh_inventory_panel()

func _refresh_inventory_panel() -> void:
	if _inventory == null or _item_catalog == null or _inventory_slot_buttons.is_empty(): return
	for index: int in range(_inventory_slot_buttons.size()):
		var item: ItemInstance = _inventory.get_item(index)
		var button: Button = _inventory_slot_buttons[index]
		if item == null:
			button.text = "%02d\n—" % index
		else:
			var definition: ItemDefinitionResource = _item_catalog.get_item(item.definition_id)
			button.text = "%02d\n%s\nx%d" % [index, definition.display_name, item.quantity]
		button.button_pressed = index == _selected_inventory_slot
	if _selected_inventory_slot >= 0:
		var selected_item: ItemInstance = _inventory.get_item(_selected_inventory_slot)
		if selected_item != null:
			var comparison: Dictionary = EquipmentState.compare_item_with_equipped(selected_item, _equipment, _item_catalog)
			if bool(comparison.get("ok", false)) and not comparison.get("deltas", []).is_empty():
				var delta_lines: Array[String] = []
				for delta: Dictionary in comparison["deltas"]:
					var stat_name: String = ["Strike damage", "Strike damage %", "Max health", "Movement speed %", "Action speed %"][int(delta["stat"])]
					delta_lines.append("%s: %+0.2f" % [stat_name, float(delta["delta"])])
				_inventory_status.text = "Compared with %s\n%s" % [str(comparison.get("equipped_name", "empty slot")), "\n".join(delta_lines)]
	var equipment_lines: Array[String] = []
	for slot: String in EquipmentState.SLOT_KEYS:
		var equipped: ItemInstance = _equipment.get_item(slot)
		var name: String = "—" if equipped == null else equipped.display_name(_item_catalog.get_item(equipped.definition_id), _item_catalog)
		equipment_lines.append("%s: %s" % [slot.capitalize(), name])
	_inventory_equipment_label.text = "\n".join(equipment_lines)

func _request_nearest_pickup() -> void:
	if _pickup_runtime == null: return
	var player_position: Vector2 = Vector2(_player.global_position.x, _player.global_position.z)
	var request: Dictionary = _pickup_runtime.request_nearest(player_position)
	if not bool(request.get("ok", false)):
		_inventory_status.text = "No item within pickup range."
		return
	_update_pickup_runtime()

func _update_pickup_runtime() -> void:
	if _pickup_runtime == null or _inventory == null or _player == null: return
	var player_position: Vector2 = Vector2(_player.global_position.x, _player.global_position.z)
	var outcome: Dictionary = _pickup_runtime.step(player_position, _inventory, _item_catalog, _campaign_runtime.current_zone_id if _campaign_runtime != null else "")
	if outcome.get("status", "") == "approaching" and _action_runtime != null and not _action_runtime.is_busy():
		_movement.retarget(_nav_grid, outcome["destination"], true)
	elif outcome.get("status", "") == "collected":
		var item_id: String = str(outcome.get("instance_id_u64", ""))
		_inventory_status.text = "Picked up %s." % item_id
		_sync_pickup_visuals()
		_refresh_inventory_panel()
	elif outcome.get("status", "") == "inventory_rejected":
		_inventory_status.text = "Inventory full — world item retained."

func _spawn_enemy_loot() -> void:
	if _pickup_runtime == null or _enemy_definition == null or _current_enemy_spawn_id.is_empty(): return
	var loot_table: LootTableDefinitionResource
	for candidate: Resource in _loot_tables:
		var table: LootTableDefinitionResource = candidate as LootTableDefinitionResource
		if table != null and table.content_id == _enemy_definition.loot_table_id:
			loot_table = table
			break
	if loot_table == null: return
	var origin: Vector2 = Vector2(_enemy.global_position.x, _enemy.global_position.z)
	var result: Dictionary = _pickup_runtime.roll_encounter_drops(_current_enemy_spawn_id, 0x41525047, _current_encounter_definition.seed_salt, loot_table, origin, _nav_grid, _item_catalog, _item_id_generator, _campaign_runtime.current_zone_id if _campaign_runtime != null else "")
	if bool(result.get("ok", false)):
		_sync_pickup_visuals()
		_inventory_status.text = "%s dropped %d item(s)." % [_enemy_definition.display_name, result.get("drops", []).size()]

func _sync_pickup_visuals() -> void:
	if _pickup_runtime == null: return
	var active_ids: Dictionary = {}
	for drop: WorldItemDrop in _pickup_runtime.get_drops_snapshot(_campaign_runtime.current_zone_id if _campaign_runtime != null else ""):
		var instance_id: String = drop.item.instance_id_u64
		active_ids[instance_id] = true
		if not _pickup_visuals.has(instance_id):
			var material: Material = _m["stone"]
			if drop.item.rarity == ItemInstance.Rarity.MAGIC: material = _m["blue"]
			elif drop.item.rarity == ItemInstance.Rarity.RARE: material = _m["gold"]
			var visual: MeshInstance3D = _instance(_box(Vector3(0.38, 0.28, 0.38)), material)
			visual.name = "WorldDrop_%s" % instance_id
			add_child(visual)
			_pickup_visuals[instance_id] = visual
		var pickup_visual: MeshInstance3D = _pickup_visuals[instance_id]
		pickup_visual.position = _ground_point(drop.position.x, drop.position.y) + Vector3(0, 0.2, 0)
	for instance_id: String in _pickup_visuals.keys():
		if not active_ids.has(instance_id):
			(_pickup_visuals[instance_id] as MeshInstance3D).queue_free()
			_pickup_visuals.erase(instance_id)

func _apply_enemy_damage(amount: float) -> void:
	if _enemy_health == null:
		return
	var outcome: Dictionary = _enemy_health.apply_damage(amount)
	if outcome["status"] != CombatHealth.STATUS_APPLIED:
		return
	_hit_flash()
	if bool(outcome["became_dead"]):
		var defeated_spawn_id: String = _current_enemy_spawn_id
		_award_enemy_xp(defeated_spawn_id, _enemy_definition.xp_reward)
		var campaign_outcome: Dictionary = _campaign_runtime.apply_event("enemy_spawn_defeated", defeated_spawn_id, _progression_runtime.paid_enemy_xp_ids)
		_apply_campaign_outcome(campaign_outcome)
		_spawn_enemy_loot()
		_enemy_runtime.mark_dead()
		_enemy_movement.stop()
		_telegraph.visible = false
		_enemy_death_started = true
		_enemy_death_time = 0.0
		_target_selection.clear()
		if _selection_ring != null:
			_selection_ring.visible = false

func _hit_flash() -> void:
	if _enemy_health == null or _enemy_health.is_dead():
		return
	var flash: MeshInstance3D = _instance(_sphere(0.82, 8, 5), _m["glow"])
	flash.position = _enemy.position + Vector3(0, 1.1, 0)
	add_child(flash)
	var tween: Tween = create_tween()
	tween.tween_property(flash, "scale", Vector3(1.5, 1.5, 1.5), 0.18)
	tween.tween_callback(flash.queue_free)

func _update_enemy(delta: float) -> void:
	if _enemy == null or _enemy_health == null or _enemy_runtime == null or _enemy_definition == null or _player_health == null:
		return
	if _enemy_health.is_dead():
		if _enemy_death_started:
			_enemy_death_time += minf(maxf(delta, 0.0), 0.05)
			if _enemy_death_time >= 0.6:
				if _current_encounter_spawn_index + 1 < _current_encounter_spawn_ids.size():
					_current_encounter_spawn_index += 1
					_spawn_current_encounter_enemy()
				else:
					_enemy.visible = false
					_enemy_death_started = false
					_refresh_campaign_hud()
		return
	var enemy_position: Vector2 = Vector2(_enemy.global_position.x, _enemy.global_position.z)
	var player_position: Vector2 = Vector2(_player.global_position.x, _player.global_position.z)
	var outcome: Dictionary = _enemy_runtime.step_lifecycle(delta, _enemy_health.is_alive(), enemy_position, _enemy.rotation.y, _player_health.is_alive(), player_position, _enemy_definition)
	if bool(outcome.get("entered_telegraph", false)):
		_telegraph.visible = true
		_telegraph.global_position = _ground_point(_enemy_runtime.committed_origin.x, _enemy_runtime.committed_origin.y) + Vector3(0, 0.06, 0)
		_telegraph.global_rotation.y = _enemy_runtime.committed_yaw
	if bool(outcome.get("resolve_strike", false)):
		_telegraph.visible = false
		if _enemy_runtime.committed_strike_hits_target(player_position, 0.35, false):
			_player_health.apply_damage(_enemy_definition.damage)
	if _enemy_runtime.state != EnemyCombatRuntime.State.TELEGRAPHING:
		_telegraph.visible = false
	if _enemy_runtime.state == EnemyCombatRuntime.State.CHASING or _enemy_runtime.state == EnemyCombatRuntime.State.RETURNING:
		var destination: Vector2 = player_position if _enemy_runtime.state == EnemyCombatRuntime.State.CHASING else _enemy_runtime.home_position
		_enemy_movement.retarget(_nav_grid, destination, true)
		_enemy_movement.step(delta, _nav_grid)
		_enemy.global_position = _ground_point(_enemy_movement.position.x, _enemy_movement.position.y)
		_enemy.rotation.y = _enemy_movement.facing_yaw
	else:
		_enemy_movement.stop()

func _random_position() -> Vector3:
	var p: Vector3 = Vector3(_rng.randf_range(-16.5, 16.5), 0, _rng.randf_range(-15.5, 15.5))
	if absf(p.z - 4.5) < 1.5:
		p.z += 2.5 if p.z >= 4.5 else -2.5
	if p.distance_to(Vector3(-2, 0, 0)) < 2.4 or p.distance_to(Vector3(3.5, 0, 0)) < 2.5:
		p.x += 5
	return p

func _instance(mesh: Mesh, material: Material) -> MeshInstance3D:
	var instance: MeshInstance3D = MeshInstance3D.new()
	instance.mesh = mesh
	instance.material_override = material
	return instance

func _sphere(radius: float, radial: int, rings: int) -> SphereMesh:
	var mesh: SphereMesh = SphereMesh.new()
	mesh.radius = radius
	mesh.height = radius * 2
	mesh.radial_segments = radial
	mesh.rings = rings
	return mesh

func _cylinder(radius: float, height: float, segments: int) -> CylinderMesh:
	var mesh: CylinderMesh = CylinderMesh.new()
	mesh.top_radius = radius * 0.72
	mesh.bottom_radius = radius
	mesh.height = height
	mesh.radial_segments = segments
	return mesh

func _box(size: Vector3) -> BoxMesh:
	var mesh: BoxMesh = BoxMesh.new()
	mesh.size = size
	return mesh

func _capsule(radius: float, height: float) -> CapsuleMesh:
	var mesh: CapsuleMesh = CapsuleMesh.new()
	mesh.radius = radius
	mesh.height = height
	mesh.radial_segments = 9
	mesh.rings = 5
	return mesh

func _torus(radius: float, inner_radius: float) -> TorusMesh:
	var mesh: TorusMesh = TorusMesh.new()
	mesh.inner_radius = inner_radius
	mesh.outer_radius = radius
	mesh.rings = 32
	mesh.ring_segments = 6
	return mesh
