# AI-Assisted Implementation Workflow

This document is the reusable operating contract for Google AI Studio or another coding assistant working in this repository.

## Required context

Before editing, inspect the repository and read:
- `README.md`
- `docs/PROJECT_CHARTER.md`
- `docs/ARCHITECTURE.md`
- `docs/DECISIONS.md`
- `docs/DEFINITION_OF_DONE.md`
- The active phase specification

The repository root is the existing React/TypeScript/Vite/Three.js workbench. The Rust/Bevy game belongs under `/game`. Never move the workbench or put Cargo workspace files at repository root.

The workbench uses Bun `1.4.5` and the committed root `bun.lock`; use `bun install --frozen-lockfile`, `bun run lint`, and `bun run build`. The game uses Rust `1.100.1` pinned in `game/rust-toolchain.toml` (workspace MSRV `1.97.1`), Bevy `=0.20.1`, and the Cargo-generated `game/Cargo.lock`. Never hand-author a lockfile.

## Copy/paste implementation prompt

```text
You are implementing Project ARPG. Treat the checked-in project documentation as the source of truth.

First inspect the repository and read README.md, docs/PROJECT_CHARTER.md,
docs/ARCHITECTURE.md, docs/DECISIONS.md, docs/DEFINITION_OF_DONE.md,
and the active phase specification.

TARGET:
[Specify the exact application and directory, e.g. the Rust game under /game.]

ACTIVE PHASE:
[Specify phase number and title.]

TASK:
[Describe the bounded task.]

ALLOWED SCOPE:
[List only the systems and files this task may change.]

EXPLICIT EXCLUSIONS:
[List systems that must not be implemented.]

ACCEPTANCE CRITERIA:
[Copy the relevant observable criteria from the phase specification.]

VALIDATION:
[Run the exact commands required by the phase specification and Definition of Done.]

RULES:
- Inspect before editing; preserve unrelated existing files and behavior.
- Do not invent or silently change approved product or architecture decisions.
- If documentation conflicts, stop and report the conflict rather than guessing.
- Do not implement future-phase features or speculative abstractions.
- Do not hold implementation of the active phase or a sufficiently specified next phase solely because validation requires a local PC. Record PC-only checks as pending, continue source work, and never report them as passed.
- Do not claim tests/builds/manual checks passed unless you actually ran them.
- Keep the root workbench separate from the /game Rust workspace.
- Update affected documentation and the decision log when an approved decision changes.
- Do not leave placeholders or mocks presented as finished behavior.

FINAL REPORT:
Summarize behavior delivered, files changed, exact commands and results,
manual checks performed, known limitations, and documentation updated.
Clearly mark anything not run or not verified.
```

## Phase-specific rule

For Phase 0, implement only the Rust/Bevy foundation described in
[Phase 0 Specification](phase-0/PHASE_0_SPEC.md). In particular, do not add
player movement, combat, enemies, skills, inventory, loot, or progression.

## Workbench snapshot rule

The root React/Three.js workbench is a legacy prototype and is not the game runtime.
Its embedded repository explorer data under `src/data/` is a frozen Phase 0
bootstrap snapshot, not a mirror of the current `/game` workspace. The ZIP export
has been disabled because that snapshot omitted later phases and previously
contained obsolete licence metadata.

Use the live repository under `/game` as the only implementation source of truth.
Do not copy code from the legacy explorer snapshot into the game or represent it as
current. If a future task reactivates export, first regenerate the complete file
set from canonical `/game`, include the repository-wide root `LICENSE`, verify
all manifests/assets/fixtures and current licence metadata, and run workbench
lint/build before enabling the export again.

## Live Bevy inspection through MCP

The game supports the Bevy Remote Protocol (BRP) through an optional local-development
feature. The supported toolchain is pinned to the compatible release pair:
- Bevy Engine: `0.20.1`
- `bevy_brp_extras`: `0.24.0`
- `bevy_brp_mcp`: `0.24.0`

The optional `dev-brp` feature on `arpg_app` adds
`bevy_brp_extras::BrpExtrasPlugin`. It is not enabled in ordinary builds by default.
The workspace `metadata.dev.features` declaration lets the BRP MCP launch workflow
enable it for local development builds. The plugin provides BRP transport and
development methods, including ECS inspection/mutation, screenshots, input simulation,
diagnostics, and application lifecycle methods.

### Native Linux build prerequisites

On Ubuntu/Debian, install the development headers required by Bevy's default
Wayland, gamepad, and audio backends before compiling the full application:

```sh
sudo apt-get install -y libasound2-dev libwayland-dev libxkbcommon-dev libudev-dev
```

A missing `wayland-client.pc`, `xkbcommon.pc`, `libudev.pc`, or `alsa.pc` is a
system dependency issue, not a Rust source error. Re-run the workspace build after
installing the corresponding development package.

### Local MCP server

Install the MCP executable with the Rust toolchain:

```sh
cargo install bevy_brp_mcp --version 0.24.0 --locked
```

The MCP process uses stdio; it connects to the running game over Bevy Remote Protocol
on port `15702`. Keep that endpoint local to the development machine. Do not bind it
to `0.0.0.0` or expose it to an untrusted network: BRP can inspect and mutate live ECS
state.

### Claude Code CLI

Register the local stdio server:

```sh
claude mcp add --scope user brp -- bevy_brp_mcp
claude mcp list
```

### Hermes

Add this entry under the top-level `mcp_servers:` key in
`~/.hermes/config.yaml` (merge it with existing configuration; do not replace the
file):

```yaml
mcp_servers:
  brp:
    command: "/home/crow/.cargo/bin/bevy_brp_mcp"
    args: []
    timeout: 120
    connect_timeout: 60
```

Restart Hermes after changing the configuration. The server is a local stdio child
process; both agents may use the same installed executable, but should not share one
running MCP process.

### Launch and verification

Run the game from the `game` workspace using the MCP server's `brp_launch` tool, or
build/run with the `dev-brp` feature explicitly enabled. Confirm the game responds
on the local BRP port, then use `rpc_discover`, `world_query`, and
`brp_extras_screenshot` to verify connectivity. The screenshot/input extras require
the `png` feature, which is enabled for the app.

Do not treat a successful MCP handshake as proof that game behavior is correct. Use
the MCP for live inspection and interaction alongside Rust tests and the phase
acceptance checks. Mark unavailable or unexecuted checks honestly.


### Verified local integration state (2026-12-11)

- `bevy_brp_mcp` 0.24.0 is installed at `~/.cargo/bin/bevy_brp_mcp`.
- Claude CLI reports both `brp` and `blender` MCP servers connected.
- Hermes reports `brp` enabled; `hermes mcp test brp` connected and discovered 52 tools.
- This verifies MCP server startup and tool discovery only. A running Project-ARPG app, BRP endpoint handshake, live ECS query, and screenshot have not yet been verified.
