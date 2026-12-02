use display_info::DisplayInfo;
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;

use crate::platform::brightness::DdcMonitor;
use crate::platform::{BrightnessMonitors, Monitor};

pub struct WindowsBrightness;

impl BrightnessMonitors for WindowsBrightness {
    fn external(&self) -> Vec<Box<dyn Monitor>> {
        match DisplayInfo::all() {
            Ok(displays) => displays
                .iter()
                .filter(|display| !display.is_builtin)
                .flat_map(physical)
                .collect(),
            Err(error) => {
                crate::log::append(&format!("brightness: could not list monitors: {error}"));
                Vec::new()
            }
        }
    }

    fn under_pointer(&self) -> Vec<Box<dyn Monitor>> {
        let mut point = POINT { x: 0, y: 0 };
        // SAFETY: plain Win32 call; `point` outlives it.
        if unsafe { GetCursorPos(&mut point) } == 0 {
            return Vec::new();
        }
        match DisplayInfo::from_point(point.x, point.y) {
            Ok(display) if display.is_builtin => Vec::new(),
            Ok(display) => physical(&display),
            Err(error) => {
                crate::log::append(&format!(
                    "brightness: could not read the display under the pointer: {error}"
                ));
                Vec::new()
            }
        }
    }
}

/// Named by the display configuration, as Windows display settings show it.
/// The DDC/CI description is "Generic PnP Monitor" for a monitor without a
/// vendor driver, and differs from the shown name with one.
fn physical(display: &DisplayInfo) -> Vec<Box<dyn Monitor>> {
    // `ddc-winapi` takes `winapi`'s `HMONITOR`, the same handle under another type.
    match ddc_winapi::get_physical_monitors_from_hmonitor(display.raw_handle.0.cast()) {
        Ok(monitors) => monitors
            .into_iter()
            .map(|monitor| {
                // SAFETY: the handle was just returned by the OS and goes into
                // exactly one `Monitor`, whose `Drop` destroys it.
                let monitor = unsafe { ddc_winapi::Monitor::new(monitor) };
                Box::new(DdcMonitor::new(display.friendly_name.clone(), monitor))
                    as Box<dyn Monitor>
            })
            .collect(),
        Err(error) => {
            crate::log::append(&format!(
                "brightness: could not open {}: {error}",
                display.friendly_name
            ));
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prints what this machine's monitors are called:
    /// `cargo test monitors_are_named_as_display_settings_show_them -- --ignored --nocapture`.
    #[test]
    #[ignore = "reads this machine's monitors"]
    fn monitors_are_named_as_display_settings_show_them() {
        let monitors = WindowsBrightness.external();
        for monitor in &monitors {
            eprintln!("{}", monitor.name());
        }
        assert!(monitors
            .iter()
            .all(|monitor| monitor.name() != "Generic PnP Monitor"));
    }
}
