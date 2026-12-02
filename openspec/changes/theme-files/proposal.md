# Proposal

## Why

The launcher has two fixed themes and always follows the operating system. The
author wants to choose the colours: use one theme always, or pick which theme
shows in light and in dark, with themes written as files, the way Zed does it.

## What Changes

- A top-level `theme` setting in `config.toml` with two shapes. Static:
  `theme = "nord"` always shows one theme. Dynamic: `[theme]` with `light` and
  `dark` follows the operating system and names a theme for each side. There
  is no `mode` key as in Zed: a forced side is the static form.
- Themes are files: `themes/<id>.toml` in the config directory, one theme per
  file, the id is the file name. A theme file gives every colour role. There is
  no partial theme and no inheritance.
- **BREAKING**: the built-in themes are renamed from Graphite and Paper to
  `dark` and `light`. Both names are reserved: a file with either name is
  never loaded.
- **BREAKING**: six colour roles no component uses are removed from the
  theme: `canvas`, `background`, `accent-foreground`, `solid`,
  `solid-foreground`, and `unknown`. 19 roles remain.
- A theme file edit, and a `theme` setting edit, apply without a restart.
- A missing or invalid theme never stops Dango: it keeps the last good colours
  or the built-in theme, and reports the problem in the log and the tray.
- One JSON Schema for theme files, and a theme section in `docs/config.md`
  that shows both built-in themes as full files to copy.
- The `design-system` rule that forbids theme files is removed.

## Non-goals

- No theme picker, command, or preview in the launcher. Config only.
- No partial themes, no `appearance` key, no theme that extends another.
- No `mode` key and no problem report for a file named `dark.toml` or
  `light.toml`.
- No theming of sizes, radii, spacing, or type faces. Colour roles only.
- No bundled themes beyond `dark` and `light`.
- No change to the colour forms the view protocol takes for tiles.
- No per-extension or per-view themes.
- No import of theme files from Zed or other tools.

## Platforms

Windows and macOS, same behaviour. Only the dynamic form and the default read an OS
value, the way the launcher does today.

## Capabilities

### New Capabilities

- `themes`: which theme the launcher and the notice show, the `theme` setting,
  theme files, the two built-in themes, live edits, and how a bad theme is
  reported.

### Modified Capabilities

- `design-system`: the requirement that the theme follows the operating system
  and bans theme files moves to `themes`; the colour requirement no longer
  speaks of exactly two themes.
- `config-files`: `themes/*.toml` become user files; they share one schema;
  they are user-owned, watched, and the one place where a left-out key is an
  error.
- `configuration`: `theme` joins the reserved top-level names.
- `config-schema`: the config schema accepts both `theme` shapes, a theme
  schema exists, and the settings reference has a theme section.
- `notice`: its colours come from the theme `themes` selects, not only from
  the operating system's appearance.

## Impact

- `ui/theme.slint`: presets renamed, the theme takes a light and a dark colour set
  from Rust.
- `src/config/`: the `theme` setting, theme file loading, schema, reference,
  a watch on `themes/`.
- `src/shell.rs`, `src/slint_shell/`, `src/app/`: a way to hand the resolved
  theme to the launcher and notice windows; a tray line for theme problems.
- `src/slint_shell/render/grid.rs`: the hand-rolled colour parser gives way to
  a crate, with no change in what tiles accept.
- New dependency: one hex colour crate (see design).
- `AGENTS.md`: the theme paragraph and the "Rust never passes colour" rule.
- `docs/config.md`, `README.md`: theme setting and theme files.
- No change to the extension manifest or the view protocol.
