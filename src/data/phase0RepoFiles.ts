import type { RepoCategory, RepoFile } from '../types/arpg';
import { ASSETS_AND_DOCS_FILES } from './repoAssetsAndDocs';
import { RUST_CRATE_FILES } from './repoRustCrates';

export const PHASE0_REPO_FILES: RepoFile[] = [
  ...RUST_CRATE_FILES,
  ...ASSETS_AND_DOCS_FILES,
];

export const REPO_CATEGORIES: Array<{ id: RepoCategory | 'all'; label: string }> = [
  { id: 'all', label: 'All Files' },
  { id: 'arpg_app', label: 'arpg_app' },
  { id: 'arpg_domain', label: 'arpg_domain' },
  { id: 'arpg_content', label: 'arpg_content' },
  { id: 'arpg_content_check', label: 'arpg_content_check' },
  { id: 'assets', label: 'Assets & RON' },
  { id: 'fixtures', label: 'Test Fixtures' },
  { id: 'docs', label: 'Docs & ADRs' },
  { id: 'root', label: 'Root & CI' },
];
