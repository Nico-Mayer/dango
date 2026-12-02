# Spec Delta

## Purpose

Which colours the launcher and the notice use: the two built-in themes, the
`theme` setting that picks one theme or one per appearance, theme files the
user writes, and what happens when a theme cannot be used.

## ADDED Requirements

### Requirement: Two themes are built in

Dango SHALL ship two themes, `dark` and `light`, that need no file. With no
`theme` setting, Dango SHALL show `dark` when the operating system's
appearance is dark and `light` when it is light, and SHALL follow a change of
that appearance the next time the launcher is painted, without a restart.

#### Scenario: Dark appearance on Windows

- **WHEN** the config has no `theme` setting, Windows is set to the dark app
  mode, and the launcher is shown
- **THEN** the launcher uses the `dark` theme

#### Scenario: Light appearance on Windows

- **WHEN** the config has no `theme` setting, Windows is set to the light app
  mode, and the launcher is shown
- **THEN** the launcher uses the `light` theme

#### Scenario: Dark appearance on macOS

- **WHEN** the config has no `theme` setting, macOS is set to the dark
  appearance, and the launcher is shown
- **THEN** the launcher uses the `dark` theme

#### Scenario: Light appearance on macOS

- **WHEN** the config has no `theme` setting, macOS is set to the light
  appearance, and the launcher is shown
- **THEN** the launcher uses the `light` theme

#### Scenario: The appearance changes while Dango runs

- **WHEN** the operating system's appearance changes while Dango is running
  and the user then shows the launcher
- **THEN** the launcher uses the matching theme without Dango being restarted

### Requirement: A theme name alone always shows that theme

When the top-level `theme` setting is a string, Dango SHALL show the theme
with that name whatever the operating system's appearance is. The name SHALL
be `dark`, `light`, or the id of a theme file.

#### Scenario: One theme in both appearances

- **WHEN** the config sets `theme = "nord"` and `themes/nord.toml` is a valid
  theme
- **THEN** the launcher uses the colours of `nord` when the operating system
  is dark and when it is light

#### Scenario: A built-in theme by name

- **WHEN** the config sets `theme = "light"` and the operating system is dark
- **THEN** the launcher uses the `light` theme

### Requirement: The theme table picks a theme per appearance

When `theme` is a table, it SHALL take `mode`, `light`, and `dark`. `light`
and `dark` SHALL each name a theme, and default to `light` and `dark`. `mode`
SHALL be `system`, `light`, or `dark`, and default to `system`. With `system`,
Dango SHALL show the theme named by `light` or by `dark` to match the
operating system's appearance. With `light` or `dark`, it SHALL always show
the theme named by that key. Dango SHALL NOT check whether a theme's colours
are light or dark.

#### Scenario: Following the system with two file themes

- **WHEN** the config sets `mode = "system"`, `light = "latte"`, and
  `dark = "nord"` in `[theme]`, and both files are valid
- **THEN** the launcher uses `latte` while the operating system is light and
  `nord` while it is dark

#### Scenario: A forced side

- **WHEN** the config sets `mode = "dark"` and `dark = "nord"` in `[theme]`
  and the operating system is light
- **THEN** the launcher uses `nord`

#### Scenario: Keys left out

- **WHEN** the config sets only `dark = "nord"` in `[theme]`
- **THEN** the launcher follows the operating system, using `nord` when it is
  dark and the built-in `light` when it is light

#### Scenario: A light theme in the dark slot

- **WHEN** the config sets `dark = "latte"` in `[theme]` and the operating
  system is dark
- **THEN** the launcher uses `latte`, without a problem being reported

### Requirement: A theme is one file in the themes folder

A theme the user writes SHALL be a TOML file named `<id>.toml` in the `themes`
folder of the config directory. The id, the file name without `.toml`, SHALL
be the name the `theme` setting uses. Dango SHALL NOT create the `themes`
folder and SHALL NOT create or change a file in it. A file the `theme` setting
does not name SHALL have no effect, valid or not.

#### Scenario: The file name is the theme's name

- **WHEN** the config directory holds `themes/nord.toml` and the config sets
  `theme = "nord"`
- **THEN** the launcher uses the colours in that file

#### Scenario: No themes folder

- **WHEN** Dango starts and the config directory has no `themes` folder
- **THEN** Dango runs on the built-in themes and does not create the folder

#### Scenario: An unused broken file

- **WHEN** `themes/draft.toml` does not parse and the `theme` setting does not
  name `draft`
- **THEN** no problem is reported and the theme in use is unchanged

### Requirement: A theme file gives every colour role

A theme file SHALL give a colour for each of the 19 roles: `chrome`,
`surface`, `popover`, `raised`, `hover`, `selected`, `selection`, `border`,
`input`, `foreground`, `muted`, `dim`, `accent`, `working`, `blocked`, `done`,
`idle`, `danger`, and `shadow`. A colour SHALL be a string `#rrggbb` or
`#rrggbbaa`. A file that leaves a role out, or gives one another value, SHALL
be invalid as a whole.

#### Scenario: A complete theme

- **WHEN** a theme file gives all 19 roles as `#rrggbb` or `#rrggbbaa`
- **THEN** the theme is valid and every role the launcher draws uses the
  file's colour

#### Scenario: A translucent role

- **WHEN** a theme file sets `hover = "#ffffff0d"`
- **THEN** a hovered row is filled with white at that opacity

#### Scenario: A role is missing

- **WHEN** a theme file gives 18 roles and leaves out `shadow`
- **THEN** the theme is invalid and none of its colours are used

#### Scenario: A value that is not a colour

- **WHEN** a theme file sets `accent = "blue"` or `accent = "#12345"`
- **THEN** the theme is invalid

### Requirement: The built-in names are reserved

The names `dark` and `light` SHALL always mean the built-in themes. A file
`themes/dark.toml` or `themes/light.toml` SHALL NOT be loaded, and Dango SHALL
report it: `dango.log` says the name is built in and the file must be renamed,
and the tray shows `Theme file "dark.toml" is not used, see dango.log` with
the file's name.

#### Scenario: A file with a built-in name

- **WHEN** the config directory holds a valid `themes/dark.toml` and the
  launcher shows the `dark` theme
- **THEN** the launcher uses the built-in colours, not the file's
- **AND** the tray shows `Theme file "dark.toml" is not used, see dango.log`

#### Scenario: The file is renamed

- **WHEN** the user renames `themes/dark.toml` to `themes/night.toml`
- **THEN** the tray line is gone without a restart

### Requirement: Theme edits apply live

A change to the `theme` setting, and a change to a theme file the setting
names, SHALL take effect without a restart, on the launcher's next paint.

#### Scenario: Editing the theme in use

- **WHEN** the launcher uses `nord` and the user saves `themes/nord.toml` with
  a new `accent`
- **THEN** the launcher shows the new accent without Dango being restarted

#### Scenario: Naming another theme

- **WHEN** the user changes `theme = "nord"` to `theme = "latte"` in
  `config.toml` and saves
- **THEN** the launcher uses `latte` without Dango being restarted

#### Scenario: A theme file added while Dango runs

- **WHEN** Dango runs without a `themes` folder, the user creates
  `themes/nord.toml`, and then saves `config.toml` with `theme = "nord"`
- **THEN** the launcher uses `nord` without Dango being restarted

### Requirement: A theme that cannot be used falls back and is reported

When the `theme` setting names a theme whose file is missing or invalid, Dango
SHALL keep running. For that appearance it SHALL keep the colours last loaded
cleanly for it, or the built-in theme of that appearance if none were.
`dango.log` SHALL name the file, the line when there is one, and what is
wrong, naming every missing role. The tray SHALL show
`Theme "<name>" could not be loaded, see dango.log` until the theme loads.

#### Scenario: The named theme has no file

- **WHEN** Dango starts with `theme = "nord"` and there is no
  `themes/nord.toml`
- **THEN** the launcher follows the operating system with the built-in themes
- **AND** the tray shows `Theme "nord" could not be loaded, see dango.log`

#### Scenario: A saved mistake keeps the last good colours

- **WHEN** the launcher uses `nord` and the user saves `themes/nord.toml` with
  a role removed
- **THEN** the launcher keeps the colours `nord` had before the save
- **AND** `dango.log` names `themes/nord.toml` and the missing role

#### Scenario: Only one side is broken

- **WHEN** `[theme]` sets `light = "latte"` and `dark = "nord"`, `latte` is
  valid, and `nord` does not parse
- **THEN** the launcher uses `latte` when the operating system is light and
  the built-in `dark` when it is dark

#### Scenario: The problem is fixed

- **WHEN** the tray shows that `nord` could not be loaded and the user saves a
  valid `themes/nord.toml`
- **THEN** the launcher uses `nord` and the tray line is gone

### Requirement: The notice uses the same theme

The notice SHALL use the theme the launcher would use at that moment: the same
setting, the same theme files, the same fallback.

#### Scenario: A file theme on the notice

- **WHEN** the config sets `theme = "nord"` and a notice shows
- **THEN** the notice's fill, text, and dot use the colours of `nord`

#### Scenario: The theme changes between two notices

- **WHEN** a notice has shown in `nord`, the user changes the setting to
  `latte`, and another notice shows
- **THEN** the second notice uses `latte`
