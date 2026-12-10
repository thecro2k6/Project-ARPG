# Game Design Baseline

**Status:** Baseline; details intentionally incomplete  
**Last updated:** 2026-12-10

This document records approved high-level design constraints. It is not a complete game design document. Unspecified mechanics remain open questions and must not be invented as if already approved.

## 1. Player experience

The player controls one character in a single-player dark-fantasy world. The core experience is expected to combine:
- Navigating authored environments.
- Fighting groups of enemies and significant bosses.
- Acquiring equipment and other rewards.
- Improving a character through skills, items, and longer-term progression.
- Unlocking and traversing connected zones.

## 2. Camera and controls

- The game is fully 3D.
- The camera uses a fixed-angle isometric-style perspective.
- Movement is click-to-move.
- The camera should maintain a consistent gameplay framing and prioritize combat readability.
- Camera rotation, zoom range, occlusion handling, and exact projection type remain to be specified during the movement/camera phase.

## 3. World and level structure

- The world is composed of handcrafted zones connected through authored transitions.
- It is not a seamless open world.
- Zones should be designed around clear traversal routes, combat spaces, landmarks, and intentional encounter placement.
- Streaming, loading transitions, checkpoint rules, and zone persistence remain future design decisions.

## 4. Combat and progression direction

The combat direction is **Path of Exile 2-inspired action combat**, interpreted as Project ARPG's own design rather than a literal recreation. The intended combat feel is active, positional, skill-led, readable, and responsive. Combat must reward movement, timing, threat recognition, and deliberate ability use rather than reducing encounters to selecting an enemy and waiting for an automatic attack loop.

Approved high-level principles:
- **Player-issued actions:** selecting or hovering an enemy is not itself permission to attack. Attacks and skills require an explicit player action/skill command.
- **Position and aim matter:** attacks resolve against authored spatial areas, directions, projectiles, or explicitly selected targets according to each skill. Target-lock may exist as an optional convenience for suitable abilities, but must not be the universal combat model.
- **Movement and combat coexist:** the player must be able to reposition during combat. Whether a specific skill permits movement, roots the player, moves the player, or commits them to an animation is defined by that skill.
- **Committed actions with clear feedback:** wind-up, active, recovery, interruption, and cancellation rules must be explicit per action. Do not make every attack instantly cancellable, nor impose one global lock on all skills.
- **Active defence:** a responsive dodge/evade action is a core combat expectation. Its movement, collision, recovery, and any damage-avoidance rules must be explicitly modeled and tested; do not assume invulnerability frames.
- **Readable threats:** enemy attacks should communicate intent through timing, facing, telegraphs, and impact feedback. Avoid unavoidable damage caused by unclear or off-screen attack presentation.
- **Skill-led combat identity:** the skill system must support differentiated attack patterns and behaviours, not merely different damage values on the same auto-attack loop.
- **Combat stats remain composable:** action speed, movement speed, cooldowns, resource costs, damage, and defensive effects must remain distinct concepts with explicit interactions.

The current control baseline remains click-to-move. Combat actions must use separate, unambiguous input intents; this decision does not silently introduce WASD movement or controller bindings. Input remapping and alternate movement schemes remain future design decisions.

The initial Phase 3 action-combat slice (explicit input intents, four differentiated skills including active Evade without i-frames, per-phase movement/cancellation policies, and readable non-homing enemy telegraphs) is specified in [Phase 3 Specification](phase-3/PHASE_3_SPEC.md). Broader weapon combos, full resource/flask loops, damage/defence matrices, status ailments, and support/modifier interactions remain to be specified in their relevant future phases. Reference mechanics must be expressed in Project ARPG terms and independently balanced. Do not copy proprietary values, assets, names, or implementation details.

## 5. Visual and audio direction

- Visual target: realistic dark fantasy.
- Environment and character art should support silhouette readability and combat clarity.
- Effects should communicate impact and state without overwhelming the screen.
- The project must use original, licensed, or otherwise legally usable assets and audio.
- Exact art bible, palette, animation standards, sound direction, and accessibility settings are future deliverables.

## 6. Content authoring

Prefer data-driven definitions for items, enemies, skills, zones, and other tunable content. Data formats, schemas, stable IDs, validation rules, and runtime loading behavior are defined in [Architecture](ARCHITECTURE.md). Invalid content should fail validation with actionable diagnostics rather than silently producing undefined gameplay.

## 7. Explicitly undecided

The Phase 4 equipment, inventory, and loot vertical slice establishes `Weapon`, `Armor`, and `Trinket` slots, `Normal`/`Magic`/`Rare` rarities, a bounded `5` stat modifiers (`FlatStrikeDamage`, `PercentStrikeDamage`, `MaxHealthBonus`, `MovementSpeedPercent`, `ActionSpeedPercent`), a fixed `20`-slot inventory, deterministic weighted loot tables, and explicit comparison/equip/save flows in [Phase 4 Specification](phase-4/PHASE_4_SPEC.md).

The Phase 5 character progression vertical slice establishes bounded leveling (`Level 1..=10`), combat XP rewards, three core attributes (`Might`, `Vitality`, `Agility`), a `7`-node connected data-driven passive skill DAG (`assets/data/passives/*.ron`), point-preserving refund/respec rules, interactive `[P]` progression UI, and `SaveFileV2` (with `SaveFileV1 -> SaveFileV2` migration) in [Phase 5 Specification](phase-5/PHASE_5_SPEC.md).

The following remain open design decisions for future phases, not omissions to be filled by implementation agents:
- Setting, narrative premise, factions, and world lore.
- Character classes or classless starting model.
- Broader defense matrices (armour, evasion, resistances, status ailments), endgame/paragon scaling beyond Level 10, and multi-branch/class passive trees.
- Skill acquisition, skill customization, and support gems.
- Expanded item slots (helm, boots, gloves, belt, amulet), vendor economy, stash tabs, advanced crafting/rerolling, and loot filters.
- Additional enemy families and bosses beyond the Phase 7 Obsidian Warden, plus broader multi-zone campaign pacing.
- Controller/WASD movement alternatives, localization, audio identity, and final art direction details.

Phase 7 establishes one three-phase Obsidian Warden boss, a deterministic Temper Equipment recipe (Normal→Magic for 2 Ashen Shards; Magic→Rare for 3), and a replayable Echo challenge costing 1 Ashen Shard per run. Echo rewards dedicated loot but no XP or campaign progression. Its full contract is in [Phase 7 Specification](phase-7/PHASE_7_SPEC.md); values remain provisional pending native balance testing.

Open decisions should be resolved just in time for the phase that needs them. Avoid prematurely designing systems that are many milestones away.


### Crafting station

The Wayfarer's Anvil is located in the Ashen Courtyard at the authored `loc.crafting_anvil` trigger. After clearing the courtyard vanguard, move within its interaction radius and press [C]. The inventory/equipment panel exposes **Temper Selected** for the currently selected equipment item. Crafting requests are revalidated against station proximity, campaign progression, and player life state by the authoritative runtime.
