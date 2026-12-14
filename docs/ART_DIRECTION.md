# Project ARPG — Visual Art Direction

**Status:** Approved foundational direction  
**Last updated:** 2026-12-14

## 1. Identity

Project ARPG is a **warm-fantasy** action RPG. Its visual identity is the deliberate opposite of the dark gothic medieval identity used by the separate Ashes of the Damned project.

The target is **stylized hand-painted 3D**: beautiful, ancient, colourful, magical and alive, with enough material detail and environmental depth to feel grounded. It must not become photorealistic, generic dark gothic fantasy, or childish/cartoonish.

## 2. Presentation

- Fully 3D environments and characters.
- Fixed-angle isometric-style gameplay camera.
- Orthographic or near-orthographic projection is preferred; final choice is made in the Godot visual benchmark.
- Distinct silhouettes and controlled detail density.
- Hand-painted or hand-painted-looking albedo with intentional colour variation, edge accents and material separation.
- Geometry should be efficient and art-directed; visual richness should not rely on excessive polygon counts.
- Lighting supports readability first: warm key light, soft but legible shadows, atmospheric depth and restrained bloom.
- Combat telegraphs, projectiles, hit effects and loot must remain readable against the environment.

## 3. Environmental language

- **Forests:** lush foliage, layered greens, sunbeams, flowers, moss and clear streams.
- **Grasslands:** golden grasses, warm earth, wildflowers and distant blue-green hills.
- **Settlements:** welcoming timber, stone, warm roof colours, lived-in detail and inviting light.
- **Ancient ruins:** weathered pale stone, overgrown carvings, luminous plants and traces of lost magic.
- **Dungeons:** mysterious, atmospheric and dangerous; local darkness should contrast with the brighter world.
- **Magical locations:** luminous structures, unusual plants, coloured light and carefully controlled visual effects.

## 4. Character, enemy and item language

- Characters: readable heroic silhouettes, practical adventurer clothing, layered materials, painted armour and restrained gold/colour accents.
- Enemies: clear size, shape and threat language; distinctive forms readable at gameplay camera distance.
- Bosses: mythical and imposing rather than uniformly grotesque or horror-coded.
- Equipment: material identity should be obvious (steel, leather, cloth, wood, stone, crystal).
- Rarity: use controlled colour/value accents and optional restrained VFX; never rely on colour alone for accessibility.
- Magic: luminous, colourful elemental and arcane effects with clear origin, direction, impact and duration.

## 5. Initial palette references

| Role | Name | Hex |
|---|---|---|
| Sunlight | Golden sun | #DDAF65 |
| Foliage | Forest green | #789B59 |
| Sky/water | Sky blue | #77AFC0 |
| Warm accents | Terracotta | #C9784D |
| Neutral light | Warm ivory | #E5D7B7 |
| Arcane accent | Arcane violet | #7963A8 |
| Ancient metal | Ancient gold | #B9A35D |
| Earth/material | Earth brown | #665443 |

These colours are a starting palette, not hard-coded material requirements. Maintain contrast, hue variation and biome-specific flexibility.

## 6. Material and asset rules

- Prefer painted albedo detail over noisy procedural surface effects.
- Keep roughness/material response stylized and consistent; avoid physically realistic gloss everywhere.
- Use normal/roughness/metallic maps only where they materially improve readability and remain within the VRAM budget.
- Avoid tiny high-frequency details that disappear at the intended camera distance.
- Test assets under actual game lighting and camera, not only in a modelling viewport.
- Export engine-ready assets as GLB/glTF from Blender; retain source project files and provenance.
- Every generated or sourced asset needs provenance, model/node/license details and an approval state before integration.
- AssetGen may support generation and transfer, but is not a runtime dependency and must not be duplicated inside the game.

## 7. First visual benchmark

Build this scene before committing to broad production asset creation:
1. A compact forest clearing with terrain, grass, flowers, trees, rocks, a stream and a small ancient stone feature.
2. One player placeholder with a readable silhouette and simple idle/movement animation.
3. One enemy placeholder with a distinct silhouette and readable attack telegraph.
4. One basic attack and one magical ability.
5. The intended isometric camera, warm key light, soft shadows, atmospheric depth and restrained post-processing.

Evaluate style consistency, visual warmth, character/enemy/telegraph readability at gameplay zoom, ground/prop/material readability, navigation clarity, performance and VRAM on the GTX 970 4 GB target, and whether the style remains attractive without expensive post-processing.

The benchmark is a decision gate. Do not begin large-scale environment production until its visual direction and technical settings are approved.

## 8. Relationship to Ashes of the Damned

The projects may use compatible neutral interchange formats and shared tools, but they must retain separate visual identities, asset registers and approval decisions. Do not reuse gothic assets or dark-fantasy visual rules as the default for Project ARPG. Do not duplicate the AssetGen pipeline; consume approved outputs through ordinary files.
