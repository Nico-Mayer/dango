# Spec Delta

## MODIFIED Requirements

### Requirement: A development build never registers itself

A debug build or a sandboxed instance (see `sandbox-instance`) SHALL NOT
create, update, or remove a login entry, whatever the config file says, so a
development or test run never leaves a login entry that points at a build
directory.

#### Scenario: Debug run with the setting on

- **WHEN** a debug build starts with `launcher.autostart` set to true
- **THEN** no login entry is created or changed
- **AND** `dango.log` says the setting was ignored because this is a development build

#### Scenario: Sandboxed run with the setting on

- **WHEN** a release build starts with `$DANGO_SANDBOX` set and `launcher.autostart` set to true
- **THEN** no login entry is created or changed
- **AND** `dango.log` says the setting was ignored because this is a sandbox
