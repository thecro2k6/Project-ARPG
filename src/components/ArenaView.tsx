import { useEffect, useState } from 'react';
import {
  ChevronDown,
  ChevronUp,
  Compass,
  Crosshair,
  Flame,
  Grid,
  LocateFixed,
  RotateCcw,
  Route,
} from 'lucide-react';
import { ArenaViewport } from '../engine/ArenaViewport';
import type {
  CameraConfig,
  GroundClickPoint,
  HoverPoint,
  PlayerNavTelemetry,
} from '../types/arpg';

interface ArenaViewProps {
  config: CameraConfig;
  onConfigChange: (next: CameraConfig) => void;
  onResetDefaults: () => void;
}

const CAMERA_PRESETS: Array<{
  label: string;
  pitchDeg: number;
  yawDeg: number;
  distance: number;
}> = [
  { label: 'Isometric 48°', pitchDeg: 48, yawDeg: 45, distance: 18 },
  { label: 'Tactical 62°', pitchDeg: 62, yawDeg: 45, distance: 20 },
  { label: 'Cinematic 34°', pitchDeg: 34, yawDeg: 32, distance: 14 },
];

export function ArenaView({
  config,
  onConfigChange,
  onResetDefaults,
}: ArenaViewProps) {
  const [dockCollapsed, setDockCollapsed] = useState(false);
  const [resetTargetSignal, setResetTargetSignal] = useState(0);
  const [clickPoint, setClickPoint] = useState<GroundClickPoint>({
    x: 0,
    y: 0,
    z: 3.5,
    distanceFromOrigin: 3.5,
    timestamp: Date.now(),
    clickCount: 0,
    clamped: false,
    waypointCount: 0,
  });
  const [hoverPoint, setHoverPoint] = useState<HoverPoint>({
    x: 0,
    z: 0,
    valid: false,
    walkable: true,
  });
  const [telemetry, setTelemetry] = useState<PlayerNavTelemetry>({
    x: 0,
    z: 3.5,
    phase: 'idle',
    speed: 0,
    distanceToTarget: 0,
    waypointCount: 0,
    clamped: false,
  });

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (
        e.key.toLowerCase() === 'h' &&
        !(e.target instanceof HTMLInputElement) &&
        !(e.target instanceof HTMLTextAreaElement)
      ) {
        setDockCollapsed((prev) => !prev);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  const handleResetCamera = () => {
    onResetDefaults();
    setResetTargetSignal((n) => n + 1);
  };

  return (
    <div className="relative h-full w-full overflow-hidden bg-[#0B0D10]">
      {/* Full-viewport 3D WebGL Canvas */}
      <ArenaViewport
        config={config}
        resetSignal={resetTargetSignal}
        onGroundClick={setClickPoint}
        onHoverChange={setHoverPoint}
        onTelemetryChange={setTelemetry}
        onDistanceChange={(distance) => onConfigChange({ ...config, distance })}
        onFollowChange={(followCamera) =>
          onConfigChange({ ...config, followCamera })
        }
      />

      {/* Quiet Top-Left Viewport Instructions & Live Cursor/Player State */}
      <div className="pointer-events-none absolute top-4 left-5 z-10 flex flex-col gap-1">
        <div className="flex flex-wrap items-center gap-2 text-xs text-[#9CA3AF]">
          <span>Left-click or hold to move</span>
          <span aria-hidden="true">·</span>
          <span>Right-drag or Shift-drag to pan</span>
          <span aria-hidden="true">·</span>
          <span>Scroll to zoom</span>
        </div>
        <div className="font-mono-tabular flex flex-wrap items-center gap-2 text-xs text-[#E5E0D8]/85">
          <span>
            {hoverPoint.valid
              ? `Cursor (${hoverPoint.x.toFixed(2)}, ${hoverPoint.z.toFixed(2)})`
              : 'Cursor off ground'}
          </span>
          {hoverPoint.valid && !hoverPoint.walkable && (
            <>
              <span aria-hidden="true">·</span>
              <span className="text-amber-400">
                {hoverPoint.clampedX !== undefined &&
                hoverPoint.clampedZ !== undefined
                  ? `Obstacle (clamps to ${hoverPoint.clampedX.toFixed(1)}, ${hoverPoint.clampedZ.toFixed(1)})`
                  : 'Blocked'}
              </span>
            </>
          )}
          <span aria-hidden="true">·</span>
          <span>
            Player ({telemetry.x.toFixed(2)}, {telemetry.z.toFixed(2)})
          </span>
          <span aria-hidden="true">·</span>
          <span className={telemetry.phase === 'moving' ? 'text-amber-300' : 'text-[#9CA3AF]'}>
            {telemetry.phase === 'moving'
              ? `Moving ${telemetry.speed.toFixed(1)} m/s`
              : 'Idle'}
          </span>
        </div>
      </div>

      {/* Collapsible Bottom Control Dock (Zero Center Occlusion) */}
      <div
        className={`absolute bottom-5 left-1/2 z-20 w-[min(980px,94vw)] -translate-x-1/2 transition-transform duration-200 ease-out ${
          dockCollapsed ? 'translate-y-[calc(100%+20px)]' : 'translate-y-0'
        }`}
      >
        {/* Collapse / Expand Tab */}
        <div className="flex justify-center">
          <button
            type="button"
            onClick={() => setDockCollapsed((v) => !v)}
            className="flex items-center gap-1.5 border border-b-0 border-white/10 bg-[#14171D] px-3 py-1 text-xs font-medium text-[#9CA3AF] transition-colors hover:text-[#E5E0D8] focus-visible:outline-2 focus-visible:outline-amber-500 whitespace-nowrap shrink-0"
            title="Toggle camera dock (H)"
          >
            {dockCollapsed ? (
              <>
                <ChevronUp className="h-3.5 w-3.5" />
                <span>Show Controls (H)</span>
              </>
            ) : (
              <>
                <ChevronDown className="h-3.5 w-3.5" />
                <span>Hide Controls (H)</span>
              </>
            )}
          </button>
        </div>

        {/* Solid Dark Basalt Dock Surface (No backdrop-blur over WebGL) */}
        <div className="border border-white/10 bg-[#14171D] p-4 shadow-2xl">
          <div className="flex flex-wrap items-center justify-between gap-4 border-b border-white/8 pb-3">
            {/* Selected Navigation Target Readout */}
            <div className="flex flex-wrap items-center gap-4">
              <div className="flex items-center gap-2">
                <Crosshair className="h-4 w-4 text-amber-500" />
                <span className="text-xs font-medium text-[#9CA3AF]">
                  Destination
                </span>
              </div>
              <div className="font-mono-tabular flex flex-wrap items-center gap-3 text-sm text-[#E5E0D8]">
                <span>X {clickPoint.x.toFixed(2)}</span>
                <span className="text-white/20">/</span>
                <span>Z {clickPoint.z.toFixed(2)}</span>
                <span className="text-xs text-[#9CA3AF]">
                  {telemetry.phase === 'moving'
                    ? `${telemetry.distanceToTarget.toFixed(2)}m remaining · ${telemetry.waypointCount} wp`
                    : `${clickPoint.distanceFromOrigin.toFixed(2)}m from origin · ${clickPoint.clickCount} moves`}
                  {clickPoint.clamped ? ' · clamped' : ''}
                </span>
              </div>
            </div>

            {/* Camera Presets & Projection Toggle */}
            <div className="flex flex-wrap items-center gap-2">
              <div className="flex items-center border border-white/8 bg-[#0B0D10] p-0.5">
                {CAMERA_PRESETS.map((preset) => {
                  const active =
                    Math.abs(config.pitchDeg - preset.pitchDeg) < 1 &&
                    Math.abs(config.yawDeg - preset.yawDeg) < 1;
                  return (
                    <button
                      key={preset.label}
                      type="button"
                      onClick={() =>
                        onConfigChange({
                          ...config,
                          pitchDeg: preset.pitchDeg,
                          yawDeg: preset.yawDeg,
                          distance: preset.distance,
                        })
                      }
                      className={`px-2.5 py-1 text-xs font-medium transition-colors whitespace-nowrap shrink-0 ${
                        active
                          ? 'bg-amber-600 text-[#0B0D10]'
                          : 'text-[#9CA3AF] hover:text-[#E5E0D8]'
                      }`}
                    >
                      {preset.label}
                    </button>
                  );
                })}
              </div>

              <div className="flex items-center border border-white/8 bg-[#0B0D10] p-0.5">
                <button
                  type="button"
                  onClick={() =>
                    onConfigChange({ ...config, projection: 'perspective' })
                  }
                  className={`px-2.5 py-1 text-xs font-medium transition-colors whitespace-nowrap shrink-0 ${
                    config.projection === 'perspective'
                      ? 'bg-[#232833] text-[#E5E0D8]'
                      : 'text-[#9CA3AF] hover:text-[#E5E0D8]'
                  }`}
                >
                  Perspective 38°
                </button>
                <button
                  type="button"
                  onClick={() =>
                    onConfigChange({ ...config, projection: 'orthographic' })
                  }
                  className={`px-2.5 py-1 text-xs font-medium transition-colors whitespace-nowrap shrink-0 ${
                    config.projection === 'orthographic'
                      ? 'bg-[#232833] text-[#E5E0D8]'
                      : 'text-[#9CA3AF] hover:text-[#E5E0D8]'
                  }`}
                >
                  Orthographic
                </button>
              </div>
            </div>
          </div>

          {/* Sliders & Scene Toggles */}
          <div className="mt-3 flex flex-wrap items-center justify-between gap-4">
            <div className="grid min-w-[260px] flex-1 grid-cols-1 gap-4 sm:grid-cols-3">
              <label className="flex flex-col gap-1">
                <div className="flex items-center justify-between text-xs">
                  <span className="text-[#9CA3AF]">Camera Pitch</span>
                  <span className="font-mono-tabular text-[#E5E0D8]">
                    {config.pitchDeg.toFixed(0)}°
                  </span>
                </div>
                <input
                  type="range"
                  min={22}
                  max={78}
                  step={1}
                  value={config.pitchDeg}
                  onChange={(e) =>
                    onConfigChange({
                      ...config,
                      pitchDeg: Number(e.target.value),
                    })
                  }
                  className="h-1.5 w-full cursor-pointer accent-amber-500"
                />
              </label>

              <label className="flex flex-col gap-1">
                <div className="flex items-center justify-between text-xs">
                  <span className="text-[#9CA3AF]">Camera Yaw</span>
                  <span className="font-mono-tabular text-[#E5E0D8]">
                    {config.yawDeg.toFixed(0)}°
                  </span>
                </div>
                <input
                  type="range"
                  min={0}
                  max={360}
                  step={1}
                  value={config.yawDeg}
                  onChange={(e) =>
                    onConfigChange({
                      ...config,
                      yawDeg: Number(e.target.value),
                    })
                  }
                  className="h-1.5 w-full cursor-pointer accent-amber-500"
                />
              </label>

              <label className="flex flex-col gap-1">
                <div className="flex items-center justify-between text-xs">
                  <span className="text-[#9CA3AF]">Distance</span>
                  <span className="font-mono-tabular text-[#E5E0D8]">
                    {config.distance.toFixed(1)}m
                  </span>
                </div>
                <input
                  type="range"
                  min={8}
                  max={28}
                  step={0.5}
                  value={config.distance}
                  onChange={(e) =>
                    onConfigChange({
                      ...config,
                      distance: Number(e.target.value),
                    })
                  }
                  className="h-1.5 w-full cursor-pointer accent-amber-500"
                />
              </label>
            </div>

            {/* Scene & Navigation Toggles */}
            <div className="flex flex-wrap items-center gap-2">
              <button
                type="button"
                onClick={() =>
                  onConfigChange({ ...config, showPath: !config.showPath })
                }
                className={`flex items-center gap-1.5 border px-2.5 py-1.5 text-xs font-medium transition-colors whitespace-nowrap shrink-0 ${
                  config.showPath
                    ? 'border-amber-500/50 bg-amber-500/10 text-amber-300'
                    : 'border-white/10 bg-[#0B0D10] text-[#9CA3AF] hover:text-[#E5E0D8]'
                }`}
              >
                <Route className="h-3.5 w-3.5" />
                <span>Path</span>
              </button>

              <button
                type="button"
                onClick={() =>
                  onConfigChange({
                    ...config,
                    followCamera: !config.followCamera,
                  })
                }
                className={`flex items-center gap-1.5 border px-2.5 py-1.5 text-xs font-medium transition-colors whitespace-nowrap shrink-0 ${
                  config.followCamera
                    ? 'border-amber-500/50 bg-amber-500/10 text-amber-300'
                    : 'border-white/10 bg-[#0B0D10] text-[#9CA3AF] hover:text-[#E5E0D8]'
                }`}
              >
                <LocateFixed className="h-3.5 w-3.5" />
                <span>Follow</span>
              </button>

              <button
                type="button"
                onClick={() =>
                  onConfigChange({
                    ...config,
                    showOriginAxes: !config.showOriginAxes,
                  })
                }
                className={`flex items-center gap-1.5 border px-2.5 py-1.5 text-xs font-medium transition-colors whitespace-nowrap shrink-0 ${
                  config.showOriginAxes
                    ? 'border-amber-500/50 bg-amber-500/10 text-amber-300'
                    : 'border-white/10 bg-[#0B0D10] text-[#9CA3AF] hover:text-[#E5E0D8]'
                }`}
              >
                <Compass className="h-3.5 w-3.5" />
                <span>Axes</span>
              </button>

              <button
                type="button"
                onClick={() =>
                  onConfigChange({ ...config, showGrid: !config.showGrid })
                }
                className={`flex items-center gap-1.5 border px-2.5 py-1.5 text-xs font-medium transition-colors whitespace-nowrap shrink-0 ${
                  config.showGrid
                    ? 'border-amber-500/50 bg-amber-500/10 text-amber-300'
                    : 'border-white/10 bg-[#0B0D10] text-[#9CA3AF] hover:text-[#E5E0D8]'
                }`}
              >
                <Grid className="h-3.5 w-3.5" />
                <span>Grid</span>
              </button>

              <button
                type="button"
                onClick={() =>
                  onConfigChange({
                    ...config,
                    showBraziers: !config.showBraziers,
                  })
                }
                className={`flex items-center gap-1.5 border px-2.5 py-1.5 text-xs font-medium transition-colors whitespace-nowrap shrink-0 ${
                  config.showBraziers
                    ? 'border-amber-500/50 bg-amber-500/10 text-amber-300'
                    : 'border-white/10 bg-[#0B0D10] text-[#9CA3AF] hover:text-[#E5E0D8]'
                }`}
              >
                <Flame className="h-3.5 w-3.5" />
                <span>Braziers</span>
              </button>

              <button
                type="button"
                onClick={handleResetCamera}
                className="flex items-center gap-1.5 border border-white/10 bg-[#0B0D10] px-2.5 py-1.5 text-xs font-medium text-[#E5E0D8] transition-colors hover:border-white/25 whitespace-nowrap shrink-0"
              >
                <RotateCcw className="h-3.5 w-3.5" />
                <span>Reset</span>
              </button>
            </div>
          </div>
        </div>
      </div>

      {/* Floating Re-open Trigger When Collapsed */}
      {dockCollapsed && (
        <button
          type="button"
          onClick={() => setDockCollapsed(false)}
          className="absolute bottom-4 left-1/2 z-20 flex -translate-x-1/2 items-center gap-1.5 border border-white/15 bg-[#14171D] px-3.5 py-1.5 text-xs font-medium text-[#E5E0D8] shadow-lg transition-colors hover:border-amber-500/50 whitespace-nowrap shrink-0"
        >
          <ChevronUp className="h-3.5 w-3.5 text-amber-500" />
          <span>Show Controls (H)</span>
        </button>
      )}
    </div>
  );
}
