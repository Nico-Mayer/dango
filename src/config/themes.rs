//! Themes: the `theme` setting, the theme files in `themes/`, and how the two
//! resolve to the colours the windows show.

use std::path::Path;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::line_of;

pub const FOLDER: &str = "themes";
pub const SCHEMA_FILE: &str = "theme.schema.json";
const LIGHT: &str = "light";
const DARK: &str = "dark";

/// The theme to use. One name always shows that theme. A table with `light`
/// and `dark` follows the system. A name is `dark`, `light`, or a file in
/// `themes` without `.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum ThemeSetting {
    Name(String),
    PerAppearance(ThemeTable),
}

/// A theme for each appearance of the system.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ThemeTable {
    /// The theme used when the system is light.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<String>,
    /// The theme used when the system is dark.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dark: Option<String>,
}

/// What the theme schema accepts for a colour. `parse_color` accepts the same.
pub const COLOR_PATTERN: &str = "^#([0-9a-fA-F]{6}|[0-9a-fA-F]{8})$";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

/// `#rrggbb`.
pub fn parse_rgb(text: &str) -> Option<Rgba> {
    (text.len() == 7).then(|| parse_color(text)).flatten()
}

/// `#rrggbb` or `#rrggbbaa`.
pub fn parse_color(text: &str) -> Option<Rgba> {
    let hex = text.strip_prefix('#')?;
    // `from_str_radix` alone would also take a sign.
    if !matches!(hex.len(), 6 | 8) || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
    Some(Rgba {
        r: byte(0)?,
        g: byte(2)?,
        b: byte(4)?,
        a: if hex.len() == 8 { byte(6)? } else { 0xff },
    })
}

macro_rules! roles {
    ($($field:ident $name:literal $description:literal,)*) => {
        /// The colours of one theme, one per role.
        #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
        pub struct ThemeColors {
            $(pub $field: Rgba,)*
        }

        #[derive(Deserialize)]
        struct RawTheme {
            $(#[serde(default, rename = $name)] $field: Option<toml::Spanned<String>>,)*
        }

        /// Every role's key in a theme file and what it colours.
        pub const ROLES: &[(&str, &str)] = &[$(($name, $description),)*];

        impl ThemeColors {
            /// Each role's key and colour, in the order of `ROLES`.
            pub fn roles(&self) -> Vec<(&'static str, Rgba)> {
                vec![$(($name, self.$field),)*]
            }

            fn from_raw(raw: RawTheme, text: &str) -> Result<Self, ThemeError> {
                let mut colors = ThemeColors::default();
                let mut missing = Vec::new();
                $(match raw.$field {
                    Some(value) => {
                        colors.$field = parse_color(value.get_ref()).ok_or_else(|| {
                            ThemeError::Color {
                                role: $name,
                                line: line_of(text, Some(value.span())),
                            }
                        })?;
                    }
                    None => missing.push($name),
                })*
                if missing.is_empty() {
                    Ok(colors)
                } else {
                    Err(ThemeError::Missing(missing))
                }
            }
        }
    };
}

roles! {
    chrome "chrome" "Fill of the ActionBar.",
    surface "surface" "Fill of form controls.",
    popover "popover" "Fill of the SearchBar, the card, the action panel, and the notice.",
    raised "raised" "Fill of tiles, loading shapes, and progress tracks.",
    hover "hover" "Fill of the row, tile, or action under the pointer.",
    selected "selected" "Fill of the selected row, tile, or action.",
    selection "selection" "Fill behind selected text.",
    border "border" "Lines and dividers.",
    input "input" "Border of a form control.",
    foreground "foreground" "Main text.",
    muted "muted" "Secondary text.",
    dim "dim" "Placeholder text.",
    accent "accent" "Focus borders, the loading sweep, and accent tags.",
    working "working" "Status dot and progress fill while work runs.",
    blocked "blocked" "Status dot when input is needed.",
    done "done" "Status dot on success.",
    idle "idle" "Status dot of a queued step.",
    danger "danger" "Failures and destructive actions.",
    shadow "shadow" "Shadow of the SearchBar, the card, and the action panel.",
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ThemeError {
    #[error("file not found")]
    NotFound,
    #[error("could not be read: {0}")]
    Read(String),
    #[error("line {line}: {message}")]
    Parse { line: usize, message: String },
    #[error("missing roles: {}", .0.join(", "))]
    Missing(Vec<&'static str>),
    #[error("line {line}: {role} is not a colour, use #rrggbb or #rrggbbaa")]
    Color { role: &'static str, line: usize },
}

impl ThemeColors {
    pub fn parse(text: &str) -> Result<Self, ThemeError> {
        // The message without the quoted source line, as for `auth.toml`.
        let raw: RawTheme = toml::from_str(text).map_err(|error| ThemeError::Parse {
            line: line_of(text, error.span()),
            message: error.message().to_string(),
        })?;
        Self::from_raw(raw, text)
    }

    pub fn load(path: &Path) -> Result<Self, ThemeError> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::parse(&text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(ThemeError::NotFound),
            Err(error) => Err(ThemeError::Read(error.to_string())),
        }
    }
}

/// The theme as a file the user can save: the schema header, then every role.
pub fn to_toml(colors: &ThemeColors) -> String {
    let mut text = format!("#:schema ../.schemas/{SCHEMA_FILE}\n");
    for (role, color) in colors.roles() {
        let Rgba { r, g, b, a } = color;
        text.push_str(&format!("{role} = \"#{r:02x}{g:02x}{b:02x}"));
        if a != 0xff {
            text.push_str(&format!("{a:02x}"));
        }
        text.push_str("\"\n");
    }
    text
}

/// What one appearance shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    BuiltinLight,
    BuiltinDark,
    File(ThemeColors),
}

/// What the windows show: one slot while the system is light, one while dark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedTheme {
    pub light: Slot,
    pub dark: Slot,
}

impl Default for ResolvedTheme {
    fn default() -> Self {
        ResolvedTheme {
            light: Slot::BuiltinLight,
            dark: Slot::BuiltinDark,
        }
    }
}

/// A theme the setting names that didn't load.
#[derive(Debug, PartialEq, Eq)]
pub struct Problem {
    pub name: String,
    pub error: ThemeError,
}

impl Problem {
    pub fn log_line(&self) -> String {
        format!("{FOLDER}/{}.toml: {}", self.name, self.error)
    }
}

/// The tray line for a theme that didn't load.
pub fn problem_line(name: &str) -> String {
    format!("Theme {name} didn't load, see dango.log")
}

/// Turns the setting into what to show, reading the theme files it names from
/// `dir`. A slot whose theme doesn't load keeps what `previous` had there.
pub fn resolve(
    setting: Option<&ThemeSetting>,
    dir: &Path,
    previous: &ResolvedTheme,
) -> (ResolvedTheme, Vec<Problem>) {
    let (light, dark) = match setting {
        None => (LIGHT, DARK),
        Some(ThemeSetting::Name(name)) => (name.as_str(), name.as_str()),
        Some(ThemeSetting::PerAppearance(table)) => (
            table.light.as_deref().unwrap_or(LIGHT),
            table.dark.as_deref().unwrap_or(DARK),
        ),
    };
    let mut problems = Vec::new();
    let mut failed = |name: &str, error| {
        problems.push(Problem {
            name: name.to_string(),
            error,
        })
    };
    let light_slot = slot(light, dir);
    let resolved = if dark == light {
        ResolvedTheme {
            light: light_slot.as_ref().copied().unwrap_or(previous.light),
            dark: light_slot.as_ref().copied().unwrap_or(previous.dark),
        }
    } else {
        ResolvedTheme {
            light: light_slot.as_ref().copied().unwrap_or(previous.light),
            dark: slot(dark, dir).unwrap_or_else(|error| {
                failed(dark, error);
                previous.dark
            }),
        }
    };
    if let Err(error) = light_slot {
        failed(light, error);
    }
    (resolved, problems)
}

fn slot(name: &str, dir: &Path) -> Result<Slot, ThemeError> {
    // The file systems of both platforms ignore case, so `Dark` would
    // otherwise open `dark.toml`.
    if name.eq_ignore_ascii_case(LIGHT) {
        return Ok(Slot::BuiltinLight);
    }
    if name.eq_ignore_ascii_case(DARK) {
        return Ok(Slot::BuiltinDark);
    }
    let file = format!("{name}.toml");
    // A name is a file in the folder, never a path out of it: `C:x` would
    // replace the whole path on Windows.
    if Path::new(&file).file_name() != Some(std::ffi::OsStr::new(&file)) {
        return Err(ThemeError::NotFound);
    }
    ThemeColors::load(&dir.join(FOLDER).join(file)).map(Slot::File)
}

/// A theme file with every role but those in `skip`, for tests.
#[cfg(test)]
pub(crate) fn theme_text(skip: &[&str]) -> String {
    ROLES
        .iter()
        .filter(|(name, _)| !skip.contains(name))
        .map(|(name, _)| format!("{name} = \"#102030\"\n"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEX: &str = "#102030";

    fn full() -> ThemeColors {
        ThemeColors::parse(&theme_text(&[])).unwrap()
    }

    fn dir_with(themes: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        if !themes.is_empty() {
            std::fs::create_dir(dir.path().join(FOLDER)).unwrap();
        }
        for (name, text) in themes {
            std::fs::write(dir.path().join(FOLDER).join(format!("{name}.toml")), text).unwrap();
        }
        dir
    }

    fn table(light: Option<&str>, dark: Option<&str>) -> ThemeSetting {
        ThemeSetting::PerAppearance(ThemeTable {
            light: light.map(str::to_string),
            dark: dark.map(str::to_string),
        })
    }

    fn name(name: &str) -> ThemeSetting {
        ThemeSetting::Name(name.to_string())
    }

    #[test]
    fn a_colour_is_six_or_eight_hex_digits() {
        assert_eq!(
            parse_color("#1f2024"),
            Some(Rgba {
                r: 0x1f,
                g: 0x20,
                b: 0x24,
                a: 0xff
            })
        );
        assert_eq!(
            parse_color("#ffffff0d"),
            Some(Rgba {
                r: 0xff,
                g: 0xff,
                b: 0xff,
                a: 0x0d
            })
        );
        assert_eq!(parse_color("#1F2024"), parse_color("#1f2024"));
        for bad in [
            "#12345",
            "#f00",
            "#f00f",
            "blue",
            "#gggggg",
            "1f2024",
            "#+12345",
            "#1f2024é",
        ] {
            assert_eq!(parse_color(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_complete_theme_loads() {
        let colors = full();
        assert_eq!(ROLES.len(), 19);
        assert!(colors
            .roles()
            .iter()
            .all(|(_, color)| Some(*color) == parse_color(HEX)));
    }

    #[test]
    fn a_printed_theme_loads_back() {
        let mut colors = full();
        colors.hover.a = 0x0d;
        let text = to_toml(&colors);
        assert!(text.starts_with("#:schema ../.schemas/theme.schema.json\nchrome = \"#102030\"\n"));
        assert!(text.contains("hover = \"#1020300d\"\n"));
        assert_eq!(ThemeColors::parse(&text), Ok(colors));
    }

    #[test]
    fn every_missing_role_is_named() {
        let error = ThemeColors::parse(&theme_text(&["hover", "shadow"])).unwrap_err();
        assert_eq!(error, ThemeError::Missing(vec!["hover", "shadow"]));
        assert_eq!(error.to_string(), "missing roles: hover, shadow");
    }

    #[test]
    fn a_bad_colour_names_its_role_and_line() {
        let text = theme_text(&[]).replace("surface = \"#102030\"", "surface = \"blue\"");
        let error = ThemeColors::parse(&text).unwrap_err();
        assert_eq!(
            error,
            ThemeError::Color {
                role: "surface",
                line: 2
            }
        );
        assert_eq!(
            error.to_string(),
            "line 2: surface is not a colour, use #rrggbb or #rrggbbaa"
        );
    }

    #[test]
    fn a_parse_error_reports_the_line_without_the_source() {
        let text = "chrome = \"#102030\"\nsurface = = oops\n";
        let error = ThemeColors::parse(text).unwrap_err();
        let ThemeError::Parse { line, message } = &error else {
            panic!("{error:?}");
        };
        assert_eq!(*line, 2);
        assert!(!message.contains("oops"), "{message}");
        assert!(!error.to_string().contains('\n'));
    }

    #[test]
    fn a_role_of_the_wrong_type_is_a_parse_error() {
        let text = theme_text(&["shadow"]) + "shadow = 3\n";
        assert!(matches!(
            ThemeColors::parse(&text),
            Err(ThemeError::Parse { line: 19, .. })
        ));
    }

    #[test]
    fn an_unknown_key_is_ignored() {
        let text = theme_text(&[]) + "acent = \"#000000\"\n";
        assert_eq!(ThemeColors::parse(&text), Ok(full()));
    }

    #[test]
    fn a_version_is_allowed() {
        let text = format!("version = 1\n{}", theme_text(&[]));
        assert_eq!(ThemeColors::parse(&text), Ok(full()));
    }

    #[test]
    fn no_setting_gives_the_built_ins() {
        let dir = dir_with(&[]);
        let (resolved, problems) = resolve(None, dir.path(), &ResolvedTheme::default());
        assert_eq!(resolved, ResolvedTheme::default());
        assert!(problems.is_empty());
    }

    #[test]
    fn a_name_fills_both_slots() {
        let dir = dir_with(&[("nord", &theme_text(&[]))]);
        let (resolved, problems) =
            resolve(Some(&name("nord")), dir.path(), &ResolvedTheme::default());
        assert_eq!(resolved.light, Slot::File(full()));
        assert_eq!(resolved.dark, Slot::File(full()));
        assert!(problems.is_empty());
    }

    #[test]
    fn light_by_name_fills_the_dark_slot_with_the_built_in_light() {
        let dir = dir_with(&[]);
        let (resolved, _) = resolve(Some(&name("light")), dir.path(), &ResolvedTheme::default());
        assert_eq!(resolved.light, Slot::BuiltinLight);
        assert_eq!(resolved.dark, Slot::BuiltinLight);
    }

    #[test]
    fn a_left_out_key_takes_the_built_in() {
        let dir = dir_with(&[("nord", &theme_text(&[]))]);
        let (resolved, problems) = resolve(
            Some(&table(None, Some("nord"))),
            dir.path(),
            &ResolvedTheme::default(),
        );
        assert_eq!(resolved.light, Slot::BuiltinLight);
        assert_eq!(resolved.dark, Slot::File(full()));
        assert!(problems.is_empty());
    }

    #[test]
    fn a_missing_file_falls_back_to_the_built_in() {
        let dir = dir_with(&[]);
        let (resolved, problems) =
            resolve(Some(&name("nord")), dir.path(), &ResolvedTheme::default());
        assert_eq!(resolved, ResolvedTheme::default());
        assert_eq!(
            problems,
            vec![Problem {
                name: "nord".into(),
                error: ThemeError::NotFound
            }]
        );
        assert_eq!(problems[0].log_line(), "themes/nord.toml: file not found");
        assert_eq!(
            problem_line("nord"),
            "Theme nord didn't load, see dango.log"
        );
    }

    #[test]
    fn a_broken_file_keeps_the_last_good_colours() {
        let dir = dir_with(&[("nord", &theme_text(&[]))]);
        let (good, _) = resolve(Some(&name("nord")), dir.path(), &ResolvedTheme::default());
        std::fs::write(
            dir.path().join(FOLDER).join("nord.toml"),
            theme_text(&["hover"]),
        )
        .unwrap();
        let (resolved, problems) = resolve(Some(&name("nord")), dir.path(), &good);
        assert_eq!(resolved, good);
        assert_eq!(problems.len(), 1);
        assert_eq!(
            problems[0].log_line(),
            "themes/nord.toml: missing roles: hover"
        );
    }

    #[test]
    fn only_the_broken_side_falls_back() {
        let dir = dir_with(&[("latte", &theme_text(&[])), ("nord", "nope = = 1")]);
        let (resolved, problems) = resolve(
            Some(&table(Some("latte"), Some("nord"))),
            dir.path(),
            &ResolvedTheme::default(),
        );
        assert_eq!(resolved.light, Slot::File(full()));
        assert_eq!(resolved.dark, Slot::BuiltinDark);
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].name, "nord");
    }

    #[test]
    fn a_file_named_dark_is_not_loaded() {
        let dir = dir_with(&[("dark", &theme_text(&[])), ("light", "nope = = 1")]);
        let (resolved, problems) =
            resolve(Some(&name("dark")), dir.path(), &ResolvedTheme::default());
        assert_eq!(resolved.light, Slot::BuiltinDark);
        assert_eq!(resolved.dark, Slot::BuiltinDark);
        assert!(problems.is_empty());

        let (resolved, problems) = resolve(
            Some(&table(Some("Light"), Some("DARK"))),
            dir.path(),
            &ResolvedTheme::default(),
        );
        assert_eq!(resolved, ResolvedTheme::default());
        assert!(problems.is_empty());
    }

    #[test]
    fn a_name_in_both_slots_is_reported_once() {
        let dir = dir_with(&[]);
        let (_, problems) = resolve(
            Some(&table(Some("nord"), Some("nord"))),
            dir.path(),
            &ResolvedTheme::default(),
        );
        assert_eq!(problems.len(), 1);
    }

    #[test]
    fn an_unnamed_broken_file_is_not_reported() {
        let dir = dir_with(&[("draft", "nope = = 1")]);
        let (resolved, problems) = resolve(None, dir.path(), &ResolvedTheme::default());
        assert_eq!(resolved, ResolvedTheme::default());
        assert!(problems.is_empty());
    }

    #[test]
    fn no_themes_folder_is_not_created() {
        let dir = dir_with(&[]);
        resolve(Some(&name("nord")), dir.path(), &ResolvedTheme::default());
        assert!(!dir.path().join(FOLDER).exists());
    }

    #[test]
    fn a_name_is_never_a_path() {
        let dir = dir_with(&[]);
        std::fs::write(dir.path().join("out.toml"), theme_text(&[])).unwrap();
        std::fs::create_dir(dir.path().join(FOLDER)).unwrap();
        for path in ["../out", "..\\out", "C:out", "sub/out"] {
            let (resolved, problems) =
                resolve(Some(&name(path)), dir.path(), &ResolvedTheme::default());
            assert_eq!(resolved, ResolvedTheme::default(), "{path}");
            assert_eq!(problems[0].error, ThemeError::NotFound, "{path}");
        }
    }
}
