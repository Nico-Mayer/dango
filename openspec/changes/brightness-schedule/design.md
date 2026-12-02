# Design

## Context

See `proposal.md` for why and `specs/brightness-schedule/spec.md` for behaviour. Builds on the code of the open `display-brightness` and `brightness-follows-pointer` changes (see their `design.md`), which is on `main`.

- `src/extensions/display/mod.rs` has the step commands. `BrightnessStep::invoke` takes the bus lock (`Presses.bus`), enumerates monitors fresh, and runs `step_all`. One read or write costs about 60 ms per monitor.
- `Monitor` is not `Send`: monitors are enumerated, used, and dropped on one thread.
- The extension already reads the shared `Arc<RwLock<Config>>` on every step. A config reload replaces the config behind it; services are not restarted (`host.reload_enabled()` only starts and stops them with `enabled`).
- Other built-ins run a service as a loop that sleeps in short slices and checks a stop flag (`games`, `updates`). `updates` measures on the wall clock because a monotonic sleep stops while the machine sleeps.
- The project uses the `time` crate. `time` 0.3.55 reads the local offset with `localtime_r` on Unix with no thread check (read in the vendored source), so it works in Dango's multi-threaded process on macOS too.

## Goals / Non-Goals

**Goals:**

- Curve reading (anchors, order, interpolation, wrap, when a pause ends) is pure and covered by `cargo test` with fixed dates, no clock and no monitors.
- The apply loop is one function of "now" and fake monitors, so every `brightness-schedule` scenario about monitors is a unit test.
- No new OS event source, and platform code only for what a monitor is called.

**Non-Goals:**

- Caching monitor handles or ranges between ticks.
- Tracking monitors one by one (see "Applying").
- Astronomical precision. A minute either way is invisible here.

## Decisions

### Setting: `display.schedule` with a list of points

```toml
[display.schedule]
latitude = 50.1
longitude = 8.7
curve = [
  { at = "sunrise-30m", percent = 30 },
  { at = "sunrise+1h",  percent = 90 },
  { at = "noon",        percent = 70 },
  { at = "sunset-1h",   percent = 55 },
  { at = "sunset+30m",  percent = 30 },
  { at = "23:00",       percent = 20 },
]
```

`DisplayTable` gains `schedule: Option<ScheduleTable>`. `ScheduleTable` has `latitude: f64`, `longitude: f64`, `curve: Vec<CurvePoint>`, all required, and derives `PartialEq` so the service can see an edit. `CurvePoint` has `at: Anchor` and `percent`. `Anchor` is `Clock(time::Time)` or `Sun(SunEvent, offset in minutes)`, read from and written as one string, with a schema `pattern`.

Ranges and the `at` syntax are checked while the file is read (serde), so a bad value fails `Config::parse` and takes the existing "invalid file" path: last good config kept, tray problem, log line. Each check's message starts with the setting's name.

Two points with the same anchor (compared after reading, so `"sunrise+1h"` equals `"sunrise+60m"`) fail the same way.

Against `config-files`: keys are kebab-case; the level's key names its unit (`percent`); several values are an array; points have no id, so "named entries are tables" does not apply. Required keys go against "an absent key means the default", which so far names theme colour roles as its one exception, so this change adds the schedule's keys to that requirement. Against `configuration`: `display.schedule.curve` then `at` is three keys below the extension table.

### A scale per monitor: `display.schedule.scale-percent`

```toml
[display.schedule.scale-percent]
"DELL U2717D" = 80
```

`ScheduleTable` gains `scale_percent: BTreeMap<String, u8>`, optional, values 1 to 100 checked while reading. The value written to a monitor is `round(maximum * percent * scale / 10000)`. The lookup lowercases both sides. A monitor not named gets 100.

The author's two monitors differ in peak brightness, so one percent value looks different on each. That difference is a fixed ratio, which one number per monitor expresses; the curve stays the single thing to tune.

Against `config-files`: the entries are named by the user, so they are values keyed by their id, and the key names its unit. Against `configuration`: `display.schedule.scale-percent.<name>` is three keys below the extension table. A 0 is refused: it would hold a monitor at black through the whole curve, which is "off" said another way.

The brightness commands do not use the scale: they step from each monitor's current level, and the notice reports the real level.

Rejected:

- **A floor and a ceiling per monitor**: also fixes a monitor that is too dark at the low end, with two numbers each. The author chose the single scale for now; a floor can join the same table later as a second table without breaking this one.
- **A level per monitor in each point**: every point repeated per monitor, and the curve hard to read.
- **Whole curves per monitor**: two curves to keep in step by hand.
- **Monitors by position or index** (`1`, `2`): changes when a cable moves or a third display turns on.
- **`display.schedule.monitors.<name>.scale-percent`**: four keys deep, over the `configuration` limit.

### Monitor names on Windows: from the display configuration

Measured on the author's PC (three displays, two with DDC/CI): `GetPhysicalMonitorsFromHMONITOR`, which `ddc_winapi::Monitor::description()` returns, calls one monitor "Generic PnP Monitor" and the other "Dell U4025QW (DP)". The system's own names for them are `DELL U2717D` and `DELL U4025QW`. So the DDC/CI description cannot name a monitor in a config file: it is generic without a vendor driver and differs from what the user sees with one.

`display-info` also says whether a display is built in (`is_builtin`). Built-in panels are left out of both lists, so a laptop's own screen is no longer opened and asked on every step, and the schedule does not retry it. Not tried on a laptop yet; the open laptop hand checks of `display-brightness` and `brightness-follows-pointer` cover it.

`display-info` 0.5.10 gives both halves on Windows: `DisplayInfo::all()` returns each display's `friendly_name` (from `QueryDisplayConfig`, `monitorFriendlyDeviceName`, read in its source) and its `raw_handle`, an `HMONITOR`. `WindowsBrightness::external()` then walks those displays and opens each one's physical monitors with `ddc_winapi::get_physical_monitors_from_hmonitor`, as `under_pointer()` already does for one handle, naming them by `friendly_name`. `under_pointer()` gets its name the same way, through `DisplayInfo::from_point`. The dependency is Windows only.

A side effect: the brightness commands' log lines carry the same names.

macOS needs nothing: `ddc_macos::Monitor::description()` is the product name, with vendor and model numbers as fallback.

Monitor names are logged ("brightness schedule: monitors: DELL U4025QW, DELL U2717D") when the service first applies and when the set of names differs from the last one seen, so the user can copy one.

Rejected:

- **Own `QueryDisplayConfig` code on `windows-sys`**: what `display-info` already does.
- **WMI (`WmiMonitorID`)**: gives the names, but no handle to tie a name to a DDC/CI monitor.
- **Keep the DDC/CI description**: see the measurement above.
- **EDID serial numbers as ids**: would tell two monitors of one model apart, but nobody can type a serial from memory, and the author's monitors differ in model.

### Settings reference: arrays of tables

`curve` is the first array of tables in `config.toml` (the others are arrays of strings). `Reference::section` in `src/config/schema.rs`, which writes `docs/config.md`, follows `properties`, `additionalProperties`, and `$defs`, and knows nothing of array `items`. It learns one more case: a property whose `items` is an object with `properties` (directly or through a `$ref`) gets a section of its own, titled like `display.schedule.curve[]`.

Rejected:

- **Points keyed by sun elevation** (`{ sun = -6, percent = 30 }`): the first idea. Morning and evening come out as mirror images, and the author's room (northeast window) is bright in the morning and in shadow after noon.
- **Clock times only**: no location needed, but sunset moves about five hours over the year in Germany, so the curve would need editing through the seasons.
- **`day` and `night` levels only**: the two-point case of the curve. A second way to say the same thing.
- **Separate curve files or named curves**: a new `UserFile`, schema, and watcher for one short list. Inline gets schema, reference, and live reload from the existing config path.
- **`latitude` and `longitude` optional when no point uses the sun**: needs a check across fields after parsing. Two required numbers cost the user less than that code costs.
- **`brightness = 30` as the key**: reads well, but `config-files` wants the unit in the key.

### Sun times: the `sun` crate

`sun` 0.3.1 (a port of suncalc) has no dependencies and works in Unix milliseconds: `sun::time_at_phase(unixtime_ms, SunPhase::Sunrise | SunPhase::Sunset, lat, lon, 0.0) -> i64`. That converts to and from `time::OffsetDateTime` in one call each way. It is asked with the local noon of the day wanted, so its "nearest solar day" rounding picks that day.

- `noon` is the midpoint of that day's sunrise and sunset. The crate itself derives sunrise as noon minus (sunset minus noon), so the midpoint is its solar noon exactly.
- A day without sunrise or sunset: the crate's hour angle is `acos` of a value outside -1 to 1, so `NaN`, which its `from_julian` rounds to 0 (read in the source). A result more than a day away from the asked time counts as "does not happen".

Rejected:

- `sunrise` 3.0.0: returns `Option<DateTime<Utc>>`, which handles the missing-event case more cleanly, but it speaks `chrono` types (in the lock file only through other crates; Dango's own code uses `time`) and has no noon either.
- `suncalc`, `spa`, `solar-positioning`: seen in the search, not looked into further, since `sun` does the job.

### Reading `at`

One small hand-written function in the config module, no new crate and no new feature:

- Clock: split on `:`, two numbers, then `time::Time::from_hms`, which checks the ranges.
- Sun: the event name, then optional `+` or `-` and an offset of the form `<n>h`, `<n>m`, or `<n>h<n>m`. Hours go up to 23, minutes after hours up to 59, minutes alone up to 999, so an offset is always under a day and the pattern can say the same.

The same grammar is the schema `pattern`, so the editor and Dango agree on what is valid. One test runs a table of strings through both (`regex` as a dev-dependency, already in the lock file).

Evaluated and not used:

- `humantime` 2.4.0 (`parse_duration`): its unit list has hours and minutes, but also seconds, milliseconds, days, weeks, months, and years, and long unit names (read in `src/duration.rs`). The spec allows hours and minutes only, so every result would need a second check that costs as much as reading the two units directly.
- `time`'s `parsing` feature with `[hour]:[minute]`: works, but turns on a feature for what `Time::from_hms` already validates.

### Curve maths: one pure module

`src/extensions/display/curve.rs`, no clock, no I/O:

- `resolve(schedule, day, offset) -> Vec<(OffsetDateTime, u8)>`: the day's points as instants. Sun points of an event that does not happen are dropped.
- The working set is the points of five days, two each way from today, sorted by instant with a stable sort, so points on the same instant keep the order they were written in. Three days would do for clock points, but a sun point's offset can carry it into the next or previous day (`sunset+8h`), and then the instance that falls on yesterday belongs to the day before it. With one point or more per day, "now" always sits between two of them, so wrapping over midnight needs no special case, and a clock point and a sun point that swap places are just sorted.
- `level_at(points, now) -> Option<u8>`: the last point at or before `now` and the first point after it, straight line between them, rounded to a whole percent. Picking the last point at or before `now` makes same-instant points a step to the later-written one and keeps the span above zero. A day whose points all dropped out still gets a line from the last point before it to the first after it. `None` only when none of the five days has a point.
- `resume_after(points, since) -> Option<OffsetDateTime>`: the first point after `since` whose level differs from the next point's in the sorted set. `None` for a curve with one level: the pause then lasts until an edit or a restart, which costs nothing, since such a curve never writes after its first apply.

Local time: the offset for each day comes from `UtcOffset::local_offset_at` at that day's local noon, so a clock point stays on the wall clock across a daylight saving change. If the offset cannot be read, the service logs once and uses UTC, as the existing `now_local` callers do.

### The pause rule: "the next point from which the level changes"

The author chose: a manual change wins until the next ramp starts, also when the press lands in a ramp (then the rest of that ramp is skipped). With free points, "a ramp starts" is a point whose level differs from the next point's. This one rule gives both chosen cases, and works for a curve without any flat stretch, such as the example above, where it means "until the next point".

The step command only stores when it ran: after a successful `step_all`, still holding the bus lock, it writes `now` into a shared `Mutex<Option<OffsetDateTime>>`. The service works out the end of the pause from the curve on each tick with `resume_after`. So the step needs no curve, and an edited curve is judged by the new points.

Rejected:

- **"Until the curve leaves a flat stretch"** (the wording from the exploration): never ends on a curve with no flat stretch, and needed a second rule for that.
- **Work out the resume time at the press**: the step would need the curve and the location, and an edit in between would leave a stale time.
- **Manual change as an offset on the curve**: no clear moment to drop the offset.
- **A fixed pause (30 minutes) during ramps**: a second rule and a timer. The author chose one rule.
- **Blend from the manual level back to the curve**: smoother, but the level then depends on history, not only on the time. A small jump at one point is accepted.

### Applying: a service thread that ticks on the wall clock

`DisplayExtension::services()` returns one `ScheduleService`; the manifest sets `services: true`. Like `games`, it runs a plain thread with a stop flag, because monitors are not `Send` and DDC/CI calls block. The host already stops it when `display` is disabled and starts it when enabled. Each `start` makes a fresh stop flag and state for its thread and `stop` sets the flag of the running one, so disabling and enabling within one tick cannot leave two loops alive on one shared flag (`games` reuses one flag, which is safe there only because its loop wakes every 200 ms).

Each tick (every 5 seconds; it does no DDC/CI work unless something is due) calls one function, `tick(state, schedule, now, monitors, log)`:

1. No schedule: forget the applied level, done.
2. Schedule differs from the one seen last tick: forget the applied level and end the pause, so an edit applies at once. What was logged (monitor names, standing failures) is kept, so an edit does not log it again.
3. Paused: if `now` has reached `resume_after`, clear the pause and the applied level; otherwise done.
4. Target = `level_at(now)`. Equal to the applied level: done. This is what leaves a flat stretch alone.
5. Take the bus lock, check the pause once more (a press may have landed), enumerate `external()`, and for each monitor read its range and write the level scaled for its name (see "A scale per monitor").
6. Every monitor took it: remember the target as applied, done until the level changes.
7. No monitor took it: leave the applied level unset and run steps 5 and 6 again one minute later, without end.
8. Some took it and some did not: run steps 5 and 6 again one minute later, at most 5 times for this target, then remember it as applied. A new target starts the count again.

Step 8 is for waking from sleep: the first tick comes within seconds, and one monitor may answer DDC/CI before another. A retry writes to every monitor, since monitors cannot be told apart (see rejected below); writing the level a monitor already has changes nothing on screen. The limit keeps a monitor that never answers (DDC/CI off, or a Windows laptop panel beside an external monitor) from being asked for good.

"Now" is read from the wall clock on every tick, so waking from sleep needs no OS event: the next tick sees a target that differs from the applied level. The first tick runs when the service starts, on its thread, off the startup path.

Failures are logged when the failure state changes, not on every write or retry: one line per monitor when it first fails for a target, one line when no monitor answers, one when they answer again. A monitor that never answers gives one line per start of the service, not one per level change: the set of failing monitor names is remembered and a line is written only when it changes.

Rejected:

- **A tokio task**: the `Monitor` values cannot cross an await, and the calls block; it would be `spawn_blocking` around the same loop.
- **OS sleep and wake notifications** (`WM_POWERBROADCAST`, `NSWorkspaceDidWakeNotification`): platform code on both sides for what the wall-clock tick already gives.
- **Sleeping until the next change is due**: fewer wakeups, but then config edits and wake from sleep each need their own signal.
- **Tracking each monitor's applied level**: would let one late monitor catch up alone, but monitors have no stable id across enumerations (two of one model share a name).
- **Retry without end while any monitor is missing**: with DDC/CI off on one monitor it would rewrite the working one every minute for good and undo changes made with its buttons on a flat stretch. Five tries bound that to five minutes after a level change.
- **No retry after a partial success** (the first version of this design): a monitor that answers a little later than the other after wake would stay at the old level until the next level change, hours on a flat stretch. Found in review.
- **Applying to `under_pointer()` when `display.monitors = "pointer"`**: that setting says which monitor a press means. The schedule has no pointer to follow.

### Contracts and surfaces

- Manifest: `services: true` on a built-in. The field exists; no contract change. No view protocol change.
- No UI and no design-system part. The schedule shows nothing (`notice` spec: the notice reports outcomes of what the user did).

### Copy

Written with the ux-writing skill and checked against `interface-copy`. Setting descriptions (schema and `docs/config.md`):

- `schedule`: "Sets monitor brightness through the day along a curve. Absent means off. A brightness command holds its level until the next point where the curve changes."
- `latitude`: "Where you are, in degrees north of the equator. South is negative."
- `longitude`: "Where you are, in degrees east of Greenwich. West is negative."
- `curve`: "The points of the curve, in any order. Brightness moves in a straight line from each point to the next, also over midnight."
- `at`: "When the point falls: a time like "23:00", or sunrise, noon, or sunset with an optional offset like "sunset-30m" or "sunrise+1h"."
- `percent`: "Brightness at this point, from 0 to 100."
- `scale-percent`: "How much of the curve's level each monitor gets, from 1 to 100, keyed by the monitor's name as your display settings show it. A monitor not named gets 100."

Config problems (log; the tray shows the existing config problem line):

- "at must be a time like "23:00", or sunrise, noon, or sunset with an offset like "sunset-30m""
- "percent must be from 0 to 100"
- "latitude must be from -90 to 90"
- "longitude must be from -180 to 180"
- "curve needs at least one point"
- "at is the same for two points: sunrise+1h"
- "scale-percent must be from 1 to 100"

Log only: "brightness schedule: monitors: <names>", "brightness schedule: no monitor answers", "brightness schedule: monitors answer again", and per monitor the existing "brightness: <name> did not answer: <error>" form.

### Hand checks

Windows gets platform code (monitor names), so its hand check covers that. The schedule itself is platform-neutral, for which `openspec/config.yaml` gives no manual tasks, but three of its behaviours exist only on real hardware and no fake can show them: whether monitors answer DDC/CI at different times after wake (the reason for step 8), whether a read wakes a monitor in standby, and whether the service thread survives the machine sleeping. So each platform keeps one hand check for exactly those, plus the monitor's name, and everything else is a unit test.

## Risks / Trade-offs

- [`display-info` builds on the `windows` crate] → It asks for 0.62, the version the project already uses, so `cargo tree -d` shows no new copy (checked in task 3.1).
- [`DisplayInfo::all()` reads more than the name (size, scale, a device context per display), on every brightness step] → A few system calls per display, small beside one 60 ms DDC/CI message.
- [A monitor's name on macOS (`ddc-macos` product name) may differ from what System Settings shows] → Not checked on the author's Mac yet; hand check 5.2 compares them. The logged name is what `scale-percent` matches either way.
- [A scale makes the low end darker too: 80 on a curve at 10% gives 8%] → That is what a ratio does. A floor per monitor is the later answer if it is too dark.
- [The level jumps when a pause ends, by as much as the manual change was] → Accepted by the author. It happens once, at a point of the curve.
- [A monitor plugged in on a flat stretch, or one that starts to answer more than five minutes after the others, gets the level only at the next change] → On a ramp that is within minutes; on a flat stretch it can be hours. A brightness command fixes it at once. Revisit with per-monitor tracking only if it annoys.
- [For up to five minutes after a level change with one monitor failing, retries write the level again and undo a change made with the working monitor's buttons] → Bounded, and only while a monitor fails.
- [On the day daylight saving time changes, the day's offset is the one at local noon, so clock points before the switch are one hour off that day] → Two days a year, in the small hours. Accepted.
- [Monitors in standby are asked once a minute through the night] → Reads only, on the service thread. Whether a DDC/CI read wakes any monitor is not known; hand check 5.1 looks for it.
- [A long ramp makes many small writes: 50 points of level are 50 writes per monitor] → Whether frequent DDC/CI brightness writes wear a monitor's memory is claimed in places and not verified here. A ramp writes far less often than holding the brightness hotkey does.
- [`display-info` skips a display it cannot read and says so only through the `log` crate, which Dango has no backend for] → Such a display ignores brightness with nothing in `dango.log`. Not seen; noted in AGENTS.md.
- [Editing the curve takes up to one tick to show] → 5 seconds, fine for tuning a curve.
- [`sun` returns 0 for a missing event rather than an error] → Guarded by the "more than a day away" check and a test at a polar location.
- [The local offset cannot be read] → Logged once, UTC used; clock points are then off by the offset. Not seen on either platform with `time` 0.3.55.
