# Spec Delta

## MODIFIED Requirements

### Requirement: Configuration lives in one TOML file

Dango SHALL read its configuration from a single TOML file named `config.toml`
in a fixed directory, `~/.config/dango/` on both platforms, and SHALL honour a
`$DANGO_CONFIG_DIR` environment override for that directory. `$DANGO_SANDBOX`
SHALL take precedence over both (see `sandbox-instance`). The directory SHALL
be created if it does not exist. The file follows the contract in
`config-files`.

The file SHALL be optional: with no file present, Dango runs entirely on its
built-in defaults.

#### Scenario: No file means defaults

- **WHEN** Dango starts and no `config.toml` exists
- **THEN** it runs normally with every setting at its built-in default
- **AND** it does not create a config file the user did not ask for

#### Scenario: The override relocates the directory

- **WHEN** `$DANGO_CONFIG_DIR` is set and contains a `config.toml`
- **THEN** Dango reads configuration from there rather than `~/.config/dango/`

#### Scenario: A sandbox relocates the directory

- **WHEN** `$DANGO_SANDBOX` is set
- **THEN** Dango reads configuration from inside the sandbox folder
- **AND** ignores `$DANGO_CONFIG_DIR` and `~/.config/dango/`

#### Scenario: An old JSON file is not read

- **WHEN** the config directory holds a `config.json` and no `config.toml`
- **THEN** Dango runs on its built-in defaults
- **AND** the `config.json` is left untouched
