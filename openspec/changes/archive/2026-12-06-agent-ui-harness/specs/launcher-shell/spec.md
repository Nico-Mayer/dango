# Spec Delta

## MODIFIED Requirements

### Requirement: Single instance

Only one Dango process SHALL run per user session and sandbox folder (see
`sandbox-instance`). Launching Dango while an instance with the same sandbox
folder, or with none, is already running SHALL show that instance's launcher
instead of starting a second process.

#### Scenario: Second launch is redirected

- **WHEN** Dango is already running and the user launches it again
- **THEN** no second process remains running
- **AND** the existing instance shows its launcher

#### Scenario: A sandboxed instance does not block a normal one

- **WHEN** only a sandboxed Dango runs and the user launches Dango normally
- **THEN** a normal instance starts beside it
