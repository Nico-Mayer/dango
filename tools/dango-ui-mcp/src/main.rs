//! Keeps the Slint MCP server of a Dango debug build reachable from Claude
//! Code. Claude Code gives up on an HTTP server that is not listening when the
//! session starts, and Slint's server only exists while a debug build runs.
//! This stdio server is always up: it forwards Slint's tools once the build
//! listens, tells Claude Code when they appear, starts and restarts the build,
//! and adds tools Slint's set lacks for an agent.

mod dango;
mod keys;
mod logs;
mod os;
mod snapshot;

use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, JsonObject,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::{NotificationContext, RequestContext, RunningService};
use rmcp::transport::{stdio, StreamableHttpClientTransport};
use rmcp::{ErrorData, Peer, RoleClient, RoleServer, ServerHandler, ServiceExt};
use serde_json::{json, Value};
use tokio::process::Child;
use tokio::sync::Mutex;

use dango::Checkout;
use keys::KeyEvent;

const LAUNCH: &str = "launch_dango";
const RESTART: &str = "restart_dango";
const PRESS: &str = "press";
const SNAPSHOT: &str = "snapshot";
const WAIT_FOR: &str = "wait_for";
const LOGS: &str = "logs";
const OS_KEYS: &str = "os_keys";
const SCREEN: &str = "screen";
const FOREGROUND: &str = "foreground";
const CLIPBOARD: &str = "clipboard";
const SCREEN_WIDTH: u32 = 1600;
/// Slint tools agents should not reach for: raw key dispatch takes Slint's
/// private key characters, which an agent can't send. `press` covers it.
const HIDDEN: &[&str] = &["dispatch_key_event"];
const WAIT_DEFAULT: Duration = Duration::from_secs(5);
const WAIT_MAX: Duration = Duration::from_secs(30);
const POLL: Duration = Duration::from_secs(2);
/// A cold debug build of the whole app takes minutes.
const LAUNCH_DEADLINE: Duration = Duration::from_secs(600);

type Upstream = RunningService<RoleClient, ()>;

struct Proxy {
    upstream: Mutex<Option<Upstream>>,
    client: OnceLock<Peer<RoleServer>>,
    checkout: Checkout,
    dango: Mutex<Option<Child>>,
    /// The Slint server port of the build this server started. Nothing else
    /// is attached: a build listening elsewhere may be another worktree's.
    port: Mutex<Option<u16>>,
    logs: Mutex<logs::Tail>,
    input: os::Input,
}

impl Proxy {
    /// Connects when nothing is connected. True when this call connected.
    async fn connect(&self) -> bool {
        let mut upstream = self.upstream.lock().await;
        if upstream.as_ref().is_some_and(|u| !u.is_transport_closed()) {
            return false;
        }
        *upstream = None;
        let Some(port) = *self.port.lock().await else {
            return false;
        };
        let url = format!("http://127.0.0.1:{port}/mcp");
        let Ok(service) = ().serve(StreamableHttpClientTransport::from_uri(url)).await else {
            return false;
        };
        *upstream = Some(service);
        drop(upstream);
        self.announce().await;
        true
    }

    async fn announce(&self) {
        if let Some(client) = self.client.get() {
            let _ = client.notify_tool_list_changed().await;
        }
    }

    async fn connected(&self) -> bool {
        self.upstream
            .lock()
            .await
            .as_ref()
            .is_some_and(|u| !u.is_transport_closed())
    }

    /// Spots a build that stopped, so its tools go away.
    async fn watch(self: Arc<Self>) {
        loop {
            tokio::time::sleep(POLL).await;
            if !self.connected().await {
                let was_connected = self.upstream.lock().await.take().is_some();
                if !self.connect().await && was_connected {
                    self.announce().await;
                }
            }
        }
    }

    async fn show(&self) {
        let checkout = self.checkout.clone();
        let _ = tokio::task::spawn_blocking(move || checkout.show()).await;
    }

    async fn launch(&self) -> CallToolResult {
        if self.connected().await {
            return text("Dango is already running with its MCP server.");
        }
        self.stop().await;
        // The build log and the sandbox's dango.log start over below.
        *self.logs.lock().await = logs::Tail::default();
        if let Err(error) = self.checkout.build().await {
            return failure(error);
        }
        if let Err(error) = self.checkout.reset_sandbox() {
            return failure(format!(
                "Couldn't reset the sandbox at {}: {error}",
                self.checkout.sandbox().display()
            ));
        }
        let port = match dango::free_port() {
            Ok(port) => port,
            Err(error) => return failure(format!("Couldn't find a free port: {error}")),
        };
        *self.port.lock().await = Some(port);
        let child = match self.checkout.spawn(port) {
            Ok(child) => child,
            Err(error) => return failure(format!("Couldn't start Dango: {error}")),
        };
        let mut dango = self.dango.lock().await;
        let child = dango.insert(child);

        let started = Instant::now();
        while started.elapsed() < LAUNCH_DEADLINE {
            tokio::time::sleep(Duration::from_millis(500)).await;
            if let Ok(Some(status)) = child.try_wait() {
                return failure(format!(
                    "Dango stopped ({status}).\n\n{}",
                    self.checkout.log_tail(20)
                ));
            }
            if !self.checkout.holds_instance() {
                continue;
            }
            self.show().await;
            if self.connect().await || self.connected().await {
                return text(format!(
                    "Dango's debug build is running in a fresh sandbox at {}, beside any \
                     installed Dango, and its tools are available. Log: {}",
                    self.checkout.sandbox().display(),
                    self.checkout.log.display()
                ));
            }
        }
        failure(format!(
            "Dango did not open its MCP server in time. Log: {}",
            self.checkout.log.display()
        ))
    }

    /// Stops this checkout's debug build, however it was started. Returns
    /// how many processes it stopped.
    async fn stop(&self) -> usize {
        let had_tools = self.upstream.lock().await.take().is_some();
        self.dango.lock().await.take();
        self.port.lock().await.take();
        let checkout = self.checkout.clone();
        let stopped = tokio::task::spawn_blocking(move || checkout.stop())
            .await
            .unwrap_or(0);
        if had_tools {
            self.announce().await;
        }
        stopped
    }

    async fn restart(&self) -> CallToolResult {
        let stopped = self.stop().await;
        let result = self.launch().await;
        if stopped == 0 || result.is_error == Some(true) {
            return result;
        }
        text(
            "Stopped the old debug build, rebuilt, reset the sandbox, and started it again. \
             Its tools are available.",
        )
    }

    async fn call(&self, name: &'static str, arguments: Value) -> Result<Value, String> {
        let upstream = self.upstream.lock().await;
        let upstream = upstream.as_ref().ok_or_else(not_running)?;
        let arguments = match arguments {
            Value::Object(map) => map,
            _ => JsonObject::new(),
        };
        let result = upstream
            .call_tool(CallToolRequestParams::new(name).with_arguments(arguments))
            .await
            .map_err(|error| format!("Dango didn't answer: {error}"))?;
        let body = result
            .content
            .iter()
            .filter_map(ContentBlock::as_text)
            .map(|t| t.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        if result.is_error == Some(true) {
            return Err(format!("`{name}` failed: {body}"));
        }
        Ok(result
            .structured_content
            .unwrap_or_else(|| serde_json::from_str(&body).unwrap_or(Value::Null)))
    }

    async fn window(&self, arguments: &JsonObject) -> Result<Value, String> {
        if let Some(handle) = arguments.get("windowHandle") {
            return Ok(handle.clone());
        }
        // The notice is a window too, and lists first once it has shown. The
        // launcher is always the taller one.
        let windows = self.call("list_windows", json!({})).await?;
        let mut tallest: Option<(f64, Value)> = None;
        for handle in windows["windowHandles"].as_array().into_iter().flatten() {
            let properties = self
                .call("get_window_properties", json!({ "windowHandle": handle }))
                .await?;
            let height = properties["size"]["height"].as_f64().unwrap_or(0.0);
            if tallest.as_ref().is_none_or(|(best, _)| height > *best) {
                tallest = Some((height, handle.clone()));
            }
        }
        tallest
            .map(|(_, handle)| handle)
            .ok_or_else(|| "Dango has no window open.".into())
    }

    async fn press(&self, arguments: JsonObject) -> Result<String, String> {
        let steps = steps(&arguments)?;
        let events = steps
            .iter()
            .map(|step| keys::parse(step))
            .collect::<Result<Vec<_>, _>>()?;
        let window = self.window(&arguments).await?;
        for event in events.into_iter().flatten() {
            let (key, event_type) = match event {
                KeyEvent::Press(key) => (key, "Press"),
                KeyEvent::Release(key) => (key, "Release"),
                KeyEvent::Tap(key) => (key, "PressAndRelease"),
                KeyEvent::Wait(duration) => {
                    tokio::time::sleep(duration).await;
                    continue;
                }
            };
            let text = keys::slint_text(key)
                .ok_or_else(|| format!("{key:?} can't be sent to the window; use `os_keys`."))?;
            self.call(
                "dispatch_key_event",
                json!({
                    "windowHandle": window,
                    "text": text,
                    "eventType": event_type,
                }),
            )
            .await?;
        }
        let pressed = format!("Pressed {}.", steps.join(", "));
        if wants_snapshot(&arguments) {
            return Ok(format!("{pressed}\n\n{}", self.snapshot(arguments).await?));
        }
        Ok(pressed)
    }

    async fn snapshot(&self, arguments: JsonObject) -> Result<String, String> {
        let (elements, height, truncated) = self.tree(&arguments).await?;
        Ok(snapshot::render(&elements, height, truncated))
    }

    async fn wait_for(&self, arguments: JsonObject) -> Result<String, String> {
        let wanted = |key: &str| {
            arguments
                .get(key)
                .and_then(Value::as_str)
                .map(str::to_owned)
        };
        let (label, value) = (wanted("label"), wanted("value"));
        if label.is_none() && value.is_none() {
            return Err("Give `label`, `value`, or both.".into());
        }
        let timeout = arguments
            .get("timeout_ms")
            .and_then(Value::as_u64)
            .map_or(WAIT_DEFAULT, Duration::from_millis)
            .min(WAIT_MAX);
        let started = Instant::now();
        loop {
            let (elements, height, truncated) = self.tree(&arguments).await?;
            if snapshot::contains(&elements, label.as_deref(), value.as_deref()) {
                return Ok(snapshot::render(&elements, height, truncated));
            }
            if started.elapsed() >= timeout {
                return Err(format!(
                    "Nothing matched within {} ms. Last snapshot:\n{}",
                    timeout.as_millis(),
                    snapshot::render(&elements, height, truncated)
                ));
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    async fn logs(&self) -> Result<String, String> {
        let mut tail = self.logs.lock().await;
        let mut out = Vec::new();
        for path in [
            self.checkout.log.clone(),
            self.checkout.sandbox().join("config").join("dango.log"),
        ] {
            let new = tail
                .read_new(&path)
                .map_err(|error| format!("Couldn't read {}: {error}", path.display()))?;
            if !new.is_empty() {
                out.push(format!("== {} ==\n{}", path.display(), new.trim_end()));
            }
        }
        if out.is_empty() {
            return Ok("No new log lines.".into());
        }
        Ok(out.join("\n\n"))
    }

    async fn os_keys(&self, arguments: JsonObject) -> Result<String, String> {
        let steps = steps(&arguments)?;
        let events = steps
            .iter()
            .map(|step| keys::parse(step))
            .collect::<Result<Vec<_>, _>>()?;
        let held = self
            .input
            .run(events.into_iter().flatten().collect())
            .await?;
        let mut report = format!("Pressed {}.", steps.join(", "));
        if !held.is_empty() {
            report.push_str(&format!(" Still held: {held:?}."));
        }
        report.push(' ');
        report.push_str(&self.foreground().await?);
        Ok(report)
    }

    async fn sandbox_pid(&self) -> Option<u32> {
        self.dango.lock().await.as_ref().and_then(Child::id)
    }

    async fn foreground(&self) -> Result<String, String> {
        let sandbox = self.sandbox_pid().await;
        let window = tokio::task::spawn_blocking(move || os::foreground(sandbox))
            .await
            .map_err(|error| error.to_string())??;
        Ok(os::describe(window.as_ref(), sandbox))
    }

    async fn screen(&self, arguments: JsonObject) -> CallToolResult {
        let max_width = arguments
            .get("max_width")
            .and_then(Value::as_u64)
            .map_or(SCREEN_WIDTH, |width| width as u32);
        match tokio::task::spawn_blocking(move || os::screen(max_width)).await {
            Ok(Ok(png)) => CallToolResult::success(vec![ContentBlock::image(png, "image/png")]),
            Ok(Err(error)) => failure(error),
            Err(error) => failure(error.to_string()),
        }
    }

    async fn clipboard(&self, arguments: JsonObject) -> CallToolResult {
        if let Some(wanted) = arguments.get("write").and_then(Value::as_str) {
            let written = wanted.to_owned();
            return match tokio::task::spawn_blocking(move || os::write_clipboard(&written)).await {
                Ok(Ok(())) => text("Wrote the text to the clipboard."),
                Ok(Err(error)) => failure(error),
                Err(error) => failure(error.to_string()),
            };
        }
        match tokio::task::spawn_blocking(os::read_clipboard).await {
            Ok(Ok(os::ClipboardContent::Text(content))) => text(content),
            Ok(Ok(os::ClipboardContent::Image(png))) => {
                CallToolResult::success(vec![ContentBlock::image(png, "image/png")])
            }
            Ok(Ok(os::ClipboardContent::Empty)) => text("The clipboard holds no text or image."),
            Ok(Err(error)) => failure(error),
            Err(error) => failure(error.to_string()),
        }
    }

    async fn tree(&self, arguments: &JsonObject) -> Result<(Vec<Value>, f64, bool), String> {
        let window = self.window(arguments).await?;
        let properties = self
            .call("get_window_properties", json!({ "windowHandle": window }))
            .await?;
        let scale = properties["scaleFactor"].as_f64().unwrap_or(1.0);
        let height = properties["size"]["height"].as_f64().unwrap_or(0.0) / scale;
        let mut tree = self
            .call(
                "get_element_tree",
                json!({
                    "elementHandle": properties["rootElementHandle"],
                    "maxElements": 1000,
                }),
            )
            .await?;
        let truncated = tree["truncated"].as_bool().unwrap_or(false);
        let Value::Array(elements) = tree["elements"].take() else {
            return Ok((Vec::new(), height, truncated));
        };
        Ok((elements, height, truncated))
    }
}

impl ServerHandler for Proxy {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_tool_list_changed()
                .build(),
        )
        .with_instructions(
            "Inspects and drives the Dango launcher UI of a sandboxed debug build, beside \
             any installed Dango. When only the proxy's own tools are listed, call \
             `launch_dango`; Slint's tools appear once Dango runs. After changing code, call \
             `restart_dango`. Prefer `snapshot` over `get_element_tree`, `wait_for` over \
             polling snapshots, and `logs` to see build output and panics.",
        )
    }

    async fn on_initialized(&self, context: NotificationContext<RoleServer>) {
        let _ = self.client.set(context.peer);
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let mut tools = own_tools();
        if let Some(upstream) = self.upstream.lock().await.as_ref() {
            if let Ok(forwarded) = upstream.list_all_tools().await {
                tools.extend(visible(forwarded));
            }
        }
        Ok(ListToolsResult::with_all_items(tools))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let arguments = request.arguments.clone().unwrap_or_default();
        let result = match request.name.as_ref() {
            LAUNCH => self.launch().await,
            RESTART => self.restart().await,
            PRESS => outcome(self.press(arguments).await),
            SNAPSHOT => outcome(self.snapshot(arguments).await),
            WAIT_FOR => outcome(self.wait_for(arguments).await),
            LOGS => outcome(self.logs().await),
            OS_KEYS => outcome(self.os_keys(arguments).await),
            SCREEN => self.screen(arguments).await,
            FOREGROUND => outcome(self.foreground().await),
            CLIPBOARD => self.clipboard(arguments).await,
            _ => {
                let upstream = self.upstream.lock().await;
                match upstream.as_ref() {
                    None => failure(not_running()),
                    Some(upstream) => match upstream.call_tool(request).await {
                        Ok(result) => result,
                        Err(error) => failure(format!("Dango didn't answer: {error}")),
                    },
                }
            }
        };
        Ok(result.into())
    }
}

fn steps(arguments: &JsonObject) -> Result<Vec<String>, String> {
    arguments
        .get("steps")
        .and_then(|steps| serde_json::from_value(steps.clone()).ok())
        .ok_or_else(|| "`steps` must be a list of strings.".into())
}

fn wants_snapshot(arguments: &JsonObject) -> bool {
    arguments.get("snapshot").and_then(Value::as_bool) == Some(true)
}

fn visible(mut tools: Vec<Tool>) -> Vec<Tool> {
    tools.retain(|tool| !HIDDEN.contains(&tool.name.as_ref()));
    tools
}

fn own_tools() -> Vec<Tool> {
    let window_handle = json!({
        "type": "object",
        "description": "Optional. Defaults to the launcher, the tallest window.",
        "properties": {"index": {"type": "string"}, "generation": {"type": "string"}},
    });
    vec![
        tool(
            LAUNCH,
            "Build and start this checkout's Dango debug build with the Slint MCP \
             server, in a sandbox reset from the fixture (hotkey alt+shift+space, no \
             hyperkey), beside any installed Dango. Shows the launcher once so the \
             server starts, and waits until its UI tools are available.",
            json!({"type": "object"}),
        ),
        tool(
            RESTART,
            "Stop this checkout's running debug build (never an installed Dango), \
             rebuild, reset the sandbox, and start it again. Use after changing code.",
            json!({"type": "object"}),
        ),
        tool(
            PRESS,
            "Press keys in the Dango window, in order. Each step is a key (`down`, \
             `up`, `enter`, `escape`, `tab`, `backspace`, `home`, `end`, `pageup`, \
             `f1`, a single character), a chord with `ctrl`, `shift`, `alt`, `meta` \
             (`ctrl+k`, `shift+tab`), or `text:<characters>` to type. Use this instead \
             of dispatch_key_event, which can't carry arrow or modifier keys from an \
             agent.",
            json!({
                "type": "object",
                "properties": {
                    "steps": {"type": "array", "items": {"type": "string"}},
                    "snapshot": {
                        "type": "boolean",
                        "description": "Also return a snapshot after the keys.",
                    },
                    "windowHandle": window_handle,
                },
                "required": ["steps"],
            }),
        ),
        tool(
            WAIT_FOR,
            "Wait until an element of the Dango window shows whose accessible label \
             contains `label` and whose value contains `value` (give one or both), then \
             return a snapshot. Fails after `timeout_ms` (default 5000, at most 30000) \
             with the last snapshot.",
            json!({
                "type": "object",
                "properties": {
                    "label": {"type": "string"},
                    "value": {"type": "string"},
                    "timeout_ms": {"type": "integer", "minimum": 0},
                    "windowHandle": window_handle,
                },
            }),
        ),
        tool(
            OS_KEYS,
            "Press keys through the operating system, reaching whatever window is in \
             front, as a real keyboard would: the global hotkey (the sandbox uses \
             alt+shift+space), shortcuts in other apps, paste. Same steps as `press`, \
             plus `wait:<ms>`, and `down:<key>` / `up:<key>` to hold a key across steps \
             and calls. Returns the window in front afterwards; call `foreground` first \
             and check it before sending enter, escape, or a ctrl chord.",
            json!({
                "type": "object",
                "properties": {"steps": {"type": "array", "items": {"type": "string"}}},
                "required": ["steps"],
            }),
        ),
        tool(
            SCREEN,
            "Capture every display as one PNG, for what lives outside the Dango window: \
             placement, notices, focus, other apps. For the Dango window itself use \
             take_screenshot, which needs no screen permission.",
            json!({
                "type": "object",
                "properties": {
                    "max_width": {
                        "type": "integer",
                        "minimum": 1,
                        "description": "Scale down to at most this width. Default 1600.",
                    },
                },
            }),
        ),
        tool(
            FOREGROUND,
            "Name the window in front: title, app, pid, and whether it is the sandboxed \
             Dango.",
            json!({"type": "object"}),
        ),
        tool(
            CLIPBOARD,
            "Read the system clipboard's text or image, or write text to it with `write`.",
            json!({
                "type": "object",
                "properties": {"write": {"type": "string"}},
            }),
        ),
        tool(
            LOGS,
            "Return the lines added since the previous call to the build and app output \
             (target/dango-ui-mcp.log) and the sandbox's dango.log. Shows build errors \
             and panics.",
            json!({"type": "object"}),
        ),
        tool(
            SNAPSHOT,
            "List the Dango window's elements an agent acts on, one per line: \
             `#index/generation role \"label\" value=\"...\" selected offscreen`. \
             `#23/1` is elementHandle {\"index\":\"23\",\"generation\":\"1\"}. Far smaller \
             than get_element_tree; use that only for layout details.",
            json!({
                "type": "object",
                "properties": {"windowHandle": window_handle},
            }),
        ),
    ]
}

fn tool(name: &'static str, description: &'static str, schema: Value) -> Tool {
    let Value::Object(schema) = schema else {
        unreachable!("tool schemas are objects")
    };
    Tool::new(name, description, schema)
}

fn not_running() -> String {
    format!("Dango isn't running with its MCP server. Call `{LAUNCH}` first.")
}

fn text(message: impl Into<String>) -> CallToolResult {
    CallToolResult::success(vec![ContentBlock::text(message)])
}

fn failure(message: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(message)])
}

fn outcome(result: Result<String, String>) -> CallToolResult {
    match result {
        Ok(message) => text(message),
        Err(message) => failure(message),
    }
}

/// Windows can't replace a running exe, so while any session runs this proxy,
/// `cargo run` in the next one fails to rebuild it after a change. Windows
/// can rename a running exe, though: move ours aside and copy it back. The
/// copy keeps the timestamp, so cargo still sees the build as fresh.
#[cfg(windows)]
fn release_own_exe() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(dir) = exe.parent() else {
        return;
    };
    // cargo hard-links the exe from `deps/`, so both names point at the
    // running file.
    let names = [exe.clone(), dir.join("deps").join("dango_ui_mcp.exe")];
    let pid = std::process::id();
    for (n, name) in names.iter().enumerate() {
        let aside = name.with_extension(format!("exe.old-{pid}-{n}"));
        if std::fs::rename(name, &aside).is_ok() {
            let _ = std::fs::copy(&aside, name);
        }
    }
    for dir in [dir.to_path_buf(), dir.join("deps")] {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().contains(".exe.old-") {
                // Fails for files other sessions still run, which is fine.
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

#[tokio::main]
async fn main() {
    #[cfg(windows)]
    release_own_exe();
    let proxy = Arc::new(Proxy {
        upstream: Mutex::default(),
        client: OnceLock::new(),
        checkout: Checkout::new(),
        dango: Mutex::default(),
        port: Mutex::default(),
        logs: Mutex::default(),
        input: os::Input::new(),
    });
    tokio::spawn(proxy.clone().watch());
    let Ok(server) = proxy.clone().serve(stdio()).await else {
        return;
    };
    let _ = server.waiting().await;
    proxy.input.release_all().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_key_dispatch_is_hidden() {
        let forwarded = vec![
            tool("take_screenshot", "", json!({"type": "object"})),
            tool("dispatch_key_event", "", json!({"type": "object"})),
        ];
        let names: Vec<_> = visible(forwarded)
            .into_iter()
            .map(|tool| tool.name.to_string())
            .collect();
        assert_eq!(names, ["take_screenshot"]);
    }

    #[test]
    fn snapshot_after_press_is_opt_in() {
        let arguments = |value: Value| match value {
            Value::Object(map) => map,
            _ => unreachable!(),
        };
        assert!(wants_snapshot(&arguments(json!({"snapshot": true}))));
        assert!(!wants_snapshot(&arguments(json!({"snapshot": false}))));
        assert!(!wants_snapshot(&arguments(json!({}))));
    }

    #[test]
    fn own_tools_include_the_observers() {
        let names: Vec<_> = own_tools()
            .into_iter()
            .map(|tool| tool.name.to_string())
            .collect();
        for name in [WAIT_FOR, LOGS, OS_KEYS, SCREEN, FOREGROUND, CLIPBOARD] {
            assert!(names.iter().any(|n| n == name), "{name} missing");
        }
    }
}
