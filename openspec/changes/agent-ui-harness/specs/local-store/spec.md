# Spec Delta

## MODIFIED Requirements

### Requirement: Local database in the per-user data directory

Dango SHALL persist its data in a single database file in the per-user
application data directory for the platform, created on first run. When
`$DANGO_SANDBOX` is set, the data directory lies inside the sandbox folder
(see `sandbox-instance`).

#### Scenario: First run creates the database

- **WHEN** Dango starts and no database exists
- **THEN** it is created and the application starts normally

#### Scenario: Location on macOS

- **WHEN** Dango runs on macOS
- **THEN** the database is `dango.sqlite` in
  `~/Library/Application Support/com.nimayer.dango/`

#### Scenario: Location on Windows

- **WHEN** Dango runs on Windows
- **THEN** the database is `dango.sqlite` in `%APPDATA%\com.nimayer.dango\`

#### Scenario: Location in a sandbox

- **WHEN** Dango runs with `$DANGO_SANDBOX` set
- **THEN** the database is `dango.sqlite` inside the sandbox folder
- **AND** the platform data directory is not touched
