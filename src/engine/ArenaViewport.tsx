import { useEffect, useRef, useState } from 'react';
import * as THREE from 'three';
import { RoomEnvironment } from 'three/addons/environments/RoomEnvironment.js';
import type { CameraConfig, GroundClickPoint, HoverPoint } from '../types/arpg';
import {
  createBasaltObelisk,
  createClickMarker,
  createEmberBrazier,
  createHoverReticle,
  createOriginMonument,
  createPerimeterCrags,
  createReferenceSentinel,
  type MaterialPalette,
} from './arenaGeometry';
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
  onDistanceChange: (distance: number) => void;
}

// Pre-allocated math helpers outside the render loop (zero GC churn)
const _raycaster = new THREE.Raycaster();
const _pointerNdc = new THREE.Vector2();
const _groundPlane = new THREE.Plane(new THREE.Vector3(0, 1, 0), 0);
const _intersectVec = new THREE.Vector3();
const _desiredCamPos = new THREE.Vector3();
const _currentTarget = new THREE.Vector3();
const _desiredTarget = new THREE.Vector3();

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
  onDistanceChange,
}: ArenaViewportProps) {
  const mountRef = useRef<HTMLDivElement | null>(null);
  const [contextLost, setContextLost] = useState(false);
  const [webglUnavailable, setWebglUnavailable] = useState(false);

  const configRef = useRef(config);
  configRef.current = config;

  const callbacksRef = useRef({
    onGroundClick,
    onHoverChange,
    onDistanceChange,
  });
  callbacksRef.current = {
    onGroundClick,
    onHoverChange,
    onDistanceChange,
  };

  const resetFlagRef = useRef(resetSignal);
  useEffect(() => {
    if (resetSignal !== resetFlagRef.current) {
      resetFlagRef.current = resetSignal;
      _desiredTarget.set(0, 0, 0);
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

    _currentTarget.set(0, 0, 0);
    _desiredTarget.set(0, 0, 0);
    computeSphericalOffset(
      configRef.current.pitchDeg,
      configRef.current.yawDeg,
      configRef.current.distance,
      _desiredCamPos,
    );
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
    const gridHelper = new THREE.GridHelper(36, 36, 0x7c5827, 0x222833);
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

    // Hover Reticle & Animated Ground Click Marker
    const hoverReticle = createHoverReticle();
    hoverReticle.visible = false;
    scene.add(hoverReticle);

    const clickMarker = createClickMarker(runeTex);
    clickMarker.group.position.set(2.5, 0, 2.5);
    scene.add(clickMarker.group);

    let clickPulse = 1.0;
    let totalClicks = 0;

    // Emit initial default click coordinate so HUD starts populated
    callbacksRef.current.onGroundClick({
      x: 2.5,
      y: 0,
      z: 2.5,
      distanceFromOrigin: Math.hypot(2.5, 2.5),
      timestamp: Date.now(),
      clickCount: 0,
    });

    if (!isSoftwareGl) {
      renderer.compile(scene, perspCamera);
    }

    // Pointer Interaction State
    let isPanning = false;
    let pointerDownButton = -1;
    let downClientX = 0;
    let downClientY = 0;
    let lastClientX = 0;
    let lastClientY = 0;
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

      // Clamp to playable ground plane extents
      _intersectVec.x = THREE.MathUtils.clamp(_intersectVec.x, -34, 34);
      _intersectVec.z = THREE.MathUtils.clamp(_intersectVec.z, -34, 34);
      return true;
    };

    const handlePointerDown = (e: PointerEvent) => {
      pointerDownButton = e.button;
      downClientX = e.clientX;
      downClientY = e.clientY;
      lastClientX = e.clientX;
      lastClientY = e.clientY;

      // Right-click, middle-click, or Shift+left-click pans the camera target
      if (e.button === 1 || e.button === 2 || (e.button === 0 && e.shiftKey)) {
        isPanning = true;
        renderer.domElement.setPointerCapture(e.pointerId);
      }
    };

    const handlePointerMove = (e: PointerEvent) => {
      if (isPanning) {
        const dx = e.clientX - lastClientX;
        const dy = e.clientY - lastClientY;
        lastClientX = e.clientX;
        lastClientY = e.clientY;

        const yawRad = THREE.MathUtils.degToRad(configRef.current.yawDeg);
        const panScale = configRef.current.distance * 0.0014;
        const cosY = Math.cos(yawRad);
        const sinY = Math.sin(yawRad);

        // Screen X moves along camera right; Screen Y moves along projected ground forward
        const moveX = (-dx * cosY - dy * sinY) * panScale;
        const moveZ = (dx * sinY - dy * cosY) * panScale;

        _desiredTarget.x = THREE.MathUtils.clamp(_desiredTarget.x + moveX, -14, 14);
        _desiredTarget.z = THREE.MathUtils.clamp(_desiredTarget.z + moveZ, -14, 14);
        return;
      }

      const now = performance.now();
      if (now - lastHoverTime < 28) return;
      lastHoverTime = now;

      if (raycastGround(e.clientX, e.clientY)) {
        hoverReticle.visible = true;
        hoverReticle.position.set(_intersectVec.x, 0, _intersectVec.z);
        callbacksRef.current.onHoverChange({
          x: _intersectVec.x,
          z: _intersectVec.z,
          valid: true,
        });
      } else {
        hoverReticle.visible = false;
        callbacksRef.current.onHoverChange({ x: 0, z: 0, valid: false });
      }
    };

    const handlePointerUp = (e: PointerEvent) => {
      if (isPanning) {
        isPanning = false;
        if (renderer.domElement.hasPointerCapture(e.pointerId)) {
          renderer.domElement.releasePointerCapture(e.pointerId);
        }
        pointerDownButton = -1;
        return;
      }

      const movedDist = Math.hypot(e.clientX - downClientX, e.clientY - downClientY);
      if (pointerDownButton === 0 && !e.shiftKey && movedDist < 6) {
        if (raycastGround(e.clientX, e.clientY)) {
          totalClicks += 1;
          clickMarker.group.position.set(_intersectVec.x, 0, _intersectVec.z);
          clickPulse = 1.0;

          callbacksRef.current.onGroundClick({
            x: _intersectVec.x,
            y: 0,
            z: _intersectVec.z,
            distanceFromOrigin: Math.hypot(_intersectVec.x, _intersectVec.z),
            timestamp: Date.now(),
            clickCount: totalClicks,
          });
        }
      }
      pointerDownButton = -1;
    };

    const handlePointerLeave = () => {
      hoverReticle.visible = false;
      callbacksRef.current.onHoverChange({ x: 0, z: 0, valid: false });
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

      // Update ortho frustum smoothly with distance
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

      // Ground Click Marker animation
      clickPulse = THREE.MathUtils.damp(clickPulse, 0, 5.5, delta);
      const pulseScale = 1 + clickPulse * 0.38;
      clickMarker.outerRing.scale.setScalar(pulseScale);
      clickMarker.outerRing.rotation.z = elapsed * 0.55;
      clickMarker.innerRing.rotation.z = -elapsed * 1.1;
      clickMarker.beaconPin.rotation.y = elapsed * 1.8;
      clickMarker.beaconPin.position.y =
        0.44 + Math.sin(elapsed * 3.0) * 0.06 + clickPulse * 0.18;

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
      dom.removeEventListener('pointerleave', handlePointerLeave);
      dom.removeEventListener('wheel', handleWheel);
      dom.removeEventListener('contextmenu', handleContextMenu);
      dom.removeEventListener('webglcontextlost', handleContextLost);
      dom.removeEventListener('webglcontextrestored', handleContextRestored);

      scene.traverse((obj) => {
        if (obj instanceof THREE.Mesh) {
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
              : 'Hardware or software WebGL2 could not be initialized. You can still inspect the Rust Phase 0 repository and RON validator.'}
          </p>
        </div>
      </div>
    );
  }

  return (
    <div
      ref={mountRef}
      className="h-full w-full cursor-crosshair select-none overflow-hidden bg-[#0B0D10]"
      aria-label="Project ARPG Phase 0 3D Isometric Arena"
    />
  );
}
