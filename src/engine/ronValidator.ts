import type {
  ParsedZoneMetadata,
  RonValidationIssue,
  RonValidationResult,
  RonZoneFile,
} from '../types/arpg';

export const CURRENT_CONTENT_VERSION = 1;

export interface RonPreset {
  id: string;
  label: string;
  description: string;
  files: RonZoneFile[];
}

export const RON_PRESETS: RonPreset[] = [
  {
    id: 'valid',
    label: 'Valid Assets',
    description: 'Matches assets/data/zones/*.ron with unique zone IDs and schema v1.',
    files: [
      {
        id: 'phase0',
        path: 'assets/data/zones/phase0_test_ground.ron',
        content: `(\n    content_version: 1,\n    id: "zone.phase0_test_ground",\n    display_name: "Ashen Courtyard (Phase 0)",\n)\n`,
      },
      {
        id: 'ruins',
        path: 'assets/data/zones/forgotten_ruins.ron',
        content: `(\n    content_version: 1,\n    id: "zone.forgotten_ruins",\n    display_name: "Forgotten Ruins",\n)\n`,
      },
    ],
  },
  {
    id: 'duplicate',
    label: 'Duplicate IDs',
    description: 'Two zone files declaring the same zone.shared_crypt identifier.',
    files: [
      {
        id: 'dup-a',
        path: 'tests/fixtures/invalid_duplicate/zones/duplicate_a.ron',
        content: `(\n    content_version: 1,\n    id: "zone.shared_crypt",\n    display_name: "Shared Crypt A",\n)\n`,
      },
      {
        id: 'dup-b',
        path: 'tests/fixtures/invalid_duplicate/zones/duplicate_b.ron',
        content: `(\n    content_version: 1,\n    id: "zone.shared_crypt",\n    display_name: "Shared Crypt B",\n)\n`,
      },
    ],
  },
  {
    id: 'version',
    label: 'Bad Version',
    description: 'Zone definition declaring unsupported content_version 99.',
    files: [
      {
        id: 'bad-ver',
        path: 'tests/fixtures/invalid_version/zones/bad_version.ron',
        content: `(\n    content_version: 99,\n    id: "zone.future_vault",\n    display_name: "Future Vault",\n)\n`,
      },
    ],
  },
  {
    id: 'namespace',
    label: 'Wrong Namespace',
    description: 'Zone definition mistakenly using a skill.* ID instead of zone.*',
    files: [
      {
        id: 'bad-ns',
        path: 'tests/fixtures/invalid_namespace/zones/wrong_ns.ron',
        content: `(\n    content_version: 1,\n    id: "skill.fireball",\n    display_name: "Misplaced Skill",\n)\n`,
      },
    ],
  },
  {
    id: 'malformed',
    label: 'Malformed RON',
    description: 'Syntax error missing closing parenthesis or unquoted string.',
    files: [
      {
        id: 'broken',
        path: 'tests/fixtures/malformed/zones/broken.ron',
        content: `(\n    content_version: 1,\n    id: "zone.broken_bridge",\n    display_name: "Broken Bridge"\n`,
      },
    ],
  },
];

function stripRonComments(source: string): string {
  // Strip line comments (//...) outside string literals
  let out = '';
  let inString = false;
  let escape = false;

  for (let i = 0; i < source.length; i++) {
    const ch = source[i];
    const next = source[i + 1];

    if (inString) {
      out += ch;
      if (escape) {
        escape = false;
      } else if (ch === '\\') {
        escape = true;
      } else if (ch === '"') {
        inString = false;
      }
      continue;
    }

    if (ch === '"') {
      inString = true;
      out += ch;
      continue;
    }

    if (ch === '/' && next === '/') {
      while (i < source.length && source[i] !== '\n') {
        i += 1;
      }
      out += '\n';
      continue;
    }

    out += ch;
  }

  return out;
}

function isValidContentSegment(segment: string): boolean {
  return /^[a-z0-9_]+$/.test(segment);
}

/**
 * Parses and validates a bundle of ZoneMetadata RON files using the exact
 * rules implemented in `arpg_domain::ids` and `arpg_content::validation`.
 */
export function validateRonBundle(files: RonZoneFile[]): RonValidationResult {
  const issues: RonValidationIssue[] = [];
  const validZones: ParsedZoneMetadata[] = [];
  const seenIds = new Map<string, string>();

  for (const file of files) {
    const cleaned = stripRonComments(file.content).trim();
    if (!cleaned.startsWith('(') || !cleaned.endsWith(')')) {
      issues.push({
        code: 'SYNTAX_ERROR',
        path: file.path,
        message: 'Expected top-level RON struct wrapped in "(" and ")" parentheses.',
      });
      continue;
    }

    const body = cleaned.slice(1, -1).trim();
    if (!body) {
      issues.push({
        code: 'MISSING_FIELD',
        path: file.path,
        message: 'Empty RON struct; missing content_version, id, and display_name.',
      });
      continue;
    }

    // Parse key: value pairs respecting quoted strings
    const fields = new Map<string, string>();
    let syntaxFailed = false;
    let i = 0;
    while (i < body.length) {
      while (i < body.length && /[\s,]/.test(body[i])) i += 1;
      if (i >= body.length) break;

      const keyMatch = /^[a-zA-Z_][a-zA-Z0-9_]*/.exec(body.slice(i));
      if (!keyMatch) {
        issues.push({
          code: 'SYNTAX_ERROR',
          path: file.path,
          message: `Unexpected token near '${body.slice(i, i + 18)}'.`,
        });
        syntaxFailed = true;
        break;
      }

      const key = keyMatch[0];
      i += key.length;
      while (i < body.length && /\s/.test(body[i])) i += 1;

      if (body[i] !== ':') {
        issues.push({
          code: 'SYNTAX_ERROR',
          path: file.path,
          message: `Expected ':' after field '${key}'.`,
        });
        syntaxFailed = true;
        break;
      }
      i += 1;
      while (i < body.length && /\s/.test(body[i])) i += 1;

      if (body[i] === '"') {
        i += 1;
        let strVal = '';
        let closed = false;
        let esc = false;
        while (i < body.length) {
          const c = body[i];
          i += 1;
          if (esc) {
            strVal += c;
            esc = false;
          } else if (c === '\\') {
            esc = true;
          } else if (c === '"') {
            closed = true;
            break;
          } else {
            strVal += c;
          }
        }
        if (!closed) {
          issues.push({
            code: 'SYNTAX_ERROR',
            path: file.path,
            message: `Unterminated string literal for field '${key}'.`,
          });
          syntaxFailed = true;
          break;
        }
        if (fields.has(key)) {
          issues.push({
            code: 'SYNTAX_ERROR',
            path: file.path,
            message: `Duplicate field '${key}' in RON struct.`,
          });
          syntaxFailed = true;
          break;
        }
        fields.set(key, `"${strVal}"`);
      } else {
        let numVal = '';
        while (i < body.length && !/[\s,]/.test(body[i])) {
          numVal += body[i];
          i += 1;
        }
        if (!numVal) {
          issues.push({
            code: 'SYNTAX_ERROR',
            path: file.path,
            message: `Missing value for field '${key}'.`,
          });
          syntaxFailed = true;
          break;
        }
        if (fields.has(key)) {
          issues.push({
            code: 'SYNTAX_ERROR',
            path: file.path,
            message: `Duplicate field '${key}' in RON struct.`,
          });
          syntaxFailed = true;
          break;
        }
        fields.set(key, numVal);
      }
    }

    if (syntaxFailed) continue;

    const rawVersion = fields.get('content_version');
    const rawId = fields.get('id');
    const rawName = fields.get('display_name');

    if (!rawVersion) {
      issues.push({
        code: 'MISSING_FIELD',
        path: file.path,
        message: "Missing required field 'content_version'.",
      });
    }
    if (!rawId) {
      issues.push({
        code: 'MISSING_FIELD',
        path: file.path,
        message: "Missing required field 'id'.",
      });
    }
    if (!rawName) {
      issues.push({
        code: 'MISSING_FIELD',
        path: file.path,
        message: "Missing required field 'display_name'.",
      });
    }
    if (!rawVersion || !rawId || !rawName) continue;

    if (!/^\d+$/.test(rawVersion)) {
      issues.push({
        code: 'SYNTAX_ERROR',
        path: file.path,
        message: `Field 'content_version' must be an unsigned integer (found '${rawVersion}').`,
      });
      continue;
    }
    const contentVersion = Number.parseInt(rawVersion, 10);

    if (!rawId.startsWith('"') || !rawId.endsWith('"')) {
      issues.push({
        code: 'SYNTAX_ERROR',
        path: file.path,
        message: "Field 'id' must be a quoted string.",
      });
      continue;
    }
    const id = rawId.slice(1, -1);

    if (!rawName.startsWith('"') || !rawName.endsWith('"')) {
      issues.push({
        code: 'SYNTAX_ERROR',
        path: file.path,
        message: "Field 'display_name' must be a quoted string.",
      });
      continue;
    }
    const displayName = rawName.slice(1, -1);

    let recordHasError = false;

    if (contentVersion !== CURRENT_CONTENT_VERSION) {
      issues.push({
        code: 'UNSUPPORTED_VERSION',
        path: file.path,
        message: `Unsupported content_version ${contentVersion} (expected ${CURRENT_CONTENT_VERSION}).`,
      });
      recordHasError = true;
    }

    const dotParts = id.split('.');
    if (id.length === 0) {
      issues.push({
        code: 'INVALID_ID',
        path: file.path,
        message: 'Content ID cannot be empty.',
      });
      recordHasError = true;
    } else if (dotParts.length !== 2 || !dotParts[0] || !dotParts[1]) {
      issues.push({
        code: 'INVALID_ID',
        path: file.path,
        message: `Content ID '${id}' must follow 'namespace.identifier' format.`,
      });
      recordHasError = true;
    } else if (
      !isValidContentSegment(dotParts[0]) ||
      !isValidContentSegment(dotParts[1])
    ) {
      issues.push({
        code: 'INVALID_ID',
        path: file.path,
        message: `Content ID '${id}' may only contain lowercase ASCII letters, digits, and '_'.`,
      });
      recordHasError = true;
    } else if (dotParts[0] !== 'zone') {
      issues.push({
        code: 'INVALID_NAMESPACE',
        path: file.path,
        message: `Expected 'zone.' namespace prefix for ZoneMetadata, found '${dotParts[0]}.'.`,
      });
      recordHasError = true;
    }

    if (displayName.trim().length === 0) {
      issues.push({
        code: 'EMPTY_DISPLAY_NAME',
        path: file.path,
        message: `Definition '${id}' must have a non-empty display_name.`,
      });
      recordHasError = true;
    }

    const firstPath = seenIds.get(id);
    if (firstPath) {
      issues.push({
        code: 'DUPLICATE_ID',
        path: file.path,
        message: `Duplicate content ID '${id}' (already defined in ${firstPath}).`,
      });
      recordHasError = true;
    } else if (id.length > 0) {
      seenIds.set(id, file.path);
    }

    if (!recordHasError) {
      validZones.push({
        sourcePath: file.path,
        contentVersion,
        id,
        displayName,
      });
    }
  }

  return {
    exitCode: issues.length === 0 ? 0 : 1,
    checkedFiles: files.length,
    validZones,
    issues,
  };
}
