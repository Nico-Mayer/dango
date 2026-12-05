# Proposal

## Why

Room light changes through the day, so the right monitor brightness does too. Today the user corrects it by hand with the brightness commands several times a day. A schedule the user shapes once does that work and leaves the commands for the odd grey day.

Sun elevation alone is the wrong signal: the author's room has a northeast window, bright in the morning and in shadow after noon. So the user draws the curve, and the sun only moves its anchors through the seasons.

## What Changes

- New optional table `display.schedule` in the config file: `latitude`, `longitude`, and `curve`, a list of points. Absent means off, as today.
- Each point has `at` (when) and `percent` (brightness). `at` is a clock time (`"23:00"`) or a sun event (`sunrise`, `noon`, `sunset`) with an optional offset (`"sunset-30m"`, `"sunrise+1h"`). Both kinds mix freely in one curve.
- Brightness moves in a straight line from each point to the next, also over midnight.
- While Dango runs, the `display` extension keeps every external monitor on the curve, each as a share of its own range. It applies at start, follows ramps as they go, and catches up after the machine sleeps.
- Optional `display.schedule.scale-percent` table: a scale per monitor name, so two monitors with different peak brightness look alike on one curve. A monitor not named follows the curve as it is.
- Monitors get the name the system shows in its display settings. On Windows that needs a lookup: DDC/CI calls one of the author's monitors "Generic PnP Monitor".
- A brightness command pauses the schedule: the manual level holds until the next curve point from which the level changes. At that point the schedule takes over again.
- Schedule changes are silent. A monitor that does not answer is logged, never shown.
- Edits to the table apply without a restart. A bad value makes the config file invalid, reported like any other config problem.
- Platforms: Windows and macOS. The schedule itself is platform-neutral and uses the monitor access the brightness commands already have. Only the monitor name lookup is Windows code; macOS already reports the product name.

## Non-goals

- Reacting to real light (clouds, lamps). No sensor, no webcam. Manual presses stay the correction.
- Detecting changes made with the monitor's own buttons. Only Dango's brightness commands pause the schedule.
- Per-monitor curves, a level per monitor in each point, or a floor per monitor. One curve, one scale per monitor.
- A schedule that follows `display.monitors = "pointer"`.
- Telling two monitors of one model apart. They share a name and a scale.
- Using the scale in the brightness commands.
- Separate curve files, named curves, or presets. One list in `config.toml`.
- Curved (eased) interpolation. Straight lines between points.
- Finding the location automatically. The user writes it.
- Colour temperature or night light.
- Keeping the pause across a restart of Dango.
- Commands or UI to turn the schedule on or off. Ending a pause early is `Follow schedule now` in the `display-status` change.
- Built-in laptop panels (out of scope for the `display` extension).
- Linux (out of scope for the project).

## Capabilities

### New Capabilities

- `brightness-schedule`: the `display.schedule` setting, how the curve is read, when Dango changes monitors by itself, and how a manual brightness change pauses it.

### Modified Capabilities

- `config-files`: "An absent key means the default" names theme colour roles as its one exception. The keys of `display.schedule` and of its points are required too, once the table is written.

The brightness commands keep their own behaviour (`display-brightness`, still in the open `display-brightness` and `brightness-follows-pointer` changes). What a press does to the schedule is a requirement of the new capability.

## Impact

- `src/config/tables.rs`: `DisplayTable` gains `schedule`; new types for the table, a point, and the `at` anchor. Config schema and `docs/config.md` regenerated.
- `src/config/schema.rs`: the settings reference learns to list the keys of an array of tables, which `curve` is the first of.
- `src/extensions/display/`: new module for the curve (resolve points for a day, level at a time, when a pause ends) and a background service that applies it. The brightness step records a manual change. The manifest sets `services: true`.
- `src/platform/windows/brightness.rs`: monitors are named from the system's display configuration instead of the DDC/CI description. This also changes the names in the brightness commands' log lines.
- `Cargo.toml`: two new crates, `sun` (sun event times) and, on Windows only, `display-info` (monitor names).
- No macOS platform code, no manifest contract change, no view protocol change, no UI.
- Builds on code from the two open brightness changes, which is already on `main`. No archive order between them and this change.
