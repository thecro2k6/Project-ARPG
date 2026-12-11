# Definition of Done and Engineering Standards

These rules apply to workbench and game changes unless a phase specification explicitly narrows them.

## 1. General completion criteria

A task is done when:
- The requested behavior is implemented within the approved scope.
- Existing behavior outside the scope is preserved.
- Relevant automated checks pass.
- Manual checks are completed for behavior that cannot reasonably be automated.
- Errors and edge cases are handled intentionally.
- Documentation, examples, schemas, and generated templates affected by the change are updated.
- No placeholder, stub, TODO, or mock is presented as a completed feature.
- The change can be reviewed from a clear summary of files changed, decisions made, and checks run.

## 2. Rust game checks

Run from `/game`:

```bash
cargo fmt --all --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
```

A check that was not run must be reported as **not run**, not implied to have passed. If a command fails because a toolchain or platform dependency is unavailable, record the exact failure and distinguish environment blockers from code defects.

## 3. Workbench checks

Run from repository root:

```bash
bun install --frozen-lockfile
bun run lint
bun run build
```

Run any additional test or formatting scripts that exist and are relevant. Do not invent a passing test result.

## 4. Scope discipline

- Implement only the current phase and explicitly approved prerequisites.
- Do not add future-phase systems “for convenience.”
- Do not introduce speculative frameworks, generic abstractions, or dependencies without a concrete requirement.
- Prefer the smallest vertical slice that proves the intended behavior.
- Preserve the root workbench while changing the game workspace, and vice versa.

## 5. Code quality

- Use clear ownership boundaries and descriptive names.
- Keep domain rules deterministic and testable.
- Avoid hidden global state and unnecessary coupling.
- Handle invalid input and content explicitly.
- Do not swallow errors or silently substitute defaults for required data.
- Avoid premature optimization, but profile before making performance claims.
- Keep comments focused on rationale and non-obvious constraints.

## 6. Content and persistence

- Persistent IDs must be stable and explicit.
- Validate content before runtime use.
- Save formats must be versioned and use explicit DTOs.
- Add tests for parsing, validation, serialization round trips, and migrations as appropriate.
- Never assume a data-format change is backward compatible without evidence.

## 7. Security, licensing, and provenance

- Never commit API keys, tokens, passwords, private keys, or local environment files.
- Use environment variables or documented secret-management mechanisms for credentials.
- Record provenance and license status for third-party assets before inclusion in distributable builds.
- Do not copy proprietary game assets, source code, or protected text.

## 8. Required completion report

Every implementation task should conclude with:
1. **Summary:** what changed.
2. **Files:** key files added/modified.
3. **Behavior:** what the user can now observe or do.
4. **Validation:** exact commands run and pass/fail/not-run status.
5. **Known limitations:** remaining issues and deferred work.
6. **Documentation:** documents updated or decision IDs added.
