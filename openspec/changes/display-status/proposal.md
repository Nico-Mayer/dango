# Proposal

## Why

The brightness schedule works silently, so today the only way to see what it does is `dango.log` and the monitors themselves. Was a monitor skipped? Is the schedule paused, and until when? What level should it be at now? Which name does `scale-percent` want? A status view in root search answers all of this in one place.

## What Changes

- New root command `Display Status` in the `display` extension. It opens a list:
  - One row per external monitor: its name, its current level, and, while the schedule is on, the level the schedule wants for it (curve times scale) with a tag saying whether they match. A monitor that does not answer DDC/CI says so.
  - One schedule row: off, following the curve, or paused until a time, with the curve's level now.
- A detail pane beside the list. A monitor row shows its level, scheduled level, and scale. The schedule row shows the location, today's sunrise and sunset, and today's curve points with their clock times.
- Actions:
  - `Follow schedule now`: ends a pause and sets every monitor to the curve's level at once, then shows the refreshed status. This reverses the `brightness-schedule` non-goal "no UI to resume the schedule early", at the author's request.
  - `Copy monitor name`: copies a monitor's name as `scale-percent` matches it.
  - `Open config file`: opens `config.toml`, as the `system` command does.
- The view is a snapshot taken when it opens, plus after `Follow schedule now`. It does not update live.
- Platforms: Windows and macOS. Platform-neutral: it reads monitors through the existing `BrightnessMonitors` trait and the schedule through the existing curve code. No platform code.

## Non-goals

- Live updates while the view is open.
- Changing brightness from the view (sliders, per-monitor steps). The brightness commands do that.
- Pausing, turning off, or editing the schedule from the view. Only `Follow schedule now`, which ends a pause.
- A chart or drawing of the curve. Points are listed as text.
- Showing the service's retry state (how many tries are left). A monitor that missed the level shows as not matching, which is what the user acts on.
- Built-in laptop panels (out of scope for the `display` extension).
- A root item or inline answer showing brightness without opening the command.
- Linux (out of scope for the project).

## Capabilities

### New Capabilities

- `display-status`: the `Display Status` command, what its rows and detail pane show, when a monitor counts as matching the schedule, and its actions, including ending a pause early.

### Modified Capabilities

None. `brightness-schedule` and `display-brightness` are still in open changes (`brightness-schedule`, `display-brightness`, `brightness-follows-pointer`), not in `openspec/specs/`. Ending a pause early is stated in `display-status`, as one more way a pause ends beside those in `brightness-schedule`.

## Impact

- `src/extensions/display/`: new `status` module (rows, detail, matching rule), a third command in the manifest, `perform_action` for the three actions. `DisplayExtension` gains a `FileConfig` and an `OpenFile` for `Open config file`.
- `src/extensions/display/curve.rs`: exposes today's resolved points with the anchor each came from, and today's sunrise and sunset.
- `src/extensions/display/schedule.rs`: `scaled`, `apply_all`, and `local_offset` reused by the status and by `Follow schedule now`.
- `src/extensions/system/commands.rs`: the body of `OpenConfigFile` moves to a shared function both extensions call.
- `src/app/startup.rs` and `src/app/tests.rs`: pass the new parts to `DisplayExtension::new`.
- No manifest contract change, no view protocol change, no new crate, no new UI component.
