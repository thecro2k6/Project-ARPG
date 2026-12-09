import * as THREE from 'three';

export interface MaterialPalette {
  stoneDark: THREE.MeshStandardMaterial;
  stoneTrim: THREE.MeshStandardMaterial;
  forgedIron: THREE.MeshStandardMaterial;
  agedBronze: THREE.MeshStandardMaterial;
  obsidianCrystal: THREE.MeshPhysicalMaterial;
  emberCore: THREE.MeshStandardMaterial;
  contactShadow: THREE.MeshBasicMaterial;
}

function addContactShadow(
  parent: THREE.Group,
  radius: number,
  material: THREE.MeshBasicMaterial,
): void {
  const shadow = new THREE.Mesh(new THREE.PlaneGeometry(radius * 2, radius * 2), material);
  shadow.rotation.x = -Math.PI / 2;
  shadow.position.y = 0.012;
  shadow.renderOrder = 1;
  parent.add(shadow);
}

/**
 * Composite 6-part Scene Origin Astrolabe Plinth marking world coordinate (0, 0, 0).
 * Bottom-center pivot sits flush on y = 0.
 */
export function createOriginMonument(palette: MaterialPalette): THREE.Group {
  const group = new THREE.Group();
  group.name = 'OriginMonument';

  addContactShadow(group, 2.5, palette.contactShadow);

  // 1. Wide octagonal base step
  const baseStep = new THREE.Mesh(
    new THREE.CylinderGeometry(1.65, 1.85, 0.18, 8),
    palette.stoneDark,
  );
  baseStep.position.y = 0.09;
  baseStep.castShadow = true;
  baseStep.receiveShadow = true;
  group.add(baseStep);

  // 2. Inner raised dais
  const upperDais = new THREE.Mesh(
    new THREE.CylinderGeometry(1.12, 1.32, 0.16, 8),
    palette.stoneTrim,
  );
  upperDais.position.y = 0.26;
  upperDais.castShadow = true;
  upperDais.receiveShadow = true;
  group.add(upperDais);

  // 3. Bronze astrolabe compass ring inset
  const bronzeRing = new THREE.Mesh(
    new THREE.TorusGeometry(0.95, 0.045, 12, 32),
    palette.agedBronze,
  );
  bronzeRing.rotation.x = Math.PI / 2;
  bronzeRing.position.y = 0.35;
  bronzeRing.castShadow = true;
  group.add(bronzeRing);

  // 4. Four wrought-iron cardinal claws
  for (let i = 0; i < 4; i++) {
    const angle = (i * Math.PI) / 2;
    const claw = new THREE.Mesh(
      new THREE.BoxGeometry(0.14, 0.42, 0.24),
      palette.forgedIron,
    );
    claw.position.set(Math.cos(angle) * 0.65, 0.46, Math.sin(angle) * 0.65);
    claw.rotation.y = -angle;
    claw.castShadow = true;
    group.add(claw);
  }

  // 5. Central pedestal core
  const core = new THREE.Mesh(
    new THREE.CylinderGeometry(0.32, 0.46, 0.36, 6),
    palette.stoneDark,
  );
  core.position.y = 0.52;
  core.castShadow = true;
  group.add(core);

  // 6. Obsidian center spire crystal marking exact origin
  const spire = new THREE.Mesh(
    new THREE.OctahedronGeometry(0.28, 0),
    palette.obsidianCrystal,
  );
  spire.scale.set(0.85, 1.65, 0.85);
  spire.position.y = 1.05;
  spire.castShadow = true;
  spire.name = 'OriginSpireCrystal';
  group.add(spire);

  return group;
}

/**
 * Composite 7-part human-scale (~1.85m) Iron Sentinel Armor Stand placed near origin
 * as a Phase 0 spatial scale reference object.
 */
export function createReferenceSentinel(palette: MaterialPalette): THREE.Group {
  const group = new THREE.Group();
  group.name = 'ReferenceSentinel';

  addContactShadow(group, 1.15, palette.contactShadow);

  // 1. Grounded stone plinth
  const plinth = new THREE.Mesh(
    new THREE.CylinderGeometry(0.55, 0.65, 0.16, 8),
    palette.stoneTrim,
  );
  plinth.position.y = 0.08;
  plinth.castShadow = true;
  plinth.receiveShadow = true;
  group.add(plinth);

  // 2. Iron mounting post
  const post = new THREE.Mesh(
    new THREE.CylinderGeometry(0.06, 0.08, 1.45, 10),
    palette.forgedIron,
  );
  post.position.y = 0.88;
  post.castShadow = true;
  group.add(post);

  // 3. Armored greaves / lower skirt
  const skirt = new THREE.Mesh(
    new THREE.CylinderGeometry(0.22, 0.31, 0.58, 8),
    palette.forgedIron,
  );
  skirt.position.y = 0.62;
  skirt.castShadow = true;
  group.add(skirt);

  // 4. Cuirass torso
  const cuirass = new THREE.Mesh(
    new THREE.CylinderGeometry(0.28, 0.21, 0.54, 8),
    palette.agedBronze,
  );
  cuirass.position.y = 1.18;
  cuirass.scale.set(1.15, 1, 0.8);
  cuirass.castShadow = true;
  group.add(cuirass);

  // 5. Left & right pauldrons
  for (const side of [-1, 1]) {
    const pauldron = new THREE.Mesh(
      new THREE.SphereGeometry(0.17, 12, 10, 0, Math.PI * 2, 0, Math.PI * 0.6),
      palette.forgedIron,
    );
    pauldron.position.set(side * 0.34, 1.38, 0);
    pauldron.rotation.z = -side * 0.35;
    pauldron.castShadow = true;
    group.add(pauldron);
  }

  // 6. Gorget collar
  const gorget = new THREE.Mesh(
    new THREE.TorusGeometry(0.14, 0.04, 8, 16),
    palette.agedBronze,
  );
  gorget.rotation.x = Math.PI / 2;
  gorget.position.y = 1.48;
  group.add(gorget);

  // 7. Knightly helm & crest
  const helm = new THREE.Mesh(
    new THREE.CylinderGeometry(0.12, 0.14, 0.28, 8),
    palette.forgedIron,
  );
  helm.position.y = 1.66;
  helm.castShadow = true;
  group.add(helm);

  const crest = new THREE.Mesh(
    new THREE.BoxGeometry(0.05, 0.14, 0.26),
    palette.agedBronze,
  );
  crest.position.y = 1.80;
  crest.castShadow = true;
  group.add(crest);

  return group;
}

/**
 * Composite 5-part Wrought-Iron Ember Brazier with warm local light flicker.
 */
export function createEmberBrazier(
  palette: MaterialPalette,
  enablePointLight: boolean,
): { group: THREE.Group; light: THREE.PointLight | null; flameMesh: THREE.Mesh } {
  const group = new THREE.Group();
  group.name = 'EmberBrazier';

  addContactShadow(group, 1.05, palette.contactShadow);

  // 1. Stepped stone pedestal
  const foot = new THREE.Mesh(
    new THREE.CylinderGeometry(0.45, 0.56, 0.22, 6),
    palette.stoneTrim,
  );
  foot.position.y = 0.11;
  foot.castShadow = true;
  foot.receiveShadow = true;
  group.add(foot);

  // 2. Column stem
  const stem = new THREE.Mesh(
    new THREE.CylinderGeometry(0.24, 0.32, 0.72, 6),
    palette.stoneDark,
  );
  stem.position.y = 0.58;
  stem.castShadow = true;
  stem.receiveShadow = true;
  group.add(stem);

  // 3. Iron fire bowl
  const bowl = new THREE.Mesh(
    new THREE.CylinderGeometry(0.55, 0.26, 0.34, 8),
    palette.forgedIron,
  );
  bowl.position.y = 1.08;
  bowl.castShadow = true;
  group.add(bowl);

  // 4. Bronze rim band
  const rim = new THREE.Mesh(
    new THREE.TorusGeometry(0.54, 0.04, 8, 16),
    palette.agedBronze,
  );
  rim.rotation.x = Math.PI / 2;
  rim.position.y = 1.24;
  group.add(rim);

  // 5. Glowing ember coal mound
  const ember = new THREE.Mesh(
    new THREE.DodecahedronGeometry(0.32, 1),
    palette.emberCore,
  );
  ember.scale.set(1.25, 0.55, 1.25);
  ember.position.y = 1.24;
  group.add(ember);

  let light: THREE.PointLight | null = null;
  if (enablePointLight) {
    light = new THREE.PointLight(0xff8c32, 6.5, 12.5, 1.8);
    light.position.set(0, 1.65, 0);
    light.castShadow = false; // Keep shadow caster budget tight for GTX 970
    group.add(light);
  }

  return { group, light, flameMesh: ember };
}

/**
 * Composite 4-part weathered basalt obelisk / ruined pillar.
 */
export function createBasaltObelisk(
  palette: MaterialPalette,
  heightScale = 1,
): THREE.Group {
  const group = new THREE.Group();
  group.name = 'BasaltObelisk';

  addContactShadow(group, 1.4, palette.contactShadow);

  // 1. Plinth base
  const base = new THREE.Mesh(
    new THREE.BoxGeometry(1.5, 0.32, 1.5),
    palette.stoneTrim,
  );
  base.position.y = 0.16;
  base.castShadow = true;
  base.receiveShadow = true;
  group.add(base);

  // 2. Iron collar clamp
  const collar = new THREE.Mesh(
    new THREE.BoxGeometry(1.18, 0.16, 1.18),
    palette.forgedIron,
  );
  collar.position.y = 0.40;
  collar.castShadow = true;
  group.add(collar);

  // 3. Tapered monolith shaft
  const shaftHeight = 2.6 * heightScale;
  const shaft = new THREE.Mesh(
    new THREE.CylinderGeometry(0.36, 0.52, shaftHeight, 4),
    palette.stoneDark,
  );
  shaft.rotation.y = Math.PI / 4;
  shaft.position.y = 0.48 + shaftHeight * 0.5;
  shaft.castShadow = true;
  shaft.receiveShadow = true;
  group.add(shaft);

  // 4. Pyramidion cap
  const cap = new THREE.Mesh(
    new THREE.ConeGeometry(0.51, 0.58, 4),
    palette.agedBronze,
  );
  cap.rotation.y = Math.PI / 4;
  cap.position.y = 0.48 + shaftHeight + 0.29;
  cap.castShadow = true;
  group.add(cap);

  return group;
}

/**
 * Composite 3-part animated ground click rune marker placed at the raycast target.
 */
export function createClickMarker(runeTexture: THREE.CanvasTexture): {
  group: THREE.Group;
  outerRing: THREE.Mesh;
  innerRing: THREE.Mesh;
  beaconPin: THREE.Mesh;
} {
  const group = new THREE.Group();
  group.name = 'GroundClickMarker';

  const outerMat = new THREE.MeshBasicMaterial({
    map: runeTexture,
    transparent: true,
    opacity: 0.95,
    depthWrite: false,
    blending: THREE.AdditiveBlending,
    polygonOffset: true,
    polygonOffsetFactor: -2,
    polygonOffsetUnits: -2,
  });
  const outerRing = new THREE.Mesh(new THREE.PlaneGeometry(1.9, 1.9), outerMat);
  outerRing.rotation.x = -Math.PI / 2;
  outerRing.position.y = 0.025;
  outerRing.renderOrder = 3;
  group.add(outerRing);

  const innerMat = new THREE.MeshBasicMaterial({
    color: 0xfbbf24,
    transparent: true,
    opacity: 0.9,
    depthWrite: false,
  });
  const innerRing = new THREE.Mesh(new THREE.RingGeometry(0.18, 0.25, 24), innerMat);
  innerRing.rotation.x = -Math.PI / 2;
  innerRing.position.y = 0.032;
  innerRing.renderOrder = 4;
  group.add(innerRing);

  const beaconMat = new THREE.MeshStandardMaterial({
    color: 0xf59e0b,
    emissive: 0xd97706,
    emissiveIntensity: 1.8,
    roughness: 0.2,
    metalness: 0.6,
    transparent: true,
    opacity: 0.92,
  });
  const beaconPin = new THREE.Mesh(new THREE.OctahedronGeometry(0.14, 0), beaconMat);
  beaconPin.scale.set(0.7, 1.8, 0.7);
  beaconPin.position.y = 0.45;
  group.add(beaconPin);

  return { group, outerRing, innerRing, beaconPin };
}

/**
 * Subtle cursor hover ring showing live ground-plane tracking and obstacle walkability.
 */
export function createHoverReticle(): {
  group: THREE.Group;
  ringMaterial: THREE.MeshBasicMaterial;
  clampedRing: THREE.Mesh;
} {
  const group = new THREE.Group();
  group.name = 'GroundHoverReticle';

  const ringMaterial = new THREE.MeshBasicMaterial({
    color: 0xe5e0d8,
    transparent: true,
    opacity: 0.45,
    depthWrite: false,
  });
  const ring = new THREE.Mesh(
    new THREE.RingGeometry(0.32, 0.38, 32),
    ringMaterial,
  );
  ring.rotation.x = -Math.PI / 2;
  ring.position.y = 0.022;
  ring.renderOrder = 2;
  group.add(ring);

  const clampedRing = new THREE.Mesh(
    new THREE.RingGeometry(0.24, 0.30, 24),
    new THREE.MeshBasicMaterial({
      color: 0xf59e0b,
      transparent: true,
      opacity: 0.72,
      depthWrite: false,
    }),
  );
  clampedRing.rotation.x = -Math.PI / 2;
  clampedRing.position.y = 0.024;
  clampedRing.renderOrder = 2;
  clampedRing.visible = false;

  return { group, ringMaterial, clampedRing };
}

/**
 * Composite 8-part controllable player character anchored at ground level (y = 0),
 * facing local -Z with an amber visor crest and articulated stride pivots.
 */
export function createPlayerCharacter(palette: MaterialPalette): {
  group: THREE.Group;
  leftLegPivot: THREE.Group;
  rightLegPivot: THREE.Group;
  torsoGroup: THREE.Group;
} {
  const group = new THREE.Group();
  group.name = 'PlayerCharacter';

  addContactShadow(group, 0.9, palette.contactShadow);

  // Subtle base ring grounding player position on y = 0
  const footRing = new THREE.Mesh(
    new THREE.RingGeometry(0.42, 0.47, 32),
    new THREE.MeshBasicMaterial({
      color: 0xd97706,
      transparent: true,
      opacity: 0.45,
      depthWrite: false,
    }),
  );
  footRing.rotation.x = -Math.PI / 2;
  footRing.position.y = 0.016;
  footRing.renderOrder = 2;
  group.add(footRing);

  // Articulated leg pivots (hip height y = 0.56)
  const leftLegPivot = new THREE.Group();
  leftLegPivot.position.set(-0.14, 0.56, 0);
  const leftBoot = new THREE.Mesh(
    new THREE.CylinderGeometry(0.08, 0.1, 0.56, 8),
    palette.forgedIron,
  );
  leftBoot.position.y = -0.28;
  leftBoot.castShadow = true;
  leftLegPivot.add(leftBoot);
  group.add(leftLegPivot);

  const rightLegPivot = new THREE.Group();
  rightLegPivot.position.set(0.14, 0.56, 0);
  const rightBoot = new THREE.Mesh(
    new THREE.CylinderGeometry(0.08, 0.1, 0.56, 8),
    palette.forgedIron,
  );
  rightBoot.position.y = -0.28;
  rightBoot.castShadow = true;
  rightLegPivot.add(rightBoot);
  group.add(rightLegPivot);

  // Upper body assembly (for subtle stride bob)
  const torsoGroup = new THREE.Group();
  group.add(torsoGroup);

  // Lower battle coat / tassets
  const coat = new THREE.Mesh(
    new THREE.CylinderGeometry(0.24, 0.34, 0.46, 8),
    palette.stoneDark,
  );
  coat.position.y = 0.68;
  coat.castShadow = true;
  coat.receiveShadow = true;
  torsoGroup.add(coat);

  // Armored cuirass
  const cuirass = new THREE.Mesh(
    new THREE.CylinderGeometry(0.28, 0.21, 0.48, 8),
    palette.forgedIron,
  );
  cuirass.position.y = 1.06;
  cuirass.scale.set(1.12, 1, 0.82);
  cuirass.castShadow = true;
  torsoGroup.add(cuirass);

  // Aged bronze belt / sash ring
  const sash = new THREE.Mesh(
    new THREE.TorusGeometry(0.22, 0.035, 8, 16),
    palette.agedBronze,
  );
  sash.rotation.x = Math.PI / 2;
  sash.position.y = 0.85;
  torsoGroup.add(sash);

  // Pauldrons
  for (const side of [-1, 1]) {
    const pauldron = new THREE.Mesh(
      new THREE.SphereGeometry(0.15, 10, 8, 0, Math.PI * 2, 0, Math.PI * 0.62),
      palette.agedBronze,
    );
    pauldron.position.set(side * 0.32, 1.24, 0);
    pauldron.rotation.z = -side * 0.32;
    pauldron.castShadow = true;
    torsoGroup.add(pauldron);
  }

  // Hooded helm
  const helm = new THREE.Mesh(
    new THREE.CylinderGeometry(0.12, 0.15, 0.24, 8),
    palette.stoneTrim,
  );
  helm.position.y = 1.46;
  helm.castShadow = true;
  torsoGroup.add(helm);

  // Forward-facing amber visor crest (-Z is forward)
  const visor = new THREE.Mesh(
    new THREE.BoxGeometry(0.18, 0.08, 0.18),
    palette.emberCore,
  );
  visor.position.set(0, 1.45, -0.13);
  torsoGroup.add(visor);

  return { group, leftLegPivot, rightLegPivot, torsoGroup };
}

export const MAX_PATH_VERTICES = 128;
export const MAX_PATH_PIPS = 64;
export const MAX_WAYPOINT_NODES = 24;

export interface PathIndicator {
  group: THREE.Group;
  line: THREE.Line;
  linePositions: Float32Array;
  pips: THREE.InstancedMesh;
  nodes: THREE.InstancedMesh;
}

/**
 * Pre-allocated zero-GC ground navigation path indicator consisting of:
 * 1. Continuous glowing route polyline from player through remaining waypoints.
 * 2. Animated directional diamond breadcrumbs traveling along the route.
 * 3. Intermediate corner rings highlighting A* obstacle-avoidance pivots.
 */
export function createPathIndicator(): PathIndicator {
  const group = new THREE.Group();
  group.name = 'NavigationPathIndicator';

  const linePositions = new Float32Array(MAX_PATH_VERTICES * 3);
  const lineGeo = new THREE.BufferGeometry();
  lineGeo.setAttribute(
    'position',
    new THREE.BufferAttribute(linePositions, 3),
  );
  lineGeo.setDrawRange(0, 0);

  const lineMat = new THREE.LineBasicMaterial({
    color: 0xfbbf24,
    transparent: true,
    opacity: 0.78,
    depthWrite: false,
  });
  const line = new THREE.Line(lineGeo, lineMat);
  line.frustumCulled = false;
  line.renderOrder = 4;
  group.add(line);

  const pipGeo = new THREE.OctahedronGeometry(0.09, 0);
  pipGeo.scale(0.85, 0.35, 1.35);
  const pipMat = new THREE.MeshBasicMaterial({
    color: 0xfde68a,
    transparent: true,
    opacity: 0.9,
    depthWrite: false,
  });
  const pips = new THREE.InstancedMesh(pipGeo, pipMat, MAX_PATH_PIPS);
  pips.count = 0;
  pips.frustumCulled = false;
  pips.renderOrder = 5;
  group.add(pips);

  const nodeGeo = new THREE.RingGeometry(0.13, 0.19, 16);
  nodeGeo.rotateX(-Math.PI / 2);
  const nodeMat = new THREE.MeshBasicMaterial({
    color: 0xf59e0b,
    transparent: true,
    opacity: 0.85,
    depthWrite: false,
  });
  const nodes = new THREE.InstancedMesh(nodeGeo, nodeMat, MAX_WAYPOINT_NODES);
  nodes.count = 0;
  nodes.frustumCulled = false;
  nodes.renderOrder = 4;
  group.add(nodes);

  return { group, line, linePositions, pips, nodes };
}

/**
 * Instanced basalt perimeter boulders framing the outdoor sanctuary into the horizon fog
 * so the terrain never looks like a floating slab in an empty void.
 */
export function createPerimeterCrags(
  stoneMaterial: THREE.MeshStandardMaterial,
): THREE.InstancedMesh {
  const count = 44;
  const rockGeo = new THREE.DodecahedronGeometry(1.0, 0);
  const instanced = new THREE.InstancedMesh(rockGeo, stoneMaterial, count);
  instanced.castShadow = true;
  instanced.receiveShadow = true;

  const dummy = new THREE.Object3D();
  const color = new THREE.Color();

  for (let i = 0; i < count; i++) {
    const angle = (i / count) * Math.PI * 2 + ((i * 37) % 13) * 0.025;
    const radius = 15.5 + ((i * 53) % 11) * 0.75;
    const sx = 1.1 + ((i * 19) % 7) * 0.32;
    const sy = 1.2 + ((i * 29) % 9) * 0.45;
    const sz = 1.1 + ((i * 41) % 7) * 0.28;

    dummy.position.set(
      Math.cos(angle) * radius,
      sy * 0.38,
      Math.sin(angle) * radius,
    );
    dummy.rotation.set(
      ((i * 17) % 10) * 0.08,
      angle + ((i * 11) % 5) * 0.4,
      ((i * 23) % 10) * 0.07,
    );
    dummy.scale.set(sx, sy, sz);
    dummy.updateMatrix();
    instanced.setMatrixAt(i, dummy.matrix);

    const shade = 0.75 + ((i * 13) % 10) * 0.035;
    color.setRGB(shade, shade * 1.02, shade * 1.06);
    instanced.setColorAt(i, color);
  }

  instanced.instanceMatrix.needsUpdate = true;
  if (instanced.instanceColor) {
    instanced.instanceColor.needsUpdate = true;
  }
  instanced.computeBoundingSphere();

  return instanced;
}
