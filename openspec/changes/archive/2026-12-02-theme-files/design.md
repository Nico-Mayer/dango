# Design

## Context

See `proposal.md` for the motivation. What shapes the approach:

- `ui/theme.slint` holds one `Theme` global with two private presets and picks
  one by `Palette.color-scheme`. Every component reads `Theme.<role>`.
- Slint globals exist once per component instance. `LauncherWindow` and
  `NoticeWindow` are separate components (`src/slint_shell/mod.rs`), so each
  has its own `Theme`.
- `src/config/watch.rs` watches one named file, not a folder.
  `src/js/watch.rs` watches the extensions folder recursively and filters
  events by path prefix (`folder_of`).
- `UserFile` (`src/config/files.rs`) is a fixed list of single files; schema
  writing and the reference loop over `UserFile::ALL`.
- `TrayStatus.problems` (`src/shell.rs`) holds lines. `Core::reload_js`
  already replaces an extension's line at run time: it removes the lines
  equal to `js::load::problem_line(id)` and adds the new ones.
  `Core::report_problem` instead sets a flag that is never cleared.
- Six roles are read by no component: `canvas`, `background`,
  `accent-foreground`, `solid`, `solid-foreground`, `unknown`.
- `parse_color` in `src/slint_shell/render/grid.rs` is hand-rolled. It is
  meant to take `#rrggbb` only, but also takes a sign (`#+12345`), because
  `from_str_radix` does.

## Goals / Non-Goals

**Goals:**

- One place resolves the setting and the files into what the windows show, as
  a pure function that `cargo test` covers without a window.
- Built-in colours stay in one place.
- Reuse the config reload path, its error rules, and the tray pattern
  extensions use.

**Non-Goals:**

- No cache of theme files and no scan of the `themes` folder: only the files
  the setting names are read.
- No change to `Palette.color-scheme`, so std-widgets' `ScrollView` keeps
  following the operating system (see risks).
- No change to the extension manifest or the view protocol. Neither is
  touched by this change.

## Decisions

### 1. Built-in colours stay in Slint; Rust passes colour only from a file

`Theme` keeps the two presets, renamed `builtin-dark` and `builtin-light`, and
exposes them as `out` properties. It gains two colour sets that Rust writes,
which start as the built-ins:

```
out property <ThemeColors> builtin-light: { ... };
out property <ThemeColors> builtin-dark:  { ... };

in property <ThemeColors> light-colors: root.builtin-light;
in property <ThemeColors> dark-colors:  root.builtin-dark;

out property <bool> dark: Palette.color-scheme == ColorScheme.dark;
property <ThemeColors> colors: root.dark ? root.dark-colors : root.light-colors;
```

`dark` is unchanged. `ThemeColors` is exported so Rust can fill it. With
nothing set, the launcher looks as it does today, also in the slint-lsp
preview. For a slot that shows a built-in, Rust reads `builtin-light` or
`builtin-dark` and writes it back, so every `set_theme` writes both slots.
Whether an `in` property may default to another property of the same global
is checked by compiling in task 2.2; if not, the defaults are written twice.

The AGENTS.md rule "Rust never passes colour" becomes "Rust passes colour only
from a theme file".

*Rejected: built-ins as two TOML files in the repo, loaded like user themes.*
One loader for everything, and the reference could embed the files. But
`theme.slint` would need the same 38 colours again as defaults, or the
slint-lsp preview would have no colours.

*Rejected: a source enum per slot (`builtin-light`, `builtin-dark`, `file`)
next to the colour set.* Two enums and three more properties to say what two
colour sets already say.

### 2. Two shapes, no mode

`theme` is a serde untagged enum: a string, or a table with `light` and
`dark`. A string resolves as both slots holding that theme. A table follows
the system because `Theme.dark` does. So the resolver has one output shape and
Slint needs no mode.

*Rejected: Zed's `mode` key (`system`, `light`, `dark`).* A forced side says
nothing the string form does not: `mode = "dark"` with `dark = "nord"` is
`theme = "nord"`. It would add a mode enum, a mode property in Slint, and a
changed `dark` formula.

*Rejected: Rust sets `Palette.color-scheme` to force a scheme.* The Fluent
style follows the system again when it is set to `unknown`
(`i-slint-compiler` 1.18.1, `widgets/fluent/styling.slint`), but then
`Palette.color-scheme` reads `unknown` and `Theme` cannot see the system's
scheme. Not needed without a mode.

### 3. One resolver in `src/config/themes.rs`

```
config.theme + config dir + last good per slot
        |
        v
resolve()  ->  ResolvedTheme { light: Slot, dark: Slot }  +  problems
        |
        v
Shell::set_theme(&ResolvedTheme)   -> launcher Theme + notice Theme
tray.problems                      -> one line per theme that didn't load
```

- `Slot` is `BuiltinLight`, `BuiltinDark`, or `File(ThemeColors)`.
- `ThemeColors` is a Rust struct with the 19 roles. One `roles!` list gives
  the struct, the role names with their descriptions, and the loader. The
  loader reads a struct of optional roles so it can name every missing role
  at once, then builds `ThemeColors`. Unknown keys and `version` are ignored
  at run time; the schema is built from the same role list and is closed to
  the roles and `version`.
- The previous resolve is the "last good" state: a slot whose theme fails
  keeps whatever the slot held before, built-in or file.
- The resolver reads at most two files. The names `dark` and `light` never
  reach the file system.
- `Core` keeps the last resolve next to the tray lines it reported.
- It runs at startup, in `apply_config_reload`, and when something under
  `themes/` changes.
- Errors are a typed enum (missing file, parse error with line, missing roles
  with their names, bad colour with role and line).

`Shell` gains `set_theme`. `SlintShell` writes `light-colors` and
`dark-colors` on both windows; the recording fake keeps the value for `Core`
tests.

*Rejected: a `UserFile::Theme` variant.* Every method of `UserFile` returns
one fixed path. A theme is many files. The theme schema's name and the folder
name are constants in `themes.rs`; `schema::write_all` and `reference` call
the theme parts after their `UserFile::ALL` loop.

### 4. One recursive watch on the config directory, filtered to `themes/`

`config/watch.rs` gets a second function that watches the config directory
recursively and calls back, with no content, when an event's path is under
`themes/`. It shares the debounce loop with the file watch. The callback
re-runs the resolver on the main thread. The config directory always exists
(the file watch creates it), so the watch starts at startup with no extra
state, and it sees the `themes` folder being made, removed, or made again.

*Rejected: watching `themes/` itself, started once it exists.* A theme file
made after a start without the folder would not apply until `config.toml` is
saved, against the spec.

*Rejected: creating `themes/` at startup so it can be watched.* The spec says
Dango does not create it, in line with not creating `config.toml`.

### 5. Theme problems use the extension pattern on the tray

`themes::problem_line(name)` builds the tray line. After each resolve, `Core`
removes the lines for the names it reported last time and adds the new ones,
as `reload_js` does for extensions. No new field on `TrayStatus`.
`report_problem` is not used, since a clean reload does not clear it.

### 6. Colour parsing is hand-written

Candidates, and why neither fits:

- `hex_color` 3.0.0: hexadecimal RGB and RGBA only. Tried in task 1: its
  `parse_rgb` also takes `#rgb`, `parse_rgba` also takes `#rgba`, and both
  take a sign (`#+12345`). Refusing those needs a length check and a hex
  digit check in front, after which the crate only turns digit pairs into
  bytes.
- `csscolorparser` 0.9.2: a full CSS colour parser, with named colours and
  functional forms. The schema pattern must accept exactly what the parser
  accepts, so this crate would need the same pre-check.

So `parse_color` in `src/config/themes.rs` is about ten lines: `#`, 6 or 8 hex
digits, pairs to bytes. `grid.rs` uses its 6-digit form in place of its own
parser. Tiles keep taking `#rrggbb` only, so the view protocol does not
change; `#+12345`, which was accepted by accident, is now refused.

The theme schema's colour pattern is `^#([0-9a-fA-F]{6}|[0-9a-fA-F]{8})$`, and
a test feeds the same samples to the pattern and the parser, like the hotkey
pattern test.

### 7. The six unused roles are removed

`canvas`, `background`, `accent-foreground`, `solid`, `solid-foreground`, and
`unknown` leave `Theme`. Since a theme file must give every role, each role is
part of the file contract: adding one later makes existing theme files
invalid. That is free in alpha, and cheaper than asking for six colours that
draw nothing.

### 8. The reference reads the built-ins from the component

`schema::reference` takes the two built-in colour sets as arguments. The test
that keeps `docs/config.md` current builds the launcher component on the
testing backend, reads `Theme.builtin-dark` and `Theme.builtin-light`,
converts them to `ThemeColors`, and passes them in. The reference prints each
as TOML with the `#:schema ../.schemas/theme.schema.json` header, alpha
included only when it is not `ff`.

## Design-system parts

No new component and no changed layout. Every surface keeps its part from
`ui/atoms/`, `ui/shell/`, `ui/views/`; only `ui/theme.slint` changes.

## Interface text

Written with the `ux-writing` skill and checked against
`openspec/specs/interface-copy/spec.md`.

Tray line, in the form of the existing
`Extension <id> didn't load, see dango.log`:

- `Theme <name> didn't load, see dango.log`

Schema descriptions, shown by the editor and in `docs/config.md`:

- `theme`: "The theme to use. One name always shows that theme. A table with
  `light` and `dark` follows the system. A name is `dark`, `light`, or a file
  in `themes` without `.toml`."
- `theme.light`: "The theme used when the system is light."
- `theme.dark`: "The theme used when the system is dark."
- theme file: "One theme. Every colour is required, as `#rrggbb` or
  `#rrggbbaa`. Save it as `themes/<name>.toml` and name it in `theme` in
  config.toml."
- reference headings: "Theme setting", "Theme per appearance", "Built-in
  themes".
- reference, under "Built-in themes": "`dark` and `light` need no file. To
  start your own theme, copy one of them into a file and change the colours."
- `chrome`: "Fill of the ActionBar."
- `surface`: "Fill of form controls."
- `popover`: "Fill of the SearchBar, the card, the action panel, and the
  notice."
- `raised`: "Fill of tiles, loading shapes, and progress tracks."
- `hover`: "Fill of the row, tile, or action under the pointer."
- `selected`: "Fill of the selected row, tile, or action."
- `selection`: "Fill behind selected text."
- `border`: "Lines and dividers."
- `input`: "Border of a form control."
- `foreground`: "Main text."
- `muted`: "Secondary text."
- `dim`: "Placeholder text."
- `accent`: "Focus borders, the loading sweep, and accent tags."
- `working`: "Status dot and progress fill while work runs."
- `blocked`: "Status dot when input is needed."
- `done`: "Status dot on success."
- `idle`: "Status dot of a queued step."
- `danger`: "Failures and destructive actions."
- `shadow`: "Shadow of the SearchBar, the card, and the action panel."

Log lines (`dango.log`), each on the `themes/<file>` it is about:

- `themes/nord.toml: file not found`
- `themes/nord.toml: line 4: <what the TOML parser reports, without the
  source line>`
- `themes/nord.toml: missing roles: hover, shadow`
- `themes/nord.toml: line 7: accent is not a colour, use #rrggbb or
  #rrggbbaa`

The role descriptions are checked against each role's use in `ui/` during
apply; a description that does not match the code is corrected there and
here.

## Risks / Trade-offs

- [std-widgets' `ScrollView` draws its scrollbar from the Fluent palette,
  which follows the operating system. With a static theme whose brightness is
  opposite to the system, the scrollbar can be in the other scheme] → Hand
  check on the machine at hand. If it looks wrong, open a GitHub issue; the
  fix (own scrollbar) is outside this change.
- [A new role later breaks every theme file] → Accepted in alpha. The error
  names the missing roles, and the reference shows the full built-in to copy
  from.
- [The recursive watch also gets every event under `extensions/` and
  `.schemas/`] → They are dropped by the path filter before the debounce. The
  JS watcher already pays the same cost.
- [`toml` error text quotes the source line] → Harmless for colours, but the
  log line uses the span's line only, through `config::line_of`, to keep one
  format with `auth.toml`.
- [A theme with poor contrast is unreadable] → Not checked. Removing the
  `theme` setting restores the built-ins.

## Migration Plan

None. No config uses `theme` today, and the built-in names are not stored
anywhere.
