# Spec Delta

## MODIFIED Requirements

### Requirement: Dango checks for updates in the background

A release build of Dango SHALL check for a newer release once shortly after
startup and then every 6 hours while it runs. A check SHALL NOT delay startup,
the hotkey, or search, and SHALL NOT show anything when no update exists or the
check fails. A development build or a sandboxed
instance (see `sandbox-instance`) SHALL never check.

Only a published release with a higher version than the running one counts as
an update. Drafts and pre-releases do not.

#### Scenario: An update is found after startup on Windows

- **WHEN** a release build starts on Windows and a newer release is published
- **THEN** the update item appears in root search without the user doing anything

#### Scenario: An update is found after startup on macOS

- **WHEN** a release build starts on macOS and a newer release is published
- **THEN** the update item appears in root search without the user doing anything

#### Scenario: A release published while Dango runs

- **WHEN** Dango has been running and a newer release is published
- **THEN** the update item appears within 6 hours without a restart

#### Scenario: The check does not slow activation

- **WHEN** the user summons the launcher while a check is in progress
- **THEN** the launcher appears and searches without visible lag

#### Scenario: The check fails quietly

- **WHEN** the automatic check fails, for example because the machine is offline
- **THEN** nothing is shown to the user
- **AND** `dango.log` records the failure
- **AND** the next scheduled check runs as usual

#### Scenario: Running the newest version

- **WHEN** the running version is the newest published release
- **THEN** no update item is shown

#### Scenario: Development builds never check

- **WHEN** a development build runs
- **THEN** it makes no update request at any time

#### Scenario: A sandboxed instance never checks

- **WHEN** a release build runs with `$DANGO_SANDBOX` set
- **THEN** it makes no update request at any time

### Requirement: The user can check for updates on demand

A built-in "Check for Updates" command SHALL check at once and show the result
in the launcher. If an update is found, the result SHALL offer "Install
update", and the update item SHALL appear in root search.

#### Scenario: Checking

- **WHEN** the user runs "Check for Updates"
- **THEN** the launcher shows "Checking for updates" until the check ends

#### Scenario: An update is found

- **WHEN** the user runs "Check for Updates" and version 0.5.0 is available
- **THEN** the launcher shows "Dango 0.5.0 is available" with "Install update" as the primary action
- **AND** the update item is at the top of root search the next time the launcher opens

#### Scenario: Already up to date

- **WHEN** the user runs "Check for Updates" and the running version is the newest
- **THEN** the launcher shows "You have the latest version" and the running version

#### Scenario: The check fails

- **WHEN** the user runs "Check for Updates" and the check fails
- **THEN** the launcher shows "Couldn't check for updates. Check your connection and try again."

#### Scenario: Development build

- **WHEN** the user runs "Check for Updates" in a development build
- **THEN** the launcher shows "Updates are off in development builds."
- **AND** no update request is made

#### Scenario: Sandboxed instance

- **WHEN** the user runs "Check for Updates" in a sandboxed release build
- **THEN** the launcher shows "Updates are off in a sandbox."
- **AND** no update request is made
