# Game Design Baseline

**Status:** Approved high-level baseline; details intentionally incomplete  
**Last updated:** 2026-12-14

This document records approved product and gameplay constraints. It is not a complete game design document. Unspecified mechanics remain open questions and must not be invented as if already approved.

## 1. Player experience

The player controls one character in a single-player warm-fantasy world. The core experience combines navigating handcrafted environments, fighting groups of enemies and significant bosses, acquiring equipment and rewards, improving a character through skills/items/progression, unlocking connected zones, and discovering ancient magical places in a world that is generally vibrant and alive.

## 2. Camera and controls

- Fully 3D gameplay with a fixed-angle isometric-style camera.
- Orthographic or near-orthographic projection is the target; exact projection, tilt, zoom and occlusion treatment are to be proven in the Godot visual benchmark.
- Movement remains click-to-move as the approved baseline.
- Camera framing prioritizes navigation and combat readability.
- Combat actions use separate, unambiguous player input intents. Selecting or hovering an enemy does not itself authorize an attack.
- Do not silently introduce WASD movement or controller bindings. Alternate schemes and remapping remain open decisions.

## 3. World and level structure

- The world is composed of handcrafted zones connected through authored transitions; it is not a seamless open world.
- Environments use clear traversal routes, combat spaces, landmarks, and intentional encounter placement.
- The baseline mood is warm fantasy: lush forests, golden grasslands, clear rivers, mountain settlements, ancient ruins, sunlit interiors and magical landscapes.
- Threatening, corrupted, subterranean or dark areas are allowed as deliberate contrast, not as the default visual identity.
- Streaming, loading transitions, checkpoint rules, and zone persistence remain governed by gameplay specifications and migration acceptance criteria.

## 4. Combat and progression direction

The combat direction is **explicit, skill-led action combat**. It must be active, positional, readable and responsive. Encounters reward movement, timing, threat recognition and deliberate ability use rather than selecting an enemy and waiting for an automatic attack loop.

Approved principles:
- **Player-issued actions:** selection/hover is not permission to attack; attacks and skills require an explicit command.
- **Position and aim matter:** attacks resolve through authored spatial areas, directions, projectiles or explicit target contracts. Target-lock may be an optional convenience for suitable abilities, not the universal model.
- **Movement and combat coexist:** repositioning remains possible during combat. Per-skill movement, rooting, displacement, commitment and cancellation rules must be explicit.
- **Committed actions with feedback:** wind-up, active, recovery, interruption and cancellation rules are explicit per action.
- **Active defence:** responsive evade/dodge is a core expectation. Collision, movement, recovery and damage avoidance are explicitly modeled; do not assume invulnerability frames.
- **Readable threats:** enemy attacks communicate intent through timing, facing, telegraphs and impact feedback. Avoid unavoidable damage from unclear or off-screen presentation.
- **Skill-led identity:** skills provide differentiated patterns and behaviours, not only different damage values on a common auto-attack.
- **Composable stats:** action speed, movement speed, cooldowns, resource costs, damage and defensive effects remain distinct concepts.

Existing Phase 0–7 specifications describe gameplay contracts and acceptance intent. They were authored against the former Rust/Bevy implementation and must be translated to Godot/GDScript where they contain engine-specific instructions. Their gameplay requirements remain reference requirements unless superseded by a recorded decision. A phase is not considered ported or accepted merely because its former Rust implementation exists.

## 5. Visual direction

**Approved:** warm fantasy, stylized hand-painted 3D, presented through a 3D isometric camera.

- Painterly, authored-looking surfaces with intentional colour variation and material definition.
- Readable silhouettes and carefully controlled geometry; detailed without visual noise.
- Warm natural lighting, soft but legible shadows, atmospheric depth and restrained bloom.
- Vibrant environments, distinctive characters and monsters, and luminous magical effects.
- Equipment and loot communicate material, category and rarity clearly.
- Not photorealistic, not generic dark gothic fantasy, and not childish/cartoonish.

See [Visual Art Direction](ART_DIRECTION.md) for the palette, asset rules, benchmark scene and rendering constraints.

## 6. Content authoring and persistence

- Prefer data-driven definitions for items, enemies, skills, zones, encounters and progression.
- Use stable authored IDs; do not use scene instance IDs, NodePaths or array positions as persistent identity.
- Validate required content before it becomes playable. Invalid required data must fail with actionable diagnostics, not silently fall back.
- Save explicit, versioned data structures rather than serializing the live Godot scene tree.
- Preserve deterministic gameplay rules where the existing specifications require them.

## 7. Existing feature baseline

The previous Rust/Bevy project defined the following gameplay scope, which remains the migration reference pending Godot parity:
- Phase 0: project foundation and 3D interaction.
- Phase 1: player, camera and click-to-move navigation.
- Phase 2: combat and enemy foundation.
- Phase 3: explicit skill-led combat, spatial targeting, evade and enemy telegraphs.
- Phase 4: equipment, inventory, deterministic loot and save/load.
- Phase 5: attributes, XP/leveling, passive progression and persistence.
- Phase 6: connected zones, campaign objectives, encounters and checkpoints.
- Phase 7: boss encounter, crafting and replay systems.
- Phase 8: polish, optimization and release.

These phase labels describe the existing feature sequence, not current Godot implementation status. See [Godot Migration Plan](GODOT_MIGRATION_PLAN.md).

## 8. Explicitly undecided

Setting, narrative premise, factions, world lore, character classes/ascendancies, broader defense systems, skill acquisition/customization, expanded item slots/economy, additional campaign acts/bosses, controller/WASD alternatives, localization, audio identity, accessibility settings, and final camera/performance values remain open. Resolve them just in time for the phase that needs them.
