# Design

## Context

See proposal.md - Why. Current state:

- `.skillshare/config.yaml` declares the `dango-ui` server, and `mise run agents` writes it to `.mcp.json`. It starts the proxy with `cargo run --manifest-path tools/dango-ui-mcp/Cargo.toml`. Its target folder is per worktree, so each new herdr worktree compiles it cold (logs: 23-29 s, client limit 30 s).
- The proxy finds the checkout from `CARGO_MANIFEST_DIR`, fixed at compile time.
- It starts `target/debug/dango` with `SLINT_MCP_PORT=9315`, and also attaches to any build listening on 9315.
- Config dir: `config::config_dir()`, honouring `DANGO_CONFIG_DIR`.
- Data and cache: `startup::data_dir()` and `startup::cache_dir()`, both under `IDENTIFIER`.
- Instance lock and socket name: `IDENTIFIER`.
- `dango.log` sits in the config dir, so it moves with it.
- Debug builds already skip autostart (`autostart.rs`) and updates (`startup.rs`, `extensions/updates/mod.rs`). The sandbox rule matters for release builds tested by hand.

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

The `dango-ui` entry in `.skillshare/config.yaml`, changed through `skillshare mcp -p`, runs `mise run --quiet mcp:serve`. `mise run agents` then writes it to `.mcp.json`, which is never edited by hand. The task sets `CARGO_TARGET_DIR` to `<git common dir>/../target/dango-ui-mcp`, which is the main checkout's `target/`, and runs `cargo run --quiet --manifest-path tools/dango-ui-mcp/Cargo.toml`. `mise run agents`, which runs after clone and in mise's postinstall, also builds the proxy once.

All dependencies are then built and shared. Measured on Windows: 4.6-7 s from start to the first answer in a fresh worktree, against 23-29 s before.

All worktrees write the same `dango-ui-mcp.exe` (MSVC names it without a hash), and cargo re-links that shared file into place even for a worktree whose own build it counts as fresh. Without help, one worktree ran another's proxy source (seen in task 2.2). The proxy's `build.rs` therefore names a file that never exists in `rerun-if-changed`, so cargo rebuilds the small proxy crate on every start, about 1-2 s.

Also rejected for this:
- **`build.build-dir` shared with a per-worktree target.** Tried: cargo re-links the shared output into each target, so it is just as stale.
- **Copying main's target into a new worktree.** About 1.1 GB per worktree.

Rejected:
- **Status quo with per-worktree targets.** That is the timeout.
- **`cargo install` into `~/.cargo/bin` and running the binary.** It connects fastest, but it is stale after a proxy edit until reinstalled, and Windows can't overwrite the exe while any session runs it.
- **`CARGO_TARGET_DIR=${HOME}/...` in `.mcp.json`.** Not tied to the repository, and depends on `HOME` being set in the client's environment.
- **Raising `MCP_TIMEOUT`.** Hides the cost, and it is a user-level setting outside the repo.
- **mise daemons.** They supervise long-running processes, but the slow part is the compile.

The existing rename-aside trick in `release_own_exe` keeps the running exe replaceable. Mise must write nothing to stdout ahead of the protocol: its warnings go to stderr, and the task sets `quiet`. Task 2.2 verifies this.

### 2. Checkout found at start-up

The proxy walks up from its working directory to the first folder holding `tools/dango-ui-mcp/Cargo.toml`. Claude Code and the mise task both start it in the worktree root. One shared binary therefore serves every worktree.

Rejected: the task passing the root as an argument. It works too, but the walk-up keeps the proxy working when started by plain `cargo run`, the fallback in Risks.

### 3. `DANGO_SANDBOX=<dir>` relocates everything

- Config: `<dir>/config`. Data: `<dir>/data`. Cache: `<dir>/cache`.
- A single `sandbox()` lookup, read once, feeds `config_dir`, `data_dir`, `cache_dir`, the instance name, autostart and updates.
- Path functions take the sandbox as an argument so tests need no env vars.
- Instance name: `com.nimayer.dango.sandbox-<hex>`, where `<hex>` is `std`'s `DefaultHasher::new()` over the canonical sandbox path. Its keys are fixed, and a first and second launch run the same exe, so stability across builds is not needed. No new crate.
- On macOS the lock file already moves with the data dir, and the socket name uses the same suffix.
- New text, checked against `interface-copy` (sentence case, plain, says what is happening):
  - Tray hint: `Dango sandbox`. A noun phrase matching the current hint `Dango`.
  - "Check for Updates" in a sandbox: `Updates are off in a sandbox.` Mirrors `Updates are off in development builds.`
  - `dango.log` line: `autostart: ignored in a sandbox`. Mirrors `autostart: ignored in a development build`.

Rejected:
- **Extending `DANGO_CONFIG_DIR` to move data and cache too.** It changes a user-facing override that five specs and the dotfiles use case rely on.
- **Separate `DANGO_DATA_DIR` and `DANGO_CACHE_DIR`.** Three variables to keep in sync, and the identity still needs its own rule.
- **A named profile (`DANGO_PROFILE=test`).** Still needs a folder rule, and a name collides across worktrees where a path does not.

### 4. Fixture reset before every start

`tools/dango-ui-mcp/fixture/config/config.toml` sets:
- the global hotkey to `alt+shift+space`, since the default is not touched and `ctrl+alt` reads as AltGr on Windows;
- `hyperkey` off;
- no command hotkeys.

Before each launch and restart, the proxy replaces `config/` from the fixture, deletes `data/` and `cache/clipboard/`, and starts the build with `DANGO_SANDBOX` set to `<worktree>/target/dango-sandbox`. Clipboard images go with the database that names them. The rest of `cache/` (app icons, favicons, thumbnails) stays, so a restart doesn't re-extract every icon.

Rejected: keeping the sandbox between restarts. Leftover state from an earlier test makes results depend on history.

### 5. Own port per launch, no attaching to foreign builds

The proxy picks a free localhost port (bind to port 0, read the port, release it), passes it as `SLINT_MCP_PORT`, and connects only to that port. Two worktrees can then run their sandboxes at once. It stops attaching to whatever listens on 9315, which could belong to another worktree's build. `mise run ui` keeps 9315 for humans.

To show the launcher it runs the same exe again with the same env. The app's single instance then forwards "show" to the running sandbox, so the proxy needs no copy of the instance-name hash.

Rejected: a fixed port per worktree, derived from the path. Collisions are possible, and it is no simpler than asking the OS.

### 6. OS tools from crates

| Job | Crate | Why |
|---|---|---|
| Keys, chords, text | `enigo` 0.6 | Already used by Dango. Windows SendInput, macOS CGEvent. Reports `NoPermission` without Accessibility. |
| Display capture and foreground window | `xcap` 0.9 | `Monitor::capture_image` for displays. `Window::all` with `is_focused`, `title`, `app_name`, `pid` for the foreground window (checked in the 0.9.11 source). Both platforms. Updated 2026-11. |
| Clipboard text and image | `arboard` 3.7 | Text and image read/write on both. Most used. The proxy needs no file lists, the job `clipboard-rs` does in Dango. |

Rejected: `active-win-pos-rs` and `x-win` for the foreground window. `xcap` already covers it, so a fourth crate buys nothing.

- `keys.rs` splits into a parser that turns steps into neutral key events and two mappers: one to Slint key characters for `press`, one to `enigo` keys for `os_keys`. Today `keys::parse` returns Slint characters directly.
- `os_keys` takes the `press` grammar plus `wait:<ms>`, `down:<key>` and `up:<key>`, the steps `send-keys.ps1` had. A key held with `down:` stays down across calls until `up:`. Chords hold the modifier briefly after the key (Notepad trap in AGENTS.md).
- `os_keys` returns the foreground window. The sandbox is identified by the pid of the child process the proxy started.
- `screen` captures every display, stitched into one PNG, scaled down to a `max_width` (default 1600 px) so it stays small in context. Pixels of the Dango window come from Slint's `take_screenshot`, which needs no Screen Recording on macOS. The tool description points there.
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
- **Mise output corrupts the stdio stream.** Mitigation: `quiet` task and a check in task 2.2. Fallback: the skillshare entry calls `cargo` directly with `--target-dir` set by a small wrapper.
- **Screen capture puts private screen content in the agent's context.** Mitigation: `screen` runs only when called, and its description sends window checks to `take_screenshot`.
- **The always-rebuild costs 1-2 s per session start and on every proxy `cargo test`.** Accepted: still far inside the 30 s limit.
- **A show run outlives a dead first instance.** If the sandbox exits, the next show run becomes a full instance the proxy doesn't track. Low impact: `stop` kills by exe path.
- **`os_keys` presses into whatever is in front, which could be the author's editor.** Mitigation: the result always names the foreground window. The tool description tells agents to check it first, as AGENTS.md already does for `keys`.
- **`DefaultHasher` output changes with a Rust update.** Two builds then disagree on the sandbox identity, and a second launch starts a second process instead of showing the first. Low impact: the proxy kills its own builds by exe path before every start anyway.

## Migration Plan

None needed (alpha, tooling). After merge, run `mise run agents` once per machine to prebuild the proxy.
