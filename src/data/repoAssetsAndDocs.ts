import type { RepoFile } from '../types/arpg';

export const ASSETS_AND_DOCS_FILES: RepoFile[] = [
  // ── Assets & RON Data ────────────────────────────────────────────────────
  {
    path: 'assets/README.md',
    category: 'assets',
    language: 'markdown',
    summary: 'Asset directory convention for /game/assets.',
    content: `# Project ARPG Assets

- \`data/zones/\` — RON zone metadata definitions validated by \`arpg_content_check\`.
`,
  },
  {
    path: 'assets/data/zones/phase0_test_ground.ron',
    category: 'assets',
    language: 'ron',
    summary: 'Primary Phase 0 dark-fantasy courtyard zone definition.',
    content: `(
    content_version: 1,
    id: "zone.phase0_test_ground",
    display_name: "Ashen Courtyard (Phase 0)",
)
`,
  },
  {
    path: 'assets/data/zones/forgotten_ruins.ron',
    category: 'assets',
    language: 'ron',
    summary: 'Secondary connected zone metadata fixture.',
    content: `(
    content_version: 1,
    id: "zone.forgotten_ruins",
    display_name: "Forgotten Ruins",
)
`,
  },

  // ── Test Fixtures ────────────────────────────────────────────────────────
  {
    path: 'tests/fixtures/valid/zones/test_zone.ron',
    category: 'fixtures',
    language: 'ron',
    summary: 'Valid zone fixture used by arpg_content_check unit tests.',
    content: `(
    content_version: 1,
    id: "zone.test_arena",
    display_name: "Test Arena",
)
`,
  },
  {
    path: 'tests/fixtures/invalid_duplicate/zones/duplicate_a.ron',
    category: 'fixtures',
    language: 'ron',
    summary: 'Duplicate ID fixture (first occurrence).',
    content: `(
    content_version: 1,
    id: "zone.shared_crypt",
    display_name: "Shared Crypt A",
)
`,
  },
  {
    path: 'tests/fixtures/invalid_duplicate/zones/duplicate_b.ron',
    category: 'fixtures',
    language: 'ron',
    summary: 'Duplicate ID fixture (conflicting occurrence).',
    content: `(
    content_version: 1,
    id: "zone.shared_crypt",
    display_name: "Shared Crypt B",
)
`,
  },
  {
    path: 'tests/fixtures/invalid_version/zones/bad_version.ron',
    category: 'fixtures',
    language: 'ron',
    summary: 'Unsupported schema version fixture for regression tests.',
    content: `(
    content_version: 99,
    id: "zone.future_vault",
    display_name: "Future Vault",
)
`,
  },
];
