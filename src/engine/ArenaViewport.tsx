import { useEffect, useRef, useState } from 'react';
import * as THREE from 'three';
import { RoomEnvironment } from 'three/addons/environments/RoomEnvironment.js';
import type {
  CameraConfig,
  GroundClickPoint,
  HoverPoint,
  PlayerNavTelemetry,
} from '../types/arpg';
import {
  createBasaltObelisk,
  createClickMarker,
  createEmberBrazier,
  createHoverReticle,
  createOriginMonument,
  createPathIndicator,
  createPerimeterCrags,
  createPlayerCharacter,
  createReferenceSentinel,
  MAX_PATH_PIPS,
  MAX_PATH_VERTICES,
  MAX_WAYPOINT_NODES,
  type MaterialPalette,
} from './arenaGeometry';
import {
  DEFAULT_MOVEMENT_CONFIG,
  NavGrid2d,
  PlanarMovementController,
  type ObstacleFootprint,
} from './navigation';
import {
  createContactShadowTexture,
  createForgedMetalTexture,
  createObsidianStoneTextures,
  createRuneCircleTexture,
} from './proceduralTextures';

interface ArenaViewportProps {
  config: CameraConfig;
  resetSignal: number;
  onGroundClick: (point: GroundClickPoint) => void;
  onHoverChange: (hover: HoverPoint) => void;
  onTelemetryChange: (telemetry: PlayerNavTelemetry) => void;
  onDistanceChange: (distance: number) => void;
  onFollowChange: (follow: boolean) => void;
}

// Pre-allocated math helpers outside the render loop (zero GC churn)
const _raycaster = new THREE.Raycaster();
const _pointerNdc = new THREE.Vector2();
const _groundPlane = new THREE.Plane(new THREE.Vector3(0, 1, 0), 0);
const _intersectVec = new THREE.Vector3();
const _desiredCamPos = new THREE.Vector3();
const _currentTarget = new THREE.Vector3();
const _desiredTarget = new THREE.Vector3();
const _dummy = new THREE.Object3D();

const PLAYER_SPAWN_X = 0.0;
const PLAYER_SPAWN_Z = 3.5;

const ARENA_OBSTACLES: ObstacleFootprint[] = [
  // Origin Monument astrolabe base at (0, 0)
  { kind: 'circle', x: 0, z: 0, radius: 1.85 },
  // Reference Sentinel stone plinth
  { kind: 'circle', x: -2.9, z: 1.8, radius: 0.68 },
  // 4 Basalt Obelisks
  { kind: 'circle', x: -7.5, z: -7.5, radius: 0.96 },
  { kind: 'circle', x: 7.8, z: -7.2, radius: 0.96 },
  { kind: 'circle', x: -8.2, z: 6.8, radius: 0.96 },
  { kind: 'circle', x: 7.4, z: 7.6, radius: 0.96 },
  // 4 Wrought-Iron Ember Braziers
  { kind: 'circle', x: -4.6, z: -4.6, radius: 0.58 },
  { kind: 'circle', x: 4.6, z: -4.6, radius: 0.58 },
  { kind: 'circle', x: -4.6, z: 4.6, radius: 0.58 },
  { kind: 'circle', x: 4.6, z: 4.6, radius: 0.58 },
];

function detectSoftwareWebGl(): boolean {
  const probeCanvas = document.createElement('canvas');
  const gl = probeCanvas.getContext('webgl2');
  if (!gl) return true;
  const ext = gl.getExtension('WEBGL_debug_renderer_info');
  const param = ext ? ext.UNMASKED_RENDERER_WEBGL : gl.RENDERER;
  const gpu = String(gl.getParameter(param));
  gl.getExtension('WEBGL_lose_context')?.loseContext();
  return /SwiftShader|llvmpipe|softpipe|Software|Basic Render/i.test(gpu);
}

function computeSphericalOffset(
  pitchDeg: number,
  yawDeg: number,
  distance: number,
  out: THREE.Vector3,
): THREE.Vector3 {
  const pitch = THREE.MathUtils.degToRad(THREE.MathUtils.clamp(pitchDeg, 18, 82));
  const yaw = THREE.MathUtils.degToRad(yawDeg);
  const horiz = Math.cos(pitch) * distance;
  out.set(
    Math.sin(yaw) * horiz,
    Math.sin(pitch) * distance,
    Math.cos(yaw) * horiz,
  );
  return out;
}

export function ArenaViewport({
  config,
  resetSignal,
  onGroundClick,
  onHoverChange,
  onTelemetryChange,
  onDistanceChange,
  onFollowChange,
}: ArenaViewportProps) {
  const mountRef = useRef<HTMLDivElement | null>(null);
  const [contextLost, setContextLost] = useState(false);
  const [webglUnavailable, setWebglUnavailable] = useState(false);

  const configRef = useRef(config);
  configRef.current = config;

  const callbacksRef = useRef({
    onGroundClick,
    onHoverChange,
    onTelemetryChange,
    onDistanceChange,
    onFollowChange,
  });
  callbacksRef.current = {
    onGroundClick,
    onHoverChange,
    onTelemetryChange,
    onDistanceChange,
    onFollowChange,
  };

  const resetFlagRef = useRef(resetSignal);
  const playerPosRef = useRef({ x: PLAYER_SPAWN_X, z: PLAYER_SPAWN_Z });
  useEffect(() => {
    if (resetSignal !== resetFlagRef.current) {
      resetFlagRef.current = resetSignal;
      _desiredTarget.set(
        THREE.MathUtils.clamp(playerPosRef.current.x, -10, 10),
        0,
        THREE.MathUtils.clamp(playerPosRef.current.z, -10, 10),
      );
    }
  }, [resetSignal]);

  useEffect(() => {
    const container = mountRef.current;
    if (!container) return;

    const isSoftwareGl = detectSoftwareWebGl();

    let renderer: THREE.WebGLRenderer;
    try {
      renderer = new THREE.WebGLRenderer({
        antialias: !isSoftwareGl,
        powerPreference: 'high-performance',
      });
    } catch {
      setWebglUnavailable(true);
      return;
    }

    renderer.outputColorSpace = THREE.SRGBColorSpace;
    renderer.toneMapping = THREE.ACESFilmicToneMapping;
    renderer.toneMappingExposure = 1.15;
    renderer.setPixelRatio(
      isSoftwareGl ? 1 : Math.min(window.devicePixelRatio, 2),
    );
    renderer.shadowMap.enabled = !isSoftwareGl;
    renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    renderer.domElement.style.display = 'block';
    renderer.domElement.style.width = '100%';
    renderer.domElement.style.height = '100%';

    container.appendChild(renderer.domElement);

    const handleContextLost = (e: Event) => {
      e.preventDefault();
      setContextLost(true);
    };
    const handleContextRestored = () => {
      setContextLost(false);
    };
    renderer.domElement.addEventListener('webglcontextlost', handleContextLost);
    renderer.domElement.addEventListener('webglcontextrestored', handleContextRestored);

    const width = container.clientWidth || window.innerWidth;
    const height = container.clientHeight || window.innerHeight;
    const aspect = width / Math.max(height, 1);

    const scene = new THREE.Scene();
    scene.background = new THREE.Color('#0b0d10');
    scene.fog = new THREE.FogExp2('#0b0d10', 0.022);

    // Studio PBR environment reflections so metallic iron & bronze read clearly
    const pmremGenerator = new THREE.PMREMGenerator(renderer);
    const roomEnv = new RoomEnvironment();
    const envTarget = pmremGenerator.fromScene(roomEnv, 0.04);
    scene.environment = envTarget.texture;
    roomEnv.dispose();
    pmremGenerator.dispose();

    // Cameras (Narrow-FOV Isometric Perspective + Orthographic toggle)
    const perspCamera = new THREE.PerspectiveCamera(38, aspect, 0.25, 160);
    const orthoHalfH = configRef.current.distance * 0.42;
    const orthoCamera = new THREE.OrthographicCamera(
      -orthoHalfH * aspect,
      orthoHalfH * aspect,
      orthoHalfH,
      -orthoHalfH,
      0.25,
      160,
    );

    _currentTarget.set(
      THREE.MathUtils.clamp(PLAYER_SPAWN_X, -10, 10),
      0,
      THREE.MathUtils.clamp(PLAYER_SPAWN_Z, -10, 10),
    );
    _desiredTarget.copy(_currentTarget);
    computeSphericalOffset(
      configRef.current.pitchDeg,
      configRef.current.yawDeg,
      configRef.current.distance,
      _desiredCamPos,
    );
    _desiredCamPos.add(_currentTarget);
    perspCamera.position.copy(_desiredCamPos);
    perspCamera.lookAt(_currentTarget);
    orthoCamera.position.copy(_desiredCamPos);
    orthoCamera.lookAt(_currentTarget);

    const setSize = (w: number, h: number) => {
      const safeH = Math.max(h, 1);
      const asp = w / safeH;
      renderer.setSize(w, safeH, false);
      perspCamera.aspect = asp;
      perspCamera.updateProjectionMatrix();

      const halfH = configRef.current.distance * 0.42;
      orthoCamera.left = -halfH * asp;
      orthoCamera.right = halfH * asp;
      orthoCamera.top = halfH;
      orthoCamera.bottom = -halfH;
      orthoCamera.updateProjectionMatrix();
    };
    setSize(width, height);

    // Lighting Rig: Warm Key + Cool Hemisphere Fill + Subtle Rim Light
    const hemiLight = new THREE.HemisphereLight(0x6c7d96, 0x17191f, 0.72);
    scene.add(hemiLight);

    const keyLight = new THREE.DirectionalLight(0xffe1be, 2.15);
    keyLight.position.set(14, 22, 11);
    keyLight.castShadow = !isSoftwareGl;
    keyLight.shadow.mapSize.width = 2048;
    keyLight.shadow.mapSize.height = 2048;
    keyLight.shadow.camera.near = 2;
    keyLight.shadow.camera.far = 64;
    keyLight.shadow.camera.left = -20;
    keyLight.shadow.camera.right = 20;
    keyLight.shadow.camera.top = 20;
    keyLight.shadow.camera.bottom = -20;
    keyLight.shadow.bias = -0.0005;
    keyLight.shadow.normalBias = 0.02;
    scene.add(keyLight);

    const rimLight = new THREE.DirectionalLight(0x7ca3d4, 0.78);
    rimLight.position.set(-16, 10, -14);
    scene.add(rimLight);

    // Procedural Textures & Material Library
    const maxAniso = renderer.capabilities.getMaxAnisotropy();
    const stoneTex = createObsidianStoneTextures(maxAniso);
    const metalTex = createForgedMetalTexture(maxAniso);
    const runeTex = createRuneCircleTexture(maxAniso);
    const contactTex = createContactShadowTexture();

    const palette: MaterialPalette = {
      stoneDark: new THREE.MeshStandardMaterial({
        color: 0x262b34,
        roughness: 0.86,
        metalness: 0.06,
      }),
      stoneTrim: new THREE.MeshStandardMaterial({
        color: 0x3b424f,
        roughness: 0.74,
        metalness: 0.12,
      }),
      forgedIron: new THREE.MeshStandardMaterial({
        map: metalTex,
        color: 0x62666f,
        roughness: 0.42,
        metalness: 0.88,
      }),
      agedBronze: new THREE.MeshStandardMaterial({
        map: metalTex,
        color: 0xa67c44,
        roughness: 0.34,
        metalness: 0.86,
      }),
      obsidianCrystal: new THREE.MeshPhysicalMaterial({
        color: 0x1e293b,
        emissive: 0xd97706,
        emissiveIntensity: 0.45,
        roughness: 0.14,
        metalness: 0.15,
        clearcoat: 1.0,
        clearcoatRoughness: 0.1,
      }),
      emberCore: new THREE.MeshStandardMaterial({
        color: 0xf59e0b,
        emissive: 0xea580c,
        emissiveIntensity: 2.6,
        roughness: 0.5,
      }),
      contactShadow: new THREE.MeshBasicMaterial({
        map: contactTex,
        transparent: true,
        opacity: 0.65,
        depthWrite: false,
      }),
    };

    // Ground Courtyard (76m x 76m weathered obsidian flagstone)
    const groundMat = new THREE.MeshStandardMaterial({
      map: stoneTex.map,
      bumpMap: stoneTex.bumpMap,
      bumpScale: 0.04,
      roughnessMap: stoneTex.roughnessMap,
      roughness: 0.88,
      metalness: 0.08,
    });
    const groundGeo = new THREE.PlaneGeometry(76, 76);
    const groundMesh = new THREE.Mesh(groundGeo, groundMat);
    groundMesh.rotation.x = -Math.PI / 2;
    groundMesh.receiveShadow = true;
    groundMesh.name = 'ArenaGroundPlane';
    scene.add(groundMesh);

    // Subtle Arena Grid Helper (y = 0.008)
    const gridHelper = new THREE.GridHelper(32, 32, 0x7c5827, 0x222833);
    gridHelper.position.y = 0.008;
    if (Array.isArray(gridHelper.material)) {
      gridHelper.material.forEach((m) => {
        m.transparent = true;
        m.opacity = 0.42;
      });
    } else {
      gridHelper.material.transparent = true;
      gridHelper.material.opacity = 0.42;
    }
    scene.add(gridHelper);

    // Origin Coordinate Axes Helper (y = 0.03)
    const axesHelper = new THREE.AxesHelper(2.4);
    axesHelper.position.set(0, 0.03, 0);
    scene.add(axesHelper);

    // Scene Origin Monument at (0, 0, 0)
    const originMonument = createOriginMonument(palette);
    scene.add(originMonument);

    // Human-Scale Reference Sentinel near origin
    const sentinel = createReferenceSentinel(palette);
    sentinel.position.set(-2.9, 0, 1.8);
    sentinel.rotation.y = Math.PI * 0.22;
    scene.add(sentinel);

    // Courtyard Ruined Basalt Obelisks
    const obeliskPositions: Array<[number, number, number, number]> = [
      [-7.5, -7.5, 1.15, 0.3],
      [7.8, -7.2, 0.95, -0.4],
      [-8.2, 6.8, 0.85, 0.9],
      [7.4, 7.6, 1.05, 2.1],
    ];
    for (const [ox, oz, scale, rot] of obeliskPositions) {
      const obelisk = createBasaltObelisk(palette, scale);
      obelisk.position.set(ox, 0, oz);
      obelisk.rotation.y = rot;
      scene.add(obelisk);
    }

    // 4 Wrought-Iron Ember Braziers flanking the courtyard
    const brazierGroup = new THREE.Group();
    const brazierLights: Array<{
      light: THREE.PointLight | null;
      flameMesh: THREE.Mesh;
      phase: number;
    }> = [];
    const brazierCoords: Array<[number, number]> = [
      [-4.6, -4.6],
      [4.6, -4.6],
      [-4.6, 4.6],
      [4.6, 4.6],
    ];
    brazierCoords.forEach(([bx, bz], index) => {
      const brazier = createEmberBrazier(palette, true);
      brazier.group.position.set(bx, 0, bz);
      brazierGroup.add(brazier.group);
      brazierLights.push({
        light: brazier.light,
        flameMesh: brazier.flameMesh,
        phase: index * 1.7,
      });
    });
    scene.add(brazierGroup);

    // Natural Outer Basalt Crag Perimeter
    const crags = createPerimeterCrags(palette.stoneDark);
    scene.add(crags);

    // Navigation Grid & Controllable Player Character
    const navGrid = new NavGrid2d({
      halfExtent: 16.0,
      cellSize: 0.5,
      agentRadius: 0.45,
      maxClampRadius: 4.0,
      arenaWalkableRadius: 14.3,
      obstacles: ARENA_OBSTACLES,
    });
    const movement = new PlanarMovementController(
      PLAYER_SPAWN_X,
      PLAYER_SPAWN_Z,
      0,
    );

    const playerChar = createPlayerCharacter(palette);
    playerChar.group.position.set(movement.x, 0, movement.z);
    playerChar.group.rotation.y = movement.facingYaw;
    scene.add(playerChar.group);

    // Path Indicator (polyline + waypoint corner rings + flowing breadcrumbs)
    const pathIndicator = createPathIndicator();
    pathIndicator.group.visible = false;
    scene.add(pathIndicator.group);

    // Hover Reticle & Animated Ground Click Marker
    const hoverReticle = createHoverReticle();
    hoverReticle.group.visible = false;
    hoverReticle.clampedRing.visible = false;
    scene.add(hoverReticle.group);
    scene.add(hoverReticle.clampedRing);

    const clickMarker = createClickMarker(runeTex);
    clickMarker.group.visible = false;
    scene.add(clickMarker.group);

    let clickPulse = 0.0;
    let totalClicks = 0;
    let stridePhase = 0.0;
    let lastTelemetryTime = 0;
    let lastReportedPhase = movement.phase;

    callbacksRef.current.onGroundClick({
      x: PLAYER_SPAWN_X,
      y: 0,
      z: PLAYER_SPAWN_Z,
      distanceFromOrigin: Math.hypot(PLAYER_SPAWN_X, PLAYER_SPAWN_Z),
      timestamp: Date.now(),
      clickCount: 0,
      clamped: false,
      waypointCount: 0,
    });
    callbacksRef.current.onTelemetryChange({
      x: movement.x,
      z: movement.z,
      phase: movement.phase,
      speed: 0,
      distanceToTarget: 0,
      waypointCount: 0,
      clamped: false,
    });

    if (!isSoftwareGl) {
      renderer.compile(scene, perspCamera);
    }

    // Pointer Interaction State (Move-only Left Click/Hold + Right/Shift Pan)
    let isPanning = false;
    let isMoveHeld = false;
    let movePointerId = -1;
    let lastClientX = 0;
    let lastClientY = 0;
    let lastHoverClientX = 0;
    let lastHoverClientY = 0;
    let lastHoverTime = 0;

    const getActiveCamera = () =>
      configRef.current.projection === 'orthographic' ? orthoCamera : perspCamera;

    const raycastGround = (clientX: number, clientY: number): boolean => {
      const rect = renderer.domElement.getBoundingClientRect();
      if (rect.width <= 0 || rect.height <= 0) return false;

      _pointerNdc.x = ((clientX - rect.left) / rect.width) * 2 - 1;
      _pointerNdc.y = -((clientY - rect.top) / rect.height) * 2 + 1;

      const cam = getActiveCamera();
      _raycaster.setFromCamera(_pointerNdc, cam);
      const hit = _raycaster.ray.intersectPlane(_groundPlane, _intersectVec);
      if (!hit) return false;

      _intersectVec.x = THREE.MathUtils.clamp(_intersectVec.x, -16, 16);
      _intersectVec.z = THREE.MathUtils.clamp(_intersectVec.z, -16, 16);
      return true;
    };

    const issueMoveCommand = (
      clientX: number,
      clientY: number,
      isHeld: boolean,
    ) => {
      if (!raycastGround(clientX, clientY)) return;
      const resolution = movement.retargetWithGrid(
        navGrid,
        _intersectVec.x,
        _intersectVec.z,
        DEFAULT_MOVEMENT_CONFIG,
        isHeld,
      );
      if (!resolution || resolution.kind === 'unreachable') return;

      if (!isHeld) {
        totalClicks += 1;
        clickPulse = 1.0;
      }

      if (movement.finalDestination) {
        clickMarker.group.position.set(
          movement.finalDestination.x,
          0,
          movement.finalDestination.z,
        );
        clickMarker.group.visible = movement.phase === 'moving';
      }

      callbacksRef.current.onGroundClick({
        x: resolution.point.x,
        y: 0,
        z: resolution.point.z,
        distanceFromOrigin: Math.hypot(resolution.point.x, resolution.point.z),
        timestamp: Date.now(),
        clickCount: totalClicks,
        clamped: resolution.kind === 'clamped',
        waypointCount: movement.waypoints.length,
      });
    };

    const updateHoverFeedback = (clientX: number, clientY: number) => {
      if (!raycastGround(clientX, clientY)) {
        hoverReticle.group.visible = false;
        hoverReticle.clampedRing.visible = false;
        callbacksRef.current.onHoverChange({
          x: 0,
          z: 0,
          valid: false,
          walkable: false,
        });
        return;
      }

      const hx = _intersectVec.x;
      const hz = _intersectVec.z;
      const resolution = navGrid.resolveDestination(
        { x: movement.x, z: movement.z },
        { x: hx, z: hz },
      );

      hoverReticle.group.visible = true;
      hoverReticle.group.position.set(hx, 0, hz);

      if (resolution.kind === 'exact') {
        hoverReticle.ringMaterial.color.setHex(0xe5e0d8);
        hoverReticle.ringMaterial.opacity = 0.48;
        hoverReticle.clampedRing.visible = false;
        callbacksRef.current.onHoverChange({
          x: hx,
          z: hz,
          valid: true,
          walkable: true,
        });
      } else if (resolution.kind === 'clamped') {
        hoverReticle.ringMaterial.color.setHex(0xf87171);
        hoverReticle.ringMaterial.opacity = 0.65;
        hoverReticle.clampedRing.visible = true;
        hoverReticle.clampedRing.position.set(
          resolution.point.x,
          0.024,
          resolution.point.z,
        );
        callbacksRef.current.onHoverChange({
          x: hx,
          z: hz,
          valid: true,
          walkable: false,
          clampedX: resolution.point.x,
          clampedZ: resolution.point.z,
        });
      } else {
        hoverReticle.ringMaterial.color.setHex(0xf87171);
        hoverReticle.ringMaterial.opacity = 0.55;
        hoverReticle.clampedRing.visible = false;
        callbacksRef.current.onHoverChange({
          x: hx,
          z: hz,
          valid: true,
          walkable: false,
        });
      }
    };

    const handlePointerDown = (e: PointerEvent) => {
      lastClientX = e.clientX;
      lastClientY = e.clientY;
      lastHoverClientX = e.clientX;
      lastHoverClientY = e.clientY;

      // Right-click, middle-click, or Shift+left-click pans the camera target
      if (e.button === 1 || e.button === 2 || (e.button === 0 && e.shiftKey)) {
        isPanning = true;
        if (configRef.current.followCamera) {
          callbacksRef.current.onFollowChange(false);
        }
        renderer.domElement.setPointerCapture(e.pointerId);
        return;
      }

      // Dedicated Move-Only LMB press: starts moving immediately & tracks held drag
      if (e.button === 0 && !e.shiftKey) {
        isMoveHeld = true;
        movePointerId = e.pointerId;
        renderer.domElement.setPointerCapture(e.pointerId);
        issueMoveCommand(e.clientX, e.clientY, false);
        updateHoverFeedback(e.clientX, e.clientY);
      }
    };

    const handlePointerMove = (e: PointerEvent) => {
      lastHoverClientX = e.clientX;
      lastHoverClientY = e.clientY;

      if (isPanning) {
        const dx = e.clientX - lastClientX;
        const dy = e.clientY - lastClientY;
        lastClientX = e.clientX;
        lastClientY = e.clientY;

        const yawRad = THREE.MathUtils.degToRad(configRef.current.yawDeg);
        const panScale = configRef.current.distance * 0.0014;
        const cosY = Math.cos(yawRad);
        const sinY = Math.sin(yawRad);

        const moveX = (-dx * cosY - dy * sinY) * panScale;
        const moveZ = (dx * sinY - dy * cosY) * panScale;

        _desiredTarget.x = THREE.MathUtils.clamp(_desiredTarget.x + moveX, -12, 12);
        _desiredTarget.z = THREE.MathUtils.clamp(_desiredTarget.z + moveZ, -12, 12);
        return;
      }

      const now = performance.now();
      if (now - lastHoverTime < 28) return;
      lastHoverTime = now;

      if (isMoveHeld) {
        issueMoveCommand(e.clientX, e.clientY, true);
      }
      updateHoverFeedback(e.clientX, e.clientY);
    };

    const handlePointerUp = (e: PointerEvent) => {
      if (isPanning) {
        isPanning = false;
        if (renderer.domElement.hasPointerCapture(e.pointerId)) {
          renderer.domElement.releasePointerCapture(e.pointerId);
        }
        return;
      }

      if (isMoveHeld && e.pointerId === movePointerId) {
        // Releasing retains the active destination (point-to-point completion)
        isMoveHeld = false;
        movePointerId = -1;
        if (renderer.domElement.hasPointerCapture(e.pointerId)) {
          renderer.domElement.releasePointerCapture(e.pointerId);
        }
      }
    };

    const handlePointerLeave = () => {
      hoverReticle.group.visible = false;
      hoverReticle.clampedRing.visible = false;
      callbacksRef.current.onHoverChange({
        x: 0,
        z: 0,
        valid: false,
        walkable: false,
      });
    };

    const handleWheel = (e: WheelEvent) => {
      e.preventDefault();
      const nextDist = THREE.MathUtils.clamp(
        configRef.current.distance + e.deltaY * 0.012,
        8,
        28,
      );
      callbacksRef.current.onDistanceChange(Number(nextDist.toFixed(1)));
    };

    const handleContextMenu = (e: MouseEvent) => e.preventDefault();

    const dom = renderer.domElement;
    dom.addEventListener('pointerdown', handlePointerDown);
    dom.addEventListener('pointermove', handlePointerMove);
    dom.addEventListener('pointerup', handlePointerUp);
    dom.addEventListener('pointercancel', handlePointerUp);
    dom.addEventListener('pointerleave', handlePointerLeave);
    dom.addEventListener('wheel', handleWheel, { passive: false });
    dom.addEventListener('contextmenu', handleContextMenu);

    const resizeObserver = new ResizeObserver((entries) => {
      for (const entry of entries) {
        const { width: cw, height: ch } = entry.contentRect;
        if (cw > 0 && ch > 0) setSize(cw, ch);
      }
    });
    resizeObserver.observe(container);

    // Sync path visual buffers cleanly with zero per-frame heap allocations
    const updatePathVisuals = (elapsed: number, showPath: boolean) => {
      if (
        !showPath ||
        movement.phase !== 'moving' ||
        movement.waypoints.length === 0
      ) {
        pathIndicator.group.visible = false;
        pathIndicator.line.geometry.setDrawRange(0, 0);
        pathIndicator.pips.count = 0;
        pathIndicator.nodes.count = 0;
        return;
      }

      pathIndicator.group.visible = true;

      // 1. Update polyline vertices: [player, ...waypoints]
      const arr = pathIndicator.linePositions;
      let vertCount = 0;
      arr[0] = movement.x;
      arr[1] = 0.045;
      arr[2] = movement.z;
      vertCount = 1;

      const wps = movement.waypoints;
      for (let i = 0; i < wps.length && vertCount < MAX_PATH_VERTICES; i++) {
        const base = vertCount * 3;
        arr[base] = wps[i].x;
        arr[base + 1] = 0.045;
        arr[base + 2] = wps[i].z;
        vertCount += 1;
      }

      const posAttr = pathIndicator.line.geometry.getAttribute(
        'position',
      ) as THREE.BufferAttribute;
      posAttr.needsUpdate = true;
      pathIndicator.line.geometry.setDrawRange(0, vertCount);

      // 2. Intermediate turn-node rings (skip final destination covered by ClickMarker)
      let nodeCount = 0;
      for (let i = 0; i < wps.length - 1 && nodeCount < MAX_WAYPOINT_NODES; i++) {
        _dummy.position.set(wps[i].x, 0.04, wps[i].z);
        _dummy.rotation.set(0, 0, 0);
        const pulse = 0.92 + Math.sin(elapsed * 4.5 + i) * 0.1;
        _dummy.scale.setScalar(pulse);
        _dummy.updateMatrix();
        pathIndicator.nodes.setMatrixAt(nodeCount, _dummy.matrix);
        nodeCount += 1;
      }
      pathIndicator.nodes.count = nodeCount;
      pathIndicator.nodes.instanceMatrix.needsUpdate = true;

      // 3. Flowing directional chevron breadcrumbs along segments
      const spacing = 0.72;
      const phaseOffset = (elapsed * 1.85) % spacing;
      let pipCount = 0;
      let prevX = movement.x;
      let prevZ = movement.z;
      let accumDist = 0;

      for (let i = 0; i < wps.length && pipCount < MAX_PATH_PIPS; i++) {
        const nextX = wps[i].x;
        const nextZ = wps[i].z;
        const dx = nextX - prevX;
        const dz = nextZ - prevZ;
        const segLen = Math.hypot(dx, dz);

        if (segLen > 0.05) {
          const dirX = dx / segLen;
          const dirZ = dz / segLen;
          const yaw = Math.atan2(dirX, dirZ);

          // Sample points offset cleanly along path distance
          let firstOffset = spacing - ((accumDist - phaseOffset) % spacing);
          if (firstOffset > spacing) firstOffset -= spacing;
          if (firstOffset < 0.25 && i === 0) firstOffset += spacing;

          for (
            let d = firstOffset;
            d < segLen - 0.15 && pipCount < MAX_PATH_PIPS;
            d += spacing
          ) {
            // Avoid crowding the final destination marker
            if (i === wps.length - 1 && segLen - d < 0.45) break;
            _dummy.position.set(prevX + dirX * d, 0.06, prevZ + dirZ * d);
            _dummy.rotation.set(0, yaw, 0);
            _dummy.scale.setScalar(1.0);
            _dummy.updateMatrix();
            pathIndicator.pips.setMatrixAt(pipCount, _dummy.matrix);
            pipCount += 1;
          }
          accumDist += segLen;
        }
        prevX = nextX;
        prevZ = nextZ;
      }

      pathIndicator.pips.count = pipCount;
      pathIndicator.pips.instanceMatrix.needsUpdate = true;
    };

    // Animation Loop with Software-WebGL Pacing
    const clock = new THREE.Clock();
    let frameId = 0;
    let disposed = false;

    const afterDraw = (cb: () => void) => {
      const gl = renderer.getContext() as WebGL2RenderingContext;
      const sync = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
      gl.flush();
      const poll = () => {
        if (disposed) return;
        const state = sync && gl.getSyncParameter(sync, gl.SYNC_STATUS);
        if (state === gl.UNSIGNALED) {
          frameId = window.setTimeout(poll, 5);
        } else {
          if (sync) gl.deleteSync(sync);
          frameId = window.setTimeout(cb, 80);
        }
      };
      frameId = window.setTimeout(poll, 5);
    };

    let currentPitch = configRef.current.pitchDeg;
    let currentYaw = configRef.current.yawDeg;
    let currentDist = configRef.current.distance;

    const tick = () => {
      if (disposed) return;

      const delta = Math.min(clock.getDelta(), 0.05);
      const elapsed = clock.elapsedTime;
      const cfg = configRef.current;

      // Continuous held-cursor tracking even when cursor is stationary and camera pans
      if (isMoveHeld && !isPanning) {
        issueMoveCommand(lastHoverClientX, lastHoverClientY, true);
      }

      // Advance player planar movement & facing
      movement.step(delta, DEFAULT_MOVEMENT_CONFIG, navGrid);
      playerPosRef.current.x = movement.x;
      playerPosRef.current.z = movement.z;

      playerChar.group.position.set(movement.x, 0, movement.z);
      playerChar.group.rotation.y = movement.facingYaw;

      // Procedural stride & torso bob proportional to actual planar speed
      const speedNorm =
        movement.phase === 'moving'
          ? Math.min(1, movement.currentSpeed / DEFAULT_MOVEMENT_CONFIG.baseMoveSpeed)
          : 0;
      if (speedNorm > 0.02) {
        stridePhase += delta * (10.5 * speedNorm);
        const swing = Math.sin(stridePhase) * 0.45 * speedNorm;
        playerChar.leftLegPivot.rotation.x = swing;
        playerChar.rightLegPivot.rotation.x = -swing;
        playerChar.torsoGroup.position.y = Math.abs(Math.sin(stridePhase)) * 0.045 * speedNorm;
      } else {
        playerChar.leftLegPivot.rotation.x = THREE.MathUtils.damp(
          playerChar.leftLegPivot.rotation.x,
          0,
          14,
          delta,
        );
        playerChar.rightLegPivot.rotation.x = THREE.MathUtils.damp(
          playerChar.rightLegPivot.rotation.x,
          0,
          14,
          delta,
        );
        playerChar.torsoGroup.position.y = THREE.MathUtils.damp(
          playerChar.torsoGroup.position.y,
          0,
          14,
          delta,
        );
      }

      // Camera target follows player unless manually panned
      if (cfg.followCamera && !isPanning) {
        _desiredTarget.set(
          THREE.MathUtils.clamp(movement.x, -10, 10),
          0,
          THREE.MathUtils.clamp(movement.z, -10, 10),
        );
      }

      // Smooth exponential damping for camera parameters and target pan
      currentPitch = THREE.MathUtils.damp(currentPitch, cfg.pitchDeg, 9, delta);
      currentYaw = THREE.MathUtils.damp(currentYaw, cfg.yawDeg, 9, delta);
      currentDist = THREE.MathUtils.damp(currentDist, cfg.distance, 9, delta);

      _currentTarget.x = THREE.MathUtils.damp(_currentTarget.x, _desiredTarget.x, 10, delta);
      _currentTarget.z = THREE.MathUtils.damp(_currentTarget.z, _desiredTarget.z, 10, delta);

      computeSphericalOffset(currentPitch, currentYaw, currentDist, _desiredCamPos);
      _desiredCamPos.add(_currentTarget);

      perspCamera.position.copy(_desiredCamPos);
      perspCamera.lookAt(_currentTarget);

      orthoCamera.position.copy(_desiredCamPos);
      orthoCamera.lookAt(_currentTarget);

      const halfH = currentDist * 0.42;
      const asp = perspCamera.aspect;
      if (Math.abs(orthoCamera.top - halfH) > 0.005) {
        orthoCamera.left = -halfH * asp;
        orthoCamera.right = halfH * asp;
        orthoCamera.top = halfH;
        orthoCamera.bottom = -halfH;
        orthoCamera.updateProjectionMatrix();
      }

      // Toggle helpers
      axesHelper.visible = cfg.showOriginAxes;
      gridHelper.visible = cfg.showGrid;
      brazierGroup.visible = cfg.showBraziers;

      // Subtle origin crystal levitation & rotation
      const crystal = originMonument.getObjectByName('OriginSpireCrystal');
      if (crystal) {
        crystal.rotation.y = elapsed * 0.45;
        crystal.position.y = 1.05 + Math.sin(elapsed * 1.8) * 0.04;
      }

      // Brazier ember flicker
      if (cfg.showBraziers) {
        for (const b of brazierLights) {
          const wave =
            Math.sin(elapsed * 5.2 + b.phase) * 0.65 +
            Math.sin(elapsed * 11.4 + b.phase * 1.3) * 0.35;
          if (b.light) {
            b.light.intensity = 6.2 + wave * 1.1;
          }
          const s = 1 + wave * 0.05;
          b.flameMesh.scale.set(1.25 * s, 0.55 * s, 1.25 * s);
        }
      }

      // Ground Click Marker visibility & animation (hides cleanly upon arrival)
      if (movement.phase === 'moving' && movement.finalDestination) {
        clickMarker.group.visible = true;
        clickMarker.group.position.set(
          movement.finalDestination.x,
          0,
          movement.finalDestination.z,
        );
        clickPulse = THREE.MathUtils.damp(clickPulse, 0, 5.5, delta);
        const pulseScale = 1 + clickPulse * 0.38;
        clickMarker.outerRing.scale.setScalar(pulseScale);
        clickMarker.outerRing.rotation.z = elapsed * 0.55;
        clickMarker.innerRing.rotation.z = -elapsed * 1.1;
        clickMarker.beaconPin.rotation.y = elapsed * 1.8;
        clickMarker.beaconPin.position.y =
          0.44 + Math.sin(elapsed * 3.0) * 0.06 + clickPulse * 0.18;
      } else {
        clickMarker.group.visible = false;
      }

      // Visual Navigation Path Indicator
      updatePathVisuals(elapsed, cfg.showPath);

      // Throttled HUD telemetry sync (immediate on phase transition, ~15Hz while moving)
      const nowPerf = performance.now();
      if (
        movement.phase !== lastReportedPhase ||
        (movement.phase === 'moving' && nowPerf - lastTelemetryTime > 66)
      ) {
        lastReportedPhase = movement.phase;
        lastTelemetryTime = nowPerf;
        const distToTarget = movement.finalDestination
          ? Math.hypot(
              movement.finalDestination.x - movement.x,
              movement.finalDestination.z - movement.z,
            )
          : 0;
        callbacksRef.current.onTelemetryChange({
          x: movement.x,
          z: movement.z,
          phase: movement.phase,
          speed: movement.currentSpeed,
          distanceToTarget: distToTarget,
          waypointCount: movement.waypoints.length,
          clamped: movement.lastDestinationClamped,
        });
      }

      renderer.render(scene, getActiveCamera());

      if (isSoftwareGl) {
        afterDraw(tick);
      } else {
        frameId = requestAnimationFrame(tick);
      }
    };

    tick();

    return () => {
      disposed = true;
      cancelAnimationFrame(frameId);
      clearTimeout(frameId);
      resizeObserver.disconnect();

      dom.removeEventListener('pointerdown', handlePointerDown);
      dom.removeEventListener('pointermove', handlePointerMove);
      dom.removeEventListener('pointerup', handlePointerUp);
      dom.removeEventListener('pointercancel', handlePointerUp);
      dom.removeEventListener('pointerleave', handlePointerLeave);
      dom.removeEventListener('wheel', handleWheel);
      dom.removeEventListener('contextmenu', handleContextMenu);
      dom.removeEventListener('webglcontextlost', handleContextLost);
      dom.removeEventListener('webglcontextrestored', handleContextRestored);

      scene.traverse((obj) => {
        if (obj instanceof THREE.Mesh || obj instanceof THREE.Line) {
          obj.geometry.dispose();
          if (Array.isArray(obj.material)) {
            obj.material.forEach((m) => m.dispose());
          } else {
            obj.material.dispose();
          }
        }
      });

      stoneTex.map.dispose();
      stoneTex.bumpMap.dispose();
      stoneTex.roughnessMap.dispose();
      metalTex.dispose();
      runeTex.dispose();
      contactTex.dispose();
      envTarget.dispose();

      renderer.dispose();
      if (dom.parentNode === container) {
        container.removeChild(dom);
      }
    };
  }, []);

  if (webglUnavailable || contextLost) {
    return (
      <div className="flex h-full w-full flex-col items-center justify-center bg-[#0B0D10] p-8 text-center">
        <div className="max-w-md border border-white/10 bg-[#14171D] p-6">
          <h2 className="font-display text-xl text-[#E5E0D8]">
            {contextLost ? 'WebGL Context Interrupted' : 'WebGL Unavailable'}
          </h2>
          <p className="mt-2 text-sm text-[#9CA3AF]">
            {contextLost
              ? 'The browser suspended GPU rendering. Reload or restore the tab to resume the 3D arena.'
              : 'Hardware or software WebGL2 could not be initialized. You can still inspect the Rust repository and RON validator.'}
          </p>
        </div>
      </div>
    );
  }

  return (
    <div
      ref={mountRef}
      className="h-full w-full cursor-crosshair select-none overflow-hidden bg-[#0B0D10]"
      aria-label="Project ARPG 3D Isometric Arena"
    />
  );
}
