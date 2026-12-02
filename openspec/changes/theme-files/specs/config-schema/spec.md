# Spec Delta

## ADDED Requirements

### Requirement: The theme setting and theme files have schemas

The config schema SHALL accept the top-level `theme` setting as a string or as
a table closed to `light` and `dark`. Dango SHALL generate one schema for
theme files from its own definition of a theme: closed to `version` and the
colour roles, every role required, each a string matching the colour forms the
parser accepts. At startup it SHALL be written to `.schemas/theme.schema.json`
the same way as the other schemas.

#### Scenario: Both theme shapes are accepted

- **WHEN** a config sets `theme = "nord"`, or sets `light = "latte"` and
  `dark = "nord"` in `[theme]`
- **THEN** the config schema accepts it

#### Scenario: An unknown key in the theme table is rejected

- **WHEN** a config sets `night = "nord"` in `[theme]`
- **THEN** the config schema reports the key as not allowed

#### Scenario: A missing role is flagged

- **WHEN** a theme file leaves out `shadow`
- **THEN** the theme schema reports `shadow` as required

#### Scenario: A misspelt role is flagged

- **WHEN** a theme file sets `acent`
- **THEN** the theme schema reports the key as not allowed

#### Scenario: The schema and the parser agree on a colour

- **WHEN** a value is accepted by the theme colour parser
- **THEN** the theme schema's colour pattern accepts it
- **AND** `#12345`, `#f00`, `blue`, and `#gggggg` are refused by both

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
- **THEN** its theme section lists all 19 roles with their type and
  description

#### Scenario: A built-in theme can be copied

- **WHEN** the user saves the reference's `dark` theme as `themes/mine.toml`
  and sets `theme = "mine"`
- **THEN** the theme loads without a problem and the launcher looks the same
  as with `theme = "dark"`

#### Scenario: A changed built-in colour makes the reference stale

- **WHEN** a built-in theme's colour is changed and the reference is not
  regenerated
- **THEN** the test suite fails naming `docs/config.md`

## MODIFIED Requirements

### Requirement: The schema is strict about known objects

Every table a schema describes SHALL reject keys it does not name, except
tables whose keys are the user's own names: applications bound to hotkeys, AI
providers, AI commands, the entries of the reserved `extensions` table, and
the top level of the snippet, quicklink, and key files. The config file's top
level SHALL be closed to `version`, the app tables, the `theme` setting, the
built-in extension tables, and `extensions`. Enumerated settings SHALL list
their values.

#### Scenario: A misspelt key is rejected

- **WHEN** a config contains `hotkeys` where `hotkey` is meant in `[launcher]`
- **THEN** the schema reports the key as not allowed

#### Scenario: An unknown top-level table is rejected

- **WHEN** a config contains a `[clipbaord]` table
- **THEN** the schema reports the table as not allowed

#### Scenario: A user-named entry is accepted

- **WHEN** a config binds an application, defines a provider, or defines an AI command under a name of the user's choosing
- **THEN** the schema accepts the entry and checks its contents

#### Scenario: A command setting that only one extension reads

- **WHEN** a config gives a `prompt` to a command in a table other than `[ai]`
- **THEN** the schema rejects the key for that table

#### Scenario: An enumerated value is checked

- **WHEN** a config sets a provider `kind`, a command's `thinking` or `output`, or the clipboard's `primary-action` to a value Dango does not have
- **THEN** the schema rejects it and lists the values it does have

#### Scenario: A misspelt record field is rejected

- **WHEN** a snippet entry sets `templte` instead of `template`
- **THEN** the schema reports the key as not allowed

#### Scenario: Any record id is accepted

- **WHEN** `quicklinks.toml` holds an entry under an id of the user's choosing
- **THEN** the schema accepts it and checks its fields

#### Scenario: A key must be text

- **WHEN** `auth.toml` sets a provider's key to a number
- **THEN** the schema reports the value as not a string

#### Scenario: The runtime stays lenient

- **WHEN** a user file contains a key the schema rejects as unknown
- **THEN** Dango still loads the file, exactly as before
