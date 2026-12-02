# Spec Delta

## MODIFIED Requirements

### Requirement: Every user file is TOML in the config directory

Every file the user reads or edits SHALL be a TOML file in the config
directory described in `configuration`, honouring `$DANGO_CONFIG_DIR`. The
files SHALL be `config.toml`, `snippets.toml`, `quicklinks.toml`, `auth.toml`,
and the theme files, `themes/<id>.toml`, which `themes` describes. Dango SHALL
NOT read any other file there as user data. The `extensions` folder holds
extension code, which `js-extensions` describes, and is not user data: the
rules of this specification SHALL NOT apply to it.

#### Scenario: The four files

- **WHEN** Dango starts with all four files in the config directory
- **THEN** it reads settings from `config.toml`, snippets from
  `snippets.toml`, quicklinks from `quicklinks.toml`, and keys from
  `auth.toml`

#### Scenario: The override relocates every file

- **WHEN** `$DANGO_CONFIG_DIR` is set
- **THEN** all four files and the `themes` folder are read from that directory

#### Scenario: Extension files are not user files

- **WHEN** the `extensions` folder holds `manifest.json` and `main.js` files
- **THEN** Dango neither requires a schema for them nor writes a `#:schema`
  header into them

#### Scenario: Theme files are user files

- **WHEN** the config directory holds `themes/nord.toml` and the config names
  the theme `nord`
- **THEN** Dango reads that file as a theme

#### Scenario: Other files in the themes folder are not read

- **WHEN** the `themes` folder holds `notes.txt` or `nord.json`
- **THEN** Dango does not read them

### Requirement: Each file has a schema an editor can find

Every user file SHALL have a JSON Schema in `.schemas` in the config
directory. For a file in the config directory itself it SHALL be
`.schemas/<name>.schema.json`, where `<name>` is the file's name without
`.toml`. All theme files SHALL share `.schemas/theme.schema.json`. A file
Dango creates SHALL begin with `#:schema ./.schemas/<name>.schema.json`,
the comment TOML language servers read to find a schema, and SHALL NOT need a
key to point at it. A theme file, which the user creates, points at its schema
with `#:schema ../.schemas/theme.schema.json`.

#### Scenario: A created file points at its schema

- **WHEN** Dango creates `snippets.toml`
- **THEN** its first line is `#:schema ./.schemas/snippets.schema.json`

#### Scenario: The schemas do not mix with the user's files

- **WHEN** Dango has started
- **THEN** no schema file is in the config directory itself
- **AND** each user file's schema is in `.schemas`

#### Scenario: The editor completes and checks the file

- **WHEN** a user file with its `#:schema` line is opened in an editor whose TOML language server honours `#:schema`
- **THEN** the editor offers the known keys and flags a key the schema rejects

#### Scenario: Every theme file uses one schema

- **WHEN** `themes/nord.toml` and `themes/latte.toml` each begin with
  `#:schema ../.schemas/theme.schema.json`
- **THEN** an editor checks both against the same schema

### Requirement: Each file has one owner

Each user file SHALL be either user-owned or shared. Dango SHALL NOT change an
existing user-owned file: `config.toml`, `auth.toml`, and every theme file.
Its only write to one SHALL be creating a missing `config.toml` when the user
opens it (see `system-commands`, "Open config file"). Dango SHALL NOT create a
theme file. Dango MAY write a shared file, `snippets.toml` and
`quicklinks.toml`, and its write SHALL keep the user's comments, the order of
entries, unknown keys, and every entry it did not change.

#### Scenario: Settings are never written back

- **WHEN** Dango runs with an existing `config.toml` or `auth.toml`, including
  one that does not parse
- **THEN** the file's content is the same as the user last saved it

#### Scenario: A comment survives a write

- **WHEN** `snippets.toml` has a comment above an entry and the user creates
  another snippet from the launcher
- **THEN** the comment is still in the file, above the same entry

#### Scenario: Order survives a write

- **WHEN** the user edits the second of three quicklinks from the launcher
- **THEN** the three entries keep their order in the file

#### Scenario: A theme file is never written

- **WHEN** Dango runs with a theme file in use, valid or not
- **THEN** the file's content is the same as the user last saved it
