# Project Charter

**Status:** Approved baseline  
**Project:** Project ARPG  
**Last updated:** 2026-12-11

## 1. Vision

Build a polished, single-player, 3D dark-fantasy action role-playing game centered on responsive combat, meaningful character builds, itemization, exploration, and replayable progression. The game should capture the appeal of deep loot-driven ARPG systems without attempting to reproduce the production scale of a large studio title.

## 2. Product identity

| Attribute | Baseline |
|---|---|
| Genre | Action role-playing game |
| Player mode | Single-player |
| Camera | 3D fixed-angle isometric-style camera |
| Controls | Cursor-directed click-to-move with continuous retargeting while held |
| Visual direction | Realistic dark fantasy |
| World structure | Handcrafted, connected zones; not an open world |
| Game engine | Bevy |
| Primary implementation language | Rust |
| Initial development platform | PC, with Linux as an explicit development target |
| Working title | Project ARPG |

These are project-owned design decisions. The game uses original assets, story, interface, terminology, and content.

## 3. Design pillars

1. **Combat readability and responsiveness.** Player input, enemy intent, hit feedback, damage, and status effects must be understandable.
2. **Build expression.** Character progression and skill/item combinations should enable materially different play styles.
3. **Meaningful itemization.** Loot should create interesting decisions rather than merely increasing item level.
4. **Handcrafted exploration.** Connected zones should have authored identity, landmarks, encounters, and navigational flow.
5. **Indie-scale execution.** Build a small complete vertical slice before expanding content or systemic breadth.
6. **Data-driven iteration.** Content should be authored and validated as data wherever practical, rather than requiring code changes for every balance/content adjustment.

## 4. Scope principles

The initial goal is a coherent single-player game, not an online service. Multiplayer, authoritative servers, trading, matchmaking, live operations, and always-online requirements are out of scope unless explicitly approved later.

The project should prioritize one polished gameplay loop over a broad but unfinished feature list. Systems should be designed for extension, but speculative abstractions must not delay playable milestones.

## 5. Initial technical constraints

- Bevy is the game runtime and ECS framework.
- Rust is the primary game implementation language.
- The game workspace belongs under `/game`; the existing root workbench remains separate.
- Domain rules should be testable without launching Bevy wherever practical.
- Content should use stable identifiers and validated data formats.
- Save files must be versioned and must not serialize the live Bevy ECS world directly.
- The workbench may support prototyping and content authoring, but the Bevy runtime is authoritative for shipped gameplay.

## 6. Initial performance intent

The first performance target is 1080p at approximately 60 frames per second on a modest PC, with a GTX 970-class GPU (4 GB VRAM) used as an initial constraint reference. This is a target for profiling, not a guarantee or a hard acceptance criterion until representative scenes and test hardware are defined.

Initial content budgets should favor controlled shadow-casting lights, restrained particle counts, sensible texture sizes (often 1K where sufficient), efficient materials, and bounded simultaneous enemy counts. Actual budgets must be established through profiling.

## 7. Non-goals for the foundation phase

The foundation phase does not include a full player controller, combat, enemy AI, skills, inventory, loot, passive progression, campaign content, boss encounters, crafting, or endgame systems. These belong to later phases and must not be smuggled into foundation work.

## 8. Success definition

The project succeeds when it delivers a stable, enjoyable single-player ARPG with a complete core loop, coherent progression, distinctive handcrafted zones, reliable save/load, and performance appropriate to its supported hardware. Milestone success is measured by working, testable outcomes—not by code volume or the number of planned systems.
