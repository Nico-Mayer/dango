# Design

## Context

See proposal.md - Why. Current state:

- `.mcp.json` starts the proxy with `cargo run --manifest-path tools/dango-ui-mcp/Cargo.toml`. Its target folder is per worktree, so each new herdr worktree compiles it cold (logs: 23-29 s, client limit 30 s).
- The proxy finds the checkout from `CARGO_MANIFEST_DIR`, fixed at compile time.
- It starts `target/debug/dango` with `SLINT_MCP_PORT=9315`, and also attaches to any build listening on 9315.
- Config dir: `config::config_dir()`, honouring `DANGO_CONFIG_DIR`.
- Data and cache: `startup::data_dir()` and `startup::cache_dir()`, both under `IDENTIFIER`.
- Instance lock and socket name: `IDENTIFIER`.
- `dango.log` sits in the config dir, so it moves with it.
- Debug builds already skip autostart (`autostart.rs`) and updates (`startup.rs`). The sandbox rule matters for release builds tested by hand.

Manifest and view protocol are not touched.

## Goals / Non-Goals

**Goals:**
- One mechanism (the sandbox) makes agent testing safe on the author's daily machine, for both debug and release builds.
- All proxy additions use maintained crates, the same on Windows and macOS.

**Non-Goals:**
- Sharing the app's own target folder across worktrees. A cold app build in a new worktree still takes minutes. It runs inside `launch_dango`, which already allows 10 minutes and reports progress.
- Auto-attaching to builds the proxy did not start (see Decision 5).

## Decisions

### 1. Proxy starts through a hidden mise task with a shared target folder

`.mcp.json` runs `mise run --quiet mcp:serve`. The task sets `CARGO_TARGET_DIR` to `<git common dir>/../target/dango-ui-mcp`, which is the main checkout's `target/`, and runs `cargo run --quiet --manifest-path tools/dango-ui-mcp/Cargo.toml`. `mise run agents`, which runs after clone and in mise's postinstall, builds the proxy once, so the first session never compiles.

Rejected:
- **Status quo with per-worktree targets.** That is the timeout.
- **`cargo install` into `~/.cargo/bin` and running the binary.** It connects fastest, but it is stale after a proxy edit until reinstalled, and Windows can't overwrite the exe while any session runs it.
- **`CARGO_TARGET_DIR=${HOME}/...` in `.mcp.json`.** Not tied to the repository, and depends on `HOME` being set in the client's environment.
- **Raising `MCP_TIMEOUT`.** Hides the cost, and it is a user-level setting outside the repo.
- **mise daemons.** They supervise long-running processes, but the slow part is the compile.

Worktrees with different proxy sources rebuild over each other in the shared folder. The existing rename-aside trick in `release_own_exe` keeps the running exe replaceable. Mise must write nothing to stdout ahead of the protocol: its warnings go to stderr, and the task sets `quiet`. Task 2.2 verifies this.

### 2. Checkout found at start-up

The proxy walks up from its working directory to the first folder holding `tools/dango-ui-mcp/Cargo.toml`. Claude Code and the mise task both start it in the worktree root. One shared binary therefore serves every worktree.

Rejected: `git rev-parse --show-toplevel`. It adds a process and a dependency on `git` being on PATH for nothing.

### 3. `DANGO_SANDBOX=<dir>` relocates everything

- Config: `<dir>/config`. Data: `<dir>/data`. Cache: `<dir>/cache`.
- A single `sandbox()` lookup, read once, feeds `config_dir`, `data_dir`, `cache_dir`, the instance name, autostart and updates.
- Path functions take the sandbox as an argument so tests need no env vars.
- Instance name: `com.nimayer.dango.sandbox-<hex>`, where `<hex>` is a stable hash of the canonical sandbox path. The hash function comes from a crate already in the dependency tree, picked at apply. It must stay stable across builds, so not `std`'s `DefaultHasher`.
- On macOS the lock file already moves with the data dir, and the socket name uses the same suffix.
- Tray hint: `Dango sandbox` (spec `sandbox-instance`). Checked with the ux-writing skill: a plain noun phrase, no verb needed, matching the current hint `Dango`.

Rejected:
- **Extending `DANGO_CONFIG_DIR` to move data and cache too.** It changes a user-facing override that five specs and the dotfiles use case rely on.
- **Separate `DANGO_DATA_DIR` and `DANGO_CACHE_DIR`.** Three variables to keep in sync, and the identity still needs its own rule.
- **A named profile (`DANGO_PROFILE=test`).** Still needs a folder rule, and a name collides across worktrees where a path does not.

### 4. Fixture reset before every start

`tools/dango-ui-mcp/fixture/config/config.toml` sets:
- the global hotkey to `alt+shift+space`, since the default is not touched and `ctrl+alt` reads as AltGr on Windows;
- `hyperkey` off;
- no command hotkeys.

Before each launch and restart, the proxy deletes `<worktree>/target/dango-sandbox`, copies the fixture into it, and starts the build with `DANGO_SANDBOX` pointing there. Data and cache start empty.

Rejected: keeping the sandbox between restarts. Leftover state from an earlier test makes results depend on history.

### 5. Own port per launch, no attaching to foreign builds

The proxy picks a free localhost port (bind to port 0, read the port, release it), passes it as `SLINT_MCP_PORT`, and connects only to that port. Two worktrees can then run their sandboxes at once. It stops attaching to whatever listens on 9315, which could belong to another worktree's build. `mise run ui` keeps 9315 for humans.

To show the launcher it runs the same exe again with the same env. The app's single instance then forwards "show" to the running sandbox, so the proxy needs no copy of the instance-name hash.

Rejected: a fixed port per worktree, derived from the path. Collisions are possible, and it is no simpler than asking the OS.

### 6. OS tools from crates

| Job | Crate | Why |
|---|---|---|
| Keys, chords, text | `enigo` 0.6 | Already used by Dango. Windows SendInput, macOS CGEvent. Reports `NoPermission` without Accessibility. |
| Screen and window capture | `xcap` 0.9 | Monitors and windows on both platforms. Returns `image::RgbaImage`. Updated 2026-11. |
| Foreground window | `active-win-pos-rs` 0.11 | Title, process path, pid on both platforms. 65k recent downloads vs 7.6k for `x-win`. |
| Clipboard text and image | `arboard` 3.7 | Text and image read/write on both. Most used. The proxy needs no file lists, the job `clipboard-rs` does in Dango. |

- `os_keys` uses the same step grammar as `press` (one parser in `keys.rs`), plus `wait:<ms>`. Chords hold the modifier briefly after the key (Notepad trap in AGENTS.md).
- `os_keys` returns the foreground window. The sandbox is identified by the pid of the child process the proxy started.
- `screen` encodes PNG and scales down to a `max_width` (default 1600 px) so a multi-monitor capture stays small in context. `target: "screen" | "dango"`. For `dango`, it picks the window whose pid is the sandbox's.
- macOS permission failures map to messages naming Accessibility or Screen Recording.

Rejected:
- **Keeping `scripts/*.ps1`.** Windows only, and the agent can't call them as tools.
- **native-devtools-mcp as a second server.** Has screenshots, OCR and typing, but documents no chord or hotkey tool, has a single release (2026-05), and gives an agent full desktop control beyond what this needs.
- **Windows-MCP.** Windows only, Python.

### 7. Observation tools

- **`wait_for {label?, value?, timeout_ms}`:** polls the existing snapshot about every 100 ms and matches a substring of an element's accessible label or value. Default timeout 5 s, maximum 30 s. Returns the snapshot, or an error that includes the last snapshot.
- **`press {.., snapshot: bool}`:** appends a snapshot after the keys.
- **`logs`:** keeps a byte offset per file for the proxy's build and app output log and the sandbox's `dango.log`. Returns new lines from both, labelled. If a file shrank or rotated, it reads from 0.
- **Hiding `dispatch_key_event`:** the proxy filters it out of the forwarded tool list. Other Slint tools stay.

## Risks / Trade-offs

- **Two worktrees' sandboxes share one fixture hotkey, and only the first registers it.** Dango already reports the clash. `os_keys` with the hotkey then reaches the first one, and its result names the foreground pid, so the agent can tell.
- **Mise output corrupts the stdio stream.** Mitigation: `quiet` task and a check in task 2.2. Fallback: `.mcp.json` calls `cargo` directly with the target folder set by a small wrapper.
- **Screen capture puts private screen content in the agent's context.** Mitigation: `target: "dango"` is the default, and full-screen capture happens only when asked.
- **`os_keys` presses into whatever is in front, which could be the author's editor.** Mitigation: the result always names the foreground window. The tool description tells agents to check it first, as AGENTS.md already does for `keys`.
- **The stable hash crate changes its output.** Two builds then disagree on the sandbox identity, and a second launch starts a second process instead of showing the first. Low impact: the proxy kills its own builds by exe path before every start anyway.

## Migration Plan

None needed (alpha, tooling). After merge, run `mise run agents` once per machine to prebuild the proxy.
