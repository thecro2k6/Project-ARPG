# World Concept v0.1 — Eldermere

**Status:** Working concept; geography and campaign placement are provisional.  
**Scope:** World-building reference for Project-ARPG. This document does not authorize implementation of all regions or establish final campaign canon.  
**Art direction:** Warm, sophisticated hand-painted fantasy; lush natural environments, ancient architecture, restrained magical accents, and clear regional visual identities.

## 1. Concept summary

Eldermere is a single principal continent surrounded by ocean, with smaller islands and coastal archipelagos. The concept map establishes eight visually distinct regions connected by land corridors, mountain passes, rivers, roads, and coastal routes.

The generated map is a visual layout reference. Its illustration is not a precise geographic or navigational source: exact coastlines, distances, boundaries, elevations, watersheds, and route geometry must be resolved during world-layout design.

## 2. Regional arrangement

Use north at the top. The following placements describe the current concept, not surveyed coordinates.

| Region | Approximate placement | Primary identity |
|---|---|---|
| Sunspire Highlands | North | Snow-capped mountains, alpine valleys, waterfalls, mountain keeps and temples |
| Verdant Heartlands | Northwest to west-central | Meadows, golden grasslands, forests, rivers, farmland, villages and the principal ancient capital |
| Elderwood | North-central to east-central | Primordial forest, giant trees, forgotten shrines, magical clearings and overgrown ruins |
| Ashen Expanse | Northeast to east | Volcanic terrain, obsidian formations, ash fields, dormant craters and ruins of an ancient civilisation |
| Golden Reach | East-central to southeast | Fertile plains, vineyards, terracotta-roofed settlements, rivers and major trade corridors |
| Shattered Coast | West and southwest perimeter | Limestone cliffs, ports, coastal villages, sea caves, lighthouses and offshore islands |
| Forgotten Marches | Southwest to south-central | Wetlands, misty marshes, abandoned roads, ruined fortresses and overgrown settlements |
| Crystal Basin | Southern interior | Mineral-blue lakes, crystal formations, mountain-fed water and ancient sanctuaries |

### Regional design briefs

#### 01 — Sunspire Highlands
A major northern mountain system. Use ridgelines and high passes to create strong geographic boundaries without making the region completely inaccessible. Include snowfields, alpine meadows, waterfalls, caves, fortified passes and isolated mountain settlements.

#### 02 — Verdant Heartlands
The most approachable and settled landscape. Broad meadows, mixed woodland, grasslands, rivers and fertile valleys support villages, farms, roads and the principal ancient capital. This is the current candidate for the opening campaign territory.

#### 03 — Elderwood
A large, old forest with a distinct internal identity: dense canopy, giant ancient trees, mossy stonework, hidden clearings, shrines and ruins. Magical illumination should be selective and atmospheric rather than making the whole forest glow.

#### 04 — Golden Reach
A productive agricultural and trade region. Its rivers, plains, vineyards, roads and fortified towns make it a natural centre for commerce, crafting supply chains and regional politics.

#### 05 — Ashen Expanse
A volcanic and geologically unstable region of dark stone, ash, dormant craters and exposed ancient structures. Preserve strong visual contrast with the warm green regions; reserve the most hostile areas for deliberate high-risk exploration.

#### 06 — Shattered Coast
A broken western coastline with cliffs, coves, ports, lighthouses, sea caves and islands. Coastal settlements should follow sheltered harbours and viable landing sites.

#### 07 — Forgotten Marches
A low-lying wetland transition between the western coast and southern interior. Include marsh channels, raised roads, ruins, abandoned fortifications and areas reclaimed by vegetation.

#### 08 — Crystal Basin
A secluded southern interior basin defined by clear blue water, mineral formations and surrounding high ground. Its drainage and water source must be reconciled with the continent's larger watershed model.

## 3. Proposed regional connectivity

The following undirected adjacency graph is the working land-route model. It records which regions may share a traversable boundary or corridor; it does not imply a direct road, safe passage, or unrestricted campaign access.

| Region | Proposed land neighbours |
|---|---|
| Sunspire Highlands | Verdant Heartlands, Elderwood, Ashen Expanse |
| Verdant Heartlands | Sunspire Highlands, Elderwood, Shattered Coast, Golden Reach |
| Elderwood | Sunspire Highlands, Verdant Heartlands, Ashen Expanse, Golden Reach |
| Ashen Expanse | Sunspire Highlands, Elderwood, Golden Reach |
| Golden Reach | Verdant Heartlands, Elderwood, Ashen Expanse, Forgotten Marches, Crystal Basin |
| Shattered Coast | Verdant Heartlands, Forgotten Marches |
| Forgotten Marches | Shattered Coast, Golden Reach, Crystal Basin |
| Crystal Basin | Golden Reach, Forgotten Marches |

Sea travel may later connect coastal ports and islands. Do not create a sea route merely because two places are visually close on the concept image.

## 4. Major geographic systems to define

Before zone production, establish these systems on a single authoritative geographic layout:

1. **Mountain chains and passes:** define the main Sunspire ridge, subsidiary ranges, traversable passes, and the volcanic high ground of the Ashen Expanse.
2. **Watersheds:** rivers should originate in high ground, follow plausible downhill courses, join tributaries, feed lakes or wetlands, and ultimately reach the sea unless an explicitly designed endorheic basin is intended.
3. **Crystal Basin drainage:** decide whether the basin is closed, spring-fed, or has an outlet. Its water system must not contradict surrounding elevations.
4. **Coastline and harbours:** distinguish exposed cliffs from sheltered bays, navigable inlets and viable port locations.
5. **Regional transitions:** define ecological transition belts rather than drawing every regional border as an abrupt biome wall.
6. **Trade corridors:** connect settlements through viable river crossings, passes, bridges and roads. Roads should respect terrain and settlement logic.

## 5. Settlement and landmark placement rules

Place settlements according to geography and function:

- The principal capital belongs near a major river bend or confluence, with defensible terrain and access to fertile land and trade routes.
- Market towns should sit at route junctions, river crossings or productive agricultural centres.
- Coastal ports should occupy sheltered harbours rather than exposed cliff faces.
- Mountain keeps should control passes, valleys or strategic approaches.
- Villages should be supported by nearby water, arable land, woodland or another credible resource base.
- Ruins and sanctuaries should have a deliberate historical or geographic reason for their location.
- Dungeons should be represented as points of interest within zones, not automatically treated as separate regions.

Names such as **Greenhaven**, **Riverlands**, **Old Forest Road** and **Ancient Capital** are placeholder examples only. They are not approved canonical location names.

## 6. Provisional campaign progression

Geographic connectivity and campaign progression are separate systems. A region can be physically reachable while containing dangerous encounters or gated objectives. Avoid blanket level locks where route risk, quest state, equipment checks or optional paths can achieve the intended pacing.

Suggested broad sequence for discussion:

| Campaign band | Candidate regions | Intended experience |
|---|---|---|
| Early | Verdant Heartlands | Onboarding, core combat, first settlements and exploration |
| Early–mid | Shattered Coast, Golden Reach | Trade, factions, broader travel and enemy variety |
| Mid | Elderwood, Forgotten Marches | Ancient mysteries, hidden routes and more demanding dungeons |
| Late | Sunspire Highlands, Crystal Basin | Dangerous exploration, major discoveries and rare resources |
| Endgame candidate | Ashen Expanse | Ancient civilisation, high-risk encounters and major confrontation |

This is a pacing proposal only. It is not a final level-range specification, quest order, or mandatory unlock sequence.

## 7. World-data structure for the Godot implementation

Keep the authored world model independent of scene-tree layout and runtime loading mechanics.

Recommended logical hierarchy:

```text
World
├── Regions
│   ├── Region definition
│   ├── Region connections
│   ├── Zone references
│   └── Regional content references
└── Zones
    ├── Zone definition
    ├── Entry and exit connections
    ├── Points of interest
    ├── Encounter references
    └── Environment and audio references
```

Each region should eventually have:

- Stable region ID and display name.
- Biome and environmental specification.
- Zone membership and boundary references.
- Explicit region connection records.
- Encounter, enemy and resource catalogue references.
- Quest, landmark and point-of-interest references.
- Music and environmental-audio references.

Each zone should be independently addressable and loadable. Do not make one enormous scene per region. Use small cohesive scenes and authored data resources, with explicit IDs and validation. Runtime streaming and scene composition should be designed after zone size and memory requirements are understood.

## 8. Visual and environmental direction

Maintain the approved Project-ARPG warm-fantasy identity:

- Forest green, warm ivory, golden ochre, muted turquoise, terracotta, earthy brown and restrained arcane violet.
- Stylized hand-painted 3D environments with readable silhouettes and material definition.
- Ancient, beautiful and mysterious spaces; not childish, cartoonish or photorealistic.
- Lush and welcoming landscapes as the baseline, with corrupted, volcanic and dangerous spaces used as deliberate contrast.
- Regional consistency across terrain, vegetation, architecture, props, lighting and VFX.

The concept map is for geographical and artistic guidance. It is not an in-game map texture, final terrain heightmap, navigation mesh, zone boundary file or production asset.

## 9. Decisions still open

The following must be resolved before this concept becomes authoritative geography:

- Exact continent outline, scale, orientation and regional boundary geometry.
- Mountain ridge topology, elevations and pass locations.
- River sources, tributaries, lake levels, wetlands and coastal outlets.
- Exact location and name of the capital and major settlements.
- Whether the Crystal Basin is closed or has an outlet.
- Exact land and sea routes, bridges, ferries and travel constraints.
- Zone count, zone dimensions, loading boundaries and points of interest.
- Campaign chronology, level ranges, quest dependencies and optional access.
- Canonical names for unnamed cities, villages, dungeons and landmarks.

## 10. Acceptance and change control

This document records **World Concept v0.1 — working layout**. It is a design reference, not a final world specification.

Do not silently convert inferred map details into canon. Changes to region placement, adjacency, major watersheds or campaign progression should be recorded in a subsequent version. The next design deliverable should be a geographically coherent regional layout with boundaries, mountain passes, watersheds, settlements and route corridors before individual zone production begins.
