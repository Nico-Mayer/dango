# Spec Delta

## Purpose

The `display` extension's `Display Status` command shows each external monitor's brightness next to the level the brightness schedule wants for it, and the schedule's state, so the user can see what the schedule does without reading the log.

## ADDED Requirements

### Requirement: Display Status is a root command

The `display` extension SHALL contribute a view command titled `Display Status`, searchable in root search like any other command. When the `display` extension is disabled, it SHALL NOT appear.

#### Scenario: Found by name

- **WHEN** the user types "display status"
- **THEN** `Display Status` appears in the results

#### Scenario: Found by keyword

- **WHEN** the user types "brightness", "monitor", or "schedule"
- **THEN** `Display Status` appears in the results

#### Scenario: Extension disabled

- **WHEN** the `display` extension is disabled
- **THEN** `Display Status` appears in no query

### Requirement: The view opens without waiting for monitors

`Display Status` SHALL show its list at once, with the schedule row and marked loading. The monitor rows SHALL appear when every external monitor has answered or failed to answer, and the list SHALL then stop loading. While a brightness change is in progress, the monitors SHALL be read after it ends. The view SHALL NOT update by itself after that.

#### Scenario: Opening the view

- **WHEN** the user opens `Display Status` with two external monitors
- **THEN** the schedule row and the loading marks are shown at once
- **AND** both monitor rows appear soon after and the loading marks go away

#### Scenario: Opening during a brightness change

- **GIVEN** the user holds the `Increase Brightness` hotkey
- **WHEN** the user opens `Display Status` and releases the hotkey
- **THEN** the monitor rows show the levels the hotkey left

### Requirement: Each external monitor has a row

The list SHALL have a section "Monitors" with one row per external monitor, titled with the monitor's name as `scale-percent` matches it (see `brightness-schedule`). A row SHALL show the monitor's current level as a share of its own range. A monitor that does not answer DDC/CI SHALL show the tag "Not answering" in the danger role and no level. With no external monitor found, the section SHALL hold one row titled "No external monitors found". Built-in laptop panels SHALL NOT be listed.

#### Scenario: Two monitors

- **GIVEN** monitors named `DELL U4025QW` at 62% and `DELL U2717D` at 70%
- **WHEN** the user opens `Display Status`
- **THEN** the "Monitors" section has a row `DELL U4025QW` showing "62%" and a row `DELL U2717D` showing "70%"

#### Scenario: A monitor with DDC/CI turned off

- **GIVEN** a monitor with DDC/CI turned off in its menu
- **WHEN** the user opens `Display Status`
- **THEN** its row shows the tag "Not answering" and no level

#### Scenario: No external monitor

- **GIVEN** a laptop with no external monitor
- **WHEN** the user opens `Display Status`
- **THEN** the "Monitors" section has one row "No external monitors found"
- **AND** the laptop's own screen is not listed

### Requirement: A monitor row says whether it matches the schedule

While the curve has a level now, a monitor row SHALL compare the monitor with what the schedule sets it to now (curve level times scale). At that level, the row SHALL show the tag "On schedule". Otherwise it SHALL show "Scheduled" followed by that level, in the danger role while the schedule follows the curve and the muted role while paused. With the schedule off or no level now, the row SHALL show no such tag.

#### Scenario: A monitor on the schedule

- **GIVEN** a curve at 62% now, no scale, and a monitor the schedule set to 62%
- **WHEN** the user opens `Display Status`
- **THEN** the monitor's row shows "62%" and the tag "On schedule"

#### Scenario: A scaled monitor on the schedule

- **GIVEN** a curve at 50% now, a scale of 80 for `DELL U2717D`, and that monitor at 40%
- **WHEN** the user opens `Display Status`
- **THEN** its row shows "40%" and the tag "On schedule"

#### Scenario: A monitor changed with its own buttons

- **GIVEN** the schedule follows the curve at 62% and the user set a monitor to 30% with its buttons
- **WHEN** the user opens `Display Status`
- **THEN** that row shows "30%" and the tag "Scheduled 62%" in the danger role

#### Scenario: A monitor off the curve during a pause

- **GIVEN** a schedule paused by `Increase Brightness`, the curve at 50%, and a monitor at 60%
- **WHEN** the user opens `Display Status`
- **THEN** that row shows "60%" and the tag "Scheduled 50%" in the muted role

#### Scenario: No schedule

- **GIVEN** a config file without `display.schedule`
- **WHEN** the user opens `Display Status`
- **THEN** each monitor row shows its level and no schedule tag

### Requirement: The schedule row shows the schedule's state

The list SHALL have a section "Schedule" with one row titled "Schedule". Its subtitle SHALL read "Off" without a schedule, "Following the curve" while it follows, "Paused until" followed by the time the pause ends, "Paused until you edit the curve" when the curve has one level, and "No points near today" when the curve has no level now. A time on another day than today SHALL be preceded by "tomorrow". While the curve has a level now, the row SHALL show it as that level followed by "now".

#### Scenario: Following the curve

- **GIVEN** a schedule that is not paused, with the curve at 62% now
- **WHEN** the user opens `Display Status`
- **THEN** the schedule row reads "Following the curve" and shows "62% now"

#### Scenario: Paused until later today

- **GIVEN** points at 10:00 with 80%, 16:00 with 80%, and 18:00 with 30%, and the user ran `Decrease Brightness` at 12:00
- **WHEN** the user opens `Display Status` at 12:05
- **THEN** the schedule row reads "Paused until 16:00" and shows "80% now"

#### Scenario: Paused until tomorrow

- **GIVEN** points at 16:00 with 80%, 18:00 with 30%, 06:00 with 30%, and 08:00 with 80%, and the user ran `Increase Brightness` at 17:00
- **WHEN** the user opens `Display Status` at 17:05
- **THEN** the schedule row reads "Paused until tomorrow 06:00"

#### Scenario: Paused on a curve with one level

- **GIVEN** a curve whose points all have 70%, and the user ran `Decrease Brightness`
- **WHEN** the user opens `Display Status`
- **THEN** the schedule row reads "Paused until you edit the curve"

#### Scenario: No schedule

- **GIVEN** a config file without `display.schedule`
- **WHEN** the user opens `Display Status`
- **THEN** the schedule row reads "Off" and shows no level

#### Scenario: Polar night with only sun points

- **GIVEN** a location where the sun does not rise all week, and a curve with only `"sunrise"` and `"sunset"` points
- **WHEN** the user opens `Display Status`
- **THEN** the schedule row reads "No points near today"

### Requirement: The detail pane explains the selected row

The list SHALL show the selected row's detail beside it. A monitor's detail SHALL list its level and, while the curve has a level now, its scheduled level and scale. The schedule row's detail SHALL list the level now, the location, today's sunrise and sunset, and today's points in time order, each with clock time, level, and, for a sun point, its `at` as written. Without a schedule, the detail SHALL say how to add one.

#### Scenario: A scaled monitor's detail

- **GIVEN** a curve at 50% now and a scale of 80 for `DELL U2717D`, which is at 40%
- **WHEN** the user selects the `DELL U2717D` row
- **THEN** the detail lists "Brightness" "40%", "Scheduled" "40%", and "Scale" "80%"

#### Scenario: Today's points

- **GIVEN** points `{ at = "sunset-30m", percent = 55 }` and `{ at = "23:00", percent = 20 }`, and a day the sun sets at 16:30
- **WHEN** the user selects the schedule row
- **THEN** the detail lists "16:00" with "55% (sunset-30m)" above "23:00" with "20%"
- **AND** it lists "Sunset" with "16:30"

#### Scenario: A day without sunrise

- **GIVEN** a location where the sun does not rise today, and a curve with `"sunrise"` and `"23:00"` points
- **WHEN** the user selects the schedule row
- **THEN** the detail lists "Sunrise" and "Sunset" as "None today"
- **AND** it lists only the "23:00" point

#### Scenario: No schedule

- **GIVEN** a config file without `display.schedule`
- **WHEN** the user selects the schedule row
- **THEN** the detail reads "Set brightness through the day with a schedule in the config file."

### Requirement: Follow schedule now ends a pause and applies the curve

While the schedule has a level now, every monitor row and the schedule row SHALL offer "Follow schedule now", the schedule row as its primary action. It SHALL end a pause, set every external monitor to the curve's level times its scale, and replace the view with a fresh status while the launcher stays open. It SHALL NOT show the notice. When no monitor takes the level, the failure ticker SHALL read "Turn on DDC/CI in your monitor's menu to change brightness", and the pause SHALL still end.

#### Scenario: Ending a pause early

- **GIVEN** a schedule paused until 16:00 by `Decrease Brightness`, the curve at 80%, and a monitor at 70%
- **WHEN** the user runs "Follow schedule now" at 12:05
- **THEN** the monitor is at 80%
- **AND** the view shows its row with "On schedule" and the schedule row reading "Following the curve"

#### Scenario: Fixing a monitor changed with its buttons

- **GIVEN** the schedule follows the curve at 62% and a monitor at 30%
- **WHEN** the user runs "Follow schedule now"
- **THEN** the monitor is at 62% and its row shows "On schedule"

#### Scenario: The curve moves on afterwards

- **GIVEN** the user ran "Follow schedule now" during a ramp
- **WHEN** the ramp goes on
- **THEN** the monitors follow it as `brightness-schedule` describes

#### Scenario: No monitor answers

- **GIVEN** a paused schedule and every monitor in standby
- **WHEN** the user runs "Follow schedule now"
- **THEN** the failure ticker reads "Turn on DDC/CI in your monitor's menu to change brightness"
- **AND** the schedule is no longer paused, so it sets the monitors when they answer

#### Scenario: Not offered without a level

- **GIVEN** a config file without `display.schedule`
- **WHEN** the user opens the action panel on any row
- **THEN** "Follow schedule now" is not offered

### Requirement: A monitor's name can be copied

A monitor row SHALL offer "Copy monitor name" as its primary action. It SHALL put the monitor's name on the clipboard exactly as the row shows it.

#### Scenario: Copying a name for the scale

- **WHEN** the user selects the `DELL U2717D` row and presses Enter
- **THEN** the clipboard holds `DELL U2717D`

#### Scenario: A monitor that does not answer

- **GIVEN** a monitor row with the tag "Not answering"
- **WHEN** the user presses Enter on it
- **THEN** the clipboard holds that monitor's name

### Requirement: The config file can be opened from the view

Every row SHALL offer "Open config file", the primary action of the schedule row while the schedule has no level now and of the "No external monitors found" row. It SHALL open the config file as the `Open Config File` command does, creating it first when it is missing.

#### Scenario: Opening the config file

- **GIVEN** a config file without `display.schedule`
- **WHEN** the user selects the schedule row and presses Enter
- **THEN** the config file opens
