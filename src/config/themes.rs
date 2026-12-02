//! Themes: the `theme` setting, the theme files in `themes/`, and how the two
//! resolve to the colours the windows show.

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

#[cfg(test)]
mod tests {
    use super::*;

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
}
