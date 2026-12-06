//! What lives outside the Dango window: keys through the operating system,
//! the screen, the foreground window, and the clipboard.

use std::collections::BTreeSet;
use std::io::Cursor;
use std::sync::mpsc;
use std::time::Duration;

use base64::Engine;
use enigo::{Direction, Enigo, Keyboard, Settings};
use image::imageops::FilterType;
use image::RgbaImage;

use crate::keys::{self, Key, KeyEvent};

/// New Notepad and other WinUI apps can read a modifier released right after
/// the key as a plain key press.
const CHORD_HOLD: Duration = Duration::from_millis(40);
const STEP_GAP: Duration = Duration::from_millis(20);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Permission {
    Accessibility,
    ScreenRecording,
}

/// What macOS shows as missing, and where to grant it. The server runs inside
/// the agent's terminal, so the grant belongs to that app.
pub fn permission_hint(permission: Permission) -> String {
    let name = match permission {
        Permission::Accessibility => "Accessibility",
        Permission::ScreenRecording => "Screen Recording",
    };
    format!(
        "macOS {name} is missing for the app this server runs in, usually the terminal. \
         Grant it in System Settings > Privacy & Security > {name}, then restart that app."
    )
}

type Job = Box<dyn FnOnce(&mut InputState) + Send>;

/// Owns the one `enigo` connection on its own thread, so a key held with
/// `down:` stays down between calls: dropping the connection releases it.
pub struct Input {
    jobs: mpsc::Sender<Job>,
}

impl Input {
    pub fn new() -> Self {
        let (jobs, inbox) = mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("os-input".into())
            .spawn(move || {
                let mut state = InputState::default();
                for job in inbox {
                    job(&mut state);
                }
            })
            .expect("the input thread");
        Self { jobs }
    }

    pub async fn release_all(&self) {
        let (reply, answer) = tokio::sync::oneshot::channel();
        let job: Job = Box::new(move |state| {
            if state.enigo.is_some() {
                state.release_all();
            }
            let _ = reply.send(());
        });
        if self.jobs.send(job).is_ok() {
            let _ = answer.await;
        }
    }

    /// Presses the events in order. Returns the keys still held after them.
    pub async fn run(&self, events: Vec<KeyEvent>) -> Result<Vec<Key>, String> {
        let (reply, answer) = tokio::sync::oneshot::channel();
        self.jobs
            .send(Box::new(move |state| {
                let _ = reply.send(state.run(events));
            }))
            .map_err(|_| "The input thread stopped.".to_string())?;
        answer
            .await
            .map_err(|_| "The input thread stopped.".to_string())?
    }
}

#[derive(Default)]
struct InputState {
    enigo: Option<Enigo>,
    held: BTreeSet<Key>,
}

impl InputState {
    fn enigo(&mut self) -> Result<&mut Enigo, String> {
        if self.enigo.is_none() {
            // Created on first use: on macOS it fails without Accessibility.
            let enigo = Enigo::new(&Settings::default()).map_err(|error| match error {
                enigo::NewConError::NoPermission => permission_hint(Permission::Accessibility),
                error => format!("Couldn't start sending keys: {error}"),
            })?;
            self.enigo = Some(enigo);
        }
        Ok(self.enigo.as_mut().expect("set above"))
    }

    fn run(&mut self, events: Vec<KeyEvent>) -> Result<Vec<Key>, String> {
        unmappable(&events)?;
        self.enigo()?;
        let result = self.send_all(events);
        if result.is_err() {
            self.release_all();
        }
        result
    }

    fn send_all(&mut self, events: Vec<KeyEvent>) -> Result<Vec<Key>, String> {
        let mut after_tap = false;
        for event in events {
            match event {
                KeyEvent::Wait(duration) => std::thread::sleep(duration),
                KeyEvent::Press(key) => self.send(key, Direction::Press)?,
                KeyEvent::Release(key) => {
                    if after_tap {
                        std::thread::sleep(CHORD_HOLD);
                    }
                    self.send(key, Direction::Release)?;
                }
                KeyEvent::Tap(Key::Char(c)) if self.held.is_empty() => {
                    // Typed text goes in as characters, so it doesn't depend
                    // on the keyboard layout.
                    self.enigo()?
                        .text(&c.to_string())
                        .map_err(|error| format!("Couldn't type `{c}`: {error}"))?;
                }
                KeyEvent::Tap(key) => self.send(key, Direction::Click)?,
            }
            track(&mut self.held, &event);
            after_tap = matches!(event, KeyEvent::Tap(_));
            std::thread::sleep(STEP_GAP);
        }
        Ok(self.held.iter().copied().collect())
    }

    /// Lets go of every key still held, so none stays down system-wide.
    fn release_all(&mut self) {
        let held = std::mem::take(&mut self.held);
        for key in held.into_iter().rev() {
            let _ = self.send(key, Direction::Release);
        }
    }

    fn send(&mut self, key: Key, direction: Direction) -> Result<(), String> {
        let os_key = keys::os_key(key)
            .ok_or_else(|| format!("{key:?} can't be pressed through this operating system."))?;
        self.enigo()?
            .key(os_key, direction)
            .map_err(|error| format!("Couldn't press {key:?}: {error}"))
    }
}

/// Refuses the whole run before any key goes down, so a key this system
/// can't press never strands a modifier pressed ahead of it.
fn unmappable(events: &[KeyEvent]) -> Result<(), String> {
    for event in events {
        let key = match *event {
            KeyEvent::Press(key) | KeyEvent::Release(key) | KeyEvent::Tap(key) => key,
            KeyEvent::Wait(_) => continue,
        };
        if keys::os_key(key).is_none() {
            return Err(format!(
                "{key:?} can't be pressed through this operating system; nothing was pressed."
            ));
        }
    }
    Ok(())
}

fn track(held: &mut BTreeSet<Key>, event: &KeyEvent) {
    match *event {
        KeyEvent::Press(key) => {
            held.insert(key);
        }
        KeyEvent::Release(key) => {
            held.remove(&key);
        }
        KeyEvent::Tap(_) | KeyEvent::Wait(_) => {}
    }
}

pub struct Foreground {
    pub title: String,
    pub app: String,
    pub pid: u32,
}

struct Candidate {
    window: Foreground,
    focused: bool,
    height: u32,
}

pub fn foreground(sandbox_pid: Option<u32>) -> Result<Option<Foreground>, String> {
    let windows = xcap::Window::all().map_err(|error| format!("Couldn't list windows: {error}"))?;
    let candidates = windows
        .into_iter()
        .map(|window| Candidate {
            focused: window.is_focused().unwrap_or(false),
            height: window.height().unwrap_or(0),
            window: Foreground {
                title: window.title().unwrap_or_default(),
                app: window.app_name().unwrap_or_default(),
                pid: window.pid().unwrap_or(0),
            },
        })
        .collect();
    Ok(pick(candidates, sandbox_pid, cfg!(target_os = "macos")))
}

/// xcap's focus on macOS means "belongs to the active app", and the launcher
/// is a panel that never activates Dango. There the list holds on-screen
/// windows only, so a sandbox window in it is the launcher holding the
/// keyboard; the tallest one, since the notice is a window too.
fn pick(
    candidates: Vec<Candidate>,
    sandbox_pid: Option<u32>,
    panel_takes_keys: bool,
) -> Option<Foreground> {
    if panel_takes_keys {
        let launcher = candidates
            .iter()
            .enumerate()
            .filter(|(_, candidate)| Some(candidate.window.pid) == sandbox_pid)
            .max_by_key(|(_, candidate)| candidate.height)
            .map(|(index, _)| index);
        if let Some(index) = launcher {
            return candidates
                .into_iter()
                .nth(index)
                .map(|candidate| candidate.window);
        }
    }
    candidates
        .into_iter()
        .find(|candidate| candidate.focused)
        .map(|candidate| candidate.window)
}

pub fn describe(foreground: Option<&Foreground>, sandbox_pid: Option<u32>) -> String {
    match foreground {
        None => "No window is in front.".into(),
        Some(window) => {
            let whose = if sandbox_pid == Some(window.pid) {
                "the sandboxed Dango"
            } else {
                "not the sandboxed Dango"
            };
            format!(
                "In front: {:?} ({}, pid {}), {whose}.",
                window.title, window.app, window.pid
            )
        }
    }
}

struct Shot {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    image: RgbaImage,
}

/// Every display in one PNG, as base64, no wider than `max_width`.
pub fn screen(max_width: u32) -> Result<String, String> {
    if !may_capture() {
        return Err(format!(
            "Couldn't capture the screen. {}",
            permission_hint(Permission::ScreenRecording)
        ));
    }
    let monitors = xcap::Monitor::all().map_err(|error| capture_failure(&format!("{error}")))?;
    let mut shots = Vec::new();
    for monitor in monitors {
        let shot = (|| {
            Ok::<_, xcap::XCapError>(Shot {
                x: monitor.x()?,
                y: monitor.y()?,
                width: monitor.width()?,
                height: monitor.height()?,
                image: monitor.capture_image()?,
            })
        })()
        .map_err(|error| capture_failure(&error.to_string()))?;
        shots.push(shot);
    }
    let image = scale_to(stitch(shots).ok_or("No display to capture.")?, max_width);
    png_base64(&image)
}

/// Without Screen Recording macOS returns no error, only the wallpaper.
#[cfg(target_os = "macos")]
fn may_capture() -> bool {
    objc2_core_graphics::CGPreflightScreenCaptureAccess()
}

#[cfg(not(target_os = "macos"))]
fn may_capture() -> bool {
    true
}

fn capture_failure(error: &str) -> String {
    if cfg!(target_os = "macos") {
        format!(
            "Couldn't capture the screen ({error}). {}",
            permission_hint(Permission::ScreenRecording)
        )
    } else {
        format!("Couldn't capture the screen: {error}")
    }
}

/// Lays the displays out as the system does. On macOS positions are points
/// and images pixels, so each image is brought to the densest display's scale.
fn stitch(shots: Vec<Shot>) -> Option<RgbaImage> {
    let scale = shots
        .iter()
        .map(|shot| shot.image.width() as f64 / shot.width.max(1) as f64)
        .fold(1.0_f64, f64::max);
    let left = shots.iter().map(|shot| shot.x).min()?;
    let top = shots.iter().map(|shot| shot.y).min()?;
    let place = |value: i32, origin: i32| ((value - origin) as f64 * scale).round() as i64;
    let right = shots
        .iter()
        .map(|shot| place(shot.x, left) + (shot.width as f64 * scale).round() as i64)
        .max()?;
    let bottom = shots
        .iter()
        .map(|shot| place(shot.y, top) + (shot.height as f64 * scale).round() as i64)
        .max()?;
    let mut canvas = RgbaImage::new(right as u32, bottom as u32);
    for shot in shots {
        let width = (shot.width as f64 * scale).round() as u32;
        let height = (shot.height as f64 * scale).round() as u32;
        let image = if shot.image.dimensions() == (width, height) {
            shot.image
        } else {
            image::imageops::resize(&shot.image, width, height, FilterType::Triangle)
        };
        image::imageops::overlay(&mut canvas, &image, place(shot.x, left), place(shot.y, top));
    }
    Some(canvas)
}

fn scale_to(image: RgbaImage, max_width: u32) -> RgbaImage {
    if image.width() <= max_width || max_width == 0 {
        return image;
    }
    let height = (image.height() as u64 * max_width as u64 / image.width() as u64).max(1) as u32;
    image::imageops::resize(&image, max_width, height, FilterType::Triangle)
}

fn png_base64(image: &RgbaImage) -> Result<String, String> {
    let mut png = Vec::new();
    image
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|error| format!("Couldn't encode the image: {error}"))?;
    Ok(base64::engine::general_purpose::STANDARD.encode(png))
}

pub enum ClipboardContent {
    Text(String),
    /// PNG as base64.
    Image(String),
    Empty,
}

pub fn read_clipboard() -> Result<ClipboardContent, String> {
    let mut clipboard = arboard::Clipboard::new()
        .map_err(|error| format!("Couldn't open the clipboard: {error}"))?;
    match clipboard.get_text() {
        Ok(text) => return Ok(ClipboardContent::Text(text)),
        Err(arboard::Error::ContentNotAvailable) => {}
        Err(error) => return Err(format!("Couldn't read the clipboard: {error}")),
    }
    match clipboard.get_image() {
        Ok(image) => {
            let image = RgbaImage::from_raw(
                image.width as u32,
                image.height as u32,
                image.bytes.into_owned(),
            )
            .ok_or("The clipboard image has an unexpected size.")?;
            Ok(ClipboardContent::Image(png_base64(&image)?))
        }
        Err(arboard::Error::ContentNotAvailable) => Ok(ClipboardContent::Empty),
        Err(error) => Err(format!("Couldn't read the clipboard: {error}")),
    }
}

pub fn write_clipboard(text: &str) -> Result<(), String> {
    arboard::Clipboard::new()
        .and_then(|mut clipboard| clipboard.set_text(text))
        .map_err(|error| format!("Couldn't write the clipboard: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot(x: i32, y: i32, width: u32, height: u32, pixels: (u32, u32)) -> Shot {
        Shot {
            x,
            y,
            width,
            height,
            image: RgbaImage::from_pixel(pixels.0, pixels.1, image::Rgba([255, 0, 0, 255])),
        }
    }

    #[test]
    fn displays_side_by_side_become_one_image() {
        let image = stitch(vec![
            shot(0, 0, 100, 50, (100, 50)),
            shot(100, -20, 80, 80, (80, 80)),
        ])
        .unwrap();
        assert_eq!(image.dimensions(), (180, 80));
        assert_eq!(image.get_pixel(10, 30)[3], 255);
        assert_eq!(image.get_pixel(10, 5)[3], 0, "above the first display");
    }

    #[test]
    fn denser_displays_set_the_scale() {
        let image = stitch(vec![
            shot(0, 0, 100, 50, (200, 100)),
            shot(100, 0, 100, 50, (100, 50)),
        ])
        .unwrap();
        assert_eq!(image.dimensions(), (400, 100));
    }

    #[test]
    fn wide_images_scale_down() {
        let image = scale_to(RgbaImage::new(3200, 900), 1600);
        assert_eq!(image.dimensions(), (1600, 450));
        let small = scale_to(RgbaImage::new(800, 600), 1600);
        assert_eq!(small.dimensions(), (800, 600));
    }

    #[test]
    fn images_encode_as_png() {
        let encoded = png_base64(&RgbaImage::new(2, 2)).unwrap();
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .unwrap();
        assert_eq!(&bytes[1..4], b"PNG");
    }

    #[test]
    fn a_run_with_an_unpressable_key_is_refused_whole() {
        let events = keys::parse("ctrl+backtab").unwrap();
        assert!(unmappable(&events).is_err());
        assert!(unmappable(&keys::parse("ctrl+k").unwrap()).is_ok());
    }

    #[test]
    fn held_keys_stay_until_released() {
        let mut held = BTreeSet::new();
        track(&mut held, &KeyEvent::Press(Key::Shift));
        track(&mut held, &KeyEvent::Tap(Key::Char('a')));
        assert_eq!(held.len(), 1);
        track(&mut held, &KeyEvent::Release(Key::Shift));
        assert!(held.is_empty());
    }

    #[test]
    fn the_foreground_names_the_sandbox() {
        let window = Foreground {
            title: "Dango".into(),
            app: "dango".into(),
            pid: 42,
        };
        assert!(describe(Some(&window), Some(42)).contains("the sandboxed Dango"));
        assert!(describe(Some(&window), Some(7)).contains("not the sandboxed Dango"));
        assert_eq!(describe(None, Some(42)), "No window is in front.");
    }

    fn candidate(pid: u32, focused: bool, height: u32) -> Candidate {
        Candidate {
            window: Foreground {
                title: format!("window of {pid}"),
                app: String::new(),
                pid,
            },
            focused,
            height,
        }
    }

    #[test]
    fn the_focused_window_is_in_front() {
        let front = pick(
            vec![candidate(1, false, 500), candidate(2, true, 300)],
            Some(1),
            false,
        );
        assert_eq!(front.map(|window| window.pid), Some(2));
    }

    #[test]
    fn a_showing_panel_is_in_front_where_panels_take_keys() {
        let front = pick(
            vec![
                candidate(2, true, 900),
                candidate(1, false, 80),
                candidate(1, false, 400),
            ],
            Some(1),
            true,
        )
        .unwrap();
        assert_eq!((front.pid, front.title.as_str()), (1, "window of 1"));
        let hidden = pick(vec![candidate(2, true, 900)], Some(1), true);
        assert_eq!(hidden.map(|window| window.pid), Some(2));
    }

    #[test]
    fn permission_hints_name_the_permission() {
        assert!(permission_hint(Permission::Accessibility).contains("Accessibility"));
        assert!(permission_hint(Permission::ScreenRecording).contains("Screen Recording"));
    }
}
