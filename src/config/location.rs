//! Where the config directory is.
//!
//! A fixed `~/.config/dango/` on both platforms, chosen over the OS-native
//! config dir because the point is a predictable, git-managed path a person can
//! symlink and commit. `$DANGO_CONFIG_DIR` overrides it for anyone who keeps
//! their dotfiles elsewhere. A sandbox (`$DANGO_SANDBOX`) wins over both.

use std::path::{Path, PathBuf};

pub const CONFIG_DIR_ENV: &str = "DANGO_CONFIG_DIR";

/// The directory the config file lives in, honouring `$DANGO_SANDBOX` and
/// `$DANGO_CONFIG_DIR`.
pub fn config_dir() -> PathBuf {
    resolve(
        crate::sandbox::dir(),
        std::env::var_os(CONFIG_DIR_ENV).map(PathBuf::from),
        home(),
    )
}

fn resolve(sandbox: Option<&Path>, override_dir: Option<PathBuf>, home: PathBuf) -> PathBuf {
    if let Some(sandbox) = sandbox {
        return crate::sandbox::config_dir(sandbox);
    }
    override_dir.unwrap_or_else(|| home.join(".config").join("dango"))
}

fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_dot_config_dango() {
        let dir = resolve(None, None, PathBuf::from("/home/nico"));
        assert_eq!(dir, PathBuf::from("/home/nico/.config/dango"));
    }

    #[test]
    fn the_override_wins() {
        let dir = resolve(
            None,
            Some(PathBuf::from("/somewhere/else")),
            PathBuf::from("/home/nico"),
        );
        assert_eq!(dir, PathBuf::from("/somewhere/else"));
    }

    #[test]
    fn the_sandbox_wins_over_the_override() {
        let dir = resolve(
            Some(Path::new("/box")),
            Some(PathBuf::from("/somewhere/else")),
            PathBuf::from("/home/nico"),
        );
        assert_eq!(dir, PathBuf::from("/box/config"));
    }
}
