import { useMemo, useState } from 'react';
import { Check, Copy, Download, FileCode, Search } from 'lucide-react';
import { PHASE0_REPO_FILES, REPO_CATEGORIES } from '../data/phase0RepoFiles';
import type { RepoCategory, RepoFile } from '../types/arpg';

interface RepoExplorerViewProps {
  onDownloadArchive: () => void;
  isExporting: boolean;
}

export function RepoExplorerView({
  onDownloadArchive,
  isExporting,
}: RepoExplorerViewProps) {
  const [selectedCategory, setSelectedCategory] = useState<RepoCategory | 'all'>('all');
  const [searchQuery, setSearchQuery] = useState('');
  const [selectedPath, setSelectedPath] = useState<string>(
    'crates/arpg_content/src/validation.rs',
  );
  const [copiedPath, setCopiedPath] = useState<string | null>(null);

  const filteredFiles = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return PHASE0_REPO_FILES.filter((file) => {
      const matchesCat =
        selectedCategory === 'all' || file.category === selectedCategory;
      if (!matchesCat) return false;
      if (!q) return true;
      return (
        file.path.toLowerCase().includes(q) ||
        file.summary.toLowerCase().includes(q)
      );
    });
  }, [selectedCategory, searchQuery]);

  const activeFile: RepoFile = useMemo(() => {
    return (
      filteredFiles.find((f) => f.path === selectedPath) ??
      PHASE0_REPO_FILES.find((f) => f.path === selectedPath) ??
      filteredFiles[0] ??
      PHASE0_REPO_FILES[0]
    );
  }, [filteredFiles, selectedPath]);

  const lines = useMemo(() => activeFile.content.split('\n'), [activeFile]);

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(activeFile.content);
      setCopiedPath(activeFile.path);
      window.setTimeout(() => setCopiedPath(null), 1600);
    } catch {
      // Clipboard blocked in restricted context
    }
  };

  const handleDownloadSingleFile = () => {
    const blob = new Blob([activeFile.content], { type: 'text/plain;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = activeFile.path.split('/').pop() || 'file.txt';
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    URL.revokeObjectURL(url);
  };

  return (
    <div className="flex h-full flex-col bg-[#0B0D10]">
      {/* Workspace Filter Bar */}
      <div className="border-b border-white/8 bg-[#11141A] px-6 py-4">
        <div className="mx-auto flex max-w-[1440px] flex-wrap items-center justify-between gap-4">
          <div className="flex flex-col gap-1">
            <h1 className="font-display text-lg font-semibold text-[#E5E0D8]">
              Phase 0 Rust &amp; Bevy Workspace
            </h1>
            <p className="text-xs text-[#9CA3AF]">
              {PHASE0_REPO_FILES.filter((file) => file.category !== 'docs').length} generated game files · exported under /game · Rust 2024 · Bevy 0.20.1 · arpg_domain has no Bevy dependency
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-3">
            <div className="relative">
              <Search className="pointer-events-none absolute top-1/2 left-3 h-3.5 w-3.5 -translate-y-1/2 text-[#9CA3AF]" />
              <input
                type="text"
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder="Filter files..."
                className="w-56 border border-white/10 bg-[#0B0D10] py-1.5 pr-3 pl-8 text-xs text-[#E5E0D8] placeholder-[#6B7280] focus:border-amber-500 focus:outline-none"
              />
            </div>

            <button
              type="button"
              onClick={onDownloadArchive}
              disabled={isExporting}
              className="flex items-center gap-2 border border-amber-500/40 bg-amber-600/15 px-3.5 py-1.5 text-xs font-medium text-amber-300 transition-colors hover:bg-amber-600/25 disabled:opacity-50 whitespace-nowrap shrink-0"
            >
              <Download className="h-3.5 w-3.5" />
              <span>{isExporting ? 'Packaging...' : 'Export /game Workspace (.zip)'}</span>
            </button>
          </div>
        </div>

        {/* Category Filter Tabs */}
        <div className="mx-auto mt-3 flex max-w-[1440px] flex-wrap items-center gap-1">
          {REPO_CATEGORIES.map((cat) => {
            const active = selectedCategory === cat.id;
            return (
              <button
                key={cat.id}
                type="button"
                onClick={() => setSelectedCategory(cat.id)}
                className={`px-3 py-1.5 text-xs font-medium transition-colors whitespace-nowrap shrink-0 ${
                  active
                    ? 'bg-[#1D222C] text-amber-400 border border-white/10'
                    : 'text-[#9CA3AF] hover:text-[#E5E0D8] border border-transparent'
                }`}
              >
                {cat.label}
              </button>
            );
          })}
        </div>
      </div>

      {/* Main Split Workspace */}
      <div className="mx-auto flex min-h-0 w-full max-w-[1440px] flex-1 flex-col lg:flex-row">
        {/* Left File List */}
        <aside className="w-full shrink-0 overflow-y-auto border-b border-white/8 bg-[#0E1116] lg:w-80 lg:border-r lg:border-b-0">
          <div className="px-4 py-3 text-xs font-medium text-[#9CA3AF] border-b border-white/6">
            Files ({filteredFiles.length})
          </div>
          {filteredFiles.length === 0 ? (
            <div className="p-6 text-xs text-[#9CA3AF]">
              No repository files match "{searchQuery}".
            </div>
          ) : (
            <ul className="divide-y divide-white/5">
              {filteredFiles.map((file) => {
                const isSelected = file.path === activeFile.path;
                return (
                  <li key={file.path}>
                    <button
                      type="button"
                      onClick={() => setSelectedPath(file.path)}
                      className={`flex w-full items-start gap-2.5 px-4 py-2.5 text-left transition-colors ${
                        isSelected
                          ? 'bg-[#171B24] text-[#E5E0D8]'
                          : 'text-[#9CA3AF] hover:bg-[#131720] hover:text-[#E5E0D8]'
                      }`}
                    >
                      <FileCode
                        className={`mt-0.5 h-3.5 w-3.5 shrink-0 ${
                          isSelected ? 'text-amber-500' : 'text-[#6B7280]'
                        }`}
                      />
                      <div className="min-w-0 flex-1">
                        <div className="font-mono-tabular truncate text-xs font-medium">
                          {file.path}
                        </div>
                        <div className="mt-0.5 truncate text-[11px] text-[#6B7280]">
                          {file.summary}
                        </div>
                      </div>
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
        </aside>

        {/* Right File Inspector */}
        <section className="flex min-h-0 min-w-0 flex-1 flex-col bg-[#0B0D10]">
          <div className="flex flex-wrap items-center justify-between gap-4 border-b border-white/8 bg-[#11141A] px-6 py-3">
            <div className="min-w-0">
              <div className="font-mono-tabular truncate text-sm font-medium text-[#E5E0D8]">
                {activeFile.path}
              </div>
              <div className="mt-0.5 text-xs text-[#9CA3AF]">
                {activeFile.summary} · {lines.length} lines · {activeFile.language.toUpperCase()}
              </div>
            </div>

            <div className="flex items-center gap-2 shrink-0">
              <button
                type="button"
                onClick={handleCopy}
                className="flex items-center gap-1.5 border border-white/10 bg-[#14171D] px-3 py-1.5 text-xs font-medium text-[#E5E0D8] transition-colors hover:border-white/25 whitespace-nowrap shrink-0"
              >
                {copiedPath === activeFile.path ? (
                  <>
                    <Check className="h-3.5 w-3.5 text-amber-400" />
                    <span>Copied</span>
                  </>
                ) : (
                  <>
                    <Copy className="h-3.5 w-3.5" />
                    <span>Copy File</span>
                  </>
                )}
              </button>

              <button
                type="button"
                onClick={handleDownloadSingleFile}
                className="flex items-center gap-1.5 border border-white/10 bg-[#14171D] px-3 py-1.5 text-xs font-medium text-[#E5E0D8] transition-colors hover:border-white/25 whitespace-nowrap shrink-0"
              >
                <Download className="h-3.5 w-3.5" />
                <span>Save File</span>
              </button>
            </div>
          </div>

          <div className="min-h-0 flex-1 overflow-auto p-4 sm:p-6">
            <div className="border border-white/8 bg-[#0E1116]">
              <table className="w-full border-collapse text-left font-mono-tabular text-xs leading-relaxed">
                <tbody>
                  {lines.map((line, idx) => (
                    <tr
                      key={`${activeFile.path}-${idx}`}
                      className="hover:bg-white/[0.02]"
                    >
                      <td className="w-12 select-none border-r border-white/6 px-3 py-0.5 text-right text-[#4B5563]">
                        {idx + 1}
                      </td>
                      <td className="px-4 py-0.5 whitespace-pre text-[#E5E0D8]">
                        {line || ' '}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </section>
      </div>
    </div>
  );
}
