//! Watching the config file and applying edits live.
//!
//! The parent directory is watched rather than the file, because editors save
//! by writing a temp file and renaming over the target, which replaces the
//! file the OS was watching. Events are debounced so an editor's several writes
//! per save become one reload, and the app's own write is recognised and
//! ignored, the way the clipboard watcher ignores its own.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use notify::{RecursiveMode, Watcher};

const DEBOUNCE: Duration = Duration::from_millis(150);

/// Watches `path` and calls `apply` with the file's current text whenever it
/// changes, other than the app's own writes; the caller parses. A file still
/// missing after the debounce yields empty text, so deleting the file is a
/// change to the empty state. A read that fails otherwise is skipped.
/// Returns whether the watch started; the watcher lives on its own thread for
/// the life of the process.
pub fn watch(
    path: PathBuf,
    own_write: Arc<Mutex<Option<String>>>,
    apply: impl Fn(String) + Send + 'static,
) -> bool {
    let Some(dir) = path.parent().map(|p| p.to_path_buf()) else {
        return false;
    };
    let _ = std::fs::create_dir_all(&dir);

    let file_name = path.file_name().map(|n| n.to_owned());
    let (tx, rx) = std::sync::mpsc::channel();
    let mut watcher =
        match notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
            if let Ok(event) = result {
                if event
                    .paths
                    .iter()
                    .any(|p| p.file_name() == file_name.as_deref())
                {
                    let _ = tx.send(());
                }
            }
        }) {
            Ok(watcher) => watcher,
            Err(error) => {
                eprintln!("[dango] could not watch the config file: {error}");
                return false;
            }
        };

    if let Err(error) = watcher.watch(&dir, RecursiveMode::NonRecursive) {
        eprintln!("[dango] could not watch {}: {error}", dir.display());
        return false;
    }

    std::thread::spawn(move || {
        // Keep the watcher alive for the life of the thread; dropping it stops
        // the watch.
        let _watcher = watcher;
        while settled(&rx) {
            // A missing file reads as empty, which parses to the defaults, so
            // deleting the file returns everything to its defaults. Any other
            // read error, such as a sharing violation while an editor or a sync
            // tool holds the file, is skipped: the next event retries.
            let text = match std::fs::read_to_string(&path) {
                Ok(text) => text,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
                Err(_) => continue,
            };
            {
                let mut own = own_write.lock().unwrap();
                if own.as_deref() == Some(text.as_str()) {
                    // The app wrote this; consume the signal and do not react.
                    *own = None;
                    continue;
                }
            }
            apply(text);
        }
    });
    true
}

/// Waits for a change, then for the burst of events one save produces to end.
/// False once the watcher is gone.
fn settled(rx: &Receiver<()>) -> bool {
    if rx.recv().is_err() {
        return false;
    }
    std::thread::sleep(DEBOUNCE);
    while rx.try_recv().is_ok() {}
    true
}

/// Calls `apply` once per burst of changes under `folder` in `dir`. `dir` is
/// watched, not the folder, so the folder may be made, removed, or made again
/// while Dango runs. Returns whether the watch started.
pub fn watch_folder(dir: PathBuf, folder: &'static str, apply: impl Fn() + Send + 'static) -> bool {
    let _ = std::fs::create_dir_all(&dir);
    // Events carry real paths, so a symlinked config directory is resolved
    // before paths are compared with it.
    let dir = dir.canonicalize().unwrap_or(dir);

    let root = dir.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let watcher = notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
        if let Ok(event) = result {
            if event.paths.iter().any(|path| is_under(&root, folder, path)) {
                let _ = tx.send(());
            }
        }
    });
    let mut watcher = match watcher {
        Ok(watcher) => watcher,
        Err(error) => {
            eprintln!("[dango] could not watch the {folder} folder: {error}");
            return false;
        }
    };
    if let Err(error) = watcher.watch(&dir, RecursiveMode::Recursive) {
        eprintln!("[dango] could not watch {}: {error}", dir.display());
        return false;
    }

    std::thread::spawn(move || {
        let _watcher = watcher;
        while settled(&rx) {
            apply();
        }
    });
    true
}

fn is_under(root: &Path, folder: &str, path: &Path) -> bool {
    path.strip_prefix(root)
        .ok()
        .and_then(|relative| relative.components().next())
        .is_some_and(|first| first.as_os_str() == folder)
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{channel, Receiver};

    use super::*;

    const WAIT: Duration = Duration::from_secs(10);
    const QUIET: Duration = Duration::from_millis(600);

    fn watched() -> (tempfile::TempDir, Receiver<()>) {
        let dir = tempfile::tempdir().unwrap();
        let (tx, rx) = channel();
        assert!(watch_folder(
            dir.path().to_path_buf(),
            "themes",
            move || {
                let _ = tx.send(());
            }
        ));
        (dir, rx)
    }

    #[test]
    fn a_path_is_under_the_folder_by_its_first_component() {
        let root = Path::new("/c");
        assert!(is_under(root, "themes", Path::new("/c/themes")));
        assert!(is_under(root, "themes", Path::new("/c/themes/nord.toml")));
        assert!(!is_under(root, "themes", Path::new("/c/config.toml")));
        assert!(!is_under(
            root,
            "themes",
            Path::new("/c/extensions/themes/a.js")
        ));
        assert!(!is_under(root, "themes", Path::new("/d/themes/nord.toml")));
    }

    #[test]
    fn a_save_under_themes_calls_back_once() {
        let (dir, rx) = watched();
        let folder = dir.path().join("themes");
        std::fs::create_dir(&folder).unwrap();
        rx.recv_timeout(WAIT).expect("the folder being made");
        while rx.recv_timeout(QUIET).is_ok() {}

        std::fs::write(folder.join("nord.toml"), "a = 1").unwrap();
        std::fs::write(folder.join("nord.toml"), "a = 2").unwrap();
        rx.recv_timeout(WAIT).expect("the save");
        assert!(rx.recv_timeout(QUIET).is_err(), "one burst, one call");
    }

    #[test]
    fn a_theme_made_without_a_folder_calls_back() {
        let (dir, rx) = watched();
        let folder = dir.path().join("themes");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("nord.toml"), "a = 1").unwrap();
        rx.recv_timeout(WAIT).expect("the new theme");
    }

    #[test]
    fn a_save_outside_themes_does_not_call_back() {
        let (dir, rx) = watched();
        std::fs::write(dir.path().join("config.toml"), "a = 1").unwrap();
        std::fs::create_dir(dir.path().join("extensions")).unwrap();
        std::fs::write(dir.path().join("extensions").join("x.js"), "1").unwrap();
        assert!(rx.recv_timeout(QUIET).is_err());
    }
}
