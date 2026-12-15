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

**Milestone state:** M1 in progress. Visual approval and sustained performance review remain outstanding.
