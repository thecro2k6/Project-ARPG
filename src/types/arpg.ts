export type ProjectionMode = 'perspective' | 'orthographic';

export interface CameraConfig {
  pitchDeg: number;
  yawDeg: number;
  distance: number;
  projection: ProjectionMode;
  showOriginAxes: boolean;
  showGrid: boolean;
  showBraziers: boolean;
  showPath: boolean;
  followCamera: boolean;
}

export interface GroundClickPoint {
  x: number;
  y: number;
  z: number;
  distanceFromOrigin: number;
  timestamp: number;
  clickCount: number;
  clamped?: boolean;
  waypointCount?: number;
}

export interface HoverPoint {
  x: number;
  z: number;
  valid: boolean;
  walkable: boolean;
  clampedX?: number;
  clampedZ?: number;
}

export interface PlayerNavTelemetry {
  x: number;
  z: number;
  phase: 'idle' | 'moving';
  speed: number;
  distanceToTarget: number;
  waypointCount: number;
  clamped: boolean;
}

export type RepoCategory =
  | 'root'
  | 'arpg_app'
  | 'arpg_domain'
  | 'arpg_content'
  | 'arpg_content_check'
  | 'assets'
  | 'fixtures'
  | 'docs';

export interface RepoFile {
  path: string;
  category: RepoCategory;
  language: 'rust' | 'toml' | 'ron' | 'markdown' | 'yaml' | 'text';
  summary: string;
  content: string;
}

export interface RonZoneFile {
  id: string;
  path: string;
  content: string;
}

export interface ParsedZoneMetadata {
  sourcePath: string;
  contentVersion: number;
  id: string;
  displayName: string;
}

export type ValidationSeverity = 'error';

export interface RonValidationIssue {
  code:
    | 'SYNTAX_ERROR'
    | 'MISSING_FIELD'
    | 'INVALID_ID'
    | 'INVALID_NAMESPACE'
    | 'UNSUPPORTED_VERSION'
    | 'DUPLICATE_ID'
    | 'EMPTY_DISPLAY_NAME';
  path: string;
  message: string;
  line?: number;
}

export interface RonValidationResult {
  exitCode: 0 | 1;
  checkedFiles: number;
  validZones: ParsedZoneMetadata[];
  issues: RonValidationIssue[];
}
