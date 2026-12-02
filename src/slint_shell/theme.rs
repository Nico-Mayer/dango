//! Writes the resolved theme into a window's `Theme` global.

use slint::Color;

use super::generated::{Theme, ThemeColors as SlintColors};
use crate::config::themes::{ResolvedTheme, Rgba, Slot, ThemeColors};

pub fn apply(theme: &Theme<'_>, resolved: &ResolvedTheme) {
    let colors = |slot: Slot| match slot {
        Slot::BuiltinLight => theme.get_builtin_light(),
        Slot::BuiltinDark => theme.get_builtin_dark(),
        Slot::File(colors) => to_slint(&colors),
    };
    theme.set_light_colors(colors(resolved.light));
    theme.set_dark_colors(colors(resolved.dark));
}

fn color(rgba: Rgba) -> Color {
    Color::from_argb_u8(rgba.a, rgba.r, rgba.g, rgba.b)
}

#[cfg(test)]
fn rgba(color: Color) -> Rgba {
    Rgba {
        r: color.red(),
        g: color.green(),
        b: color.blue(),
        a: color.alpha(),
    }
}

macro_rules! convert {
    ($($role:ident)*) => {
        fn to_slint(colors: &ThemeColors) -> SlintColors {
            SlintColors { $($role: color(colors.$role),)* }
        }

        #[cfg(test)]
        pub fn from_slint(colors: &SlintColors) -> ThemeColors {
            ThemeColors { $($role: rgba(colors.$role),)* }
        }
    };
}

convert!(
    chrome surface popover raised hover selected selection border input foreground muted dim
    accent working blocked done idle danger shadow
);
