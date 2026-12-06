# Tasks

## 1. Sandboxed instance

- [ ] 1.1 Add the sandbox lookup and route `config_dir`, `data_dir` and `cache_dir` through it (`<dir>/config`, `data`, `cache`; wins over `DANGO_CONFIG_DIR`). Verify: `cargo test` covers the paths with and without a sandbox and with both variables set.
- [ ] 1.2 Give a sandboxed instance its own lock and socket name from a stable hash of the canonical sandbox path, using a crate already in the tree. Verify: `cargo test` shows the name is stable for one path, differs between paths, and differs from the normal name.
- [ ] 1.3 Skip autostart and updates when a sandbox is set, in release builds too. Verify: `cargo test` on the decision functions.
- [ ] 1.4 Set the tray hint to `Dango sandbox` in a sandbox. Verify: `cargo test` on the hint text.
- [ ] 1.5 Document `DANGO_SANDBOX` where `DANGO_CONFIG_DIR` is documented (`docs/config.md`, AGENTS.md release-testing facts). Verify: the docs test for `docs/config.md` passes.
- [ ] 1.6 Windows hand check: with the installed Dango running, start `target/debug/dango` with `DANGO_SANDBOX` set. Both run. A second start with the same sandbox shows its launcher. A copied text lands only in the sandbox history. The tray shows two icons with different tooltips.
- [ ] 1.7 macOS hand check: same as 1.6 on the Mac, plus the lock file and socket sit apart from the installed Dango's.

## 2. Proxy start-up

- [ ] 2.1 Find the checkout at start-up by walking up from the working directory to the folder holding `tools/dango-ui-mcp/Cargo.toml`. Verify: unit test in `tools/dango-ui-mcp` (`cargo test --manifest-path tools/dango-ui-mcp/Cargo.toml`).
- [ ] 2.2 Add the hidden `mcp:serve` mise task (shared `CARGO_TARGET_DIR` from the git common dir, `quiet`), point `.mcp.json` at it, and prebuild the proxy in `mise run agents`. Verify: `mise run --quiet mcp:serve < /dev/null` prints nothing to stdout before the server's first response, and a session in a fresh worktree connects (Claude Code MCP log shows `Successfully connected` well under 30 s).
- [ ] 2.3 Update the AGENTS.md build facts about `dango-ui` (start-up, shared target, prebuild). Verify: no fact still names `cargo run` in `.mcp.json` or the compile-time checkout.

## 3. Proxy starts a fresh sandbox

- [ ] 3.1 Add `tools/dango-ui-mcp/fixture/config/config.toml`: hotkey `alt+shift+space`, hyperkey off, no command hotkeys. Verify: Dango loads it without a config problem (`cargo test` loading the fixture through `config::Config::load`).
- [ ] 3.2 Reset `<worktree>/target/dango-sandbox` from the fixture before every launch and restart, and start the build with `DANGO_SANDBOX` there. Verify: unit test of the reset in the proxy crate.
- [ ] 3.3 Pick a free port per launch, connect only to it, drop attaching to 9315, and show the launcher by running the exe again with the same env. Verify: `cargo test --manifest-path tools/dango-ui-mcp/Cargo.toml`.
- [ ] 3.4 Windows hand check through `dango-ui`: with the installed Dango running, `launch_dango` succeeds. `restart_dango` resets clipboard history. The installed Dango keeps its hotkey and CapsLock.
- [ ] 3.5 macOS hand check: same as 3.4 on the Mac.

## 4. Observation tools

- [ ] 4.1 Add `wait_for` (label or value substring, default 5 s, max 30 s, last snapshot on failure). Verify: unit test of the matching on rendered snapshot elements.
- [ ] 4.2 Add the `snapshot` option to `press`. Verify: unit test of argument parsing.
- [ ] 4.3 Add `logs` with per-file offsets over the output log and the sandbox `dango.log`, reset when a file shrinks. Verify: unit test with a temp folder covering new lines only and rotation.
- [ ] 4.4 Hide `dispatch_key_event` from the forwarded tool list and update the server instructions. Verify: unit test of the filter.
- [ ] 4.5 Windows hand check through `dango-ui`: `press` with snapshot, `wait_for` on a slow result, and `logs` after a forced error all behave as the `agent-ui-tools` spec says.

## 5. OS tools

- [ ] 5.1 Add `enigo`, `xcap`, `active-win-pos-rs` and `arboard` to the proxy crate. Verify: the proxy builds and passes clippy on Windows (`cargo clippy --manifest-path tools/dango-ui-mcp/Cargo.toml --all-targets -- -D warnings`).
- [ ] 5.2 Add `os_keys` reusing the `press` step grammar plus `wait:<ms>`, holding modifiers after the key, returning the foreground window and whether it is the sandbox (by pid). Verify: unit test that the parser maps steps to enigo keys.
- [ ] 5.3 Add `screen` (`target` `dango` by default or `screen`, PNG, `max_width` default 1600) returning an image block. Verify: unit test of the scaling.
- [ ] 5.4 Add `foreground` and `clipboard` (read text or image, write text). Verify: unit test of the image-to-PNG result.
- [ ] 5.5 Map macOS permission failures to messages naming Accessibility (keys) and Screen Recording (capture). Verify: unit test of the message for each error kind.
- [ ] 5.6 Windows hand check through `dango-ui`: `os_keys alt+shift+space` shows the sandbox launcher and names it in front. `screen` returns the launcher and the full desktop. With Notepad in front, `foreground` names Notepad. A Dango copy action shows up in `clipboard`.
- [ ] 5.7 macOS hand check: same as 5.6, plus the permission messages with Accessibility and Screen Recording revoked for the terminal.

## 6. Retire the scripts

- [ ] 6.1 Delete `scripts/send-keys.ps1`, `scripts/screenshot.ps1` and the `keys` and `shot` mise tasks. Verify: `mise tasks` no longer lists them, and `rg 'send-keys|screenshot.ps1|mise run (keys|shot)'` finds nothing outside archived changes.
- [ ] 6.2 Rewrite the AGENTS.md facts that rely on `keys` and `shot` (hotkey, focus, paste, monitor checks, macOS notes) to use the new tools. Verify: read-through against the `agent-ui-tools` spec.
- [ ] 6.3 Change the manual-check rule in `openspec/config.yaml` to name the `dango-ui` OS tools instead of the scripts. Verify: `openspec validate agent-ui-harness --strict` still passes.

## 7. Integration

- [ ] 7.1 Run `mise run check` and `cargo test`, plus clippy and tests on the proxy crate. Verify: all pass.
- [ ] 7.2 Run the `ponytail-review` skill in a fresh subagent on the change's commits, without the apply context. Report findings to the author.

## Workflow follow-up

- Archive only after the macOS hand checks (1.7, 3.5, 5.7) are done in a session on the Mac.
