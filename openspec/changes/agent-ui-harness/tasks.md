# Tasks

## 1. Sandboxed instance

- [x] 1.1 Add the sandbox lookup and route `config_dir`, `data_dir` and `cache_dir` through it (`<dir>/config`, `data`, `cache`; wins over `DANGO_CONFIG_DIR`). Verify: `cargo test` covers the paths with and without a sandbox and with both variables set.
- [x] 1.2 Give a sandboxed instance its own lock and socket name, `com.nimayer.dango.sandbox-<hex>` from `DefaultHasher::new()` over the canonical path. Verify: `cargo test` shows the name is the same for one path, differs between paths, and differs from the normal name.
- [x] 1.3 Skip autostart in a sandbox with the log line `autostart: ignored in a sandbox`, in release builds too. Verify: `cargo test` on the decision and the log text.
- [x] 1.4 Skip update checks in a sandbox, and show `Updates are off in a sandbox.` from "Check for Updates". Verify: `cargo test` on the decision and the shown text.
- [x] 1.5 Set the tray hint to `Dango sandbox` in a sandbox. Verify: `cargo test` on the hint text.
- [x] 1.6 Document `DANGO_SANDBOX` in `docs/development.md` and the AGENTS.md release-testing facts (`docs/config.md` is generated from the schema and names no environment variable). Verify: the docs test for `docs/config.md` still passes.
- [ ] 1.7 Windows hand check: with the installed Dango running, start `target/debug/dango` with `DANGO_SANDBOX` set. Both run. A second start with the same sandbox shows its launcher. A copied text lands in the sandbox database (the installed Dango records it on its own). The tray shows two icons with different tooltips.
- [ ] 1.8 macOS hand check: same as 1.7 on the Mac, plus the lock file and socket sit apart from the installed Dango's.

## 2. Proxy start-up

- [x] 2.1 Find the checkout at start-up by walking up from the working directory to the folder holding `tools/dango-ui-mcp/Cargo.toml`. Verify: unit test in `tools/dango-ui-mcp` (`cargo test --manifest-path tools/dango-ui-mcp/Cargo.toml`).
- [x] 2.2 Add the hidden `mcp:serve` mise task (shared `CARGO_TARGET_DIR` from the git common dir, `quiet`). Change the `dango-ui` entry with `skillshare mcp -p` to run it, never by editing `.mcp.json`. Prebuild the proxy in `mise run agents`. Verify on Windows:
  - After `mise run agents`, `.mcp.json` runs `mise run --quiet mcp:serve`.
  - The task prints nothing to stdout before the server's first response.
  - A session in a fresh worktree connects well under 30 s in the Claude Code MCP log.
  - Two worktrees with different proxy source each run their own proxy after a restart.
- [ ] 2.3 macOS check for 2.2: the task runs from fish, finds the git common dir, and a session in a fresh worktree connects in time.
- [x] 2.4 Cut the AGENTS.md `dango-ui` build facts down to a link to the `agent-ui-tools` spec, keeping only the traps (exe rename on Windows, shared target, prebuild). Verify: no fact repeats a tool behaviour the spec states, or still names the compile-time checkout.

## 3. Proxy starts a fresh sandbox

- [x] 3.1 Add `tools/dango-ui-mcp/fixture/config/config.toml`: hotkey `alt+shift+space`, hyperkey off, no command hotkeys. Verify: `cargo test` loads the fixture through `config::Config::load` without a problem.
- [x] 3.2 Before every launch and restart, replace `config/` from the fixture and delete `data/` and `cache/clipboard/` in `<worktree>/target/dango-sandbox`, keeping the rest of `cache/`. Then start the build with `DANGO_SANDBOX` there. Verify: unit test of the reset in the proxy crate.
- [x] 3.3 Pick a free port per launch, connect only to it, stop attaching to 9315, and show the launcher by running the exe again with the same env. Verify: `cargo test --manifest-path tools/dango-ui-mcp/Cargo.toml`.
- [x] 3.4 Windows hand check through `dango-ui`: with the installed Dango running, `launch_dango` succeeds. `restart_dango` resets clipboard history. The installed Dango keeps its hotkey and CapsLock.
- [ ] 3.5 macOS hand check: same as 3.4 on the Mac.

## 4. Observation tools

- [x] 4.1 Add `wait_for` (label or value substring, default 5 s, max 30 s, last snapshot on failure). Verify: unit test of the matching on rendered snapshot elements.
- [x] 4.2 Add the `snapshot` option to `press`. Verify: unit test of argument parsing.
- [x] 4.3 Add `logs` with per-file offsets over the output log and the sandbox `dango.log`, reading from the start when a file shrinks. Verify: unit test with a temp folder covering "new lines only" and rotation.
- [x] 4.4 Hide `dispatch_key_event` from the forwarded tool list and update the server instructions. Verify: unit test of the filter.

## 5. OS tools

- [ ] 5.1 Add `enigo`, `xcap` and `arboard` to the proxy crate. Verify: `cargo clippy --manifest-path tools/dango-ui-mcp/Cargo.toml --all-targets -- -D warnings` passes on Windows.
- [ ] 5.2 Split `keys.rs` into a parser that yields neutral key events and a Slint mapper for `press`. `press` must keep its behaviour. Verify: existing and new parser unit tests pass.
- [ ] 5.3 Add `os_keys`:
  - Uses the `press` grammar plus `wait:<ms>`, `down:<key>` and `up:<key>`, with an `enigo` mapper.
  - Holds a `down:` key across calls until `up:`, and holds the modifier briefly after a chord's key.
  - Returns the foreground window and whether it is the sandbox (by pid).

  Verify: unit test of the `enigo` mapping and of the held-key state.
- [ ] 5.4 Add `screen`: every display in one PNG, `max_width` default 1600, returned as an image block. Its description points window checks to `take_screenshot`. Verify: unit test of stitching and scaling.
- [ ] 5.5 Add `foreground` from `xcap` (`Window::all`, `is_focused`) and `clipboard` (read text or image, write text). Verify: unit test of the image-to-PNG result and of picking the focused window from a list.
- [ ] 5.6 macOS: map permission failures to messages naming Accessibility (keys) and Screen Recording (capture). Verify: unit test of the message for each error kind.
- [ ] 5.7 Windows hand check through `dango-ui`:
  - `os_keys alt+shift+space` shows the sandbox launcher and names it in front.
  - `down:`/`up:` across two calls holds a key.
  - `screen` returns the full desktop on scaled displays.
  - With Notepad in front, `foreground` names Notepad.
  - A Dango copy action shows up in `clipboard`.
- [ ] 5.8 macOS hand check: same as 5.7, plus the permission messages with Accessibility and Screen Recording revoked for the terminal.

## 6. Retire the scripts

- [ ] 6.1 Delete `scripts/send-keys.ps1`, `scripts/screenshot.ps1` and the `keys` and `shot` mise tasks. Verify:
  - `mise tasks` no longer lists them.
  - `rg 'send-keys|screenshot.ps1|mise run (keys|shot)' --glob '!openspec/changes/**' --glob '!CHANGELOG.md'` finds nothing.
- [ ] 6.2 Rewrite the open hand check 5.1 in `openspec/changes/brightness-schedule/tasks.md` to use `screen` instead of `mise run shot`. Verify: `openspec validate brightness-schedule` passes.
- [ ] 6.3 Rewrite the AGENTS.md facts that rely on `keys` and `shot` (hotkey, focus, paste, monitor checks, macOS notes) to name the new tools, keeping only the traps. Verify: read-through against the `agent-ui-tools` spec, with no tool behaviour stated twice.
- [ ] 6.4 Change the manual-check rule in `openspec/config.yaml` to name the `dango-ui` OS tools instead of the scripts. Verify: `openspec validate agent-ui-harness --strict` still passes.

## 7. Integration

- [ ] 7.1 Run `mise run check` and `cargo test`, plus clippy and tests on the proxy crate. Verify: all pass.
- [ ] 7.2 Run the `ponytail-review` skill in a fresh subagent on the change's commits, without the apply context. Report findings to the author.

## Workflow follow-up

- Archive only after the macOS checks (1.8, 2.3, 3.5, 5.8) are done in a session on the Mac.
