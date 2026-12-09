# Game Design Baseline

**Status:** Baseline; details intentionally incomplete  
**Last updated:** 2026-12-09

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

The intended genre direction includes action combat, character builds, skills, equipment, loot, and progression. Exact rules—including attributes, resource model, damage types, defenses, skill targeting, cooldowns, support interactions, affix pools, rarity tiers, passive progression, and death penalties—are not yet locked.

Do not infer exact mechanics from Path of Exile or another reference game. Any adopted mechanic must be described in this project's own terms, evaluated for scope, and recorded in the decision log when it materially constrains architecture or gameplay.

## 5. Visual and audio direction

- Visual target: realistic dark fantasy.
- Environment and character art should support silhouette readability and combat clarity.
- Effects should communicate impact and state without overwhelming the screen.
- The project must use original, licensed, or otherwise legally usable assets and audio.
- Exact art bible, palette, animation standards, sound direction, and accessibility settings are future deliverables.

## 6. Content authoring

Prefer data-driven definitions for items, enemies, skills, zones, and other tunable content. Data formats, schemas, stable IDs, validation rules, and runtime loading behavior are defined in [Architecture](ARCHITECTURE.md). Invalid content should fail validation with actionable diagnostics rather than silently producing undefined gameplay.

## 7. Explicitly undecided

The following are open design decisions, not omissions to be filled by implementation agents:
- Setting, narrative premise, factions, and world lore.
- Character classes or classless starting model.
- Attributes, resources, damage and defense model.
- Skill acquisition, skill customization, and support mechanics.
- Item slots, rarity, affixes, crafting, and loot distribution.
- Passive progression structure.
- Enemy families, AI archetypes, bosses, and encounter density.
- Zone count, campaign length, difficulty model, and endgame.
- UI/UX, accessibility, controller support, and localization.
- Audio identity and final art direction details.

Open decisions should be resolved just in time for the phase that needs them. Avoid prematurely designing systems that are many milestones away.
