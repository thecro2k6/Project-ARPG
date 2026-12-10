import { useMemo, useState } from 'react';
import { AlertTriangle, CheckCircle2, Plus, RotateCcw, Trash2 } from 'lucide-react';
import { RON_PRESETS, validateRonBundle } from '../engine/ronValidator';
import type { RonZoneFile } from '../types/arpg';

export function RonValidatorView() {
  const [activePresetId, setActivePresetId] = useState<string>('valid');
  const [files, setFiles] = useState<RonZoneFile[]>(() =>
    RON_PRESETS[0].files.map((f) => ({ ...f })),
  );
  const [selectedFileId, setSelectedFileId] = useState<string>(
    RON_PRESETS[0].files[0].id,
  );

  const selectedFile = useMemo(
    () => files.find((f) => f.id === selectedFileId) ?? files[0],
    [files, selectedFileId],
  );

  const validation = useMemo(() => validateRonBundle(files), [files]);

  const applyPreset = (presetId: string) => {
    const preset = RON_PRESETS.find((p) => p.id === presetId);
    if (!preset) return;
    setActivePresetId(preset.id);
    const cloned = preset.files.map((f) => ({ ...f }));
    setFiles(cloned);
    setSelectedFileId(cloned[0]?.id ?? '');
  };

  const handleContentChange = (nextContent: string) => {
    if (!selectedFile) return;
    setFiles((prev) =>
      prev.map((f) =>
        f.id === selectedFile.id ? { ...f, content: nextContent } : f,
      ),
    );
  };

  const handleAddZoneFile = () => {
    const nextIndex = files.length + 1;
    const newFile: RonZoneFile = {
      id: `custom-${Date.now()}`,
      path: `assets/data/zones/custom_zone_${nextIndex}.ron`,
      content: `(\n    content_version: 1,\n    id: "zone.custom_zone_${nextIndex}",\n    display_name: "Custom Zone ${nextIndex}",\n)\n`,
    };
    setFiles((prev) => [...prev, newFile]);
    setSelectedFileId(newFile.id);
  };

  const handleRemoveFile = (id: string) => {
    if (files.length <= 1) return;
    const remaining = files.filter((f) => f.id !== id);
    setFiles(remaining);
    if (selectedFileId === id) {
      setSelectedFileId(remaining[0].id);
    }
  };

  return (
    <div className="flex h-full flex-col bg-[#0B0D10]">
      {/* Header & Fixture Presets */}
      <div className="border-b border-white/8 bg-[#11141A] px-6 py-4">
        <div className="mx-auto flex max-w-[1440px] flex-wrap items-center justify-between gap-4">
          <div className="flex flex-col gap-1">
            <h1 className="font-display text-lg font-semibold text-[#E5E0D8]">
              Zone Metadata RON Validator (Prototype)
            </h1>
            <p className="text-xs text-[#9CA3AF]">
              Prototype validator for zone metadata only; authoritative zone, skill, and enemy validation is `cargo run -p arpg_content_check -- assets/data`
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <div className="flex flex-wrap items-center gap-1 border border-white/8 bg-[#0B0D10] p-1">
              {RON_PRESETS.map((preset) => {
                const active = preset.id === activePresetId;
                return (
                  <button
                    key={preset.id}
                    type="button"
                    onClick={() => applyPreset(preset.id)}
                    className={`px-3 py-1 text-xs font-medium transition-colors whitespace-nowrap shrink-0 ${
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

            <button
              type="button"
              onClick={() => applyPreset('valid')}
              className="flex items-center gap-1.5 border border-white/10 bg-[#14171D] px-3 py-1.5 text-xs font-medium text-[#E5E0D8] transition-colors hover:border-white/25 whitespace-nowrap shrink-0"
            >
              <RotateCcw className="h-3.5 w-3.5" />
              <span>Reset</span>
            </button>
          </div>
        </div>
      </div>

      {/* Editor + Diagnostics Split */}
      <div className="mx-auto grid min-h-0 w-full max-w-[1440px] flex-1 grid-cols-1 lg:grid-cols-12">
        {/* Left: Multi-file RON Editor */}
        <section className="flex min-h-0 flex-col border-b border-white/8 lg:col-span-7 lg:border-r lg:border-b-0">
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-white/8 bg-[#0E1116] px-4 py-2.5">
            <div className="flex flex-wrap items-center gap-1.5">
              {files.map((file) => {
                const isSelected = file.id === selectedFile?.id;
                const fileName = file.path.split('/').pop() ?? file.path;
                return (
                  <div
                    key={file.id}
                    className={`flex items-center border text-xs ${
                      isSelected
                        ? 'border-amber-500/40 bg-[#171B24] text-[#E5E0D8]'
                        : 'border-white/8 bg-[#11141A] text-[#9CA3AF]'
                    }`}
                  >
                    <button
                      type="button"
                      onClick={() => setSelectedFileId(file.id)}
                      className="font-mono-tabular px-2.5 py-1 hover:text-[#E5E0D8] whitespace-nowrap shrink-0"
                    >
                      {fileName}
                    </button>
                    {files.length > 1 && (
                      <button
                        type="button"
                        onClick={() => handleRemoveFile(file.id)}
                        aria-label={`Remove ${fileName}`}
                        className="border-l border-white/8 px-1.5 py-1 text-[#6B7280] hover:text-red-400"
                      >
                        <Trash2 className="h-3 w-3" />
                      </button>
                    )}
                  </div>
                );
              })}
            </div>

            <button
              type="button"
              onClick={handleAddZoneFile}
              className="flex items-center gap-1 border border-white/10 bg-[#14171D] px-2.5 py-1 text-xs font-medium text-[#E5E0D8] transition-colors hover:border-amber-500/50 whitespace-nowrap shrink-0"
            >
              <Plus className="h-3.5 w-3.5" />
              <span>Add Zone File</span>
            </button>
          </div>

          {selectedFile && (
            <div className="flex min-h-0 flex-1 flex-col p-4 sm:p-6">
              <div className="mb-2 flex items-center justify-between text-xs text-[#9CA3AF]">
                <span className="font-mono-tabular">{selectedFile.path}</span>
                <span>Edit RON definition to test live validation</span>
              </div>
              <textarea
                value={selectedFile.content}
                onChange={(e) => handleContentChange(e.target.value)}
                spellCheck={false}
                className="font-mono-tabular min-h-[260px] flex-1 resize-none border border-white/10 bg-[#0E1116] p-4 text-sm leading-relaxed text-[#E5E0D8] focus:border-amber-500 focus:outline-none"
              />
            </div>
          )}
        </section>

        {/* Right: Validation Result & Parsed Records */}
        <section className="flex min-h-0 flex-col overflow-y-auto bg-[#0E1116] p-4 sm:p-6 lg:col-span-5">
          {/* Exit Code Banner (Explicit Icon + Label, never color-only) */}
          <div
            className={`border p-4 ${
              validation.exitCode === 0
                ? 'border-emerald-500/30 bg-emerald-950/20'
                : 'border-red-500/30 bg-red-950/20'
            }`}
          >
            <div className="flex items-center justify-between gap-3">
              <div className="flex items-center gap-2.5">
                {validation.exitCode === 0 ? (
                  <CheckCircle2 className="h-5 w-5 text-emerald-400" />
                ) : (
                  <AlertTriangle className="h-5 w-5 text-red-400" />
                )}
                <span className="text-sm font-semibold text-[#E5E0D8]">
                  {validation.exitCode === 0
                    ? 'Validation Passed'
                    : 'Validation Failed'}
                </span>
              </div>
              <span className="font-mono-tabular text-xs text-[#9CA3AF]">
                Exit Code: {validation.exitCode} · {validation.checkedFiles} file(s)
              </span>
            </div>
            <p className="mt-2 text-xs text-[#9CA3AF]">
              {validation.exitCode === 0
                ? `Content validation succeeded (${validation.validZones.length} zone record(s) verified).`
                : `Detected ${validation.issues.length} validation error(s) across the content bundle.`}
            </p>
          </div>

          {/* Issues List */}
          {validation.issues.length > 0 && (
            <div className="mt-6">
              <h2 className="text-xs font-semibold text-[#E5E0D8]">
                Diagnostics ({validation.issues.length})
              </h2>
              <ul className="mt-3 space-y-2.5">
                {validation.issues.map((issue, idx) => (
                  <li
                    key={`${issue.path}-${issue.code}-${idx}`}
                    className="border border-red-500/25 bg-[#14171D] p-3"
                  >
                    <div className="flex items-center justify-between gap-2 text-xs">
                      <span className="font-mono-tabular font-semibold text-red-300">
                        {issue.code}
                      </span>
                      <span className="font-mono-tabular truncate text-[#9CA3AF]">
                        {issue.path}
                      </span>
                    </div>
                    <p className="mt-1.5 text-xs leading-relaxed text-[#E5E0D8]">
                      {issue.message}
                    </p>
                  </li>
                ))}
              </ul>
            </div>
          )}

          {/* Valid Deserialized Zone Records */}
          <div className="mt-6">
            <h2 className="text-xs font-semibold text-[#E5E0D8]">
              Verified Zone Definitions ({validation.validZones.length})
            </h2>
            {validation.validZones.length === 0 ? (
              <p className="mt-2 text-xs text-[#9CA3AF]">
                No valid ZoneMetadata records deserialized yet.
              </p>
            ) : (
              <div className="mt-3 overflow-x-auto border border-white/8 bg-[#14171D]">
                <table className="w-full border-collapse text-left text-xs">
                  <thead>
                    <tr className="border-b border-white/8 text-[#9CA3AF]">
                      <th className="px-3 py-2 font-medium">Zone ID</th>
                      <th className="px-3 py-2 font-medium">Display Name</th>
                      <th className="px-3 py-2 font-medium text-right">Schema</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-white/6">
                    {validation.validZones.map((zone) => (
                      <tr key={`${zone.sourcePath}-${zone.id}`}>
                        <td className="font-mono-tabular px-3 py-2 text-amber-300">
                          {zone.id}
                        </td>
                        <td className="px-3 py-2 text-[#E5E0D8]">
                          {zone.displayName}
                        </td>
                        <td className="font-mono-tabular px-3 py-2 text-right text-[#9CA3AF]">
                          v{zone.contentVersion}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        </section>
      </div>
    </div>
  );
}
