# Tasks

## 1. Setting

- [ ] 1.1 Add `humantime` and turn on `time`'s `parsing` feature in `Cargo.toml`. Read `humantime::parse_duration` in its source under `~/.cargo/registry` and confirm `30m`, `1h`, and `1h30m` parse; if they do not, record in design.md what it could not do and read the offset by hand. Verify: `cargo build` passes
- [ ] 1.2 Add `Anchor` (`Clock(time::Time)` or `Sun(SunEvent, offset minutes)`) with string `Deserialize`, `Serialize`, and `JsonSchema` (pattern). Verify: unit tests cover `"23:00"`, `"sunrise"`, `"noon+1h30m"`, `"sunset-30m"`, a round trip back to the same string, and that `"dusk"`, `"25:00"`, and `"sunset-"` fail with the `at` message from design.md
- [ ] 1.3 Add `ScheduleTable` (`latitude`, `longitude`, `curve`, `PartialEq`) and `CurvePoint` (`at`, `percent`) in `src/config/tables.rs` with the doc comments from design.md, range checks while reading, and `schedule: Option<ScheduleTable>` on `DisplayTable`. Verify: tests in `src/config/mod.rs` cover the `brightness-schedule` scenarios "An unknown anchor", "A level out of range", "No location", "An empty curve" (each error names its setting), a latitude of 91 and a longitude of 181 failing, the example curve from design.md parsing, and an absent table giving `None`
- [ ] 1.4 Regenerate the schema and `docs/config.md` (`env DANGO_UPDATE_DOCS=1 cargo test the_settings_reference_is_current`). Verify: `docs/config.md` lists `display.schedule` with its three keys and the point's two keys; `cargo test` passes

## 2. Curve

- [ ] 2.1 Add `sun = "0.3"` and `src/extensions/display/curve.rs` with `resolve(schedule, day, offset)`: clock points and sun points as instants for one local day, `noon` as the midpoint of sunrise and sunset, and sun points dropped when the event is more than a day from the asked time. Verify: unit tests with fixed dates cover "A clock point", "A sun point with an offset", "A sun point moves with the season" (Frankfurt, a June and a December date), "Polar night" (Tromsø in December keeps only the clock point), and a clock point staying on the wall clock across a daylight saving change (fixed offsets passed in)
- [ ] 2.2 Add `level_at(points, now)` over yesterday's, today's, and tomorrow's points, sorted. Verify: unit tests cover "Halfway between two points", "Two points with the same level", "Over midnight", "One point", "Points written out of order", "A clock point and a sun point swap places", and `None` when no point resolved
- [ ] 2.3 Add `resume_after(points, since)`: the first point after `since` whose level differs from the next point's. Verify: unit tests give the resume instants of the scenarios "A press on a flat stretch" (16:00), "A press during a ramp" (06:00 the next day), "A curve where every point changes the level" (15:00), and `None` for a curve whose points all share one level

## 3. Service

- [ ] 3.1 Add `apply_all(monitors, percent, log)` next to `step_all`: per monitor read the range and write `round(percent * maximum / 100)`, log each failure, and say whether any monitor took it. Verify: unit tests with `FakeMonitors` cover "Two monitors with different ranges", "One of two monitors does not answer" (the other changes, one log line), and a monitor reporting maximum 0 counted as not answering
- [ ] 3.2 Add the schedule state and `tick(state, schedule, now, monitors, log)` as in design.md, sharing the bus lock with the step commands. Verify: unit tests drive `tick` with fake monitors and chosen instants for "Dango starts", "A ramp is followed as it goes", "A flat stretch is left alone" (the fake's level changed between ticks is not written back), "The machine wakes from sleep" (two ticks hours apart), "Monitors in standby" (no write taken, then retried no sooner than a minute later and applied; one log line for the failure and one for the recovery), "A point is edited", "The table is removed", and "No schedule table" (no monitor call at all)
- [ ] 3.3 Record a manual change: after a successful `step_all`, under the bus lock, `BrightnessStep` stores the time in the shared state; `tick` skips while paused and clears the pause at `resume_after`. Verify: unit tests cover "A press on a flat stretch", "A press during a ramp", "A curve where every point changes the level", "A press on one monitor pauses all" (`display.monitors = "pointer"`), "A failed command does not pause", "An edit ends a pause", and a press landing between a tick's pause check and its write not being overwritten
- [ ] 3.4 Add `ScheduleService` (thread, stop flag, 5 second tick on the wall clock, config read from the shared `RwLock`), return it from `DisplayExtension::services()`, and set `services: true` in the manifest. Verify: `every_built_in_manifest_validates` passes; a host test shows the service started when `display` is enabled and stopped when disabled ("The extension is disabled"); a test with a fresh state shows "Restarting Dango ends the pause"; `cargo test` passes

## 4. Hand checks

- [ ] 4.1 Windows: on the author's monitors, with a scratch config (`DANGO_CONFIG_DIR`) whose curve has clock points a few minutes apart, check that the level steps along a ramp with no notice and no focus change (`mise run shot`), that a brightness hotkey press (`mise run keys`) holds until the next changing point and the level then jumps to the curve, that editing a point applies within seconds, and that after sleep and wake the level matches the curve. Leave the monitors in standby across a point and check they did not wake and take the level once on
- [ ] 4.2 Windows: with the real location and a `sunset` point, compare the time the ramp starts with a published sunset time for that day
- [ ] 4.3 macOS: on an Apple Silicon Mac with an external monitor, repeat 4.1's ramp, press, edit, and sleep checks (chords as CGEvents, see AGENTS.md)

## 5. Wrap-up

- [ ] 5.1 Add any new platform trap or build fact found in groups 1 to 4 to AGENTS.md (at least: what `sun` returns for a missing event; whether a DDC/CI read wakes a monitor in standby). Verify: `mise run check` and `cargo test` pass
- [ ] 5.2 Run the `ponytail-review` skill in a fresh subagent on this change's commits, without the apply context; report findings to the author

## Workflow follow-up

- Archive only after the macOS task 4.3 is done in a macOS session.
- No archive order against `display-brightness` and `brightness-follows-pointer`: this change adds its own capability.
