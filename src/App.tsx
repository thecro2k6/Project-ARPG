import { useEffect, useState } from 'react';
import { ArenaView } from './components/ArenaView';
import { RepoExplorerView } from './components/RepoExplorerView';
import { RonValidatorView } from './components/RonValidatorView';
import type { CameraConfig } from './types/arpg';

type WorkspaceTab = 'arena' | 'repository' | 'validator';

const CAMERA_STORAGE_KEY = 'project_arpg_phase0_camera_v1';

const DEFAULT_CAMERA_CONFIG: CameraConfig = {
  pitchDeg: 48,
  yawDeg: 45,
  distance: 18,
  projection: 'perspective',
  showOriginAxes: true,
  showGrid: true,
  showBraziers: true,
  showPath: true,
  followCamera: true,
};

function loadInitialCameraConfig(): CameraConfig {
  try {
    const raw = localStorage.getItem(CAMERA_STORAGE_KEY);
    if (!raw) return DEFAULT_CAMERA_CONFIG;
    const parsed = JSON.parse(raw) as Partial<CameraConfig>;
    return {
      pitchDeg:
        typeof parsed.pitchDeg === 'number'
          ? parsed.pitchDeg
          : DEFAULT_CAMERA_CONFIG.pitchDeg,
      yawDeg:
        typeof parsed.yawDeg === 'number'
          ? parsed.yawDeg
          : DEFAULT_CAMERA_CONFIG.yawDeg,
      distance:
        typeof parsed.distance === 'number'
          ? parsed.distance
          : DEFAULT_CAMERA_CONFIG.distance,
      projection:
        parsed.projection === 'orthographic' ? 'orthographic' : 'perspective',
      showOriginAxes:
        typeof parsed.showOriginAxes === 'boolean'
          ? parsed.showOriginAxes
          : DEFAULT_CAMERA_CONFIG.showOriginAxes,
      showGrid:
        typeof parsed.showGrid === 'boolean'
          ? parsed.showGrid
          : DEFAULT_CAMERA_CONFIG.showGrid,
      showBraziers:
        typeof parsed.showBraziers === 'boolean'
          ? parsed.showBraziers
          : DEFAULT_CAMERA_CONFIG.showBraziers,
      showPath:
        typeof parsed.showPath === 'boolean'
          ? parsed.showPath
          : DEFAULT_CAMERA_CONFIG.showPath,
      followCamera:
        typeof parsed.followCamera === 'boolean'
          ? parsed.followCamera
          : DEFAULT_CAMERA_CONFIG.followCamera,
    };
  } catch {
    return DEFAULT_CAMERA_CONFIG;
  }
}

export default function App() {
  const [activeTab, setActiveTab] = useState<WorkspaceTab>('arena');
  const [cameraConfig, setCameraConfig] = useState<CameraConfig>(
    loadInitialCameraConfig,
  );

  useEffect(() => {
    try {
      localStorage.setItem(CAMERA_STORAGE_KEY, JSON.stringify(cameraConfig));
    } catch {
      // Ignore storage quota errors
    }
  }, [cameraConfig]);

  return (
    <div className="flex h-screen w-screen flex-col overflow-hidden bg-[#0B0D10] text-[#E5E0D8]">
      {/* Strict 3-Zone Top Bar Contract */}
      <header className="flex h-14 shrink-0 items-center justify-between gap-8 border-b border-white/8 bg-[#11141A] px-6">
        {/* Zone 1: Single Text Element Wordmark */}
        <a
          href="#arena"
          onClick={(e) => {
            e.preventDefault();
            setActiveTab('arena');
          }}
          className="font-display text-lg font-bold tracking-wide text-[#E5E0D8] whitespace-nowrap shrink-0"
        >
          Project ARPG
        </a>

        {/* Zone 2: Clean Single-Line Text Navigation Links */}
        <nav className="flex items-center gap-6 text-sm font-medium">
          <button
            type="button"
            onClick={() => setActiveTab('arena')}
            className={`border-b-2 py-4 transition-colors whitespace-nowrap shrink-0 ${
              activeTab === 'arena'
                ? 'border-amber-500 text-[#E5E0D8]'
                : 'border-transparent text-[#9CA3AF] hover:text-[#E5E0D8]'
            }`}
          >
            3D Arena
          </button>
          <button
            type="button"
            onClick={() => setActiveTab('repository')}
            className={`border-b-2 py-4 transition-colors whitespace-nowrap shrink-0 ${
              activeTab === 'repository'
                ? 'border-amber-500 text-[#E5E0D8]'
                : 'border-transparent text-[#9CA3AF] hover:text-[#E5E0D8]'
            }`}
          >
            Repository
          </button>
          <button
            type="button"
            onClick={() => setActiveTab('validator')}
            className={`border-b-2 py-4 transition-colors whitespace-nowrap shrink-0 ${
              activeTab === 'validator'
                ? 'border-amber-500 text-[#E5E0D8]'
                : 'border-transparent text-[#9CA3AF] hover:text-[#E5E0D8]'
            }`}
          >
            RON Validator
          </button>
        </nav>

        {/* Zone 3: Primary Action */}
        <div className="shrink-0 text-right text-xs text-[#9CA3AF]">
          Bevy runtime: <a className="text-amber-400 hover:text-amber-300" href="https://github.com/thecro2k6/Project-ARPG/tree/main/game" target="_blank" rel="noreferrer">canonical /game source</a>
        </div>
      </header>

      {/* Active Workspace View */}
      <main className="min-h-0 flex-1 overflow-hidden">
        {activeTab === 'arena' && (
          <ArenaView
            config={cameraConfig}
            onConfigChange={setCameraConfig}
            onResetDefaults={() => setCameraConfig(DEFAULT_CAMERA_CONFIG)}
          />
        )}
        {activeTab === 'repository' && (
          <RepoExplorerView />
        )}
        {activeTab === 'validator' && <RonValidatorView />}
      </main>
    </div>
  );
}
