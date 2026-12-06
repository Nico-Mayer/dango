//! Every named icon the product can ask for.
//!
//! An extension names an icon as `icon:<name>`; anything else is a path to an
//! image file it extracted, such as an application's own icon. Adding a named
//! icon is a deliberate line in `named` rather than an arbitrary string
//! somewhere in an extension.

use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use icondata_core::IconData;
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

use crate::extension::NAMED_ICON;
use crate::icon_cache::{IconCache, IconRgba};

pub enum Icon {
    Named(Image),
    File(Image),
    /// Unknown, or a file that would not load: a placeholder square.
    Missing,
}

/// An image larger than an icon, such as cover art or a wallpaper, is decoded
/// on a thread of its own: decoding it on the UI thread froze the launcher.
const ICON_SIDE: u32 = 256;

/// A file past this size is also shrunk: drawing it at full size slowed the
/// software renderer on every frame.
const LARGE_FILE_BYTES: u64 = 256 * 1024;

/// The longest side of a shrunk image, enough for a tile or a detail.
const THUMBNAIL_SIDE: u32 = 512;

/// Hands a finished thumbnail back to the UI thread.
pub type ThumbnailSink = Arc<dyn Fn(String, SharedPixelBuffer<Rgba8Pixel>) + Send + Sync>;

/// Lives on the UI thread, as `Image` does.
///
/// File images are kept only from one render to the next, so a key press that
/// keeps the rows decodes nothing, yet no image outlives the screen showing it.
#[derive(Default)]
pub struct Icons {
    named: RefCell<HashMap<String, Option<Image>>>,
    shown: RefCell<HashMap<String, Image>>,
    rendering: RefCell<HashMap<String, Image>>,
    thumbnails: RefCell<HashMap<String, Image>>,
    shrinking: RefCell<HashSet<String>>,
    /// Kept across shows, so showing a file icon again reads no file header.
    icon_sized: RefCell<HashMap<String, bool>>,
    /// Without one, as in tests, a large file is shrunk on the spot.
    sink: Option<(ThumbnailSink, PathBuf)>,
    /// One worker shrinks files in turn: a grid of wallpapers decoded all at
    /// once held every full image in memory together.
    queue: RefCell<Option<std::sync::mpsc::Sender<String>>>,
    #[cfg(test)]
    decoded: std::cell::Cell<usize>,
}

impl Icons {
    pub fn get(&self, icon: Option<&str>) -> Icon {
        let Some(icon) = icon else {
            return Icon::Missing;
        };
        let Some(name) = icon.strip_prefix(NAMED_ICON) else {
            return self.file(icon).map_or(Icon::Missing, Icon::File);
        };
        let image = self
            .named
            .borrow_mut()
            .entry(name.to_string())
            .or_insert_with(|| named_image(name))
            .clone();
        match image {
            Some(image) => Icon::Named(image),
            None => Icon::Missing,
        }
    }

    /// Ends a render: the file images it did not ask for are let go.
    pub fn rendered(&self) {
        *self.shown.borrow_mut() = self.rendering.take();
    }

    pub fn forget_files(&self) {
        self.shown.borrow_mut().clear();
        self.rendering.borrow_mut().clear();
        self.thumbnails.borrow_mut().clear();
    }

    /// Thumbnails are kept in `dir` across shows and restarts.
    pub fn set_thumbnail_sink(&mut self, sink: ThumbnailSink, dir: PathBuf) {
        self.sink = Some((sink, dir));
    }

    /// Takes a thumbnail a thread finished; the next render shows it.
    pub fn add_thumbnail(&self, path: String, pixels: SharedPixelBuffer<Rgba8Pixel>) {
        self.shrinking.borrow_mut().remove(&path);
        self.thumbnails
            .borrow_mut()
            .insert(path, Image::from_rgba8(pixels));
    }

    fn file(&self, path: &str) -> Option<Image> {
        if let Some(image) = self.rendering.borrow().get(path) {
            return Some(image.clone());
        }
        let image = match self.shown.borrow_mut().remove(path) {
            Some(image) => image,
            None if !self.is_icon_sized(path) => self.thumbnail(path)?,
            None => {
                #[cfg(test)]
                self.decoded.set(self.decoded.get() + 1);
                Image::load_from_path(Path::new(path)).ok()?
            }
        };
        self.rendering
            .borrow_mut()
            .insert(path.to_string(), image.clone());
        Some(image)
    }

    fn is_icon_sized(&self, path: &str) -> bool {
        *self
            .icon_sized
            .borrow_mut()
            .entry(path.to_string())
            .or_insert_with(|| is_icon_sized(path))
    }

    #[cfg(test)]
    pub fn decoded(&self) -> usize {
        self.decoded.get()
    }

    #[cfg(test)]
    pub fn holds_files(&self) -> bool {
        !self.shown.borrow().is_empty() || !self.rendering.borrow().is_empty()
    }
}

impl Icons {
    /// An image larger than an icon once a thread has decoded it. Until then
    /// the placeholder shows, and the thread is started once.
    fn thumbnail(&self, path: &str) -> Option<Image> {
        if let Some(image) = self.thumbnails.borrow().get(path) {
            return Some(image.clone());
        }
        let Some((sink, dir)) = &self.sink else {
            return decode(path).map(|image| Image::from_rgba8(pixels(image)));
        };
        if self.shrinking.borrow_mut().insert(path.to_string()) {
            let mut queue = self.queue.borrow_mut();
            let sender = queue.get_or_insert_with(|| {
                let (sender, paths) = std::sync::mpsc::channel::<String>();
                let (sink, dir) = (sink.clone(), dir.clone());
                std::thread::spawn(move || {
                    let cache = IconCache::new(dir);
                    for path in paths {
                        if let Some(image) = decode_cached(&cache, &path) {
                            sink(path, pixels(image));
                        }
                    }
                });
                sender
            });
            let _ = sender.send(path.to_string());
        }
        None
    }
}

/// A file `image` cannot read is left to Slint, which also draws SVG.
fn is_icon_sized(path: &str) -> bool {
    image::image_dimensions(path).map_or(true, |(width, height)| width.max(height) <= ICON_SIDE)
}

fn is_large(path: &str) -> bool {
    std::fs::metadata(path).is_ok_and(|metadata| metadata.len() > LARGE_FILE_BYTES)
}

fn decode(path: &str) -> Option<image::RgbaImage> {
    if is_large(path) {
        return shrink(path);
    }
    Some(image::open(path).ok()?.to_rgba8())
}

fn decode_cached(cache: &IconCache, path: &str) -> Option<image::RgbaImage> {
    if is_large(path) {
        return cached_thumbnail(cache, path);
    }
    Some(image::open(path).ok()?.to_rgba8())
}

fn cached_thumbnail(cache: &IconCache, path: &str) -> Option<image::RgbaImage> {
    let key = thumbnail_key(path)?;
    if let Some(cached) = cache.path(&key) {
        if let Ok(image) = image::open(cached) {
            return Some(image.to_rgba8());
        }
        cache.forget(&key);
    }
    let image = shrink(path)?;
    cache.ensure_with(&key, || {
        Some(IconRgba {
            width: image.width(),
            height: image.height(),
            rgba: image.as_raw().clone(),
        })
    });
    Some(image)
}

/// A changed file gets a new key, so its old thumbnail is never shown.
fn thumbnail_key(path: &str) -> Option<String> {
    let metadata = std::fs::metadata(path).ok()?;
    let mut hasher = DefaultHasher::new();
    (
        path,
        metadata.len(),
        metadata.modified().ok(),
        THUMBNAIL_SIDE,
    )
        .hash(&mut hasher);
    Some(format!("{:016x}", hasher.finish()))
}

fn shrink(path: &str) -> Option<image::RgbaImage> {
    Some(
        image::open(path)
            .ok()?
            .thumbnail(THUMBNAIL_SIDE, THUMBNAIL_SIDE)
            .to_rgba8(),
    )
}

fn pixels(image: image::RgbaImage) -> SharedPixelBuffer<Rgba8Pixel> {
    SharedPixelBuffer::clone_from_slice(image.as_raw(), image.width(), image.height())
}

fn named_image(name: &str) -> Option<Image> {
    let data = named(name)?;
    Image::load_from_svg_data(svg(data).as_bytes()).ok()
}

/// Drawn in black so a theme role can colourise it.
fn svg(data: &IconData) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="{}" fill="none" stroke="black" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
        data.view_box.unwrap_or("0 0 24 24"),
        data.stroke_width.unwrap_or("2"),
        data.data,
    )
}

fn named(name: &str) -> Option<&'static IconData> {
    use icondata_lu as lu;
    Some(match name {
        "app-window" => lu::LuAppWindow,
        "arrow-left" => lu::LuArrowLeft,
        "arrow-right" => lu::LuArrowRight,
        "calculator" => lu::LuCalculator,
        "calendar-clock" => lu::LuCalendarClock,
        "check" => lu::LuCheck,
        "circle-dot" => lu::LuCircleDot,
        "circle-alert" => lu::LuCircleAlert,
        "circle-arrow-down" => lu::LuCircleArrowDown,
        "circle-power" => lu::LuCirclePower,
        "clipboard-list" => lu::LuClipboardList,
        "clipboard-type" => lu::LuClipboardType,
        "columns-3" => lu::LuColumns3,
        "file" => lu::LuFile,
        "gamepad-2" => lu::LuGamepad2,
        "git-pull-request" => lu::LuGitPullRequest,
        "github" => lu::LuGithub,
        "grid-2x2" => lu::LuGrid2x2,
        "image" => lu::LuImage,
        "loader-circle" => lu::LuLoaderCircle,
        "link" => lu::LuLink,
        "lock" => lu::LuLock,
        "maximize" => lu::LuMaximize,
        "maximize-2" => lu::LuMaximize2,
        "minimize-2" => lu::LuMinimize2,
        "monitor" => lu::LuMonitor,
        "moon" => lu::LuMoon,
        "panel-bottom" => lu::LuPanelBottom,
        "panel-left" => lu::LuPanelLeft,
        "panel-right" => lu::LuPanelRight,
        "panel-top" => lu::LuPanelTop,
        "refresh-cw" => lu::LuRefreshCw,
        "search" => lu::LuSearch,
        "settings" => lu::LuSettings,
        "sparkles" => lu::LuSparkles,
        "square" => lu::LuSquare,
        "sun" => lu::LuSun,
        "sun-dim" => lu::LuSunDim,
        "terminal" => lu::LuTerminal,
        "trash-2" => lu::LuTrash2,
        "triangle-alert" => lu::LuTriangleAlert,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const REGISTRY: [&str; 40] = [
        "app-window",
        "arrow-left",
        "arrow-right",
        "calculator",
        "calendar-clock",
        "check",
        "circle-dot",
        "circle-alert",
        "circle-arrow-down",
        "circle-power",
        "clipboard-list",
        "clipboard-type",
        "columns-3",
        "file",
        "gamepad-2",
        "git-pull-request",
        "github",
        "grid-2x2",
        "loader-circle",
        "link",
        "lock",
        "maximize",
        "maximize-2",
        "minimize-2",
        "monitor",
        "moon",
        "panel-bottom",
        "panel-left",
        "panel-right",
        "panel-top",
        "refresh-cw",
        "search",
        "settings",
        "sparkles",
        "square",
        "sun",
        "sun-dim",
        "terminal",
        "trash-2",
        "triangle-alert",
    ];

    #[test]
    fn every_name_in_the_registry_resolves_to_an_image() {
        let icons = Icons::default();
        for name in REGISTRY {
            let icon = icons.get(Some(&format!("{NAMED_ICON}{name}")));
            match icon {
                Icon::Named(image) => assert_eq!(image.size().width, 24, "{name}"),
                _ => panic!("{name} did not resolve"),
            }
        }
    }

    #[test]
    fn an_unknown_name_falls_back_to_the_placeholder() {
        let icons = Icons::default();
        assert!(matches!(
            icons.get(Some(&format!("{NAMED_ICON}no-such-icon"))),
            Icon::Missing
        ));
        assert!(matches!(icons.get(None), Icon::Missing));
    }

    fn file_icon(name: &str) -> String {
        let path =
            std::env::temp_dir().join(format!("dango-icon-{}-{name}.png", uuid::Uuid::new_v4()));
        std::fs::copy(
            concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icons/32x32.png"),
            &path,
        )
        .unwrap();
        path.to_string_lossy().into_owned()
    }

    #[test]
    fn a_file_asked_for_in_two_renders_in_a_row_is_decoded_once() {
        let icons = Icons::default();
        let path = file_icon("kept");
        for _ in 0..2 {
            assert!(matches!(icons.get(Some(&path)), Icon::File(_)));
            assert!(matches!(icons.get(Some(&path)), Icon::File(_)));
            icons.rendered();
        }
        assert_eq!(icons.decoded.get(), 1);
    }

    #[test]
    fn a_file_a_render_did_not_ask_for_is_let_go() {
        let icons = Icons::default();
        let (first, second) = (file_icon("first"), file_icon("second"));
        icons.get(Some(&first));
        icons.rendered();
        icons.get(Some(&second));
        icons.rendered();
        assert!(!icons.shown.borrow().contains_key(&first));

        icons.get(Some(&first));
        assert_eq!(icons.decoded.get(), 3);
    }

    #[test]
    fn the_size_of_a_file_icon_is_read_once_across_shows() {
        let icons = Icons::default();
        let path = file_icon("sized");
        icons.get(Some(&path));
        icons.rendered();
        icons.forget_files();
        std::fs::remove_file(&path).unwrap();
        image::RgbImage::new(600, 900)
            .save_with_format(&path, image::ImageFormat::Png)
            .unwrap();

        icons.get(Some(&path));

        assert_eq!(icons.decoded.get(), 2, "the header was read again");
    }

    #[test]
    fn a_missing_file_falls_back_to_the_placeholder() {
        let icons = Icons::default();
        let path = std::env::temp_dir().join("dango-no-such-icon.png");
        assert!(matches!(
            icons.get(Some(path.to_str().unwrap())),
            Icon::Missing
        ));
    }

    fn large_image() -> String {
        let path =
            std::env::temp_dir().join(format!("dango-wallpaper-{}.png", uuid::Uuid::new_v4()));
        let mut seed = 7u32;
        let image = image::RgbImage::from_fn(1600, 900, |_, _| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let [a, b, c, _] = seed.to_le_bytes();
            image::Rgb([a, b, c])
        });
        image.save(&path).unwrap();
        assert!(std::fs::metadata(&path).unwrap().len() > LARGE_FILE_BYTES);
        path.to_string_lossy().into_owned()
    }

    fn temp_dir() -> PathBuf {
        std::env::temp_dir().join(format!("dango-thumbnails-{}", uuid::Uuid::new_v4()))
    }

    #[test]
    fn a_thumbnail_is_kept_on_disk_for_a_later_run() {
        let (dir, path) = (temp_dir(), large_image());
        let shrunk = cached_thumbnail(&IconCache::new(dir.clone()), &path).unwrap();
        let key = thumbnail_key(&path).unwrap();

        let cache = IconCache::new(dir);
        let cached = image::open(cache.path(&key).unwrap()).unwrap().to_rgba8();

        assert_eq!(cached.dimensions(), shrunk.dimensions());
    }

    #[test]
    fn a_thumbnail_deleted_while_running_is_written_again() {
        let (dir, path) = (temp_dir(), large_image());
        let cache = IconCache::new(dir);
        cached_thumbnail(&cache, &path).unwrap();
        let saved = cache.path(&thumbnail_key(&path).unwrap()).unwrap();
        std::fs::remove_file(&saved).unwrap();

        cached_thumbnail(&cache, &path).unwrap();

        assert!(Path::new(&saved).exists());
    }

    #[test]
    fn a_changed_file_gets_a_new_thumbnail() {
        let path = large_image();
        let before = thumbnail_key(&path);
        std::fs::write(&path, b"changed").unwrap();

        assert_ne!(thumbnail_key(&path), before);
    }

    #[test]
    fn a_large_file_is_shown_shrunk() {
        let icons = Icons::default();

        let Icon::File(image) = icons.get(Some(&large_image())) else {
            panic!("expected the image");
        };

        assert_eq!(image.size().width, THUMBNAIL_SIDE);
        assert_eq!(icons.decoded.get(), 0, "the full image was decoded");
    }

    #[test]
    fn a_large_file_is_shrunk_off_the_ui_thread_once() {
        let (sender, finished) = std::sync::mpsc::channel();
        let mut icons = Icons::default();
        icons.set_thumbnail_sink(
            Arc::new(move |path, pixels| {
                let _ = sender.send((path, pixels));
            }),
            temp_dir(),
        );
        let path = large_image();

        let first = icons.get(Some(&path));
        let again = icons.get(Some(&path));
        let (shrunk, pixels) = finished
            .recv_timeout(std::time::Duration::from_secs(10))
            .unwrap();
        icons.add_thumbnail(shrunk, pixels);
        icons.rendered();

        assert!(matches!(first, Icon::Missing));
        assert!(matches!(again, Icon::Missing));
        assert!(finished.try_recv().is_err(), "it was shrunk twice");
        assert!(matches!(icons.get(Some(&path)), Icon::File(_)));
    }

    fn cover_art() -> String {
        let path = std::env::temp_dir().join(format!("dango-cover-{}.png", uuid::Uuid::new_v4()));
        image::RgbImage::from_pixel(600, 900, image::Rgb([40, 80, 120]))
            .save(&path)
            .unwrap();
        assert!(std::fs::metadata(&path).unwrap().len() <= LARGE_FILE_BYTES);
        path.to_string_lossy().into_owned()
    }

    #[test]
    fn an_image_larger_than_an_icon_is_decoded_off_the_ui_thread_at_full_size() {
        let (sender, finished) = std::sync::mpsc::channel();
        let mut icons = Icons::default();
        icons.set_thumbnail_sink(
            Arc::new(move |path, pixels| {
                let _ = sender.send((path, pixels));
            }),
            temp_dir(),
        );
        let path = cover_art();

        let first = icons.get(Some(&path));
        let (decoded, pixels) = finished
            .recv_timeout(std::time::Duration::from_secs(10))
            .unwrap();
        icons.add_thumbnail(decoded, pixels);

        assert!(matches!(first, Icon::Missing));
        assert_eq!(icons.decoded.get(), 0);
        let Icon::File(image) = icons.get(Some(&path)) else {
            panic!("expected the image");
        };
        assert_eq!(image.size().height, 900);
    }

    #[test]
    fn large_files_are_shrunk_one_after_another_on_one_thread() {
        let (sender, finished) = std::sync::mpsc::channel();
        let mut icons = Icons::default();
        icons.set_thumbnail_sink(
            Arc::new(move |path, _| {
                let _ = sender.send((path, std::thread::current().id()));
            }),
            temp_dir(),
        );
        let paths = [large_image(), large_image(), large_image()];

        for path in &paths {
            icons.get(Some(path));
        }
        let done: Vec<_> = (0..3)
            .map(|_| {
                finished
                    .recv_timeout(std::time::Duration::from_secs(20))
                    .unwrap()
            })
            .collect();

        let order: Vec<&String> = done.iter().map(|(path, _)| path).collect();
        assert_eq!(order, paths.iter().collect::<Vec<_>>());
        assert!(done.iter().all(|(_, thread)| *thread == done[0].1));
    }
}
