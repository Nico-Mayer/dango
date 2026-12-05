# Design

## Context

See `proposal.md` for why and `specs/display-status/spec.md` for behaviour. Builds on the code of the open `display-brightness`, `brightness-follows-pointer`, and `brightness-schedule` changes, all on `main`.

- `src/extensions/display/mod.rs`: `Presses` holds the bus lock (`bus`), pending presses, and the time of the last manual change (`manual`). Every DDC/CI read or write happens under `bus`.
- `src/extensions/display/schedule.rs`: `tick` decides when the service writes. `apply_all(monitors, percent, schedule)` writes the scaled level to each monitor. `scaled` is the value written. `local_offset` reads the offset for a day. The service's `State` (applied level, retries) lives on its own thread.
- `src/extensions/display/curve.rs`: `resolve` gives a day's points as `Point { at, percent }`, without the anchor they came from. `window`, `level_at`, `resume_after` are pure.
- `Monitor` is not `Send`. `Command::invoke` and `Extension::perform_action` both run off the main thread (commands on their own thread in `src/invocation.rs`, actions through `spawn_blocking` in `Core::run_effect`), so both may block on the bus lock and DDC/CI.
- `scaled` and `local_offset` are private to `schedule.rs`; they become `pub(super)`. The manifest helper `command()` in `display/mod.rs` always declares `NoView` with `repeats: true`; it gains both as parameters.
- The service's `State.applied` survives a pause: only a pause that ends by itself in `tick` clears it.

## Goals / Non-Goals

**Goals:**

- The view is built by one pure function of the schedule, the pause, the time, and the monitor readings, so every `display-status` scenario about rows and detail is a unit test without a window or a monitor.
- The status agrees with the service by using the same functions (`window`, `level_at`, `resume_after`, `scaled`), not a copy of their rules.

**Non-Goals:**

- Reading the service's private `State`. The status works from the config, `Presses`, and the monitors.
- New view protocol features or UI components.

## Decisions

### One list with two sections and a detail pane

`View::List` with `detail_pane: true`, sections `monitors` ("Monitors") and `schedule` ("Schedule"), and `Filtering::Launcher`. Built from existing design-system parts only: list rows (`ui/views/`), text and tag accessories (`ui/atoms/`), the list's detail pane with metadata. No new component.

- Monitor row: title = name, icon `icon:monitor`, accessories text `"70%"` and a tag (see spec). Detail metadata: "Brightness", "Scheduled", "Scale".
- Schedule row: title "Schedule", icon `icon:calendar-clock`, subtitle = state, accessory text `"62% now"`. Detail metadata: "Now", "Location", "Sunrise", "Sunset", then one pair per today's point (label = clock time `HH:MM`, value = `"55% (sunset-30m)"` for a sun point, `"20%"` for a clock point). Without a schedule, the detail's markdown is the "Set brightness…" line.
- Both icon names are added to `src/slint_shell/icons.rs` if not there yet.

Rejected:

- **Single detail view with a markdown table**: no per-monitor actions, and the author chose the list.
- **One row per point of the curve**: makes the list long and mixes two kinds of rows in one section. Points fit the detail pane.
- **A grid of monitors**: tiles have no room for two levels and a tag.

### Opening: schedule row first, monitors after

`invoke` pushes the list at once with the schedule row and `loading: true` (no DDC/CI needed for that row). Then it takes the bus lock, enumerates `external()`, reads each monitor's `brightness()`, reads the schedule and `presses.manual` again while still holding the lock, drops it, and pushes the full list with `loading: false`. Reading the pause under the lock means a "Follow schedule now" run from the loading view (which already offers it) is either finished before the read or waits for it, so the later push never shows the old pause. Taking the bus lock is what makes "Opening during a brightness change" wait for the change to end. A step holds the lock only for one round of writes, so a held hotkey can delay the read by one round each time; that is accepted.

A reading is `{ name, level: Option<Level> }`; a failed read or a range of 0 is `None`, shown as "Not answering", the same rule `step_all` and `apply_all` use.

### The view is a pure function

`status::view(schedule: Option<&ScheduleTable>, manual: Option<OffsetDateTime>, clock: &Clock, readings: Option<&[Reading]>) -> ViewTree`. `readings: None` is the loading list. `Clock` is the one from `schedule.rs`, so tests pass a fixed `now` and offset as the service tests do.

Inside:

1. `points = window(schedule, now, offset_on)`, `level = level_at(&points, now)`.
2. Paused = `manual` is set and `resume_after(&points, manual)` is `None` or later than `now`. That is the exact check `tick` makes. A pause whose end has passed but that the service has not cleared yet (up to one 5 second tick) shows as following, which is what the service is about to do.
3. Scheduled value per monitor = `scaled(maximum, level, schedule.scale(name))`, matching when it equals the monitor's raw value. Comparing raw values, not percents, means a monitor the schedule just wrote always matches, and a 1-step difference on a monitor with a range above 100 still counts as off.
4. Time words: a resume instant on today's local date reads `HH:MM`, tomorrow "tomorrow HH:MM", later its English weekday and time ("Sunday 06:00"). Later only happens when sun points drop out on some days (polar transitions). `resume_after` returning `None` reads "Paused": a curve with one level, or one reduced to one level by missing sun points.

Today's points for the detail come from a new `curve::today(schedule, now, offset_on) -> Vec<(OffsetDateTime, &CurvePoint)>`. The body of `resolve`'s closure moves into `instant(point, day, offset, sun) -> Option<OffsetDateTime>`; `resolve` and `today` both call it, so `Point` and its test literals stay as they are. `today` sorts by instant. Sunrise and sunset come from `sun_times`, made `pub(super)`; `None` shows "None today".

The detail answers "when does today's curve move" from the Why: it lists the instants the schedule will act on, which is the part a user cannot work out by reading `config.toml`.

### Follow schedule now: synchronous in `perform_action`

`perform_action` already runs on a blocking thread, so the action does its work in place:

1. Read the schedule; no level now → `Failed("That action isn't available")`, the existing text for an action that does not apply (the action is not offered then, so this is only a race with a config edit).
2. Take the bus lock. Clear `presses.manual`. `apply_all(external(), level, schedule)`, logging each `Applied.failed` line as the service does.
3. Read the monitors again, still under the lock, and build the view with `manual = None`.
4. Return `ActionOutcome::Replaced(view)` when any monitor took the level. When none did, `Failed(REFUSED)` if any answered and `Failed(NO_MONITOR)` otherwise, the rule `step_all` uses. `Applied` gains an `answered` count for that.

The service then sees no pause. When every monitor took the level, its `applied` either equals the target, so it writes nothing, or not, so it writes the same level again, which changes nothing on screen. When any monitor missed it, the action sets `Presses.missed`, and the next `tick` clears its `applied` and retry state before deciding, so the missed monitor is retried as `brightness-schedule` says. Without that flag, an `applied` level left from before the pause equals the target and the service never writes again (found in review).

Reading after the write costs one more DDC/CI read per monitor (about 60 ms each) but shows what the monitors really hold, not what the action assumed.

Rejected:

- **Signal the service to run a tick now** (a flag checked each 200 ms slice): the action could not tell when the write happened or whether it worked, so it could not show a fresh status or the failure.
- **`ActionOutcome::Started` with a `Runner`** (as `updates` does): needed only for work that outlives the action or streams several views. This action is one blocking step.
- **Not clearing the pause on failure**: the user asked the schedule to take over; the service's minute retry then sets the monitors when they wake, which is the point.

### Copy monitor name: name in the item id

Item ids are `monitor/<index>/<name>` (`index` keeps two monitors of one model apart, since ids must differ). `perform_action` takes everything after the second `/` and returns `ActionOutcome::CopyToClipboard(name)`. No state is kept between the view and the action, as in `system`.

Rejected: **storing the last readings in the extension**: a second source of truth that goes stale between opens.

### Contracts and surfaces

- Manifest: one more `View` command in a built-in. No contract change.
- View protocol: uses list, sections, detail pane, metadata, text and tag accessories, all existing. No change.
- `dango.d.ts` unaffected (no protocol type change).

### Copy

Written with the ux-writing skill and checked against `interface-copy` (sentence case except the command title, action labels a verb and object of at most four words, "config file" as the term, no identifiers):

- Command title: "Display Status". Keywords: `brightness`, `monitor`, `display`, `screen`, `schedule`, `status`.
- Sections: "Monitors", "Schedule".
- Tags: "On schedule" (accent), "Scheduled 62%" (danger while following, muted while paused), "Not answering" (danger).
- Row: "No external monitors found".
- Schedule row title "Schedule"; subtitles "Off", "Following the curve", "Paused until 16:00", "Paused until tomorrow 06:00", "Paused until Sunday 06:00", "Paused", "No points near today"; accessory "62% now".
- Metadata labels: "Brightness", "Scheduled", "Scale", "Now", "Location", "Sunrise", "Sunset"; values "40%", "80%", "50.11, 8.68", "16:30", "None today", "55% (sunset-30m)".
- Detail without schedule: "Set brightness through the day with a schedule in the config file."
- Actions: "Follow schedule now", "Copy monitor name".
- Failures: existing "Turn on DDC/CI in your monitor's menu to change brightness", "Couldn't change monitor brightness", "That action isn't available". No new failure text.

`sunset-30m` in a point's value is the point's `at` in the config file's own syntax, so the user can find the point there; it is not an internal identifier. It is the parsed anchor written back, so `sunset-90m` shows as `sunset-1h30m`.

### Hand checks

None. The change is platform-neutral, reads and writes monitors only through code the brightness changes already hand-check, and every behaviour here is visible to unit tests and the Slint testing backend (`openspec/config.yaml`: a platform-neutral change has no manual tasks).

## Risks / Trade-offs

- [Opening the view costs one DDC/CI read per monitor, about 60 ms each, and waits for a running step] → The list and schedule row show at once; only the monitor rows arrive late.
- [The view goes stale while open: a ramp moves on, the service writes] → Accepted (non-goal). Reopening or "Follow schedule now" refreshes it.
- ["On schedule" uses exact raw values: a monitor that rounds a written value (writes 49, reports 50) never matches] → Not seen with the author's monitors, whose reads return what was written. If one does, compare within one step of its range instead.
- [A pause that ended in the last 5 seconds shows as following before the service writes] → At most one tick; the service writes right after.
- [Follow schedule now can race the service's own write] → Both take the bus lock, so they never overlap on the bus; the second writes the same level.
- [On a ramp the service writes up to 5 seconds after the curve's whole percent changes, so a row can show "Scheduled 63%" in the danger role for that long] → Accepted; reopening shows it matching.
- [On a range above 100, two raw values can round to one percent, so a row can read "62%" beside "Scheduled 62%"] → Accepted; it is still off by one step, which the tag reports truthfully.
- [`today` lists the points resolved for today's date, so `sunset+5h` can show as 01:00 under today, and yesterday's carried-over point is not listed] → Accepted for a list that only explains the curve; the level itself comes from `window`, which handles both.
- [Item ids carry monitor names, which may contain `/`] → Only the part after the second `/` is the name, so a `/` inside a name survives.
