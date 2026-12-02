# Design

## Context

See `proposal.md` for the motivation. What shapes the approach:

- `ui/theme.slint` holds one `Theme` global with two private presets and picks
  one by `Palette.color-scheme`. Every component reads `Theme.<role>`.
- Slint globals exist once per component instance. `LauncherWindow` and
  `NoticeWindow` are separate components (`src/slint_shell/mod.rs`), so each
  has its own `Theme`.
- `src/config/watch.rs` watches one named file, not a folder.
  `src/js/watch.rs` watches the extensions folder and is tied to extension
  folders.
- `UserFile` (`src/config/files.rs`) is a fixed list of single files; schema
  writing and the reference loop over `UserFile::ALL`.
- `TrayStatus` (`src/shell.rs`) has `problems` (startup, never cleared) and
  one `config_error` flag. A theme problem must clear when fixed.
- Six roles are read by no component: `canvas`, `background`,
  `accent-foreground`, `solid`, `solid-foreground`, `unknown`.
- `parse_color` in `src/slint_shell/render/grid.rs` is hand-rolled and takes
  `#rrggbb` only.

## Goals / Non-Goals

**Goals:**

- One place resolves the setting and the files into what the windows show, as
  a pure function that `cargo test` covers without a window.
- Built-in colours stay in one place.
- Reuse the config reload path and its error rules.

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
exposes them as `out` properties. It gains, per slot (light and dark), a
source and a colour set that Rust writes:

```
export enum ThemeMode   { system, light, dark }
export enum ThemeSource { builtin-light, builtin-dark, file }

in property <ThemeMode>   mode: system;
in property <ThemeSource> light-source: builtin-light;
in property <ThemeColors> light-file;
in property <ThemeSource> dark-source: builtin-dark;
in property <ThemeColors> dark-file;

out property <bool> dark: mode == dark
    || (mode == system && Palette.color-scheme == ColorScheme.dark);
```

`colors` picks the slot by `dark`, then the slot's source. `ThemeColors` is
exported so Rust can fill it. With nothing set, the launcher looks as it does
today, also in the slint-lsp preview.

The AGENTS.md rule "Rust never passes colour" becomes "Rust passes colour only
from a theme file".

*Rejected: built-ins as two TOML files in the repo, loaded like user themes.*
One loader for everything, and the reference could embed the files. But
`theme.slint` would need the same 38 colours again as defaults, or the
slint-lsp preview would have no colours.

*Rejected: Rust sets `Palette.color-scheme` to force a mode.* Slint documents
setting it to force a scheme. How to return to following the operating system
afterwards was not verified, and `Theme` needs its own property for the file
slots anyway.

### 2. A plain name is the table with both slots set

`theme = "nord"` resolves as `light = "nord"`, `dark = "nord"`,
`mode = system`. One code path, and the slot source `builtin-light` in the
dark slot covers `theme = "light"`. In config it is a serde untagged enum of a
string and a table.

### 3. One resolver in `src/config/themes.rs`

```
config.theme + config dir + last good per slot
        |
        v
resolve()  ->  ResolvedTheme { mode, light: Slot, dark: Slot }  +  problems
        |
        v
Shell::set_theme(&ResolvedTheme)   -> launcher Theme + notice Theme
TrayStatus.theme_problems          -> tray lines
```

- `Slot` is `BuiltinLight`, `BuiltinDark`, or `File(ThemeColors)`.
- `ThemeColors` is a Rust struct with the 19 roles, kebab-case, all required,
  deriving serde and schemars. Unknown keys are ignored at run time, as in
  every user file; the schema is closed.
- The resolver reads at most two files. It also checks whether
  `themes/dark.toml` or `themes/light.toml` exists, to report them.
- The last good colours per slot live in `Core`, next to the config. A slot
  whose file fails keeps them; with none it takes that slot's built-in.
- It runs at startup, in `apply_config_reload`, and when the themes folder
  changes.
- Errors are a typed enum (missing file, parse error with line, missing roles
  with their names, bad colour with role and line).

`Shell` gains `set_theme`. `SlintShell` writes the properties of decision 1 on
both windows; the recording fake keeps the value for `Core` tests.

*Rejected: a `UserFile::Theme` variant.* Every method of `UserFile` returns
one fixed path. A theme is many files. The theme schema's name and the folder
name are constants in `themes.rs`; `schema::write_all` and `reference` call
the theme parts after their `UserFile::ALL` loop.

### 4. The folder watch starts when the folder exists

`config/watch.rs` gets a folder variant that shares the debounce loop and
calls back on any event in `themes/`, with no content. The callback re-runs
the resolver on the main thread. The watch is started once: at startup if
`themes/` exists, otherwise by the first config reload that finds it. Dango
never creates the folder.

*Rejected: watching the config directory recursively.* It would also fire for
`.schemas` and `extensions`, which have their own handling.

*Rejected: creating `themes/` at startup so it can always be watched.* The
spec says Dango does not create it, in line with not creating `config.toml`.

### 5. Theme problems get their own tray slot

`TrayStatus` gains `theme_problems: Vec<String>`, replaced on every resolve
and listed with the other lines. `report_problem` is not used: it sets a flag
that a clean reload does not clear.

### 6. Colour parsing uses `hex_color`

Candidates checked on crates.io:

- `hex_color` 3.0.0: parses hexadecimal RGB and RGBA only. Chosen. The first
  task checks its parse functions in the vendored source and uses the ones
  that take exactly 6 and 8 digits.
- `csscolorparser` 0.9.2: a full CSS colour parser, with named colours and
  functional forms. The spec allows two hex forms only, and the schema pattern
  must accept exactly what the parser accepts. Limiting this crate to hex
  would need a pre-check that is the whole parser.

`grid.rs` uses the same crate's 6-digit parse in place of `parse_color`. Tiles
accept what they accepted before: the view protocol does not change.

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

Tray lines, in the form of the existing "Config file has an error, see
dango.log":

- `Theme "<name>" could not be loaded, see dango.log`
- `Theme file "<file>" is not used, see dango.log`

Schema descriptions, shown by the editor and in `docs/config.md`:

- `theme`: "The theme to use: one theme name, or a table that picks a theme
  for light and for dark. A name is `dark`, `light`, or a file in `themes`
  without `.toml`."
- `theme.mode`: "`system` follows the operating system. `light` and `dark`
  always use that side."
- `theme.light`: "The theme used when the appearance is light."
- `theme.dark`: "The theme used when the appearance is dark."
- theme file: "One theme. Every colour is required, as `#rrggbb` or
  `#rrggbbaa`."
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
- `themes/dark.toml: "dark" is a built-in theme, rename the file`

The role descriptions are checked against each role's use in `ui/` during
apply; a description that does not match the code is corrected there and
here.

## Risks / Trade-offs

- [std-widgets' `ScrollView` draws its scrollbar from the Fluent palette,
  which follows the operating system. With a forced mode or a file theme the
  scrollbar can be in the other scheme] → Hand check on the machine at hand
  with a mode opposite to the system. If it looks wrong, open a GitHub issue;
  the fix (own scrollbar, or forcing the palette) is outside this change.
- [A new role later breaks every theme file] → Accepted in alpha. The error
  names the missing roles, and the reference shows the full built-in to copy
  from.
- [The watch on `themes/` ends if the folder is deleted and made again] → The
  next `config.toml` save re-runs the resolver, which reads the files anyway.
  A re-armed watch is not built.
- [`toml` error text quotes the source line] → Harmless for colours, but the
  log line uses the span's line only, through `config::line_of`, to keep one
  format with `auth.toml`.
- [A theme with poor contrast is unreadable] → Not checked. Removing the
  `theme` setting restores the built-ins.

## Migration Plan

None. No config uses `theme` today, and the built-in names are not stored
anywhere.
