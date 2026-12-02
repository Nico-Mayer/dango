# Tasks

## 1. Colour parsing

- [ ] 1.1 Add `hex_color` to `Cargo.toml`. Read its parse functions in the vendored source under `~/.cargo/registry` and pick the ones that take exactly `#rrggbb` and `#rrggbbaa`; if none is that strict, note it in `design.md` decision 6 and add a length check. Verify: `cargo build` passes.
- [ ] 1.2 Add a theme colour type in `src/config/themes.rs` that parses `#rrggbb` and `#rrggbbaa` and nothing else, with serde and a schemars pattern. Verify: new test `a_colour_is_six_or_eight_hex_digits` accepts `#1f2024`, `#ffffff0d`, upper case, and refuses `#12345`, `blue`, `#gggggg`, `1f2024`.
- [ ] 1.3 Replace `parse_color` in `src/slint_shell/render/grid.rs` with the crate's 6-digit parse. Verify: the existing grid tile tests pass unchanged, and a new test `a_tile_colour_with_alpha_is_refused` shows `#ff000080` still gives no colour.

## 2. Theme global

- [ ] 2.1 In `ui/theme.slint` remove the roles `canvas`, `background`, `accent-foreground`, `solid`, `solid-foreground`, `unknown` from `ThemeColors`, both presets, and the `out` properties. Verify: `mise run check` compiles every `.slint` file.
- [ ] 2.2 Rename the presets to `builtin-dark` and `builtin-light`, make them `out`, export `ThemeColors`, and add `ThemeMode`, `ThemeSource`, `mode`, `light-source`, `light-file`, `dark-source`, `dark-file` as in design decision 1; export the new types from `ui/app.slint`. Verify: `the_scheme_picks_the_theme` and the other tests in `mod theme` of `src/slint_shell/tests.rs` pass unchanged.
- [ ] 2.3 Add UI tests in `mod theme`: `a_forced_mode_ignores_the_scheme` (mode `dark` with a light palette shows the dark colours, and the reverse), `a_file_slot_replaces_the_built_in` (a `dark-file` with source `file` changes `Theme.popover` only while dark), `a_built_in_can_fill_the_other_slot` (dark slot with source `builtin-light`), and `a_file_theme_keeps_the_layout` (same element sizes and positions with a built-in and a file theme). Verify: `cargo test theme` passes.

## 3. Setting and resolver

- [ ] 3.1 Add the top-level `theme` setting to `Config` in `src/config/mod.rs`: a string, or a table with `mode`, `light`, `dark`, with the descriptions quoted in `design.md`. Verify: new tests `a_theme_name_parses`, `a_theme_table_parses_with_defaults`, and `an_unknown_mode_makes_the_config_invalid` pass.
- [ ] 3.2 Add `ThemeColors` (19 required roles, kebab-case, role descriptions from `design.md`) and theme file loading with typed errors in `src/config/themes.rs`. Check each role description against the role's use in `ui/` and correct it in code and in `design.md` if it differs. Verify: tests `a_complete_theme_loads`, `a_missing_role_is_named` (error lists every missing role), `a_bad_colour_names_its_role_and_line`, `a_parse_error_reports_the_line_without_the_source`, and `an_unknown_key_is_ignored` pass.
- [ ] 3.3 Add `resolve` as in design decisions 2 and 3: setting, config dir, and last good slots in; `ResolvedTheme` and problems out. Verify: tests against a temp dir pass: `no_setting_follows_the_system_with_the_built_ins`, `a_name_fills_both_slots`, `light_by_name_fills_the_dark_slot_with_the_built_in_light`, `left_out_keys_take_the_built_ins`, `a_missing_file_falls_back_to_the_built_in`, `a_broken_file_keeps_the_last_good_colours`, `only_the_broken_side_falls_back`, `a_file_named_dark_is_reported_and_not_loaded`, `an_unnamed_broken_file_is_not_reported`, `no_themes_folder_is_not_created`.

## 4. Shell and core

- [ ] 4.1 Add `Shell::set_theme(&ResolvedTheme)`; record it in the testing fake; in `SlintShell` write mode, sources, and file colours to `Theme` on the launcher window and the notice window. Verify: UI tests `set_theme_colours_the_launcher` and `set_theme_colours_the_notice` in `src/slint_shell/tests.rs` pass.
- [ ] 4.2 Add `theme_problems` to `TrayStatus` and its lines, with the two tray strings from `design.md`. Verify: test `theme_problems_are_listed_and_replaced` in `src/shell.rs` and the tray UI test `the_tray_lists_the_problems` extended with a theme line pass.
- [ ] 4.3 In `Core`, keep the last good slots, run the resolver at startup and in `apply_config_reload`, call `set_theme`, replace `theme_problems`, and log each problem in the forms in `design.md`. Verify: tests in `src/app/tests.rs` pass: `startup_hands_the_theme_to_the_shell`, `a_config_reload_changes_the_theme`, `a_fixed_theme_clears_its_tray_line`, `a_broken_theme_keeps_the_last_good_one`.
- [ ] 4.4 Add the folder variant to `src/config/watch.rs` sharing the debounce loop, and start it for `themes/` once: at startup when the folder exists, else from the first config reload that finds it; its callback re-runs the resolver on the main thread. Verify: test `a_save_in_the_folder_calls_back_once` in `watch.rs` (temp dir, two writes in one burst, one callback) and `a_reload_starts_the_watch_once` in `src/app/tests.rs` pass.

## 5. Schema and reference

- [ ] 5.1 Generate the theme schema from `ThemeColors` (closed, every role required, colour pattern) and write it as `.schemas/theme.schema.json` from `schema::write_all`. Verify: tests `a_missing_role_is_flagged`, `a_misspelt_role_is_flagged`, `the_colour_pattern_agrees_with_the_parser`, and `first_start_writes_the_theme_schema` pass.
- [ ] 5.2 Make the config schema accept both `theme` shapes, closed to `mode`, `light`, `dark`, and add `theme` to the reserved names. Verify: tests `both_theme_shapes_are_accepted`, `an_unknown_theme_mode_is_rejected`, and the existing `no_built_in_takes_a_reserved_table_name` with `theme` added pass.
- [ ] 5.3 Add the theme section to `schema::reference` as in design decision 8: roles, and both built-ins as full theme files read from the component. Regenerate `docs/config.md` with the command its test names. Verify: the reference test passes, and new test `a_built_in_from_the_reference_loads_as_a_theme` parses each printed built-in with the theme loader and gets the built-in colours back.

## 6. Documentation

- [ ] 6.1 Update `AGENTS.md`: the `Theme` paragraph in the tech stack (names `dark` and `light`, mode and slots, "Rust passes colour only from a theme file"), and add under build facts that the themes folder is watched only once it exists. Verify: `rg -i "graphite|paper" AGENTS.md ui src` finds nothing.
- [ ] 6.2 Add a short theme part to the `README.md` configuration section: the two `theme` shapes and one line on `themes/<id>.toml`, linking to `docs/config.md`. Verify: the example in the README parses in test `the_readme_theme_example_parses`, or, if the README has no tested examples, by pasting it into a scratch config in task 7.2.

## 7. Integration

- [ ] 7.1 Run `mise run check` and `cargo test`. Verify: both pass with no warning.
- [ ] 7.2 Windows hand check with `dango-ui` on a debug build started with `DANGO_CONFIG_DIR` set to a scratch dir: save `theme = "nord"` with a `themes/nord.toml` copied from the reference and recoloured, then edit `accent` in the file, then set `mode` opposite to the system. Verify with `take_screenshot` after each step: the colours change without a restart, and note how the list scrollbar looks under the forced mode; if it is in the wrong scheme, open a GitHub issue as the design's risk says.
- [ ] 7.3 Run the `ponytail-review` skill in a fresh subagent on this change's commits, without the apply context. Verify: the findings are reported to the author, who decides what to fix.

## Workflow follow-up

- No macOS hand check: the change adds no platform code and reads the system appearance as before.
- Archive with `/opsx:archive` once 7.2 is done.
