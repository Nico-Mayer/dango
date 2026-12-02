# Tasks

## 1. Colour parsing

- [x] 1.1 Try `hex_color` for colour parsing. Result: it also takes a sign and the short forms, so it is not used; `design.md` decision 6 records why. Verify: `Cargo.toml` has no new dependency.
- [x] 1.2 Add `parse_color` in `src/config/themes.rs`: `#` and 6 or 8 hex digits, nothing else. Verify: new test `a_colour_is_six_or_eight_hex_digits` accepts `#1f2024`, `#ffffff0d`, upper case, and refuses `#12345`, `#f00`, `#f00f`, `blue`, `#gggggg`, `1f2024`, `#+12345`.
- [x] 1.3 Replace `parse_color` in `src/slint_shell/render/grid.rs` with the 6-digit form of the theme parser. Verify: the existing grid tile tests pass unchanged, and new test `a_tile_takes_only_six_hex_digits` shows `#ff000080`, `#f00`, and `#+12345` give no colour.

## 2. Theme global

- [x] 2.1 In `ui/theme.slint` remove the roles `canvas`, `background`, `accent-foreground`, `solid`, `solid-foreground`, `unknown` from `ThemeColors`, both presets, and the `out` properties. Verify: `mise run check` compiles every `.slint` file.
- [x] 2.2 Rename the presets to `builtin-dark` and `builtin-light`, make them `out`, export `ThemeColors` (also from `ui/app.slint`), and add `light-colors` and `dark-colors` as in design decision 1. Verify: `the_scheme_picks_the_theme` and the other tests in `mod theme` of `src/slint_shell/tests.rs` pass unchanged.
- [x] 2.3 Add UI tests in `mod theme`: `a_colour_set_replaces_the_built_in` (a changed `dark-colors` changes `Theme.popover` only while the palette is dark) and `a_file_theme_keeps_the_layout` (same element sizes and positions with the built-in and with a changed colour set). Verify: `cargo test theme` passes.

## 3. Setting and resolver

- [x] 3.1 Add the top-level `theme` setting to `Config` in `src/config/mod.rs`: a string, or a table with `light` and `dark`, with the descriptions quoted in `design.md`. Verify: new tests `a_theme_name_parses`, `a_theme_table_parses_with_defaults`, and `a_theme_of_the_wrong_type_makes_the_config_invalid` pass.
- [x] 3.2 Add `ThemeColors` (19 roles, kebab-case, role descriptions from `design.md`) and theme file loading with typed errors in `src/config/themes.rs`. Load into a struct of optional roles first, so the error lists every missing role. Check each role description against the role's use in `ui/` and correct it in code and in `design.md` if it differs. Verify: tests `a_complete_theme_loads`, `every_missing_role_is_named` (two roles left out, both in the error), `a_bad_colour_names_its_role_and_line`, `a_parse_error_reports_the_line_without_the_source`, `an_unknown_key_is_ignored`, and `a_version_is_allowed` pass.
- [x] 3.3 Add `resolve` as in design decisions 2 and 3: setting, config dir, and last good slots in; `ResolvedTheme` and problems out. Verify: tests against a temp dir pass: `no_setting_gives_the_built_ins`, `a_name_fills_both_slots`, `light_by_name_fills_the_dark_slot_with_the_built_in_light`, `a_left_out_key_takes_the_built_in`, `a_missing_file_falls_back_to_the_built_in`, `a_broken_file_keeps_the_last_good_colours`, `only_the_broken_side_falls_back`, `a_file_named_dark_is_not_loaded`, `an_unnamed_broken_file_is_not_reported`, `no_themes_folder_is_not_created`.

## 4. Shell and core

- [x] 4.1 Add `Shell::set_theme(&ResolvedTheme)`; record it in the testing fake; in `SlintShell` write `light-colors` and `dark-colors` on the launcher window and the notice window, reading the built-ins from the `out` properties. Verify: UI tests `set_theme_colours_the_launcher`, `set_theme_colours_the_notice`, and `a_built_in_slot_restores_the_built_in_colours` in `src/slint_shell/tests.rs` pass.
- [x] 4.2 In `Core`, keep the last good slots, run the resolver at startup and in `apply_config_reload`, call `set_theme`, log each problem in the forms in `design.md`, and replace the tray lines with `themes::problem_line` as `reload_js` does for extensions. Verify: tests in `src/app/tests.rs` pass: `startup_hands_the_theme_to_the_shell`, `a_config_reload_changes_the_theme`, `a_theme_that_didnt_load_gets_a_tray_line`, `a_fixed_theme_clears_its_tray_line`, `a_broken_theme_keeps_the_last_good_one`.
- [x] 4.3 Add the recursive config directory watch filtered to `themes/` in `src/config/watch.rs`, sharing the debounce loop, and start it from `startup.rs`; its callback re-runs the resolver on the main thread. Verify: tests in `watch.rs` on a temp dir pass: `a_save_under_themes_calls_back_once` (two writes in one burst, one callback), `a_theme_made_without_a_folder_calls_back` (folder and file created after the watch started), and `a_save_outside_themes_does_not_call_back`.

## 5. Schema and reference

- [x] 5.1 Generate the theme schema from `ThemeColors` (closed to the roles and `version`, every role required, colour pattern) and write it as `.schemas/theme.schema.json` from `schema::write_all`. Verify: tests `a_missing_role_is_flagged`, `a_misspelt_role_is_flagged`, `the_colour_pattern_agrees_with_the_parser`, and `first_start_writes_the_theme_schema` pass.
- [x] 5.2 Make the config schema accept both `theme` shapes, the table closed to `light` and `dark`, and add `theme` to the reserved names. Verify: tests `both_theme_shapes_are_accepted`, `an_unknown_key_in_the_theme_table_is_rejected`, and the existing `no_built_in_takes_a_reserved_table_name` with `theme` added pass.
- [x] 5.3 Add the theme section to `schema::reference` as in design decision 8: roles with descriptions, and both built-ins as full theme files read from the component. Regenerate `docs/config.md` with the command its test names. Verify: the reference test passes, and new test `a_built_in_from_the_reference_loads_as_a_theme` parses each printed built-in with the theme loader and gets the built-in colours back.

## 6. Documentation

- [x] 6.1 Update `AGENTS.md`: the `Theme` paragraph in the tech stack (names `dark` and `light`, the two colour sets, "Rust passes colour only from a theme file"). Verify: `rg -iw "graphite|paper" AGENTS.md ui src` finds nothing.
- [x] 6.2 Add a short theme part to the `README.md` configuration section: the static and the dynamic `theme` shape and one line on `themes/<id>.toml`, linking to `docs/config.md`. Verify: new test `the_readme_theme_examples_parse` reads the two examples from the README and parses them as config.

## 7. Integration

- [x] 7.1 Run `mise run check` and `cargo test`. Verify: both pass with no warning.
- [x] 7.2 Windows hand check of the scrollbar, the one thing a test cannot see: with `dango-ui` on a debug build started with `DANGO_CONFIG_DIR` set to a scratch dir, set a static theme whose brightness is opposite to the system and open a list long enough to scroll. Verify with `take_screenshot`: note how the scrollbar looks; if it is in the wrong scheme, open a GitHub issue as the design's risk says. Result: with `theme = "light"` on a dark system the scrollbar is dark; issue #51.
- [x] 7.3 Run the `ponytail-review` skill in a fresh subagent on this change's commits, without the apply context. Verify: the findings are reported to the author, who decides what to fix.

- [x] 7.4 macOS check, on the Mac: run `cargo test --lib -- watch::` (the watcher tests use real file events and were only run on Windows), then with `dango-ui` and a scratch `DANGO_CONFIG_DIR` save `theme = "nord"` with a `themes/nord.toml` and edit a colour in the file. Verify: the tests pass and `take_screenshot` shows the new colour without a restart. Result: the 5 watch tests pass; changing `popover` in `themes/nord.toml` recoloured the SearchBar in the running debug build.

## Workflow follow-up

- Archive with `/opsx:archive` once 7.4 is done.
