# Tasks

## 1. Building blocks

- [ ] 1.1 Add `written: usize` to `curve::Point` (index of the written point it came from), make `sun_times` `pub(super)`, and add `curve::today(schedule, now, offset_on)` returning today's points in time order with their `CurvePoint` (design.md, "The view is a pure function"). Verify: existing curve tests pass; new unit tests in `curve.rs` cover "Today's points" (a `sunset-30m` and a `23:00` point in time order with their written anchors) and "A day without sunrise" (Tromsø in December keeps only the clock point, `sun_times` is `None`)
- [ ] 1.2 Move the body of `OpenConfigFile::invoke` into `open_config(config, opener) -> Result<(), &'static str>` in `src/extensions/system/commands.rs` and call it from `OpenConfigFile` (design.md, "Open config file: one shared function"). Verify: the four existing `open_config_*` tests in `src/extensions/system/mod.rs` pass unchanged
- [ ] 1.3 Add `calendar-clock` to the icon registry in `src/slint_shell/icons.rs`. Verify: the registry's existing name-list test passes with the new name

## 2. Status view

- [ ] 2.1 Add `src/extensions/display/status.rs` with `Reading` and `view(schedule, manual, clock, readings)` building the list: sections, monitor rows with level text and tag, the "No external monitors found" row, the schedule row with subtitle and level, detail metadata, item ids `monitor/<index>/<name>`, and each row's actions in the order the spec gives (design.md, "One list with two sections and a detail pane", "The view is a pure function"; strings from design.md, "Copy"). Verify: unit tests with fixed clocks and readings cover the `display-status` scenarios "Two monitors", "A monitor with DDC/CI turned off", "No external monitor", "A monitor on the schedule", "A scaled monitor on the schedule", "A monitor changed with its own buttons" (danger role), "A monitor off the curve during a pause" (muted role), "No schedule" (both rows), "Following the curve", "Paused until later today", "Paused until tomorrow", "Paused on a curve with one level", "Polar night with only sun points", "A scaled monitor's detail", "Today's points", "A day without sunrise", "Not offered without a level", a loading list (`readings: None`) holding only the schedule row, and two monitors of one model getting different ids
- [ ] 2.2 Add the `display-status` command (`Display Status`, `View` mode, `icon:monitor`, keywords from design.md) to the manifest and a `DisplayStatus` command that pushes the loading view, reads the monitors under the bus lock, and pushes the full view (design.md, "Opening: schedule row first, monitors after"). Verify: `every_built_in_manifest_validates` passes; a test in `src/extensions/display/mod.rs` with `FakeMonitors` sees two pushed views, the first loading without monitor rows and the second with them ("Opening the view"); a test holding the bus lock from another thread sees the second view only after the lock is released ("Opening during a brightness change"); root search tests find the command for "display status", "brightness", "monitor", and "schedule", and not when `display` is disabled ("Found by name", "Found by keyword", "Extension disabled")

## 3. Actions

- [ ] 3.1 Give `DisplayExtension::new` the `Arc<FileConfig>` and `Arc<dyn OpenFile>` and pass them in `src/app/startup.rs` and `src/app/tests.rs`; implement `perform_action` for "Copy monitor name" and "Open config file" (design.md, "Copy monitor name: name in the item id", "Open config file: one shared function"). Verify: unit tests cover "Copying a name for the scale" (`CopyToClipboard("DELL U2717D")`), "A monitor that does not answer" (name still copied), a name containing `/` copied whole, "Opening the config file" (fake opener called with the config path, outcome `Done`), and an unknown action failing with "That action isn't available"; `cargo test` passes
- [ ] 3.2 Implement "Follow schedule now" in `perform_action`: under the bus lock clear `presses.manual`, `apply_all` the curve's level, read the monitors again, return `Replaced` with the fresh view or `Failed(NO_MONITOR)` (design.md, "Follow schedule now: synchronous in `perform_action`"). Verify: unit tests with `FakeMonitors` and a fixed clock cover "Ending a pause early" (fake at 80%, view shows "On schedule" and "Following the curve", `manual` cleared), "Fixing a monitor changed with its buttons", "No monitor answers" (`Failed` with the DDC/CI text and `manual` cleared), a schedule removed before the action runs (`Failed("That action isn't available")`), and "The curve moves on afterwards" (a `tick` after the action at a later instant on a ramp writes the new level)

## 4. Wrap-up

- [ ] 4.1 UI test in `src/slint_shell/tests.rs` on the Slint testing backend: render a status view with two monitors and a paused schedule, find the rows and tags by accessible label, move the selection to the schedule row, and find its detail metadata. Verify: `cargo test` passes
- [ ] 4.2 Add any new platform trap or build fact found in groups 1 to 4 to AGENTS.md. Verify: `mise run check` and `cargo test` pass
- [ ] 4.3 Run the `ponytail-review` skill in a fresh subagent on this change's commits, without the apply context; report findings to the author

## Workflow follow-up

- No hand checks: the change is platform-neutral (design.md, "Hand checks"), so it can be archived from either machine.
- Archive after `brightness-schedule` or together with it: `display-status` reads the schedule that change specifies.
