# Project Charter

**Status:** Approved baseline — engine and visual direction revised 2026-12-14  
**Project:** Project ARPG  
**Last updated:** 2026-12-14

## 1. Vision

Build a polished, single-player, 3D action role-playing game centered on responsive, deliberate combat, meaningful character builds, itemization, exploration, and replayable progression. Project ARPG has a **warm-fantasy** identity: a beautiful, ancient, colourful and mysterious world with warmth and life, contrasted against dangerous places and formidable enemies. The presentation is stylized hand-painted 3D, not photorealistic and not childish/cartoonish.

## 2. Product identity

| Attribute | Approved direction |
|---|---|
| Genre | Single-player action role-playing game |
| Presentation | Fully 3D, fixed-angle isometric gameplay |
| Camera | Orthographic or near-orthographic isometric-style camera; final projection tuned in the visual benchmark |
| Controls | Cursor-directed click-to-move baseline; explicit player-issued combat actions |
| Visual direction | Warm fantasy, stylized hand-painted 3D |
| World structure | Handcrafted, connected zones; not an open world |
| Engine | Godot 4.7 |
| Primary implementation language | GDScript 2.0, statically typed by default |
| Initial platform | PC; Linux remains a development target |
| Performance reference | GTX 970 4 GB VRAM and 16 GB system RAM; provisional 1080p/60 FPS target |
| Working title | Project ARPG |

These are project-owned design decisions. The game uses original assets, story, interface, terminology, and content.

## 3. Design pillars

1. **Combat readability and responsiveness.** Player input, enemy intent, hit feedback, damage, and status effects must be understandable.
2. **Build expression.** Character progression and skill/item combinations should enable materially different play styles.
3. **Meaningful itemization.** Loot should create interesting decisions rather than merely increasing item level.
4. **Warm-fantasy exploration.** Lush landscapes, welcoming settlements, ancient places, magical phenomena, and carefully contrasted danger.
5. **Hand-painted visual cohesion.** Models, textures, lighting, animation, VFX, UI, and environments must support one coherent art direction.
6. **Indie-scale execution.** Build a small complete vertical slice before expanding content or systemic breadth.
7. **Data-driven iteration.** Content should be authored and validated as data wherever practical.

## 4. Scope principles

The initial goal is a coherent single-player game, not an online service. Multiplayer, authoritative servers, trading, matchmaking, live operations, and always-online requirements are out of scope unless explicitly approved later.

Prioritize one polished gameplay loop over a broad but unfinished feature list. Systems should be designed for extension, but speculative abstractions must not delay playable milestones.

## 5. Technical constraints

- Godot 4.7 is the target engine; GDScript 2.0 is the primary game language. Do not introduce the .NET/C# edition as a project requirement.
- Use static typing, explicit contracts, small cohesive scripts, and clear separation of domain logic from scene/runtime code.
- Godot scenes/nodes own presentation, scene lifecycle, input routing, and engine integration. Reusable domain rules should remain testable without a running rendered scene wherever practical.
- Use Godot-native resources for authored game data where appropriate, with stable IDs and validation.
- Save explicit, versioned data transfer objects; never serialize the live scene tree as the save format.
- Blender and GLB/glTF are the 3D asset interchange path. ComfyUI may assist concept and texture creation. AssetGen remains a separate, engine-neutral generation/transfer/provenance tool; the game must not depend on it at runtime.
- The existing Rust/Bevy implementation is retained as a historical/reference implementation during migration. It is not the target runtime and must not be expanded as the primary implementation. Do not delete it until parity, data migration, and archival requirements are reviewed.
- The root React/TypeScript/Three.js workbench's future disposition is **not yet decided**. Do not silently merge it into Godot or delete it.

## 6. Performance intent

Use the GTX 970 4 GB / 16 GB system RAM configuration as an important low-end development constraint. A 1080p/60 FPS target is provisional and must be measured in representative scenes. Prefer quality through art direction, composition, painted textures, controlled lighting and efficient geometry—not expensive rendering features or excessive asset complexity. Establish texture, material, shadow, particle, draw-call and active-entity budgets through profiling.

## 7. Success definition

The project succeeds when it delivers a stable, enjoyable single-player ARPG with a complete core loop, coherent progression, distinctive handcrafted zones, reliable save/load, a consistent warm-fantasy art identity, and performance appropriate to its supported hardware. Milestones are measured by working, testable outcomes—not code volume or planned systems.

## 8. Related source documents

- [Game Design Baseline](GAME_DESIGN.md)
- [Technical Architecture](ARCHITECTURE.md)
- [Decision Log](DECISIONS.md)
- [Godot Migration Plan](GODOT_MIGRATION_PLAN.md)
- [Visual Art Direction](ART_DIRECTION.md)
- [Development Roadmap](ROADMAP.md)
