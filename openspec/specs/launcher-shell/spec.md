# launcher-shell Specification

## Purpose

The resident tray application and the launcher window it owns: how the window is
created, shown, hidden, positioned, and kept warm so that summoning it is
instant from anywhere in the operating system.

## Requirements

### Requirement: Resident tray application

Dango SHALL run as a resident background application with a system tray icon as
its only persistent user interface. It SHALL NOT appear in the dock, the
taskbar, or the application switcher.

#### Scenario: Application starts

- **WHEN** Dango is launched
- **THEN** a tray icon appears
- **AND** no window is visible
- **AND** the application does not take focus from the foreground application

#### Scenario: Tray menu is available on macOS

- **WHEN** the user clicks the tray icon on macOS
- **THEN** a menu appears offering to toggle the launcher and to quit

#### Scenario: Tray menu is available on Windows

- **WHEN** the user right-clicks the tray icon on Windows
- **THEN** a menu appears offering to toggle the launcher and to quit

#### Scenario: Application is absent from the switcher

- **WHEN** the user cycles applications with Command+Tab on macOS or Alt+Tab on Windows
- **THEN** Dango is not listed, whether the launcher window is visible or hidden

### Requirement: Warm launcher window

The launcher window SHALL be created hidden during application startup and SHALL
persist for the lifetime of the process. Showing and hiding the launcher SHALL
NOT create or destroy the window or build its interface again.

#### Scenario: Window exists before first use

- **WHEN** startup completes and the user has not yet pressed the shortcut
- **THEN** the launcher window exists, is hidden, and its interface is built

#### Scenario: Content is not reloaded between invocations

- **WHEN** the launcher is shown, hidden, and shown again
- **THEN** the launcher interface has been built exactly once since application
  start

### Requirement: Launcher positioning

When shown, the launcher SHALL be positioned on the display chosen by
`launcher.display`: the display under the mouse pointer, or the primary
display. It SHALL be centred horizontally and placed above the vertical centre
of that display. On Windows the launcher SHALL be placed within the display's
work area, which leaves out the taskbar, so that its maximum height fits inside
it. On macOS the launcher SHALL be placed against the display's full frame. On
Windows, while the launcher is shown, a height change SHALL keep its top edge
where it is and move only its bottom edge.

#### Scenario: Multi-monitor placement

- **WHEN** `launcher.display` is `"pointer"`, the mouse pointer is on a
  secondary display, and the user presses the shortcut
- **THEN** the launcher appears on that secondary display, not the primary one

#### Scenario: Pinned to the primary display on Windows

- **WHEN** `launcher.display` is `"primary"`, the mouse pointer is on a
  secondary monitor, and the user presses the shortcut on Windows
- **THEN** the launcher appears on the monitor Windows marks as the main
  display

#### Scenario: Pinned to the primary display on macOS

- **WHEN** `launcher.display` is `"primary"`, the mouse pointer is on a
  secondary display, and the user presses the shortcut on macOS
- **THEN** the launcher appears on the main display set in System Settings >
  Displays

#### Scenario: Display configuration changes between invocations

- **WHEN** a display is disconnected while the launcher is hidden and the user then presses the shortcut
- **THEN** the launcher appears fully within the bounds of a currently connected display

#### Scenario: Mixed display scaling

- **WHEN** the launcher is shown on a display whose scaling factor differs from the primary display
- **THEN** the launcher renders at the correct physical size for that display with no clipping

#### Scenario: Placement on Windows

- **WHEN** the launcher is shown on Windows
- **THEN** it is centred horizontally in the work area of the chosen display
  and placed above its vertical centre

#### Scenario: Placement on macOS

- **WHEN** the launcher is shown on macOS
- **THEN** it is centred horizontally on the full frame of the chosen display
  and placed above its vertical centre

#### Scenario: The SearchBar stays put on Windows

- **WHEN** the launcher is shown on Windows and the user types until the window
  shrinks and then grows again
- **THEN** the SearchBar stays at the same place on screen throughout

#### Scenario: The SearchBar stays put on macOS

- **WHEN** the launcher is shown on macOS and the user types until the number
  of results falls and rises again
- **THEN** the window keeps its size and the SearchBar stays at the same place
  on screen throughout

### Requirement: The launcher display is a config setting

Dango SHALL read `launcher.display` from the config file. `"pointer"` SHALL
mean the display under the mouse pointer and `"primary"` the primary display.
When the setting is absent, it SHALL mean `"pointer"`. The schema SHALL reject
any other value. A changed value SHALL apply to the next show without a
restart, and the setting SHALL appear in the generated schema and in the
settings reference.

#### Scenario: Setting is absent

- **WHEN** the config file does not mention `launcher.display`
- **THEN** the launcher opens on the display under the mouse pointer

#### Scenario: Setting is changed while running

- **WHEN** the user sets `launcher.display` to `"primary"` and saves the file
  while Dango is running
- **THEN** the next show places the launcher on the primary display, with no
  restart

#### Scenario: An invalid value is rejected

- **WHEN** the user sets `launcher.display` to `"secondary"`
- **THEN** editor validation against the schema reports the value as invalid
- **AND** loading the file reports an error that names the setting

#### Scenario: The setting is documented

- **WHEN** the settings reference is generated
- **THEN** it lists `launcher.display` with its type, default, allowed values,
  and description

### Requirement: Reset to root state on hide

Because the window is reused, returning the launcher to its initial state is
an explicit operation, and when it happens SHALL depend on why the launcher
was hidden.

A deliberate hide SHALL reset at once. Deliberate hides are an action that has
finished its work and hidden the launcher, and Escape that hides the launcher
(see Dismissal). The next activation SHALL present the launcher as
if it had just started.

An interrupting hide SHALL hold the launcher's state for a grace period.
Interrupting hides are the global shortcut pressed while the launcher is
visible, focus lost to another application, and a click outside the launcher
or on a transparent part of its window.
An activation within the period SHALL show the launcher as it was: the prompt
text, the pushed views, and the selected row intact, with the results for the
current prompt refreshed. When the period ends with the launcher still hidden,
the launcher SHALL reset so that the next activation presents it as if it had
just started, with the first frame already showing the root view as
`launcher.open-list` sets it (see root-search).

A command still running at an interrupting hide SHALL keep running until the
period ends. Output it produces while hidden SHALL be shown when the launcher
is activated within the period. When the period ends with the launcher still
hidden, the command SHALL be cancelled and its later output dropped. A
deliberate hide SHALL cancel a running command at once.

A command that hides the launcher on its own behalf, to paste, is neither kind
of hide: the launcher SHALL reset its view state and SHALL NOT cancel the
command, whose next view brings the launcher back. Reading a selection SHALL
NOT hide the launcher at all (see `selection-and-paste`).

A failure reported while the launcher is hidden SHALL NOT be kept for the next
activation, whether the launcher was reset or held. The notice shows it instead
(see `notice`). A background task is the one exception: its result is shown on
the next activation as well (see `background-tasks`).

A background task is not a running command for this requirement: neither kind
of hide, nor the grace period running out, SHALL cancel it.

#### Scenario: State does not leak between invocations

- **WHEN** the user types into the prompt, runs an action that hides the
  launcher, and shows it again
- **THEN** the prompt is empty and no view is pushed

#### Scenario: Shortcut pressed by mistake

- **WHEN** the user types "fire" into the prompt, presses the global shortcut,
  and presses it again within the grace period
- **THEN** the prompt still reads "fire", the results match it, and the row that
  was selected is still selected

#### Scenario: Focus lost on Windows

- **WHEN** a pushed view is on screen on Windows, another application takes the
  foreground, and the user presses the shortcut within the grace period
- **THEN** the same pushed view is on screen with its content intact
- **AND** keyboard input goes to the field that had the cursor before the hide

#### Scenario: Focus lost on macOS

- **WHEN** a pushed view is on screen on macOS, another application takes the
  foreground, and the user presses the shortcut within the grace period
- **THEN** the same pushed view is on screen with its content intact
- **AND** keyboard input goes to the field that had the cursor before the hide

#### Scenario: Held results are refreshed

- **WHEN** the launcher is hidden by an interrupting hide with a prompt typed,
  the data behind one of its results changes while hidden, and the user
  activates within the grace period
- **THEN** the results shown are for the held prompt and reflect the change

#### Scenario: The period runs out

- **WHEN** the launcher is hidden by an interrupting hide, `launcher.open-list`
  is absent, and the user activates it after the grace period has passed
- **THEN** the prompt is empty, no view is pushed, and the first painted frame
  shows the closed root view

#### Scenario: A running command survives an interrupting hide

- **WHEN** a command is streaming output into a pushed view, the user presses
  the shortcut, and presses it again within the grace period
- **THEN** the view shows everything the command produced so far
- **AND** it keeps updating until the command finishes

#### Scenario: A running command is cancelled when the period runs out

- **WHEN** a command is streaming output into a pushed view, the launcher is
  hidden by an interrupting hide, and the grace period passes
- **THEN** the command is cancelled and its later output is dropped
- **AND** the next activation presents the launcher as if it had just started

#### Scenario: A deliberate hide cancels a running command

- **WHEN** a command is streaming output and the user presses Escape until the
  launcher hides
- **THEN** the command is cancelled before the launcher is gone

#### Scenario: A zero grace period resets at once

- **WHEN** `launcher.reset-after-seconds` is 0 and the launcher is hidden by an
  interrupting hide
- **THEN** the next activation presents the launcher as if it had just started
- **AND** a command that was running is cancelled at the hide

#### Scenario: A command hides the launcher for its own work

- **WHEN** a command hides the launcher to paste and then produces a view
- **THEN** the launcher comes back showing that view
- **AND** the command was not cancelled by the hide

#### Scenario: Reading a selection does not hide the launcher

- **WHEN** a command reads the selection while the launcher is on screen
- **THEN** the launcher stays on screen and keeps its view state

#### Scenario: A failure from a dismissing action is shown afterwards

- **WHEN** an action hides the launcher and then fails
- **THEN** the notice shows that failure's message at once
- **AND** the next activation shows no failure ticker

#### Scenario: The user clears a carried failure

- **WHEN** a failure was reported while the launcher was held by an interrupting
  hide, and the user shows the launcher within the grace period
- **THEN** the held view is back without a failure ticker, because the notice
  already showed the message

#### Scenario: A background task survives the grace period

- **WHEN** an update downloads, the launcher is hidden, and the grace period
  passes
- **THEN** the download keeps going and its view is dropped

### Requirement: Dismissal

The launcher SHALL hide when it loses focus to another application and when the
global shortcut is pressed while it is visible. Both of these are interrupting
hides and SHALL hold the launcher's state as the reset requirement describes.
A click on a transparent part of the launcher window, such as the gap between
the pill and the card, SHALL count as a click outside the launcher.

At the root prompt, Escape SHALL act in stages. With text in the prompt,
Escape SHALL clear the prompt and leave the launcher open. With an empty
prompt and the empty-query list open (see root-search), Escape SHALL close
that list and leave the launcher open, unless `launcher.open-list` is `true`:
then the open list is the root view, and Escape SHALL hide the launcher. With
an empty prompt and the list closed, Escape SHALL hide the launcher. Each hide
by Escape is a deliberate hide. In a pushed view, Escape SHALL pop that view,
whether or not the prompt holds text, as the view stack in view-protocol
describes.

#### Scenario: Escape clears a non-empty prompt

- **WHEN** the launcher shows the root prompt with text in it and the user presses Escape
- **THEN** the prompt is cleared
- **AND** the launcher stays visible, showing the root view as
  `launcher.open-list` sets it

#### Scenario: Escape closes the empty-query list

- **WHEN** `launcher.open-list` is absent, the user has opened the empty-query
  list with Arrow Down, and presses Escape
- **THEN** the list closes and the launcher shows the closed root view
- **AND** the launcher stays visible

#### Scenario: Escape on the open list hides when it is the root view

- **WHEN** `launcher.open-list` is `true`, the prompt is empty, and the user
  presses Escape
- **THEN** the launcher hides
- **AND** the next activation shows the open list again

#### Scenario: Escape on an empty prompt dismisses

- **WHEN** the launcher shows the root prompt, empty, with the list closed,
  and the user presses Escape
- **THEN** the launcher hides
- **AND** focus returns to the application that was in the foreground beforehand

#### Scenario: Escape with only pinned items shown dismisses

- **WHEN** the launcher shows the closed root view with the "Needs attention"
  card and the user presses Escape
- **THEN** the launcher hides

#### Scenario: Escape in a pushed view pops it

- **WHEN** a pushed view is on screen with text in the prompt and the user
  presses Escape
- **THEN** the view is popped and the launcher stays visible

#### Scenario: Clicking away dismisses

- **WHEN** the launcher is visible and the user clicks another application
- **THEN** the launcher hides
- **AND** its state is held for the grace period

#### Scenario: Clicking the gap dismisses

- **WHEN** the launcher shows the pill and the card and the user clicks in the
  gap between them
- **THEN** the launcher hides
- **AND** its state is held for the grace period

#### Scenario: Shortcut toggles

- **WHEN** the launcher is visible and the user presses the global shortcut
- **THEN** the launcher hides
- **AND** its state is held for the grace period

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

### Requirement: The grace period is a config setting

Dango SHALL read a whole number of seconds from `launcher.reset-after-seconds` in the
config file as the grace period for interrupting hides. When the setting is
absent, the period SHALL be 60 seconds. Zero SHALL mean an interrupting hide
resets at once. The schema SHALL reject a negative or fractional value. A
changed value SHALL apply to the next hide without a restart, and the setting
SHALL appear in the generated schema and in the settings reference.

#### Scenario: Setting is absent

- **WHEN** the config file does not mention `launcher.reset-after-seconds`
- **THEN** an interrupting hide holds state for 60 seconds

#### Scenario: Setting is changed while running

- **WHEN** the user sets `launcher.reset-after-seconds` to 300 and saves the file while
  Dango is running
- **THEN** the next interrupting hide holds state for 300 seconds, with no restart

#### Scenario: An invalid value is rejected by the schema

- **WHEN** the user sets `launcher.reset-after-seconds` to -5 or to 1.5
- **THEN** editor validation against the schema reports the value as invalid

#### Scenario: The setting is documented

- **WHEN** the settings reference is generated
- **THEN** it lists `launcher.reset-after-seconds` with its type, default, and description

### Requirement: Activation feels immediate

Showing the launcher SHALL feel immediate on both supported platforms. The
activation path SHALL NOT create the window, build the interface, or wait on
work that could have run earlier.

#### Scenario: Cold first activation

- **WHEN** the user presses the shortcut for the first time after application start
- **THEN** the launcher is painted without visible delay

#### Scenario: Warm repeat activation

- **WHEN** the user presses the shortcut again after a previous show and hide
- **THEN** the launcher is painted without visible delay

### Requirement: Launcher window appearance and height

The launcher window SHALL be borderless, without a title bar, with a transparent
background, always on top of other windows, and non-resizable by the user.
It SHALL hold the visible launcher inside a transparent margin, the same on
every side, wide enough for the shadows design-system describes. The margin
SHALL NOT change where the pill and the card appear on screen. A click on the
margin is a click on a transparent part of the window (see Dismissal).

On both platforms, the card SHALL be as tall as its content: a list or grid
SHALL make it as tall as an answer card when root search shows one, its rows,
and the ActionBar, so that the pill, the gap, and the card together are at most
480 logical pixels, and the list SHALL scroll beyond that. An empty view, a
detail, and a form SHALL make the launcher the full 480 logical pixels. With
the root view closed, only the pill, or the pill and the "Needs attention"
card, SHALL be shown.

On Windows, the window's height SHALL follow the visible launcher plus the
margin above and below it. A height
change SHALL NOT flicker or show the window at an old and a new size in the
same frame. While root search is still receiving results for a query, the
window SHALL grow with them but SHALL NOT shrink until every provider has
answered.

On macOS, the window SHALL keep the same height for every view, with room for
the full 480 logical pixel launcher, and the area below the visible launcher
SHALL be transparent.

On both platforms, "No results" SHALL NOT show while root search is still
receiving results for a query, until every provider has answered.

#### Scenario: Window has no system chrome

- **WHEN** the launcher is visible
- **THEN** it shows no title bar, no border, and no window control buttons

#### Scenario: Window floats above other applications

- **WHEN** the launcher is visible and another application is in the foreground
- **THEN** the launcher remains drawn above that application

#### Scenario: Window appears over a fullscreen application on macOS

- **WHEN** the user presses the shortcut while a macOS application occupies a fullscreen space
- **THEN** the launcher is drawn above that application's window, not behind it
- **AND** the system does not switch to another space

#### Scenario: Window appears over a maximized application on Windows

- **WHEN** the user presses the shortcut while a maximized application is in the foreground
- **THEN** the launcher appears over that application

#### Scenario: The bare pill on Windows

- **WHEN** the launcher opens on Windows with an empty query and no item is
  pinned
- **THEN** the window is as tall as the pill plus the margin above and below

#### Scenario: The bare pill on macOS

- **WHEN** the launcher opens on macOS with an empty query and no item is
  pinned
- **THEN** the window keeps its full height and everything below the pill and
  its shadow is transparent

#### Scenario: Few results make a short window on Windows

- **WHEN** a query on Windows leaves three results
- **THEN** the window is as tall as the pill, the gap, three rows, the
  ActionBar, and the margin above and below

#### Scenario: Few results keep the full height on macOS

- **WHEN** a query on macOS leaves three results
- **THEN** the window keeps its full height, the card
  is as tall as three rows and the ActionBar, and the area below the card's
  shadow is transparent

#### Scenario: The margin keeps the launcher in place

- **WHEN** the launcher is shown on either platform
- **THEN** the pill and the card are where they would be without the margin:
  centred horizontally and above the display's vertical centre, as Placement
  describes

#### Scenario: A click on the margin dismisses

- **WHEN** the launcher is visible and the user clicks the margin beside the
  card
- **THEN** the launcher hides, as a click in the gap does

#### Scenario: A partial answer does not shrink the window on Windows

- **WHEN** the user types on Windows and a fast provider answers with two
  results before the others answer
- **THEN** the window keeps its height until every provider has answered, and
  then fits the final results

#### Scenario: Many results stop at the maximum

- **WHEN** a query leaves forty results
- **THEN** the launcher is 480 logical pixels tall and the list scrolls

#### Scenario: Typing changes the height without flicker on Windows

- **WHEN** the user types on Windows and each keystroke changes the number of
  results
- **THEN** the window changes height without flicker or a frame drawn at the
  wrong size

#### Scenario: Typing keeps the height on macOS

- **WHEN** the user types on macOS and each keystroke changes the number of
  results
- **THEN** the window keeps its full height

### Requirement: Quit from the tray menu

The user SHALL be able to quit Dango from the tray menu. What happens to the
global shortcut on exit is in global-activation.

#### Scenario: Quit from the tray

- **WHEN** the user quits Dango from the tray menu
- **THEN** the process exits

### Requirement: Showing never paints old content

When the launcher is shown, no frame drawn before the hide SHALL be visible.
The launcher SHALL stay invisible until its first frame with the current
state is drawn, and SHALL then appear. This holds after a reset and after a
held show alike.

#### Scenario: Show after a reset on macOS

- **GIVEN** macOS, and the launcher was hidden with a pushed view and was reset
  while hidden
- **WHEN** the user activates the launcher
- **THEN** no frame shows the pushed view
- **AND** the first visible frame shows the root view

#### Scenario: Show after a reset on Windows

- **GIVEN** Windows, and the launcher was hidden with a pushed view and was
  reset while hidden
- **WHEN** the user activates the launcher
- **THEN** no frame shows the pushed view
- **AND** the first visible frame shows the root view

### Requirement: The launcher opens with an animation

Each show after the first since Dango started SHALL fade the launcher in and
slide the pill and card a short way down into place, after the first current
frame is drawn. The first show SHALL appear without animation. The animation SHALL
be short and SHALL NOT delay input: keys pressed during it SHALL act at once.
It SHALL start with the first fresh frame, so activation still feels
immediate. Hiding SHALL stay instant, with no animation.

#### Scenario: Fade and slide on macOS

- **GIVEN** macOS
- **WHEN** the user activates the launcher
- **THEN** the launcher fades in while the pill and card slide down into place

#### Scenario: Slide on Windows

- **GIVEN** Windows
- **WHEN** the user activates the launcher
- **THEN** the pill and card slide down into place

#### Scenario: The first show has no animation

- **WHEN** the user activates the launcher for the first time after Dango
  starts
- **THEN** the launcher appears in place, with no fade and no slide

#### Scenario: Typing during the animation

- **WHEN** the user activates the launcher and types `fi` before the animation
  ends
- **THEN** the prompt holds `fi` and results for `fi` appear as usual

#### Scenario: Showing again during the animation

- **WHEN** the user hides the launcher and shows it again before the
  animation ends
- **THEN** the launcher shows no old content and the animation starts again

#### Scenario: Hide is instant

- **WHEN** the user presses Escape on an empty root prompt with the list closed
- **THEN** the launcher disappears in the next frame, with no animation

### Requirement: The open list at start is a config setting

Dango SHALL read a boolean from `launcher.open-list` in the config file. When
`true`, every reset and the first show after Dango starts SHALL present the
root view with the empty-query list open (see root-search), and the open list
SHALL stay the root view for as long as the prompt is empty. When absent, it
SHALL mean `false`. A held show SHALL NOT be affected. A changed value SHALL
apply to the next reset without a restart, and the setting SHALL appear in the
generated schema and in the settings reference.

#### Scenario: Setting is absent

- **WHEN** the config file does not mention `launcher.open-list` and the
  launcher opens after a reset
- **THEN** the root view is closed

#### Scenario: Setting is on

- **WHEN** `launcher.open-list` is `true` and the launcher opens after a reset
- **THEN** the empty-query list is open

#### Scenario: A held show keeps its state

- **WHEN** `launcher.open-list` is `true`, the user types `fi`, and focus
  moves to another application
- **AND** the user activates the launcher within the grace period
- **THEN** the prompt still reads `fi` and its results are shown

#### Scenario: Setting is changed while running

- **WHEN** the user sets `launcher.open-list` to `true` and saves the file
  while Dango is running
- **THEN** the launcher opens with the list open after the next reset, with no
  restart

#### Scenario: The setting is documented

- **WHEN** the settings reference is generated
- **THEN** it lists `launcher.open-list` with its type, default, and
  description
