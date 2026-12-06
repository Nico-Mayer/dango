//! Builds, starts, and stops this checkout's Dango debug build, always in a
//! sandbox reset from the fixture, so it runs beside an installed Dango.

use std::fs::File;
use std::io;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use tokio::process::{Child, Command};

const SANDBOX_ENV: &str = "DANGO_SANDBOX";
/// A show request hands over to the running sandbox and exits at once.
const SHOW_EXIT: std::time::Duration = std::time::Duration::from_secs(5);

#[derive(Clone)]
pub struct Checkout {
    pub root: PathBuf,
    pub log: PathBuf,
}

impl Checkout {
    /// The checkout the session runs in. One build of this server serves
    /// every worktree, so the root comes from the working directory, not from
    /// where the server was compiled.
    pub fn new() -> Self {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let root = find_root(&cwd).unwrap_or(cwd);
        let log = root.join("target").join("dango-ui-mcp.log");
        Self { root, log }
    }

    fn exe(&self) -> PathBuf {
        self.root
            .join("target")
            .join("debug")
            .join(format!("dango{}", std::env::consts::EXE_SUFFIX))
    }

    pub fn sandbox(&self) -> PathBuf {
        self.root.join("target").join("dango-sandbox")
    }

    fn fixture(&self) -> PathBuf {
        self.root.join("tools").join("dango-ui-mcp").join("fixture")
    }

    /// Starts each run from the fixture's config with no data. The icon and
    /// favicon caches stay, so a restart doesn't extract every icon again;
    /// clipboard images go with the database that names them.
    pub fn reset_sandbox(&self) -> io::Result<()> {
        reset(&self.fixture(), &self.sandbox())
    }

    fn command(&self, program: impl AsRef<std::ffi::OsStr>, log: &File) -> io::Result<Command> {
        let mut command = Command::new(program);
        command
            .current_dir(&self.root)
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log.try_clone()?)
            // Set for this server's own build by the mise task; the app
            // builds into the checkout's `target/`.
            .env_remove("CARGO_TARGET_DIR");
        #[cfg(windows)]
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        Ok(command)
    }

    /// Builds with the Slint MCP server compiled in. The build log replaces
    /// the previous one.
    pub async fn build(&self) -> Result<(), String> {
        let log = std::fs::create_dir_all(self.root.join("target"))
            .and_then(|()| File::create(&self.log))
            .map_err(|error| format!("Couldn't write {}: {error}", self.log.display()))?;
        let status = self
            .command("cargo", &log)
            .and_then(|mut command| {
                command.args(["build", "--features", "slint/mcp"]);
                command.spawn()
            })
            .map_err(|error| format!("Couldn't start `cargo build`: {error}"))?
            .wait()
            .await
            .map_err(|error| format!("`cargo build` failed: {error}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!(
                "The build failed ({status}).\n\n{}",
                self.log_tail(30)
            ))
        }
    }

    pub fn spawn(&self, port: u16) -> io::Result<Child> {
        let log = File::options().append(true).create(true).open(&self.log)?;
        let mut command = self.command(self.exe(), &log)?;
        command
            .env(SANDBOX_ENV, self.sandbox())
            .env("SLINT_MCP_PORT", port.to_string());
        command.spawn()
    }

    /// Dango opens its database only after taking the instance lock. A show
    /// request sent before that can take the lock itself, and the spawned
    /// build exits: macOS can hold a fresh debug exe back longer than one
    /// poll before `main` runs.
    pub fn holds_instance(&self) -> bool {
        self.sandbox().join("data").join("dango.sqlite").exists()
    }

    /// Starts the exe again in the same sandbox. Dango's single instance
    /// hands that to the running one, which shows the launcher.
    pub fn show(&self) -> io::Result<()> {
        let mut command = std::process::Command::new(self.exe());
        command
            .current_dir(&self.root)
            .env(SANDBOX_ENV, self.sandbox())
            .env_remove("SLINT_MCP_PORT")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let mut show = command.spawn()?;
        let started = std::time::Instant::now();
        while started.elapsed() < SHOW_EXIT {
            if show.try_wait()?.is_some() {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        // It found no running sandbox and became the instance itself.
        let _ = show.kill();
        let _ = show.wait();
        Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "the show request started a second Dango instead",
        ))
    }

    /// Kills every process running this checkout's debug build, however it
    /// was started, and waits until they are gone. Never touches an installed
    /// Dango. Returns how many it stopped.
    pub fn stop(&self) -> usize {
        let exe = std::fs::canonicalize(self.exe()).unwrap_or_else(|_| self.exe());
        let Ok(mut system) = System::new() else {
            return 0;
        };
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_exe(UpdateKind::Always),
        );
        let ours: Vec<_> = system
            .processes()
            .values()
            .filter(|process| {
                process
                    .exe()
                    .and_then(|path| std::fs::canonicalize(path).ok())
                    .is_some_and(|path| path == exe)
            })
            .collect();
        for process in &ours {
            if process.kill() {
                process.wait();
            }
        }
        ours.len()
    }

    pub fn log_tail(&self, lines: usize) -> String {
        let log = std::fs::read_to_string(&self.log).unwrap_or_default();
        let all: Vec<&str> = log.lines().collect();
        format!(
            "End of {}:\n{}",
            self.log.display(),
            all[all.len().saturating_sub(lines)..].join("\n")
        )
    }
}

/// A localhost port nothing listens on, for this launch's Slint server, so
/// builds from several worktrees never answer for each other.
pub fn free_port() -> io::Result<u16> {
    Ok(TcpListener::bind("127.0.0.1:0")?.local_addr()?.port())
}

fn reset(fixture: &Path, sandbox: &Path) -> io::Result<()> {
    for stale in [
        sandbox.join("config"),
        sandbox.join("data"),
        sandbox.join("cache").join("clipboard"),
    ] {
        match std::fs::remove_dir_all(&stale) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    copy_dir(&fixture.join("config"), &sandbox.join("config"))
}

fn copy_dir(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn find_root(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|dir| dir.join("tools/dango-ui-mcp/Cargo.toml").is_file())
        .map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_root_is_found_from_a_subfolder() {
        let checkout = std::env::temp_dir().join(format!("dango-ui-root-{}", std::process::id()));
        let manifest = checkout.join("tools/dango-ui-mcp");
        std::fs::create_dir_all(&manifest).unwrap();
        std::fs::write(manifest.join("Cargo.toml"), "").unwrap();
        let deep = checkout.join("src/deep");
        std::fs::create_dir_all(&deep).unwrap();

        assert_eq!(find_root(&deep).as_deref(), Some(checkout.as_path()));
        assert_eq!(find_root(&checkout).as_deref(), Some(checkout.as_path()));

        std::fs::remove_dir_all(&checkout).unwrap();
    }

    #[test]
    fn a_reset_keeps_icons_and_drops_data() {
        let base = std::env::temp_dir().join(format!("dango-ui-reset-{}", std::process::id()));
        let fixture = base.join("fixture");
        let sandbox = base.join("sandbox");
        std::fs::create_dir_all(fixture.join("config")).unwrap();
        std::fs::write(fixture.join("config/config.toml"), "fixture").unwrap();
        for dir in ["config", "data", "cache/clipboard", "cache/icons"] {
            std::fs::create_dir_all(sandbox.join(dir)).unwrap();
        }
        std::fs::write(sandbox.join("config/config.toml"), "edited").unwrap();
        std::fs::write(sandbox.join("config/snippets.toml"), "left over").unwrap();
        std::fs::write(sandbox.join("data/dango.sqlite"), "").unwrap();
        std::fs::write(sandbox.join("cache/clipboard/a.png"), "").unwrap();
        std::fs::write(sandbox.join("cache/icons/a.png"), "").unwrap();

        reset(&fixture, &sandbox).unwrap();

        assert_eq!(
            std::fs::read_to_string(sandbox.join("config/config.toml")).unwrap(),
            "fixture"
        );
        assert!(!sandbox.join("config/snippets.toml").exists());
        assert!(!sandbox.join("data").exists());
        assert!(!sandbox.join("cache/clipboard").exists());
        assert!(sandbox.join("cache/icons/a.png").exists());

        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_reset_works_on_a_fresh_folder() {
        let base = std::env::temp_dir().join(format!("dango-ui-fresh-{}", std::process::id()));
        std::fs::create_dir_all(base.join("fixture/config")).unwrap();
        std::fs::write(base.join("fixture/config/config.toml"), "fixture").unwrap();

        reset(&base.join("fixture"), &base.join("sandbox")).unwrap();

        assert!(base.join("sandbox/config/config.toml").exists());
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn free_ports_are_real_ports() {
        assert_ne!(free_port().unwrap(), 0);
    }

    #[test]
    fn no_root_outside_a_checkout() {
        assert_eq!(find_root(Path::new("/")), None);
    }
}
