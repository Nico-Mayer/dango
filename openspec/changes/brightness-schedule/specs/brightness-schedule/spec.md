# Spec Delta

## Purpose

The `display` extension can keep external monitors at a brightness that follows a curve through the day, which the user draws in the config file with points tied to clock times and to sunrise, noon, and sunset. A manual brightness change takes over until the curve next moves on.

## ADDED Requirements

### Requirement: The schedule is a table in the config file

The `display.schedule` table SHALL turn the schedule on. It SHALL hold `latitude` and `longitude` in degrees and `curve`, a list of one or more points. When the table is absent, or the `display` extension is disabled, Dango SHALL NOT change monitor brightness by itself.

#### Scenario: No schedule table

- **GIVEN** a config file without `display.schedule`
- **WHEN** Dango runs through a whole day
- **THEN** monitor brightness changes only when the user runs a brightness command

#### Scenario: The extension is disabled

- **GIVEN** a config file with `display.schedule` and `display.enabled = false`
- **WHEN** a point of the curve passes
- **THEN** no monitor changes

### Requirement: A point is a time and a level

Each point SHALL have `at` and `percent`. `at` SHALL be a clock time in local time, written `"HH:MM"`, or one of `sunrise`, `noon`, `sunset` at the configured location, with an optional offset of hours and minutes before or after it, as in `"sunset-30m"`, `"sunrise+1h"`, or `"noon+1h30m"`. `percent` SHALL be a whole number from 0 to 100. Clock points and sun points SHALL be allowed in the same curve, in any order.

#### Scenario: A clock point

- **GIVEN** a point `{ at = "23:00", percent = 20 }`
- **WHEN** the local time is 23:00
- **THEN** the curve is at 20%

#### Scenario: A sun point with an offset

- **GIVEN** a point `{ at = "sunset-30m", percent = 55 }` and a day when the sun sets at 16:30 at the configured location
- **WHEN** the local time is 16:00
- **THEN** the curve is at 55%

#### Scenario: A sun point moves with the season

- **GIVEN** a point `{ at = "sunset", percent = 40 }` and a location in Germany
- **WHEN** the curve is read on a day in June and on a day in December
- **THEN** the point falls hours later in June than in December

#### Scenario: Points written out of order

- **GIVEN** a curve that lists its `"23:00"` point before its `"sunrise"` point
- **WHEN** the curve is read
- **THEN** it is the same curve as with the points written in time order

### Requirement: The level moves in a straight line between points

Between two points next to each other in time, the curve SHALL move evenly from the first point's level to the second's. The curve SHALL wrap over midnight: after the day's last point it moves toward the next day's first point. A curve with one point SHALL stay at that point's level. Points SHALL be ordered by the time they fall on each day, so a clock point and a sun point MAY swap places as the seasons change.

#### Scenario: Halfway between two points

- **GIVEN** points at 08:00 with 40% and at 10:00 with 80%
- **WHEN** the local time is 09:00
- **THEN** the curve is at 60%

#### Scenario: Two points with the same level

- **GIVEN** points at 10:00 and at 16:00, both with 80%
- **WHEN** the local time is anywhere from 10:00 to 16:00
- **THEN** the curve is at 80%

#### Scenario: Over midnight

- **GIVEN** the day's last point at 22:00 with 20% and its first at 06:00 with 60%
- **WHEN** the local time is 02:00
- **THEN** the curve is at 40%

#### Scenario: One point

- **GIVEN** a curve with the single point `{ at = "noon", percent = 70 }`
- **WHEN** the curve is read at any time
- **THEN** it is at 70%

#### Scenario: A clock point and a sun point swap places

- **GIVEN** points at `"17:00"` and at `"sunset"`
- **WHEN** the curve is read on a day the sun sets at 16:30 and on a day it sets at 21:30
- **THEN** each day's curve runs through both points in the order they fall on that day

### Requirement: Points on the same instant make a step

When a clock point and a sun point fall on the same instant on some day, the curve SHALL step at that instant to the level of the point written later in the file. Two points with the same `at` are not allowed (see "A schedule that cannot be read makes the file invalid").

#### Scenario: A clock point meets a sun point

- **GIVEN** a curve that lists `{ at = "17:00", percent = 40 }` before `{ at = "sunset", percent = 60 }`, and a day when the sun sets at 17:00
- **WHEN** the local time reaches 17:00
- **THEN** the curve, which moved toward 40% until then, is at 60%

### Requirement: A sun event that does not happen is left out

On a day when the sun does not rise or does not set at the configured location, the points tied to `sunrise`, `noon`, and `sunset` SHALL be left out of that day's curve. The curve SHALL then run through the points that remain, on that day and on the days around it. While neither that day nor the day before or after it has a point, Dango SHALL NOT change brightness.

#### Scenario: Polar night

- **GIVEN** a location north of the polar circle, a day when the sun does not rise, and a curve with `"sunrise"`, `"sunset"`, and `"23:00"` points
- **WHEN** the curve is read that day
- **THEN** it is made of the `"23:00"` point alone

#### Scenario: A sun point carried past midnight

- **GIVEN** points `{ at = "sunset+8h", percent = 20 }` and `{ at = "05:00", percent = 60 }`, and a summer day when that sun point falls after 05:00
- **WHEN** the local time passes midnight
- **THEN** the curve keeps rising toward 60% without a jump

#### Scenario: Only sun points in the polar night

- **GIVEN** the same location, a week without sunrise, and a curve with only `"sunrise"` and `"sunset"` points
- **WHEN** the middle day of that week passes
- **THEN** no monitor changes

### Requirement: Monitors follow the curve while Dango runs

While the schedule is on, Dango SHALL set every external monitor that answers DDC/CI to the curve's level, as that share of the monitor's own brightness range, when Dango starts and soon after each change of the curve's level. While the level does not change, Dango SHALL leave the monitors alone. The schedule SHALL change every external monitor whatever `display.monitors` says, and SHALL NOT change built-in laptop panels.

#### Scenario: Dango starts

- **GIVEN** a curve at 60% now and a monitor at 100%
- **WHEN** Dango starts
- **THEN** the monitor is at 60% soon after

#### Scenario: A ramp is followed as it goes

- **GIVEN** points at 08:00 with 40% and at 10:00 with 80%
- **WHEN** the time moves from 08:00 to 10:00
- **THEN** the monitor's level rises in small steps through the two hours, never in one jump

#### Scenario: A flat stretch is left alone

- **GIVEN** points at 10:00 and 16:00, both with 80%, and a monitor the schedule set to 80%
- **WHEN** the user lowers the monitor to 50% with the monitor's own buttons at 11:00
- **THEN** the monitor is still at 50% at 15:00

#### Scenario: Two monitors with different ranges

- **GIVEN** a curve at 50%, one monitor with a range of 0 to 100 and one with a range of 0 to 50
- **WHEN** the schedule sets the level
- **THEN** the first monitor's value is 50 and the second's is 25

#### Scenario: The schedule ignores the pointer setting

- **GIVEN** `display.monitors = "pointer"` and two external monitors
- **WHEN** the curve's level changes
- **THEN** both monitors change

#### Scenario: The machine wakes from sleep

- **GIVEN** a curve at 80% when the machine went to sleep and at 30% when it wakes
- **WHEN** the machine wakes
- **THEN** the monitors are at 30% soon after

### Requirement: A monitor can have its own scale

The optional `display.schedule.scale-percent` table SHALL map a monitor's name to a whole number from 1 to 100. The schedule SHALL set that monitor to the curve's level times its scale, so a brighter monitor can run lower than the others on the same curve. A monitor not named SHALL have a scale of 100. Names SHALL match ignoring case. A name no connected monitor has SHALL be ignored, not treated as an error. The scale SHALL NOT change what a brightness command does.

#### Scenario: Two monitors, one scaled

- **GIVEN** `scale-percent = { "DELL U2717D" = 80 }`, monitors named `DELL U2717D` and `DELL U4025QW`, and a curve at 50%
- **WHEN** the schedule sets the level
- **THEN** `DELL U2717D` is at 40% and `DELL U4025QW` is at 50%

#### Scenario: No scale table

- **GIVEN** a schedule without `scale-percent`
- **WHEN** the schedule sets the level
- **THEN** every monitor is at the curve's level

#### Scenario: A name in other casing

- **GIVEN** `scale-percent = { "dell u2717d" = 80 }` and a monitor named `DELL U2717D`
- **WHEN** the schedule sets the level
- **THEN** that monitor is scaled by 80

#### Scenario: A monitor that is not connected

- **GIVEN** `scale-percent` names a monitor that is unplugged
- **WHEN** the config file is read
- **THEN** the file is valid and the other monitors follow the curve

#### Scenario: Two monitors of one model

- **GIVEN** two monitors with the same name and a scale for that name
- **WHEN** the schedule sets the level
- **THEN** both are scaled

#### Scenario: A scale out of range

- **WHEN** the config file has `scale-percent = { "DELL U2717D" = 120 }`
- **THEN** the file is invalid and the problem names `scale-percent`

#### Scenario: A brightness command ignores the scale

- **GIVEN** a monitor with a scale of 80 at 40%
- **WHEN** the user runs `Increase Brightness`
- **THEN** the monitor is at 50%

### Requirement: A monitor is known by the name the system shows

A monitor's name SHALL be the name the operating system shows for it in its display settings. Dango SHALL write the names of the external monitors it finds to the log when the schedule starts and when the set of monitors changes, so the user can copy a name into `scale-percent`.

#### Scenario: A Windows monitor without its own driver

- **GIVEN** a Windows PC whose monitor shows as `DELL U2717D` in display settings and as "Generic PnP Monitor" to DDC/CI
- **WHEN** the schedule starts
- **THEN** the log names the monitor `DELL U2717D`
- **AND** a scale written for `DELL U2717D` applies to it

#### Scenario: A monitor on macOS

- **GIVEN** a Mac with an external monitor that shows as `DELL U2717D` in display settings
- **WHEN** the schedule starts
- **THEN** the log names the monitor `DELL U2717D`

### Requirement: A manual change holds until the curve next moves on

When a brightness command succeeds, the schedule SHALL pause for every monitor: Dango SHALL NOT set brightness by itself until the next curve point whose level differs from the level of the point after it. At that point the schedule SHALL take over again and set the monitors to the curve's level. "Follow schedule now" in `Display Status` SHALL also end a pause (see `display-status`). A pause SHALL NOT outlive a restart of Dango.

#### Scenario: A press on a flat stretch

- **GIVEN** points at 10:00 with 80%, 16:00 with 80%, and 18:00 with 30%
- **WHEN** the user runs `Decrease Brightness` at 12:00, leaving the monitor at 70%
- **THEN** the monitor stays at 70% until 16:00
- **AND** from 16:00 it is at 80% and follows the curve down

#### Scenario: A press during a ramp

- **GIVEN** points at 16:00 with 80%, 18:00 with 30%, 06:00 with 30%, and 08:00 with 80%
- **WHEN** the user runs `Increase Brightness` at 17:00, leaving the monitor at 65%
- **THEN** the monitor stays at 65% through the rest of the ramp and the night
- **AND** from 06:00 it is at 30% and follows the curve up

#### Scenario: A curve where every point changes the level

- **GIVEN** points at 12:00 with 70%, 15:00 with 55%, and 18:00 with 30%
- **WHEN** the user runs `Increase Brightness` at 13:00
- **THEN** the manual level holds until 15:00
- **AND** from 15:00 the monitor is at 55% and follows the curve

#### Scenario: A curve with one level

- **GIVEN** a curve whose points all have 70%
- **WHEN** the user runs `Decrease Brightness`
- **THEN** the manual level holds until the curve is edited or Dango restarts

#### Scenario: A press on one monitor pauses all

- **GIVEN** `display.monitors = "pointer"`, two external monitors, and a ramp in progress
- **WHEN** the user runs `Increase Brightness` with the pointer on the first monitor
- **THEN** the second monitor also stops following the ramp until the schedule takes over again

#### Scenario: A failed command does not pause

- **GIVEN** a ramp in progress
- **WHEN** a brightness command fails because no monitor answers DDC/CI
- **THEN** the schedule is not paused

#### Scenario: Restarting Dango ends the pause

- **GIVEN** a schedule paused by a brightness command, with the curve at 60%
- **WHEN** the user quits and starts Dango
- **THEN** the monitors are at 60% soon after

### Requirement: The schedule works silently

A change the schedule makes SHALL NOT show the notice, a ticker, or the launcher, and SHALL NOT take focus. A monitor that does not answer or refuses a scheduled change SHALL be written to the log, never shown, and other monitors SHALL still be changed. Dango SHALL try the change again about once a minute: without end while no monitor takes it, and a few more times when some monitors took it and others did not.

#### Scenario: A scheduled change

- **WHEN** the schedule changes monitor brightness while the user types in another application
- **THEN** no notice appears and the application keeps focus

#### Scenario: Monitors in standby

- **GIVEN** monitors in standby that do not answer DDC/CI while the curve falls from 80% to 30%
- **WHEN** the monitors wake
- **THEN** they are at 30% soon after
- **AND** nothing was shown to the user meanwhile

#### Scenario: One of two monitors does not answer

- **GIVEN** two external monitors, one with DDC/CI turned off
- **WHEN** the curve's level changes
- **THEN** the other monitor changes
- **AND** the failure is written to the log once
- **AND** after a few more tries Dango does not try again until the level next changes

#### Scenario: One monitor answers late after wake

- **GIVEN** two external monitors and a curve at 30% on a flat stretch
- **WHEN** the machine wakes and the second monitor starts to answer DDC/CI two minutes after the first
- **THEN** both monitors are at 30% within a few minutes of the wake

### Requirement: Edits to the schedule apply without a restart

An edit to `display.schedule` SHALL apply soon after the config file is saved, without a restart: the monitors SHALL move to the new curve's level, and a pause SHALL end. Removing the table SHALL stop the schedule and leave the monitors as they are.

#### Scenario: A point is edited

- **GIVEN** a curve at 60% now
- **WHEN** the user edits the curve so it is at 40% now and saves
- **THEN** the monitors are at 40% soon after

#### Scenario: The table is removed

- **GIVEN** a schedule that set the monitors to 60%
- **WHEN** the user removes `display.schedule` and saves
- **THEN** the monitors stay at 60% and Dango no longer changes them by itself

#### Scenario: An edit ends a pause

- **GIVEN** a schedule paused by a brightness command
- **WHEN** the user edits the curve and saves
- **THEN** the monitors move to the new curve's level soon after

### Requirement: A schedule that cannot be read makes the file invalid

A `display.schedule` table with a missing `latitude`, `longitude`, or `curve`, an empty `curve`, a `latitude` outside -90 to 90, a `longitude` outside -180 to 180, a `percent` outside 0 to 100, an `at` that is neither a clock time nor a sun event, or two points with the same `at` SHALL make the config file invalid, as `config-files` describes. The problem SHALL name the setting.

#### Scenario: An unknown anchor

- **WHEN** the config file has a point `{ at = "dusk", percent = 30 }`
- **THEN** the file is invalid and the problem names `at`
- **AND** Dango keeps the schedule that last loaded cleanly

#### Scenario: A level out of range

- **WHEN** the config file has a point `{ at = "noon", percent = 150 }`
- **THEN** the file is invalid and the problem names `percent`

#### Scenario: No location

- **WHEN** the config file has `display.schedule` with a `curve` and no `latitude`
- **THEN** the file is invalid and the problem names `latitude`

#### Scenario: An offset in another unit

- **WHEN** the config file has a point `{ at = "sunset+90s", percent = 30 }`
- **THEN** the file is invalid and the problem names `at`

#### Scenario: An offset of a day or more

- **WHEN** the config file has a point `{ at = "sunset+24h", percent = 30 }`
- **THEN** the file is invalid and the problem names `at`

#### Scenario: Two points at the same time

- **WHEN** the config file has two points with `at = "sunrise+1h"`, or one with `"sunrise+1h"` and one with `"sunrise+60m"`
- **THEN** the file is invalid and the problem names `at`

#### Scenario: An empty curve

- **WHEN** the config file has `display.schedule` with `curve = []`
- **THEN** the file is invalid and the problem names `curve`
