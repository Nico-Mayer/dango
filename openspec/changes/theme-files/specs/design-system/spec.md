# Spec Delta

## MODIFIED Requirements

### Requirement: Dango's own colours come from the active theme

Every colour Dango draws itself, its surfaces, text, lines, and marks, SHALL
come from the active theme, which `themes` selects. Content brings its own
colours and keeps them: application icons, favicons, image previews, and
colour tiles a command declares. Themes SHALL differ only in colour, never in
the size or position of any part.

#### Scenario: Switching theme changes Dango's colours

- **WHEN** the operating system's appearance changes from dark to light and the
  launcher is shown
- **THEN** the launcher's surfaces, text, and selection use the light theme

#### Scenario: Content keeps its colours

- **WHEN** a grid shows a colour tile declared as `#ff0000` in either theme
- **THEN** the tile is drawn in `#ff0000`

#### Scenario: Switching theme keeps the layout

- **WHEN** the same results are shown once in the dark theme and once in the
  light theme
- **THEN** every part has the same size and position in both

#### Scenario: A theme from a file keeps the layout

- **WHEN** the same results are shown once in a built-in theme and once in a
  theme from a file
- **THEN** every part has the same size and position in both

## REMOVED Requirements

### Requirement: The theme follows the operating system

**Reason**: Themes can now come from files and the user chooses them. Which
theme shows, including following the operating system, is specified in
`themes`. The ban on theme files no longer holds.

**Migration**: None needed. With no `theme` setting Dango behaves as before;
the built-in themes are now called `dark` and `light` instead of Graphite and
Paper.
