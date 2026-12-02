# Spec Delta

## ADDED Requirements

### Requirement: The theme setting and theme files have schemas

The config schema SHALL accept the top-level `theme` setting as a string or as
a table closed to `mode`, `light`, and `dark`, with `mode` listing its values.
Dango SHALL generate one schema for theme files from its own definition of a
theme: closed to the colour roles, every role required, each a string matching
the colour forms the parser accepts. At startup it SHALL be written to
`.schemas/theme.schema.json` the same way as the other schemas.

#### Scenario: Both theme shapes are accepted

- **WHEN** a config sets `theme = "nord"`, or sets `mode = "system"`,
  `light = "latte"`, and `dark = "nord"` in `[theme]`
- **THEN** the config schema accepts it

#### Scenario: An unknown mode is rejected

- **WHEN** a config sets `mode = "auto"` in `[theme]`
- **THEN** the config schema rejects it and lists `system`, `light`, and `dark`

#### Scenario: A missing role is flagged

- **WHEN** a theme file leaves out `shadow`
- **THEN** the theme schema reports `shadow` as required

#### Scenario: A misspelt role is flagged

- **WHEN** a theme file sets `acent`
- **THEN** the theme schema reports the key as not allowed

#### Scenario: The schema and the parser agree on a colour

- **WHEN** a value is accepted by the theme colour parser
- **THEN** the theme schema's colour pattern accepts it
- **AND** `#12345`, `blue`, and `#gggggg` are refused by both

#### Scenario: First start writes the theme schema

- **WHEN** Dango starts and there is no `.schemas` folder in the config
  directory
- **THEN** `.schemas/theme.schema.json` exists afterwards, also when there is
  no `themes` folder

### Requirement: The settings reference covers themes

The settings reference SHALL have a section for theme files that lists every
colour role and shows the two built-in themes, `dark` and `light`, each as a
complete theme file the user can copy. The built-in themes shown SHALL be the
colours Dango draws, checked by the same test that keeps the reference
current.

#### Scenario: The roles are listed

- **WHEN** the reference is generated
- **THEN** its theme section lists all 19 roles with their type

#### Scenario: A built-in theme can be copied

- **WHEN** the user saves the reference's `dark` theme as `themes/mine.toml`
  and sets `theme = "mine"`
- **THEN** the theme loads without a problem and the launcher looks the same
  as with `theme = "dark"`

#### Scenario: A changed built-in colour makes the reference stale

- **WHEN** a built-in theme's colour is changed and the reference is not
  regenerated
- **THEN** the test suite fails naming `docs/config.md`
