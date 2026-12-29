# M1 Procedural Benchmark — Initial Capture

**Date:** 2026-12-15
**Engine:** Godot 4.7.2 Standard (4.7.2.stable.official.ed1daf0bf)
**GPU:** NVIDIA GeForce GTX 970 4 GB
**Renderer:** Vulkan 1.4 / Forward+
**Capture:** 1280 × 720
**Scene:** godot/scenes/world/benchmark_forest.tscn
**Image:** m1-procedural-benchmark-gtx970.png

## Initial observed metrics

Captured after a 2.4-second warm-up using an engine-level viewport image capture.

| Metric | Observed |
|---|---:|
| FPS at capture | 100 |
| Video memory reported by Godot | 96,284,928 bytes (~91.8 MiB) |
| Render objects | 431 |
| Draw calls | 225 |
| Primitives | 30,370 |

Capture SHA-256: `c0bbb4fa09e2c413629c94d16632bb7e1f97ad6b3353afaa09ba7e39786d3792`.

The headless M1 runtime smoke test passed: simulated D movement displaced the player 3.39 world units; Space melee plus Q arcane bolt reduced guardian health to 50.0. The test reports zero failures.

This is a short, single-run observation, not a sustained benchmark. The 100 FPS result may be affected by the display/compositor frame cap. No 1% low, frametime distribution, GPU utilization under extended play, or system-wide memory measurement has yet been collected.

## Current implementation

- Deterministic procedural terrain base and meadow surface.
- MultiMesh grass tufts and procedural wildflowers.
- Eight clustered-canopy trees with trunks and branches.
- Curved stream ribbon and water highlights.
- Ancient stone waygate, paving and scattered rocks.
- CharacterBody3D player with WASD movement.
- Moss Guardian with a visible ground attack telegraph.
- Space melee strike and Q arcane projectile.
- Orthographic camera follow and benchmark HUD.

## Known limitations / next iteration

- Geometry is intentionally temporary low-poly placeholder art; no hand-painted texture assets exist yet.
- Terrain surface shading and vegetation density need artistic review.
- Directional shadows are currently disabled because the first pass produced distracting dithered shadow artefacts. Reintroduce shadows only after quality tuning.
- The stream, foliage and ruins need silhouette/material refinement.
- Enemy AI is a timed telegraph/attack demonstration, not the migrated combat state machine.
- Melee and spell damage are benchmark-only local behavior, not authoritative domain combat.
- The short FPS reading is not a final performance sign-off.

**Initial capture status:** Superseded by the accepted refinement pass below. The initial capture was a baseline only; it is not the final M1 acceptance state.


## Procedural refinement pass (2026-12-15)

**Image:** `m1-procedural-refinement-gtx970.png`
**SHA-256:** `e4a11d656a32c47cfc2654d851672ef7913e177eac26e825be612f9810884b43`

The first visual refinement remains intentionally geometry-only and deterministic:

- Added 90 low-profile meadow colour/detail patches through one MultiMesh batch, with per-instance colour variation.
- Enabled vertex colours on the grass material so the existing blade mesh displays its three authored green tones.
- Added root flares and a wider, more irregular seven-cluster canopy to each tree, plus small foliage highlight clusters.
- Added waygate footing blocks, inset stone trim and restrained moss patches.
- Reduced rock mesh radial/ring resolution to create more varied faceted silhouettes without adding texture assets.

### Refined capture metrics

| Metric | Initial capture | Refined capture |
|---|---:|---:|
| FPS at capture | 100 | 100 |
| Video memory reported by Godot | 96,284,928 bytes | 96,310,048 bytes |
| Render objects | 431 | 481 |
| Draw calls | 225 | 275 |
| Primitives | 30,370 | 36,236 |

The refined capture was produced on the native GTX 970 Vulkan Forward+ renderer at 1280×720 after a 2.4-second warm-up. The additional 50 draw calls are expected from extra tree/ruin detail; the meadow patch batch itself is a single MultiMesh draw. These remain short single-run observations, not sustained performance certification.

The M1 smoke test now also checks for the meadow detail MultiMesh, its bounded instance count, and vertex-colour use by grass. It passed with zero failures. Movement and combat smoke checks remain intact.

The pass improves shape variation and colour breakup. The result remains low-poly procedural placeholder art rather than hand-painted production art. Hand-painted materials, production meshes, foliage texture detail, character art, animation and final lighting remain deferred until later production work, as agreed.


## M1 acceptance record (2026-12-15)

**Milestone state: ACCEPTED — playable migration test runtime.** The user reviewed the refined benchmark in the running game and explicitly accepted its quality as sufficient for migration testing. This acceptance closes M1 within its agreed scope.

Acceptance evidence:

- Refined native GTX 970 / Vulkan Forward+ capture at 1280×720: `m1-procedural-refinement-gtx970.png`.
- Refined benchmark smoke test passed: scene composition, movement, melee, spell damage, meadow MultiMesh and grass vertex-colour checks; zero failures.
- Follow-up verification on 2026-12-16: Godot 4.7.2; domain suite 50 assertions/0 failures; M1 smoke test 0 failures (movement 3.30 world units; enemy health 100.0 to 50.0); headless editor import exit 0; headless main-scene startup exit 0.
- User acceptance: refined low-poly procedural benchmark accepted as the migration test runtime on 2026-12-15.

**Explicitly outside M1 acceptance:** production-quality hand-painted art, final renderer selection, sustained performance certification, 1% low/frametime analysis, and 1080p/60 FPS certification. The 100 FPS capture is a short observation and must not be represented as a sustained result. These items remain deferred; they do not leave M1 in progress.


## Follow-up native performance observation (2026-12-29)

The user-reported native gameplay screenshot showed the on-screen FPS reading pegged at **100 FPS**. This is consistent with both recorded M1 GTX 970 / Vulkan Forward+ captures, which also reported 100 FPS at 1280×720 before and after the procedural refinement. The evidence therefore supports the statement that the benchmark reached its apparent 100 FPS ceiling on the GTX 970; performance should not be described as wholly unverified.

This screenshot observation does not establish how long the frame rate remained at the ceiling, nor does it provide a frametime distribution, 1% lows, GPU utilization, or a 1080p result. Extended profiling in representative multi-zone gameplay remains a separate performance-certification task. Renderer selection also remains open; the existing 100 FPS observations are for Vulkan 1.4 / Forward+ only.
