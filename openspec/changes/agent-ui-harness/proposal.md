# Proposal

## Why

Agents can't drive Dango reliably, so they can't test and check their own UI work.

- **Connect timeouts.** The `dango-ui` MCP proxy starts with `cargo run`. In a fresh worktree it compiles from scratch in 23-29 s. Claude Code waits 30 s, and 3 sessions timed out.
- **Clash with the installed Dango.** A debug build can't start while the author's installed Dango runs. When it does run, it writes into the author's real database and cache.
- **Hand-run scripts.** The global hotkey, focus, paste and full-screen pixels need `scripts/*.ps1`. These are Windows only and the agent can't call them as tools.

## What Changes

- **Proxy start-up.**
  - The proxy builds once into a target folder that all worktrees of the checkout share, so a new worktree connects without compiling.
  - It finds the checkout it drives at start-up, not at compile time.
- **Sandboxed instance.**
  - New `DANGO_SANDBOX=<dir>` environment variable. It moves config, data and cache under that folder and gives the instance its own single-instance identity.
  - A sandboxed instance runs beside a normal Dango and never touches its files.
  - `DANGO_CONFIG_DIR` stays as it is.
- **Fixtures.**
  - The proxy starts its debug build in a sandbox under `target/`, seeded from a fixture config in the repo.
  - The fixture's hotkey doesn't clash with the installed Dango, and its hyperkey is off.
- **OS tools in the proxy.**
  - Press keys and chords through the OS: global hotkey, other apps.
  - Capture the screen or a window and return the image.
  - Report the foreground window.
  - Read and write the clipboard.
- **Fewer round trips.**
  - `wait_for` waits until an element with a given label or value appears, or times out.
  - `press` can return a snapshot.
  - `logs` returns new lines from Dango's log and output since the last call.
  - Raw Slint tools that agents should not use (`dispatch_key_event`) are hidden.
- **BREAKING (tooling only):** remove `scripts/send-keys.ps1`, `scripts/screenshot.ps1` and the `mise run keys` and `mise run shot` tasks. Update the task rule in `openspec/config.yaml` and the AGENTS.md build facts that name them.

## Non-goals

- Replayable scenario files or a test runner on top of the MCP. `cargo test` UI tests stay the default proof.
- Pixel baselines or visual diffs.
- Running Dango as a mise daemon. It doesn't fix the timeout: the slow part is compiling the proxy, not keeping Dango alive.
- A second, third-party MCP server.
- Mouse automation outside the launcher window. Slint's click tools cover the launcher itself.
- Driving elevated windows (see the platform traps in AGENTS.md).

## Platforms

Windows and macOS. Work and checks happen on Windows first. macOS hand checks for the OS tools and the sandbox stay open in `tasks.md` until a session on the Mac.

## Capabilities

### New Capabilities

- `sandbox-instance`: `DANGO_SANDBOX` relocates config, data and cache, and gives the instance an identity separate from a normal Dango.
- `agent-ui-tools`: the always-connected MCP server agents use to start, inspect and drive a sandboxed debug build. Covers OS input, screen capture, foreground, clipboard, waiting and logs.

### Modified Capabilities

- `launcher-shell`: single instance applies per sandbox. A sandboxed instance neither blocks nor signals a normal one.
- `local-store`: the database lives in the sandbox when one is set.
- `configuration`: the config directory lives in the sandbox when one is set, and `DANGO_SANDBOX` takes precedence over `DANGO_CONFIG_DIR`.

## Impact

- **Code:** `tools/dango-ui-mcp/` (start-up, new tools), `.mcp.json`, `src/app/startup.rs` (`cache_dir`, `data_dir`, instance name), `src/config/location.rs`, `src/slint_shell/instance.rs`.
- **Dependencies (proxy only):** OS input, screen capture and clipboard crates. Picked in design.
- **Removed:** `scripts/send-keys.ps1`, `scripts/screenshot.ps1`, the `keys` and `shot` mise tasks.
- **Docs:** AGENTS.md build facts about `dango-ui`, `keys`/`shot` and `DANGO_CONFIG_DIR` test setups. The task rule in `openspec/config.yaml`.
