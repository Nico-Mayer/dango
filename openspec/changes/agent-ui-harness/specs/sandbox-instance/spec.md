# Spec Delta

## Purpose

Lets a second Dango run beside the user's own for testing, with its own files
and identity, so automated checks never read or change the user's config,
data, or login entry.

## ADDED Requirements

### Requirement: A sandbox folder holds all of an instance's files

When `$DANGO_SANDBOX` names a folder, Dango SHALL keep its config directory,
its data directory, and its cache directory inside that folder, creating them
if missing. It SHALL read and write no file in the normal config, data, or
cache directories. `$DANGO_SANDBOX` SHALL take precedence over
`$DANGO_CONFIG_DIR`.

#### Scenario: Files land in the sandbox

- **WHEN** Dango starts with `$DANGO_SANDBOX` set to an empty folder
- **THEN** its config file, log, database, and cached images are all read
  from and written to that folder
- **AND** nothing in the normal config, data, or cache directories changes

#### Scenario: The sandbox wins over the config override

- **WHEN** both `$DANGO_SANDBOX` and `$DANGO_CONFIG_DIR` are set
- **THEN** Dango reads its config from the sandbox folder

#### Scenario: Copied text stays in the sandbox

- **WHEN** a sandboxed Dango records a clipboard entry
- **THEN** the entry appears in the sandboxed instance's clipboard history
- **AND** the normal instance's clipboard history does not gain it

### Requirement: A sandboxed instance has its own identity

A sandboxed instance SHALL count as single only among instances using the same
sandbox folder. It SHALL start while a normal Dango or a Dango in another
sandbox runs, and launching Dango with the same sandbox again SHALL show that
sandbox's launcher.

#### Scenario: Runs beside the normal instance

- **WHEN** the normal Dango runs and Dango starts with `$DANGO_SANDBOX` set
- **THEN** both processes keep running
- **AND** the normal instance's launcher does not show

#### Scenario: A second launch with the same sandbox is redirected

- **WHEN** a sandboxed Dango runs and Dango is launched again with the same
  `$DANGO_SANDBOX`
- **THEN** no second process remains running
- **AND** the sandboxed instance shows its launcher

#### Scenario: A normal launch is not redirected to the sandbox

- **WHEN** only a sandboxed Dango runs and Dango is launched without
  `$DANGO_SANDBOX`
- **THEN** a normal instance starts
- **AND** the sandboxed instance's launcher does not show

### Requirement: A sandboxed instance leaves system-wide settings alone

A sandboxed instance SHALL NOT create, change, or remove the login entry, and
SHALL NOT download or install updates, whatever its config says.

#### Scenario: Autostart in a sandbox config is ignored

- **WHEN** a sandboxed Dango starts with `autostart = true` in its config
- **THEN** the login entry is unchanged

#### Scenario: No update is installed

- **WHEN** a newer release exists and a sandboxed Dango runs
- **THEN** the sandboxed instance downloads and installs nothing

### Requirement: A sandboxed instance is named in the tray

A sandboxed instance's tray icon tooltip SHALL read `Dango sandbox`, so the
user can tell it from the normal instance.

#### Scenario: Tooltip names the sandbox

- **WHEN** a sandboxed Dango runs
- **THEN** its tray icon tooltip reads `Dango sandbox`
