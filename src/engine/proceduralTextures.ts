import * as THREE from 'three';

function hash2d(x: number, y: number): number {
  const n = Math.sin(x * 127.1 + y * 311.7) * 43758.5453123;
  return n - Math.floor(n);
}

/**
 * Generates procedural basalt flagstone albedo, bump, and roughness textures
 * using HTML5 Canvas so zero external texture files are required.
 */
export function createObsidianStoneTextures(maxAnisotropy: number): {
  map: THREE.CanvasTexture;
  bumpMap: THREE.CanvasTexture;
  roughnessMap: THREE.CanvasTexture;
} {
  const size = 512;

  const albedoCanvas = document.createElement('canvas');
  albedoCanvas.width = size;
  albedoCanvas.height = size;
  const albedoCtx = albedoCanvas.getContext('2d');

  const bumpCanvas = document.createElement('canvas');
  bumpCanvas.width = size;
  bumpCanvas.height = size;
  const bumpCtx = bumpCanvas.getContext('2d');

  const roughCanvas = document.createElement('canvas');
  roughCanvas.width = size;
  roughCanvas.height = size;
  const roughCtx = roughCanvas.getContext('2d');

  if (albedoCtx && bumpCtx && roughCtx) {
    // Base mortar dark slate
    albedoCtx.fillStyle = '#101318';
    albedoCtx.fillRect(0, 0, size, size);

    bumpCtx.fillStyle = '#1a1a1a';
    bumpCtx.fillRect(0, 0, size, size);

    roughCtx.fillStyle = '#e5e5e5';
    roughCtx.fillRect(0, 0, size, size);

    const rows = 4;
    const cols = 4;
    const cellW = size / cols;
    const cellH = size / rows;
    const mortar = 5;

    for (let r = 0; r < rows; r++) {
      const offsetX = r % 2 === 1 ? cellW * 0.5 : 0;
      for (let c = -1; c <= cols; c++) {
        const seed = hash2d(c + 11, r + 23);
        const x = c * cellW + offsetX + mortar * 0.5;
        const y = r * cellH + mortar * 0.5;
        const w = cellW - mortar;
        const h = cellH - mortar;

        // Subtle stone tone variation (charcoal to cool slate)
        const baseL = Math.floor(24 + seed * 14);
        const blueShift = Math.floor(baseL + 4 + seed * 4);
        albedoCtx.fillStyle = `rgb(${baseL}, ${baseL + 2}, ${blueShift})`;
        albedoCtx.fillRect(x, y, w, h);

        // Chiseled edge highlight
        albedoCtx.strokeStyle = 'rgba(130, 142, 160, 0.10)';
        albedoCtx.lineWidth = 2;
        albedoCtx.strokeRect(x + 1, y + 1, w - 2, h - 2);

        // Bump height per slab
        const bumpVal = Math.floor(155 + seed * 45);
        bumpCtx.fillStyle = `rgb(${bumpVal}, ${bumpVal}, ${bumpVal})`;
        bumpCtx.fillRect(x, y, w, h);

        // Roughness variation (some weathered sheen in center)
        const roughVal = Math.floor(185 + (1 - seed) * 40);
        roughCtx.fillStyle = `rgb(${roughVal}, ${roughVal}, ${roughVal})`;
        roughCtx.fillRect(x, y, w, h);

        // Micro-pitting & stone grain
        for (let i = 0; i < 42; i++) {
          const px = x + hash2d(c * 31 + i, r * 17) * w;
          const py = y + hash2d(c * 13, r * 29 + i) * h;
          const radius = 1 + hash2d(i, c + r) * 3.5;
          const dark = hash2d(px, py) > 0.45;
          albedoCtx.fillStyle = dark
            ? 'rgba(8, 10, 14, 0.22)'
            : 'rgba(92, 102, 118, 0.10)';
          albedoCtx.beginPath();
          albedoCtx.arc(px, py, radius, 0, Math.PI * 2);
          albedoCtx.fill();

          bumpCtx.fillStyle = dark ? 'rgba(60,60,60,0.35)' : 'rgba(220,220,220,0.22)';
          bumpCtx.beginPath();
          bumpCtx.arc(px, py, radius, 0, Math.PI * 2);
          bumpCtx.fill();
        }
      }
    }
  }

  const configure = (canvas: HTMLCanvasElement, isColor: boolean): THREE.CanvasTexture => {
    const tex = new THREE.CanvasTexture(canvas);
    tex.wrapS = THREE.RepeatWrapping;
    tex.wrapT = THREE.RepeatWrapping;
    tex.repeat.set(14, 14);
    tex.anisotropy = maxAnisotropy;
    tex.colorSpace = isColor ? THREE.SRGBColorSpace : THREE.NoColorSpace;
    tex.needsUpdate = true;
    return tex;
  };

  return {
    map: configure(albedoCanvas, true),
    bumpMap: configure(bumpCanvas, false),
    roughnessMap: configure(roughCanvas, false),
  };
}

/**
 * Generates a weathered dark-bronze / wrought-iron brushed texture.
 */
export function createForgedMetalTexture(maxAnisotropy: number): THREE.CanvasTexture {
  const size = 256;
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext('2d');

  if (ctx) {
    ctx.fillStyle = '#2d2b2a';
    ctx.fillRect(0, 0, size, size);

    for (let y = 0; y < size; y += 2) {
      const v = hash2d(y, 7);
      ctx.fillStyle = v > 0.5 ? 'rgba(255,240,220,0.04)' : 'rgba(0,0,0,0.12)';
      ctx.fillRect(0, y, size, 1.5);
    }

    for (let i = 0; i < 90; i++) {
      const x = hash2d(i, 19) * size;
      const y = hash2d(23, i) * size;
      const r = 2 + hash2d(i, i) * 7;
      ctx.fillStyle = 'rgba(18, 16, 15, 0.25)';
      ctx.beginPath();
      ctx.arc(x, y, r, 0, Math.PI * 2);
      ctx.fill();
    }
  }

  const tex = new THREE.CanvasTexture(canvas);
  tex.wrapS = THREE.RepeatWrapping;
  tex.wrapT = THREE.RepeatWrapping;
  tex.anisotropy = maxAnisotropy;
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.needsUpdate = true;
  return tex;
}

/**
 * Generates an illuminated arcane rune ring texture for the ground click marker.
 */
export function createRuneCircleTexture(maxAnisotropy: number): THREE.CanvasTexture {
  const size = 512;
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext('2d');

  if (ctx) {
    const cx = size / 2;
    const cy = size / 2;
    ctx.clearRect(0, 0, size, size);

    // Soft radial aura
    const grad = ctx.createRadialGradient(cx, cy, 24, cx, cy, 236);
    grad.addColorStop(0, 'rgba(245, 158, 11, 0.35)');
    grad.addColorStop(0.55, 'rgba(217, 119, 6, 0.14)');
    grad.addColorStop(1, 'rgba(217, 119, 6, 0.0)');
    ctx.fillStyle = grad;
    ctx.beginPath();
    ctx.arc(cx, cy, 236, 0, Math.PI * 2);
    ctx.fill();

    // Outer double ring
    ctx.strokeStyle = 'rgba(251, 191, 36, 0.92)';
    ctx.lineWidth = 4;
    ctx.beginPath();
    ctx.arc(cx, cy, 206, 0, Math.PI * 2);
    ctx.stroke();

    ctx.strokeStyle = 'rgba(245, 158, 11, 0.55)';
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.arc(cx, cy, 184, 0, Math.PI * 2);
    ctx.stroke();

    // Cardinal & ordinal notches
    for (let i = 0; i < 16; i++) {
      const angle = (i / 16) * Math.PI * 2;
      const inner = i % 4 === 0 ? 156 : 170;
      const outer = 216;
      ctx.strokeStyle = i % 4 === 0 ? 'rgba(254, 243, 199, 0.95)' : 'rgba(245, 158, 11, 0.65)';
      ctx.lineWidth = i % 4 === 0 ? 4 : 2;
      ctx.beginPath();
      ctx.moveTo(cx + Math.cos(angle) * inner, cy + Math.sin(angle) * inner);
      ctx.lineTo(cx + Math.cos(angle) * outer, cy + Math.sin(angle) * outer);
      ctx.stroke();
    }

    // Inner diamond star
    ctx.strokeStyle = 'rgba(253, 224, 71, 0.78)';
    ctx.lineWidth = 2.5;
    ctx.beginPath();
    for (let i = 0; i <= 4; i++) {
      const angle = (i / 4) * Math.PI * 2;
      const r = 112;
      const px = cx + Math.cos(angle) * r;
      const py = cy + Math.sin(angle) * r;
      if (i === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    }
    ctx.stroke();
  }

  const tex = new THREE.CanvasTexture(canvas);
  tex.anisotropy = maxAnisotropy;
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.needsUpdate = true;
  return tex;
}

/**
 * Generates a soft radial contact shadow decal to ground hero props onto y=0.
 */
export function createContactShadowTexture(): THREE.CanvasTexture {
  const size = 256;
  const canvas = document.createElement('canvas');
  canvas.width = size;
  canvas.height = size;
  const ctx = canvas.getContext('2d');

  if (ctx) {
    const cx = size / 2;
    const grad = ctx.createRadialGradient(cx, cx, 10, cx, cx, cx);
    grad.addColorStop(0, 'rgba(0, 0, 0, 0.72)');
    grad.addColorStop(0.55, 'rgba(0, 0, 0, 0.30)');
    grad.addColorStop(1, 'rgba(0, 0, 0, 0.0)');
    ctx.fillStyle = grad;
    ctx.fillRect(0, 0, size, size);
  }

  const tex = new THREE.CanvasTexture(canvas);
  tex.colorSpace = THREE.SRGBColorSpace;
  tex.needsUpdate = true;
  return tex;
}
