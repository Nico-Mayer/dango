//! Building the core: the store, every built-in extension, search, hotkeys,
//! and the watchers. Runs once, on the main thread, before the first show.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, Weak};

use tokio::runtime::Handle;

use super::{
    aliased_candidates, apply_hyperkey, extension_contexts, load_problems, AiParts, Core,
    HideLauncher, HyperkeyFailure, OnMainThread,
};
use super::{Services, ViewRunner, RESULT_LIMIT};
use crate::config::{self, FileConfig};
use crate::extension::{self, EnabledStore, ExtensionHost, HostResolver};
use crate::extensions::ai::{AgentClient, AuthFile, Clients, GenAiClient};
use crate::extensions::applications::{AppIndex, ApplicationsExtension};
use crate::extensions::clipboard::{
    ClipboardExtension, ClipboardSource, ConfigPolicy, History, Watcher,
};
use crate::extensions::display::DisplayExtension;
use crate::extensions::games::{GameList, GamesExtension, SteamSource};
use crate::extensions::permissions::PermissionsExtension;
use crate::extensions::screenshots::ScreenshotsExtension;
use crate::extensions::snippets::{self, SnippetsExtension};
use crate::extensions::system::SystemExtension;
use crate::extensions::updates::{self, UpdateSource, UpdatesExtension};
use crate::extensions::window_management::WindowManagementExtension;
use crate::extensions::{self};
use crate::hotkeys::{self, Grab, Registry, SystemGrab};
use crate::icon_cache::IconCache;
use crate::invocation::Invoker;
use crate::invocation::Runner;
use crate::opener::SystemOpener;
use crate::platform::{self, Label};
use crate::ranking::{DangoRanker, FrecencyTable, InputHistory};
use crate::search::{SearchPipeline, StaticCommandSource};
use crate::shell::{Shell, TrayStatus};
use crate::store::{Opened, Store};
use crate::text;

pub const IDENTIFIER: &str = "com.nimayer.dango";

pub struct Startup {
    pub shell: Arc<dyn Shell>,
    pub runtime: Handle,
    pub updates: Arc<dyn UpdateSource>,
}

/// Where cached icons, favicons, and clipboard images live.
pub fn cache_dir() -> PathBuf {
    if let Some(sandbox) = crate::sandbox::dir() {
        return crate::sandbox::cache_dir(sandbox);
    }
    dirs::cache_dir()
        .map(|dir| dir.join(IDENTIFIER))
        .unwrap_or_else(std::env::temp_dir)
}

pub fn data_dir() -> Option<PathBuf> {
    if let Some(sandbox) = crate::sandbox::dir() {
        return Some(crate::sandbox::data_dir(sandbox));
    }
    dirs::data_dir().map(|dir| dir.join(IDENTIFIER))
}

/// Builds the core and starts everything that runs beside it. Main thread
/// only: the hotkeys and the clipboard's activation observer register there.
pub fn start(startup: Startup) -> Arc<Core> {
    let config_path = config::UserFile::Config.path();
    let (initial_config, config_error) = match config::Config::load(&config_path) {
        Ok(config) => (config, None),
        Err(error) => {
            crate::log::append(&format!(
                "{}\nUsing the built-in defaults.",
                error.to_string().trim_end()
            ));
            (config::Config::default(), Some(error.to_string()))
        }
    };
    let file_config = Arc::new(FileConfig::new(config_path, initial_config));

    let core = Arc::new_cyclic(|weak: &Weak<Core>| {
        let mut problems = Vec::new();
        let services = build_services(
            &startup,
            &file_config,
            config_error.is_some(),
            weak,
            &mut problems,
        );
        let tray = TrayStatus {
            problems,
            config_error: config_error.is_some(),
            missing: platform::permissions().missing(),
        };
        Core::new(
            startup.shell.clone(),
            startup.runtime.clone(),
            file_config.clone(),
            tray,
            services,
        )
    });

    {
        let core = core.clone();
        global_hotkey::GlobalHotKeyEvent::set_event_handler(Some(move |event| {
            core.on_hotkey(event)
        }));
    }
    core.shell.set_tray(&core.tray());
    core.watch_permissions();
    watch_config(&core);
    watch_themes(&core);
    watch_extensions(&core);
    core
}

/// Reloads an extension when a file in its folder changes, on the main
/// thread like a config edit. A folder that doesn't exist yet isn't watched.
fn watch_extensions(core: &Arc<Core>) {
    let Some(js) = &core.services.js else {
        return;
    };
    if !js.dir().is_dir() {
        return;
    }
    let weak = Arc::downgrade(core);
    crate::js::watch::watch(js.dir().to_path_buf(), move |folders| {
        let Some(core) = weak.upgrade() else {
            return;
        };
        let shell = core.shell.clone();
        shell.on_main_thread(Box::new(move || core.reload_js(folders)));
    });
}

/// Applies edits to the config file live, on the main thread.
fn watch_config(core: &Arc<Core>) {
    let weak = Arc::downgrade(core);
    let started = config::watch::watch(
        config::UserFile::Config.path(),
        core.config.own_write(),
        move |text| {
            let Some(core) = weak.upgrade() else {
                return;
            };
            let shell = core.shell.clone();
            shell.on_main_thread(Box::new(move || {
                core.apply_config_reload(config::Config::parse(&text));
            }));
        },
    );
    if !started {
        crate::log::append("config file watching is off; edits need a restart");
    }
}

/// Applies a theme file made, saved, or removed, on the main thread.
fn watch_themes(core: &Arc<Core>) {
    let weak = Arc::downgrade(core);
    let started = config::watch::watch_folder(
        core.config.dir().to_path_buf(),
        config::themes::FOLDER,
        move || {
            let Some(core) = weak.upgrade() else {
                return;
            };
            let shell = core.shell.clone();
            shell.on_main_thread(Box::new(move || core.apply_theme()));
        },
    );
    if !started {
        crate::log::append("theme file watching is off; edits need a restart");
    }
}

fn open_store() -> Result<Opened, Box<dyn std::error::Error>> {
    let dir = data_dir().ok_or("no data directory")?;
    Ok(Store::open(&dir.join("dango.sqlite"))?)
}

fn js_host(
    runtime: Handle,
    core: Weak<Core>,
    clipboard: Option<Arc<dyn ClipboardSource>>,
    exchange: Option<Arc<dyn text::TextTarget>>,
    store: Option<Arc<Store>>,
    config: Arc<std::sync::RwLock<config::Config>>,
    auth: Arc<AuthFile>,
) -> Arc<crate::js::JsHost> {
    let start_core = core.clone();
    Arc::new(crate::js::JsHost {
        runtime,
        start_view: Arc::new(move |owner, title| {
            ViewRunner {
                core: start_core.clone(),
                owner: owner.to_string(),
            }
            .start(title)
        }),
        showing: Arc::new(move |owner| {
            core.upgrade()
                .is_some_and(|core| core.view_owner().as_deref() == Some(owner))
        }),
        open: Arc::new(|target| {
            if target.contains("://") || target.starts_with("mailto:") {
                snippets::OpenUrl::open(&SystemOpener, target)
            } else {
                extensions::system::OpenFile::open(&SystemOpener, std::path::Path::new(target))
            }
        }),
        copy: Arc::new(move |text| match &clipboard {
            Some(clipboard) => {
                clipboard.set_text(text);
                Ok(())
            }
            None => Err("there is no clipboard".to_string()),
        }),
        paste: Arc::new(move |text| match &exchange {
            Some(exchange) => exchange
                .insert(text, None)
                .map_err(|error| error.to_string()),
            None => Err("pasting is off".to_string()),
        }),
        store,
        preferences: Arc::new(move |id| config.read().unwrap().preferences(id)),
        secret: Arc::new(move |id, name| {
            auth.extension_secret(id, name)
                .map_err(|error| error.to_string())
        }),
    })
}

fn register(host: &mut ExtensionHost, name: &str, extension: Arc<dyn extension::Extension>) {
    match host.register(extension) {
        Ok(report) if report.is_clean() => {}
        Ok(report) => {
            for problem in load_problems(&report) {
                crate::log::append(&format!("{name}: {problem}"));
            }
        }
        Err(error) => crate::log::append(&format!("{name} failed to load: {error}")),
    }
}

/// The tray menu is the only surface for startup problems, so they are
/// collected into `problems`. None of them stops Dango from starting.
fn build_services(
    startup: &Startup,
    file_config: &Arc<FileConfig>,
    config_broken: bool,
    core: &Weak<Core>,
    problems: &mut Vec<String>,
) -> Services {
    let tasks = super::tasks_for(core.clone());
    let store: Option<Arc<Store>> = match open_store() {
        Ok(Opened {
            store,
            recovered_from,
        }) => {
            if let Some(aside) = recovered_from {
                crate::log::append(&format!(
                    "database was corrupt, moved to {}",
                    aside.display()
                ));
                problems.push("Database was reset, see dango.log".to_string());
            }
            eprintln!(
                "[dango] store ready at schema version {}",
                store.schema_version().unwrap_or(0)
            );
            Some(Arc::new(store))
        }
        Err(error) => {
            crate::log::append(&format!("database unavailable: {error}"));
            problems.push("Database unavailable, see dango.log".to_string());
            None
        }
    };

    // Enable/disable lives in the config file, so the host reads it from there
    // rather than the database.
    let enabled: Arc<dyn EnabledStore> = file_config.clone();
    let mut host = ExtensionHost::new(enabled);

    let index = AppIndex::new(platform::app_indexer(), store.clone());
    let icons = IconCache::new(cache_dir().join("icons"));
    let applications = Arc::new(ApplicationsExtension::new(index, icons.clone()));
    register(&mut host, "applications", applications.clone());

    let games = GameList::new(Arc::new(SteamSource::default()));
    register(
        &mut host,
        "games",
        Arc::new(GamesExtension::new(games, Arc::new(SystemOpener))),
    );

    // Registering for application activations needs the main thread, which
    // this is; the watcher itself runs on its own.
    let attribution = platform::attribution();
    let clipboard = extensions::clipboard::CrateClipboard::new();
    if clipboard.is_none() {
        eprintln!("[dango] no clipboard available, so history and pasting are off");
    }

    let history = match (&store, &clipboard) {
        (Some(store), Some(clipboard)) => {
            let history = Arc::new(History::new(store.clone(), cache_dir().join("clipboard")));
            let policy = Arc::new(ConfigPolicy(file_config.shared()));
            let watcher = Arc::new(Watcher::new(
                clipboard.clone(),
                attribution,
                history.clone(),
                policy,
            ));
            Some((history, watcher))
        }
        (None, _) => {
            eprintln!("[dango] no database, so clipboard history is off");
            None
        }
        (Some(_), None) => None,
    };

    let exchange = clipboard.as_ref().and_then(|clipboard| {
        // The watcher is what keeps a paste out of the history, so the exchange
        // is built against it whenever there is one.
        let own_writes: Arc<dyn text::OwnWrites> = match &history {
            Some((_, watcher)) => watcher.clone(),
            None => Arc::new(text::Unwatched),
        };
        platform::text_exchange(
            clipboard.clone(),
            own_writes,
            Arc::new(HideLauncher(core.clone())),
            Arc::new(OnMainThread(startup.shell.clone())),
        )
        .map(Arc::new)
    });
    let exchange: Option<Arc<dyn text::TextTarget>> = match exchange {
        Some(exchange) => Some(exchange),
        None => {
            crate::log::append("no key injection or clipboard, so pasting is off");
            problems.push("Pasting is off, see dango.log".to_string());
            None
        }
    };

    register(
        &mut host,
        "screenshots",
        Arc::new(ScreenshotsExtension::new(
            file_config.shared(),
            clipboard
                .clone()
                .map(|clipboard| clipboard as Arc<dyn extensions::clipboard::ClipboardSource>),
            exchange.clone(),
        )),
    );

    if let Some((history, watcher)) = history {
        let extension = Arc::new(ClipboardExtension::new(
            history,
            watcher,
            file_config.shared(),
            exchange.clone(),
            icons.clone(),
        ));
        register(&mut host, "clipboard", extension);
    }

    register_snippets(&mut host, file_config, exchange.clone(), core, problems);

    let system = Arc::new(SystemExtension::new(
        platform::system_control(),
        icons.clone(),
        file_config.clone(),
        Arc::new(SystemOpener),
    ));
    register(&mut host, "system", system);

    let permissions = Arc::new(PermissionsExtension::new(
        platform::permissions(),
        Arc::new(SystemOpener),
    ));
    register(&mut host, "permissions", permissions);

    let calculator = Arc::new(extensions::calculator::CalculatorExtension::new(
        exchange.clone(),
    ));
    register(&mut host, "calculator", calculator);

    // Registered after permissions, so a permission warning leads the update item.
    let updates = Arc::new(UpdatesExtension::new(
        startup.updates.clone(),
        env!("CARGO_PKG_VERSION"),
        updates::off_reason(cfg!(debug_assertions), crate::sandbox::active()),
        startup.runtime.clone(),
        Some(Arc::new(ViewRunner {
            core: core.clone(),
            owner: updates::EXTENSION_ID.to_string(),
        })),
        tasks.clone(),
    ));
    register(&mut host, "updates", updates);

    let window_management = Arc::new(WindowManagementExtension::new(platform::window_manager(
        Arc::new(OnMainThread(startup.shell.clone())),
    )));
    register(&mut host, "window-management", window_management);

    let display = Arc::new(DisplayExtension::new(
        platform::brightness_monitors(),
        file_config.shared(),
    ));
    register(&mut host, "display", display);

    for error in config::schema::write_all(&config::config_dir(), &extensions::builtin_manifests())
    {
        crate::log::append(&format!("could not write a schema: {error}"));
    }

    let ai = AiParts {
        keys: Arc::new(AuthFile::new(config::UserFile::Auth.path())),
        client: Arc::new(Clients::new(
            Arc::new(GenAiClient::new(startup.runtime.clone())),
            Arc::new(AgentClient::new(cache_dir().join("agent-workspace"))),
        )),
        text: exchange.clone(),
        clipboard: clipboard
            .as_ref()
            .map(|clipboard| clipboard.clone() as Arc<dyn ClipboardSource>),
        runner: Some(Arc::new(ViewRunner {
            core: core.clone(),
            owner: extensions::ai::EXTENSION_ID.to_string(),
        })),
        tasks: tasks.clone(),
        visible: {
            let core = core.clone();
            Arc::new(move || {
                core.upgrade()
                    .is_some_and(|core| core.visible.load(std::sync::atomic::Ordering::SeqCst))
            })
        },
    };
    {
        let (extension, ai_errors) = {
            let config = file_config.shared();
            let config = config.read().unwrap();
            super::build_ai(&ai, &config)
        };
        for error in &ai_errors {
            crate::log::append(error);
        }
        if !ai_errors.is_empty() {
            problems.push("An AI command has an error, see dango.log".to_string());
        }
        register(&mut host, "ai", extension);
    }

    // After the built-ins, so a built-in keeps its id when one collides.
    let js_dir = crate::js::load::extensions_dir(&config::config_dir());
    let js_host = js_host(
        startup.runtime.clone(),
        core.clone(),
        clipboard
            .as_ref()
            .map(|clipboard| clipboard.clone() as Arc<dyn ClipboardSource>),
        exchange.clone(),
        store.clone(),
        file_config.shared(),
        Arc::new(AuthFile::new(config::UserFile::Auth.path())),
    );
    let js = Arc::new(crate::js::load::JsExtensions::new(js_dir, js_host));
    problems.extend(load_problems(&js.register_all(&mut host)));
    crate::js::types::write(js.dir());

    let frecency = Arc::new(match &store {
        Some(store) => FrecencyTable::load(Box::new(store.clone())),
        None => FrecencyTable::in_memory(),
    });
    let learned = Arc::new(match &store {
        Some(store) => InputHistory::load(Box::new(store.clone())),
        None => InputHistory::in_memory(),
    });
    let ranker = Arc::new(DangoRanker::new(frecency.clone(), learned.clone()));
    let commands = StaticCommandSource(aliased_candidates(&host, file_config));
    let pipeline = SearchPipeline::new(
        Arc::new(commands),
        host.root_providers(),
        ranker,
        RESULT_LIMIT,
    );
    let contexts = extension_contexts(&host);

    // Shared rather than owned by the invoker, because resolving a command has
    // to see the host as it is now: an extension disabled since startup must no
    // longer be invocable.
    let host = Arc::new(Mutex::new(host));
    let invoker = Arc::new(Invoker::new(Arc::new(HostResolver(host.clone()))));

    let hotkeys = register_hotkeys(file_config, problems);
    let hyperkey = Mutex::default();
    if let Some(failure) = apply_hyperkey(file_config, &hyperkey) {
        crate::log::append(failure.log_line());
        if failure == HyperkeyFailure::Refused {
            problems.push("Hyperkey didn't start, see dango.log".to_string());
        }
    }
    {
        let config = file_config.shared();
        let config = config.read().unwrap();
        // The defaults stand in for a config that failed to parse, and their
        // unset autostart would remove the user's login entry.
        if !config_broken {
            if let Err(message) =
                crate::autostart::apply(config.launcher.autostart.unwrap_or(false))
            {
                crate::log::append(&message);
                problems.push("Autostart couldn't be applied, see dango.log".to_string());
            }
        }
    }

    Services {
        host,
        invoker,
        pipeline,
        frecency,
        learned,
        contexts: std::sync::RwLock::new(contexts),
        js: Some(js),
        applications: Some(applications),
        ai: Some(ai),
        clipboard: clipboard.map(|clipboard| clipboard as Arc<dyn ClipboardSource>),
        hotkeys,
        hyperkey,
        tasks,
    }
}

/// Snippets and quicklinks are file-backed, so they load from the config
/// directory and share one extension type, differing in their file and what
/// they do on confirm.
fn register_snippets(
    host: &mut ExtensionHost,
    file_config: &Arc<FileConfig>,
    exchange: Option<Arc<dyn text::TextTarget>>,
    core: &Weak<Core>,
    problems: &mut Vec<String>,
) {
    let opener: Arc<dyn snippets::OpenUrl> = Arc::new(SystemOpener);
    // Keyword expansion skips the applications the clipboard history is told to
    // skip: one list, read fresh each keystroke.
    let excluded: snippets::ExcludedApps = {
        use extensions::clipboard::Policy;
        let policy = ConfigPolicy(file_config.shared());
        Arc::new(move || policy.excluded_applications())
    };
    let records_dir = config::config_dir();
    // Quicklinks wear the icon of the site they open, cached beside the
    // application icons.
    let favicons = snippets::FaviconCache::new(cache_dir().join("favicons"));
    let favicon_source = snippets::HttpFavicons::new();
    for kind in [snippets::Kind::Snippet, snippets::Kind::Quicklink] {
        let (records, load_error) = snippets::Records::open(&records_dir, kind);
        if let Some(error) = load_error {
            crate::log::append(&format!("{}: {error}", kind.file_name()));
            problems.push(format!("{} has an error, see dango.log", kind.file_name()));
        }
        if let Err(error) = snippets::seed_quicklinks(&records, file_config.as_ref()) {
            crate::log::append(&format!("could not create {}: {error}", kind.file_name()));
        }
        // The watch starts after the seed, so it never sees that write to
        // consume the marker; left set, it would swallow a later hand edit that
        // restores the seeded text.
        *records.own_write().lock().unwrap() = None;
        // Apply hand-edits to the file live, keeping the last good records on a
        // parse failure.
        {
            let records = records.clone();
            let core = core.clone();
            let file = kind.file_name();
            config::watch::watch(
                records.path().to_path_buf(),
                records.own_write(),
                move |text| {
                    if let Err(error) = records.reload(&text) {
                        if let Some(core) = core.upgrade() {
                            core.report_problem(&format!("{file}: {error}"));
                        }
                    }
                },
            );
        }
        let mut extension = SnippetsExtension::new(
            records,
            exchange.clone(),
            Some(opener.clone()),
            excluded.clone(),
        );
        if let Some(source) = favicon_source.clone() {
            let config = file_config.shared();
            let wanted: snippets::FaviconsEnabled = match kind {
                snippets::Kind::Quicklink => {
                    Arc::new(move || config.read().unwrap().quicklinks.favicons)
                }
                snippets::Kind::Snippet => Arc::new(|| true),
            };
            extension = extension.with_favicons(favicons.clone(), source, wanted);
        }
        register(host, &format!("{kind:?}"), Arc::new(extension));
    }
}

fn register_hotkeys(file_config: &Arc<FileConfig>, problems: &mut Vec<String>) -> Registry {
    let config = file_config.shared();
    let config = config.read().unwrap();
    let shortcut = platform::label(Label::LauncherShortcut);
    let (launcher, launcher_problem) = hotkeys::launcher(&config);
    if let Some(problem) = &launcher_problem {
        crate::log::append(problem);
        problems.push(format!(
            "Invalid launcher.hotkey, using {shortcut}, see dango.log"
        ));
    }
    let grab: Box<dyn Grab> = match SystemGrab::new() {
        Ok(grab) => Box::new(grab),
        Err(error) => {
            crate::log::append(&format!("global hotkeys are unavailable: {error}"));
            Box::new(NoGrab)
        }
    };
    let registry = Registry::new(grab, launcher);
    if let Err(error) = registry.register_launcher() {
        eprintln!("[dango] could not register the launcher hotkey: {error}");
        let taken = match config
            .launcher
            .hotkey
            .as_ref()
            .and_then(config::Hotkey::for_platform)
        {
            Some(spec) if launcher_problem.is_none() => spec,
            _ => shortcut,
        };
        problems.push(format!("{taken} is in use, set launcher.hotkey"));
    }
    let conflicts = registry.apply(&config);
    if !conflicts.is_empty() {
        for conflict in &conflicts {
            crate::log::append(conflict);
        }
        problems.push("Some hotkeys are already in use, see dango.log".to_string());
    }
    registry
}

/// Stands in when the OS refuses a hotkey manager, so the rest still starts.
struct NoGrab;

impl Grab for NoGrab {
    fn register(&self, _chord: global_hotkey::hotkey::HotKey) -> Result<(), String> {
        Err("global hotkeys are unavailable".into())
    }
    fn unregister(&self, _chord: global_hotkey::hotkey::HotKey) {}
}
