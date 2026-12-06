# agent-ui-tools Specification

## Purpose

The always-connected MCP server coding agents use to start, inspect, and
drive a sandboxed debug build of the checkout they work in, including what
happens outside the launcher window, so they can test and check UI work
without a human at the keyboard.

## Requirements

### Requirement: The server connects at session start

The `dango-ui` server SHALL answer the agent client within the client's
start-up limit whenever any checkout or worktree of the same repository on
the machine has built it before. It SHALL list its own tools whether or not
Dango runs.

#### Scenario: New worktree connects without a full compile

- **GIVEN** the server was built in one worktree of the repository
- **WHEN** an agent session starts in a new worktree of the same repository
- **THEN** the server connects without timing out
- **AND** its own tools are listed

#### Scenario: Tools are listed while Dango is stopped

- **WHEN** a session starts and no debug build runs
- **THEN** the server's own tools are listed

### Requirement: The server drives the session's own checkout

The server SHALL build, start, stop, and read the logs of the checkout or
worktree the agent session runs in, and SHALL never stop a Dango started from
another checkout or an installed Dango.

#### Scenario: Two worktrees drive their own builds

- **WHEN** sessions in two worktrees each start Dango through the server
- **THEN** each session's tools act on the build from its own worktree

#### Scenario: Restart leaves the installed Dango running

- **WHEN** the installed Dango runs and an agent restarts the debug build
- **THEN** the installed Dango keeps running

### Requirement: Dango starts in a fresh sandbox

The server SHALL start the debug build as a sandboxed instance (see
`sandbox-instance`) whose config and data are reset from the repository's
fixture before every start. The fixture's global hotkey SHALL NOT match the default
one, and the fixture SHALL turn the hyperkey off.

#### Scenario: Starts while the installed Dango runs

- **WHEN** the installed Dango runs and an agent starts the debug build
- **THEN** the debug build starts and its tools become available
- **AND** the installed Dango keeps its hotkey and hyperkey

#### Scenario: State resets on restart

- **WHEN** an agent adds a clipboard entry in the debug build and restarts it
- **THEN** the restarted build shows only the fixture's data

### Requirement: Keys can be pressed through the operating system

The server SHALL press keys, chords, and typed text through the operating
system's input, reaching whichever window is in front. A key SHALL be holdable
across steps and calls. The server SHALL report the foreground window after
the keys.

#### Scenario: Global hotkey shows the launcher

- **WHEN** an agent presses the fixture's global hotkey through the OS
- **THEN** the sandboxed launcher shows
- **AND** the result names the launcher as the foreground window

#### Scenario: A held key stays down

- **WHEN** an agent holds a key down in one call and releases it in a later
  call
- **THEN** the foreground window sees the key held between the two calls

#### Scenario: Missing permission on macOS

- **WHEN** an agent presses keys through the OS on macOS and the server's
  host app lacks Accessibility
- **THEN** the call fails and says Accessibility is missing
- **AND** no key is pressed

#### Scenario: Keys on Windows

- **WHEN** an agent presses keys through the OS on Windows
- **THEN** the keys reach the foreground window without any permission prompt

### Requirement: The screen can be captured

The server SHALL capture every display and return the image in the tool
result. Pixels of the Dango window alone come from Slint's own screenshot
tool.

#### Scenario: Capture every display

- **WHEN** an agent captures the screen
- **THEN** the result holds one image covering every display

#### Scenario: Capture on Windows

- **WHEN** an agent captures the screen on Windows with scaled displays
- **THEN** the image shows every display in full, none cropped by display
  scaling

#### Scenario: Missing permission on macOS

- **WHEN** an agent captures the screen on macOS and the server's host app
  lacks Screen Recording
- **THEN** the call fails and says Screen Recording is missing

### Requirement: The foreground window can be read

The server SHALL report the title and process of the window in front, and
whether it belongs to the sandboxed Dango.

#### Scenario: Another app in front

- **WHEN** Notepad is in front and an agent reads the foreground window
- **THEN** the result names Notepad
- **AND** says the window is not Dango's

### Requirement: The clipboard can be read and written

The server SHALL write text to the system clipboard and read its current text
or image.

#### Scenario: Copy result is read back

- **WHEN** an agent runs a Dango action that copies text and then reads the
  clipboard
- **THEN** the result holds that text

#### Scenario: Text is written

- **WHEN** an agent writes text to the clipboard
- **THEN** the next clipboard read returns that text

### Requirement: An agent can wait for the UI

The server SHALL wait until an element of the Dango window with a given label
or value exists, and SHALL return a snapshot of the window when it does. When
the time the agent allowed runs out, it SHALL fail and return the last
snapshot.

#### Scenario: Element appears

- **WHEN** an agent waits for the label of a result that appears after a slow
  search
- **THEN** the call returns once the result exists, with a snapshot

#### Scenario: Element never appears

- **WHEN** an agent waits for a label that never appears
- **THEN** the call fails when its time runs out
- **AND** the result holds the last snapshot

### Requirement: Pressing keys can return a snapshot

When the agent asks for it, the server SHALL return a snapshot of the Dango
window after pressing keys in it.

#### Scenario: Press with snapshot

- **WHEN** an agent presses `down` in the launcher and asks for a snapshot
- **THEN** the result holds a snapshot with the next row selected

### Requirement: Dango's output can be read

The server SHALL return the lines Dango wrote to its log and its output since
the agent's previous read in the session.

#### Scenario: Only new lines

- **WHEN** an agent reads the logs twice and Dango writes one line between
- **THEN** the second read returns only that line

#### Scenario: A panic is visible

- **WHEN** the debug build panics and an agent reads the logs
- **THEN** the result holds the panic message

### Requirement: Low-level key dispatch is hidden

The server SHALL NOT list Slint's raw key dispatch tool, which can't carry
arrow or modifier keys from an agent. Its own key tools cover that job.

#### Scenario: Tool list

- **WHEN** Dango runs and the agent lists the server's tools
- **THEN** `dispatch_key_event` is not among them
