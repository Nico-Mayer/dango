//! `$DANGO_SANDBOX` puts one instance's config, data, and cache in a folder of
//! its own and gives it its own single-instance identity, so a test build runs
//! beside the user's Dango without touching its files.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const ENV: &str = "DANGO_SANDBOX";

/// The sandbox folder, read once. Canonical, so two spellings of one folder
/// share an identity.
pub fn dir() -> Option<&'static Path> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = PathBuf::from(std::env::var_os(ENV).filter(|value| !value.is_empty())?);
        let _ = std::fs::create_dir_all(&dir);
        // `std` gives `\\?\C:\...` on Windows, which cmd.exe refuses as a
        // working folder, and the agent CLI runs in the cache dir.
        Some(dunce::canonicalize(&dir).unwrap_or(dir))
    })
    .as_deref()
}

pub fn active() -> bool {
    dir().is_some()
}

pub fn config_dir(sandbox: &Path) -> PathBuf {
    sandbox.join("config")
}

pub fn data_dir(sandbox: &Path) -> PathBuf {
    sandbox.join("data")
}

pub fn cache_dir(sandbox: &Path) -> PathBuf {
    sandbox.join("cache")
}

/// The single-instance name. `DefaultHasher::new` uses fixed keys, and every
/// launch that must agree on a name runs the same build.
pub fn instance_name(identifier: &str, sandbox: Option<&Path>) -> String {
    let Some(sandbox) = sandbox else {
        return identifier.to_owned();
    };
    let mut hasher = DefaultHasher::new();
    sandbox.hash(&mut hasher);
    format!("{identifier}.sandbox-{:016x}", hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_sit_inside_the_sandbox() {
        let sandbox = Path::new("/tmp/box");
        assert_eq!(config_dir(sandbox), sandbox.join("config"));
        assert_eq!(data_dir(sandbox), sandbox.join("data"));
        assert_eq!(cache_dir(sandbox), sandbox.join("cache"));
    }

    #[test]
    fn no_sandbox_keeps_the_identifier() {
        assert_eq!(
            instance_name("com.nimayer.dango", None),
            "com.nimayer.dango"
        );
    }

    #[test]
    fn a_sandbox_name_is_stable_and_distinct() {
        let one = instance_name("com.nimayer.dango", Some(Path::new("/tmp/one")));
        assert_eq!(
            one,
            instance_name("com.nimayer.dango", Some(Path::new("/tmp/one")))
        );
        assert_ne!(
            one,
            instance_name("com.nimayer.dango", Some(Path::new("/tmp/two")))
        );
        assert_ne!(one, "com.nimayer.dango");
        assert!(one.starts_with("com.nimayer.dango.sandbox-"));
    }
}
