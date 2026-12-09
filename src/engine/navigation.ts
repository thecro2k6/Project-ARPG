export interface PlanarPoint {
  x: number;
  z: number;
}

export interface GridCoord {
  x: number;
  z: number;
}

export type ObstacleFootprint =
  | { kind: 'circle'; x: number; z: number; radius: number }
  | { kind: 'aabb'; x: number; z: number; hx: number; hz: number };

export type DestinationResolution =
  | { kind: 'exact'; point: PlanarPoint; cell: GridCoord }
  | { kind: 'clamped'; point: PlanarPoint; cell: GridCoord }
  | { kind: 'unreachable' };

export type MovementPhase = 'idle' | 'moving';

export interface MovementConfig {
  baseMoveSpeed: number;
  movementSpeedMultiplier: number;
  actionSpeedMultiplier: number;
  acceleration: number;
  deceleration: number;
  arrivalTolerance: number;
  waypointTolerance: number;
  turnRateRadPerSec: number;
  maxStepDt: number;
  heldRetargetThreshold: number;
}

export const DEFAULT_MOVEMENT_CONFIG: MovementConfig = {
  baseMoveSpeed: 3.7,
  movementSpeedMultiplier: 1.0,
  actionSpeedMultiplier: 1.0,
  acceleration: 80.0,
  deceleration: 120.0,
  arrivalTolerance: 0.1,
  waypointTolerance: 0.15,
  turnRateRadPerSec: 18.0,
  maxStepDt: 0.05,
  heldRetargetThreshold: 0.15,
};

const COST_CARDINAL = 1000;
const COST_DIAGONAL = 1414;

const NEIGHBORS: ReadonlyArray<readonly [number, number, number]> = [
  [0, -1, COST_CARDINAL],
  [1, 0, COST_CARDINAL],
  [0, 1, COST_CARDINAL],
  [-1, 0, COST_CARDINAL],
  [1, -1, COST_DIAGONAL],
  [1, 1, COST_DIAGONAL],
  [-1, 1, COST_DIAGONAL],
  [-1, -1, COST_DIAGONAL],
];

interface HeapNode {
  f: number;
  h: number;
  idx: number;
  g: number;
}

class MinHeap {
  private items: HeapNode[] = [];

  get length(): number {
    return this.items.length;
  }

  push(node: HeapNode): void {
    this.items.push(node);
    this.siftUp(this.items.length - 1);
  }

  pop(): HeapNode | undefined {
    if (this.items.length === 0) return undefined;
    const top = this.items[0];
    const last = this.items.pop();
    if (this.items.length > 0 && last) {
      this.items[0] = last;
      this.siftDown(0);
    }
    return top;
  }

  private less(a: HeapNode, b: HeapNode): boolean {
    if (a.f !== b.f) return a.f < b.f;
    if (a.h !== b.h) return a.h < b.h;
    return a.idx < b.idx;
  }

  private siftUp(index: number): void {
    let i = index;
    while (i > 0) {
      const parent = (i - 1) >> 1;
      if (this.less(this.items[i], this.items[parent])) {
        const tmp = this.items[i];
        this.items[i] = this.items[parent];
        this.items[parent] = tmp;
        i = parent;
      } else {
        break;
      }
    }
  }

  private siftDown(index: number): void {
    let i = index;
    const len = this.items.length;
    while (true) {
      const left = (i << 1) + 1;
      const right = left + 1;
      let smallest = i;
      if (left < len && this.less(this.items[left], this.items[smallest])) {
        smallest = left;
      }
      if (right < len && this.less(this.items[right], this.items[smallest])) {
        smallest = right;
      }
      if (smallest === i) break;
      const tmp = this.items[i];
      this.items[i] = this.items[smallest];
      this.items[smallest] = tmp;
      i = smallest;
    }
  }
}

function pointInInflatedObstacle(
  px: number,
  pz: number,
  obs: ObstacleFootprint,
  agentRadius: number,
): boolean {
  if (obs.kind === 'circle') {
    const r = obs.radius + agentRadius;
    const dx = px - obs.x;
    const dz = pz - obs.z;
    return dx * dx + dz * dz <= r * r;
  }
  const dx = Math.abs(px - obs.x) - obs.hx;
  const dz = Math.abs(pz - obs.z) - obs.hz;
  if (dx <= 0 && dz <= 0) return true;
  const ox = Math.max(0, dx);
  const oz = Math.max(0, dz);
  return ox * ox + oz * oz <= agentRadius * agentRadius;
}

export class NavGrid2d {
  readonly minX: number;
  readonly minZ: number;
  readonly width: number;
  readonly height: number;
  readonly cellSize: number;
  readonly agentRadius: number;
  readonly maxClampRadius: number;
  readonly arenaWalkableRadius: number;
  readonly obstacles: ObstacleFootprint[];

  private readonly walkable: Uint8Array;
  private readonly components: Uint32Array;

  constructor(options: {
    halfExtent: number;
    cellSize: number;
    agentRadius: number;
    maxClampRadius: number;
    arenaWalkableRadius: number;
    obstacles: ObstacleFootprint[];
  }) {
    this.minX = -options.halfExtent;
    this.minZ = -options.halfExtent;
    this.cellSize = options.cellSize;
    this.width = Math.round((options.halfExtent * 2) / options.cellSize);
    this.height = this.width;
    this.agentRadius = options.agentRadius;
    this.maxClampRadius = options.maxClampRadius;
    this.arenaWalkableRadius = options.arenaWalkableRadius;
    this.obstacles = options.obstacles;

    const total = this.width * this.height;
    this.walkable = new Uint8Array(total);
    this.components = new Uint32Array(total);

    const maxR = options.arenaWalkableRadius - options.agentRadius;
    const maxRSq = maxR * maxR;

    for (let z = 0; z < this.height; z++) {
      for (let x = 0; x < this.width; x++) {
        const cx = this.minX + (x + 0.5) * this.cellSize;
        const cz = this.minZ + (z + 0.5) * this.cellSize;
        const insidePerimeter = cx * cx + cz * cz <= maxRSq;
        const hitsObs =
          !insidePerimeter ||
          this.obstacles.some((obs) =>
            pointInInflatedObstacle(cx, cz, obs, this.agentRadius),
          );
        this.walkable[z * this.width + x] = hitsObs ? 0 : 1;
      }
    }

    this.computeComponents();
  }

  get maxX(): number {
    return this.minX + this.width * this.cellSize;
  }

  get maxZ(): number {
    return this.minZ + this.height * this.cellSize;
  }

  private computeComponents(): void {
    const queue = new Int32Array(this.width * this.height);
    let nextId = 1;

    for (let start = 0; start < this.walkable.length; start++) {
      if (this.walkable[start] === 0 || this.components[start] !== 0) continue;
      const compId = nextId++;
      this.components[start] = compId;
      let head = 0;
      let tail = 0;
      queue[tail++] = start;

      while (head < tail) {
        const idx = queue[head++];
        const cx = idx % this.width;
        const cz = (idx / this.width) | 0;

        for (const [dx, dz] of NEIGHBORS) {
          const nx = cx + dx;
          const nz = cz + dz;
          if (nx < 0 || nz < 0 || nx >= this.width || nz >= this.height) continue;
          const nIdx = nz * this.width + nx;
          if (this.walkable[nIdx] === 0 || this.components[nIdx] !== 0) continue;
          if (dx !== 0 && dz !== 0) {
            if (
              this.walkable[cz * this.width + nx] === 0 ||
              this.walkable[nz * this.width + cx] === 0
            ) {
              continue;
            }
          }
          this.components[nIdx] = compId;
          queue[tail++] = nIdx;
        }
      }
    }
  }

  isCellWalkable(x: number, z: number): boolean {
    if (x < 0 || z < 0 || x >= this.width || z >= this.height) return false;
    return this.walkable[z * this.width + x] === 1;
  }

  componentAt(x: number, z: number): number {
    if (x < 0 || z < 0 || x >= this.width || z >= this.height) return 0;
    return this.components[z * this.width + x];
  }

  containsWorld(x: number, z: number): boolean {
    return (
      Number.isFinite(x) &&
      Number.isFinite(z) &&
      x >= this.minX &&
      x <= this.maxX &&
      z >= this.minZ &&
      z <= this.maxZ
    );
  }

  worldToCell(x: number, z: number): GridCoord | null {
    if (!this.containsWorld(x, z)) return null;
    const gx = Math.min(
      this.width - 1,
      Math.max(0, Math.floor((x - this.minX) / this.cellSize)),
    );
    const gz = Math.min(
      this.height - 1,
      Math.max(0, Math.floor((z - this.minZ) / this.cellSize)),
    );
    return { x: gx, z: gz };
  }

  cellCenter(coord: GridCoord): PlanarPoint {
    return {
      x: this.minX + (coord.x + 0.5) * this.cellSize,
      z: this.minZ + (coord.z + 0.5) * this.cellSize,
    };
  }

  isWorldPointClear(x: number, z: number): boolean {
    const cell = this.worldToCell(x, z);
    if (!cell || !this.isCellWalkable(cell.x, cell.z)) return false;
    const maxR = this.arenaWalkableRadius - this.agentRadius;
    if (x * x + z * z > maxR * maxR) return false;
    return !this.obstacles.some((obs) =>
      pointInInflatedObstacle(x, z, obs, this.agentRadius),
    );
  }

  private findStartWalkableCell(x: number, z: number): GridCoord | null {
    const cell = this.worldToCell(x, z);
    if (!cell) return null;
    if (this.isCellWalkable(cell.x, cell.z)) return cell;

    let bestDistSq = Infinity;
    let bestIdx = Infinity;
    let best: GridCoord | null = null;
    for (let dz = -1; dz <= 1; dz++) {
      for (let dx = -1; dx <= 1; dx++) {
        if (dx === 0 && dz === 0) continue;
        const nx = cell.x + dx;
        const nz = cell.z + dz;
        if (!this.isCellWalkable(nx, nz)) continue;
        const center = this.cellCenter({ x: nx, z: nz });
        const dSq = (center.x - x) ** 2 + (center.z - z) ** 2;
        const idx = nz * this.width + nx;
        if (dSq < bestDistSq || (dSq === bestDistSq && idx < bestIdx)) {
          bestDistSq = dSq;
          bestIdx = idx;
          best = { x: nx, z: nz };
        }
      }
    }
    return best;
  }

  resolveDestination(
    agentPos: PlanarPoint,
    requested: PlanarPoint,
  ): DestinationResolution {
    if (!Number.isFinite(requested.x) || !Number.isFinite(requested.z)) {
      return { kind: 'unreachable' };
    }
    const startCell = this.findStartWalkableCell(agentPos.x, agentPos.z);
    if (!startCell) return { kind: 'unreachable' };
    const startComp = this.componentAt(startCell.x, startCell.z);
    if (startComp === 0) return { kind: 'unreachable' };

    const clampedReqX = Math.max(this.minX, Math.min(this.maxX, requested.x));
    const clampedReqZ = Math.max(this.minZ, Math.min(this.maxZ, requested.z));

    const exactCell = this.worldToCell(clampedReqX, clampedReqZ);
    if (
      exactCell &&
      this.isWorldPointClear(clampedReqX, clampedReqZ) &&
      this.componentAt(exactCell.x, exactCell.z) === startComp
    ) {
      return {
        kind: 'exact',
        point: { x: clampedReqX, z: clampedReqZ },
        cell: exactCell,
      };
    }

    // Clamp to nearest reachable walkable cell within maxClampRadius
    const originCell = this.worldToCell(clampedReqX, clampedReqZ);
    if (!originCell) return { kind: 'unreachable' };
    const cellRadius = Math.ceil(this.maxClampRadius / this.cellSize) + 2;
    const maxRadiusSq = this.maxClampRadius * this.maxClampRadius;

    let bestDistSq = Infinity;
    let bestIdx = Infinity;
    let bestCell: GridCoord | null = null;
    let bestPoint: PlanarPoint | null = null;

    for (let dz = -cellRadius; dz <= cellRadius; dz++) {
      for (let dx = -cellRadius; dx <= cellRadius; dx++) {
        const nx = originCell.x + dx;
        const nz = originCell.z + dz;
        if (!this.isCellWalkable(nx, nz)) continue;
        if (this.componentAt(nx, nz) !== startComp) continue;
        const center = this.cellCenter({ x: nx, z: nz });
        const dSq = (center.x - clampedReqX) ** 2 + (center.z - clampedReqZ) ** 2;
        if (dSq > maxRadiusSq) continue;
        const idx = nz * this.width + nx;
        if (dSq < bestDistSq || (dSq === bestDistSq && idx < bestIdx)) {
          bestDistSq = dSq;
          bestIdx = idx;
          bestCell = { x: nx, z: nz };
          bestPoint = center;
        }
      }
    }

    if (!bestCell || !bestPoint) return { kind: 'unreachable' };
    return { kind: 'clamped', point: bestPoint, cell: bestCell };
  }

  hasGridLineOfSight(a: GridCoord, b: GridCoord): boolean {
    if (!this.isCellWalkable(a.x, a.z) || !this.isCellWalkable(b.x, b.z)) {
      return false;
    }
    let x = a.x;
    let z = a.z;
    const dx = Math.abs(b.x - x);
    const dz = Math.abs(b.z - z);
    const sx = x < b.x ? 1 : -1;
    const sz = z < b.z ? 1 : -1;
    let err = dx - dz;
    const steps = dx + dz;

    for (let i = 0; i <= steps; i++) {
      if (!this.isCellWalkable(x, z)) return false;
      if (x === b.x && z === b.z) return true;
      const e2 = 2 * err;
      if (e2 > -dz && e2 < dx) {
        if (!this.isCellWalkable(x + sx, z) || !this.isCellWalkable(x, z + sz)) {
          return false;
        }
        err -= dz;
        err += dx;
        x += sx;
        z += sz;
      } else if (e2 > -dz) {
        err -= dz;
        x += sx;
      } else {
        err += dx;
        z += sz;
      }
    }
    return this.isCellWalkable(b.x, b.z);
  }

  isWorldSegmentClear(from: PlanarPoint, to: PlanarPoint): boolean {
    if (!this.isWorldPointClear(to.x, to.z)) return false;
    const dist = Math.hypot(to.x - from.x, to.z - from.z);
    const stepLen = Math.max(this.cellSize * 0.45, 0.05);
    const samples = Math.max(1, Math.ceil(dist / stepLen));
    for (let i = 1; i <= samples; i++) {
      const t = i / samples;
      const sx = from.x + (to.x - from.x) * t;
      const sz = from.z + (to.z - from.z) * t;
      if (!this.isWorldPointClear(sx, sz)) return false;
    }
    return true;
  }

  hasWorldLineOfSight(from: PlanarPoint, to: PlanarPoint): boolean {
    const startCell = this.findStartWalkableCell(from.x, from.z);
    const endCell = this.worldToCell(to.x, to.z);
    if (!startCell || !endCell) return false;
    return (
      this.hasGridLineOfSight(startCell, endCell) &&
      this.isWorldSegmentClear(from, to)
    );
  }

  findPath(start: PlanarPoint, goal: PlanarPoint): PlanarPoint[] | null {
    const startCell = this.findStartWalkableCell(start.x, start.z);
    const goalCell = this.worldToCell(goal.x, goal.z);
    if (!startCell || !goalCell || !this.isWorldPointClear(goal.x, goal.z)) {
      return null;
    }

    const startComp = this.componentAt(startCell.x, startCell.z);
    const goalComp = this.componentAt(goalCell.x, goalCell.z);
    if (startComp === 0 || startComp !== goalComp) return null;

    if (startCell.x === goalCell.x && startCell.z === goalCell.z) {
      return Math.hypot(goal.x - start.x, goal.z - start.z) > 1e-4 ? [goal] : [];
    }

    const total = this.width * this.height;
    const startIdx = startCell.z * this.width + startCell.x;
    const goalIdx = goalCell.z * this.width + goalCell.x;

    const gScores = new Float64Array(total);
    gScores.fill(Infinity);
    const cameFrom = new Int32Array(total);
    cameFrom.fill(-1);
    const closed = new Uint8Array(total);

    const octile = (ax: number, az: number, bx: number, bz: number) => {
      const dx = Math.abs(ax - bx);
      const dz = Math.abs(az - bz);
      const minD = Math.min(dx, dz);
      const maxD = Math.max(dx, dz);
      return COST_DIAGONAL * minD + COST_CARDINAL * (maxD - minD);
    };

    gScores[startIdx] = 0;
    const startH = octile(startCell.x, startCell.z, goalCell.x, goalCell.z);
    const open = new MinHeap();
    open.push({ f: startH, h: startH, idx: startIdx, g: 0 });

    let found = false;
    while (open.length > 0) {
      const current = open.pop();
      if (!current) break;
      if (current.idx === goalIdx) {
        found = true;
        break;
      }
      if (closed[current.idx] === 1) continue;
      closed[current.idx] = 1;

      const cx = current.idx % this.width;
      const cz = (current.idx / this.width) | 0;

      for (const [dx, dz, stepCost] of NEIGHBORS) {
        const nx = cx + dx;
        const nz = cz + dz;
        if (!this.isCellWalkable(nx, nz)) continue;
        if (dx !== 0 && dz !== 0) {
          if (!this.isCellWalkable(cx + dx, cz) || !this.isCellWalkable(cx, cz + dz)) {
            continue;
          }
        }
        const nIdx = nz * this.width + nx;
        if (closed[nIdx] === 1) continue;

        const tentativeG = current.g + stepCost;
        if (tentativeG < gScores[nIdx]) {
          gScores[nIdx] = tentativeG;
          cameFrom[nIdx] = current.idx;
          const h = octile(nx, nz, goalCell.x, goalCell.z);
          open.push({ f: tentativeG + h, h, idx: nIdx, g: tentativeG });
        }
      }
    }

    if (!found) return null;

    const rawCells: GridCoord[] = [];
    let cur = goalIdx;
    while (cur !== -1) {
      rawCells.push({ x: cur % this.width, z: (cur / this.width) | 0 });
      if (cur === startIdx) break;
      cur = cameFrom[cur];
    }
    rawCells.reverse();

    return this.smoothPath(rawCells, start, goal);
  }

  private smoothPath(
    cells: GridCoord[],
    start: PlanarPoint,
    goal: PlanarPoint,
  ): PlanarPoint[] {
    if (cells.length === 0) return [];
    if (cells.length === 1) {
      return Math.hypot(goal.x - start.x, goal.z - start.z) > 1e-4 ? [goal] : [];
    }

    const smoothed: PlanarPoint[] = [];
    let anchorIdx = 0;
    let anchorWorld = start;

    while (anchorIdx + 1 < cells.length) {
      let furthest = anchorIdx + 1;
      for (let cand = anchorIdx + 2; cand < cells.length; cand++) {
        const candWorld =
          cand === cells.length - 1 ? goal : this.cellCenter(cells[cand]);
        if (this.hasWorldLineOfSight(anchorWorld, candWorld)) {
          furthest = cand;
        }
      }

      if (furthest === cells.length - 1) {
        if (this.hasWorldLineOfSight(anchorWorld, goal)) {
          smoothed.push(goal);
        } else {
          const lastCenter = this.cellCenter(cells[furthest]);
          smoothed.push(lastCenter);
          if (Math.hypot(goal.x - lastCenter.x, goal.z - lastCenter.z) > 1e-4) {
            smoothed.push(goal);
          }
        }
        break;
      }

      const wp = this.cellCenter(cells[furthest]);
      smoothed.push(wp);
      anchorWorld = wp;
      anchorIdx = furthest;
    }

    if (
      smoothed.length === 0 &&
      Math.hypot(goal.x - start.x, goal.z - start.z) > 1e-4
    ) {
      smoothed.push(goal);
    }

    return smoothed;
  }
}

function wrapAngle(angle: number): number {
  let a = (angle + Math.PI) % (Math.PI * 2);
  if (a < 0) a += Math.PI * 2;
  a -= Math.PI;
  return a;
}

export function directionToYaw(dx: number, dz: number): number {
  if (dx === 0 && dz === 0) return 0;
  return Math.atan2(-dx, -dz);
}

export class PlanarMovementController {
  phase: MovementPhase = 'idle';
  x: number;
  z: number;
  currentSpeed = 0;
  activeDirX = 0;
  activeDirZ = 0;
  hasActiveDir = false;
  facingYaw = 0;
  waypoints: PlanarPoint[] = [];
  finalDestination: PlanarPoint | null = null;
  targetCell: GridCoord | null = null;
  lastDestinationClamped = false;

  constructor(spawnX: number, spawnZ: number, facingYaw = 0) {
    this.x = spawnX;
    this.z = spawnZ;
    this.facingYaw = wrapAngle(facingYaw);
  }

  stop(): void {
    this.phase = 'idle';
    this.currentSpeed = 0;
    this.hasActiveDir = false;
    this.waypoints = [];
    this.finalDestination = null;
    this.targetCell = null;
  }

  private reorientScalarSpeed(nx: number, nz: number): void {
    if (this.hasActiveDir) {
      const dot = this.activeDirX * nx + this.activeDirZ * nz;
      this.currentSpeed = Math.max(0, dot) * this.currentSpeed;
    }
    this.activeDirX = nx;
    this.activeDirZ = nz;
    this.hasActiveDir = true;
  }

  retargetWithGrid(
    grid: NavGrid2d,
    requestedX: number,
    requestedZ: number,
    config: MovementConfig,
    isHeld: boolean,
  ): DestinationResolution | null {
    const resolution = grid.resolveDestination(
      { x: this.x, z: this.z },
      { x: requestedX, z: requestedZ },
    );
    if (resolution.kind === 'unreachable') {
      return null;
    }

    const { point, cell } = resolution;
    this.lastDestinationClamped = resolution.kind === 'clamped';

    if (Math.hypot(point.x - this.x, point.z - this.z) <= config.arrivalTolerance) {
      this.stop();
      return resolution;
    }

    if (
      isHeld &&
      this.phase === 'moving' &&
      this.targetCell &&
      this.targetCell.x === cell.x &&
      this.targetCell.z === cell.z
    ) {
      if (
        this.finalDestination &&
        Math.hypot(
          this.finalDestination.x - point.x,
          this.finalDestination.z - point.z,
        ) < config.heldRetargetThreshold
      ) {
        return resolution;
      }

      const anchor =
        this.waypoints.length >= 2
          ? this.waypoints[this.waypoints.length - 2]
          : { x: this.x, z: this.z };

      if (grid.hasWorldLineOfSight(anchor, point)) {
        if (this.waypoints.length > 0) {
          this.waypoints[this.waypoints.length - 1] = point;
        } else {
          this.waypoints.push(point);
        }
        this.finalDestination = point;
        if (this.waypoints.length === 1) {
          const dx = point.x - this.x;
          const dz = point.z - this.z;
          const len = Math.hypot(dx, dz);
          if (len > 1e-5) {
            this.reorientScalarSpeed(dx / len, dz / len);
          }
        }
        return resolution;
      }
    }

    const path = grid.findPath({ x: this.x, z: this.z }, point);
    if (!path || path.length === 0) {
      return null;
    }

    const first = path[0];
    const dx = first.x - this.x;
    const dz = first.z - this.z;
    const len = Math.hypot(dx, dz);
    if (len <= 1e-6) {
      this.stop();
      return resolution;
    }

    this.reorientScalarSpeed(dx / len, dz / len);
    this.waypoints = path;
    this.finalDestination = point;
    this.targetCell = cell;
    this.phase = 'moving';
    return resolution;
  }

  step(dtSeconds: number, config: MovementConfig, grid: NavGrid2d): boolean {
    if (this.phase !== 'moving' || this.waypoints.length === 0) {
      this.stop();
      return false;
    }
    if (!Number.isFinite(dtSeconds) || dtSeconds <= 0) {
      return false;
    }

    const maxDt = Math.max(0.005, config.maxStepDt);
    let remainingDt = Math.min(dtSeconds, maxDt);

    const targetSpeed = Math.max(
      0,
      config.baseMoveSpeed *
        Math.max(0, config.movementSpeedMultiplier) *
        Math.max(0, config.actionSpeedMultiplier),
    );
    if (targetSpeed <= 0) {
      this.currentSpeed = 0;
      return false;
    }

    const maxSegments = this.waypoints.length + 2;
    for (let s = 0; s < maxSegments && remainingDt > 1e-6; s++) {
      const target = this.waypoints[0];
      if (!target) {
        this.stop();
        return true;
      }

      const isFinal = this.waypoints.length === 1;
      const dist = Math.hypot(target.x - this.x, target.z - this.z);

      if (!isFinal && dist <= config.waypointTolerance) {
        this.waypoints.shift();
        const nextWp = this.waypoints[0];
        if (nextWp) {
          const ndx = nextWp.x - this.x;
          const ndz = nextWp.z - this.z;
          const nlen = Math.hypot(ndx, ndz);
          if (nlen > 1e-6) this.reorientScalarSpeed(ndx / nlen, ndz / nlen);
        }
        continue;
      }

      if (isFinal && dist <= config.arrivalTolerance) {
        if (grid.isWorldPointClear(target.x, target.z)) {
          this.x = target.x;
          this.z = target.z;
        }
        this.stop();
        return true;
      }

      const len = dist;
      if (len <= 1e-6) {
        this.waypoints.shift();
        continue;
      }
      const dirX = (target.x - this.x) / len;
      const dirZ = (target.z - this.z) / len;
      this.reorientScalarSpeed(dirX, dirZ);

      let desiredSpeed = targetSpeed;
      if (isFinal) {
        const brakeDist = (targetSpeed * targetSpeed) / (2 * config.deceleration);
        if (dist <= brakeDist) {
          const floor = Math.max(0.5 * targetSpeed, config.arrivalTolerance / maxDt);
          desiredSpeed = Math.min(
            targetSpeed,
            Math.max(floor, Math.sqrt(2 * config.deceleration * dist)),
          );
        }
      }

      if (this.currentSpeed < desiredSpeed) {
        this.currentSpeed = Math.min(
          desiredSpeed,
          this.currentSpeed + config.acceleration * remainingDt,
        );
      } else {
        this.currentSpeed = Math.max(
          desiredSpeed,
          this.currentSpeed - config.deceleration * remainingDt,
        );
      }

      if (this.currentSpeed <= 1e-6) break;
      const stepDist = this.currentSpeed * remainingDt;
      const desiredYaw = directionToYaw(dirX, dirZ);

      if (stepDist >= dist) {
        if (!grid.hasWorldLineOfSight({ x: this.x, z: this.z }, target)) {
          this.currentSpeed = 0;
          if (this.finalDestination) {
            this.retargetWithGrid(
              grid,
              this.finalDestination.x,
              this.finalDestination.z,
              config,
              false,
            );
          }
          return false;
        }
        const consumedDt = Math.min(remainingDt, dist / this.currentSpeed);
        this.rotateTowardsYaw(desiredYaw, config.turnRateRadPerSec * consumedDt);
        this.x = target.x;
        this.z = target.z;
        remainingDt = Math.max(0, remainingDt - consumedDt);
        this.waypoints.shift();

        if (isFinal) {
          this.stop();
          return true;
        }
        const nextWp = this.waypoints[0];
        if (nextWp) {
          const ndx = nextWp.x - this.x;
          const ndz = nextWp.z - this.z;
          const nlen = Math.hypot(ndx, ndz);
          if (nlen > 1e-6) this.reorientScalarSpeed(ndx / nlen, ndz / nlen);
        }
      } else {
        const cx = this.x + dirX * stepDist;
        const cz = this.z + dirZ * stepDist;
        if (grid.isWorldSegmentClear({ x: this.x, z: this.z }, { x: cx, z: cz })) {
          this.rotateTowardsYaw(desiredYaw, config.turnRateRadPerSec * remainingDt);
          this.x = cx;
          this.z = cz;
          remainingDt = 0;

          if (
            isFinal &&
            Math.hypot(target.x - this.x, target.z - this.z) <= config.arrivalTolerance
          ) {
            if (grid.isWorldPointClear(target.x, target.z)) {
              this.x = target.x;
              this.z = target.z;
            }
            this.stop();
            return true;
          }
        } else {
          this.currentSpeed = 0;
          if (this.finalDestination) {
            this.retargetWithGrid(
              grid,
              this.finalDestination.x,
              this.finalDestination.z,
              config,
              false,
            );
          }
          return false;
        }
      }
    }

    return false;
  }

  private rotateTowardsYaw(targetYaw: number, maxDelta: number): void {
    const delta = wrapAngle(targetYaw - this.facingYaw);
    if (Math.abs(delta) <= maxDelta) {
      this.facingYaw = wrapAngle(targetYaw);
    } else {
      this.facingYaw = wrapAngle(this.facingYaw + Math.sign(delta) * maxDelta);
    }
  }
}
