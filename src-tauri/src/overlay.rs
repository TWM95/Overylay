//! Where the overlay sits on screen, and "move mode" for dragging and resizing it.
//!
//! Normally the overlay is click-through, so it can't be dragged. Move mode
//! (Ctrl+Shift+M, or the button in the main window) lets the overlay take the
//! mouse until you press Done. The position and size are saved when you leave
//! move mode, in `overlay-layout.json` in the app's config folder.

use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

const FILE_NAME: &str = "overlay-layout.json";
const LAYOUT_VERSION: u32 = 1;

/// Default and minimum sizes, in logical pixels (before Windows display scaling).
const DEFAULT_WIDTH: f64 = 320.0;
const DEFAULT_HEIGHT: f64 = 480.0;
const MIN_WIDTH: f64 = 200.0;
const MIN_HEIGHT: f64 = 120.0;
/// Default offset from the top-left of the main monitor, in logical pixels.
const DEFAULT_X: f64 = 24.0;
const DEFAULT_Y: f64 = 140.0;

/// Whether move mode is on. Shared by the hotkey, the buttons and the watcher.
pub static MOVE_MODE: AtomicBool = AtomicBool::new(false);

pub fn moving() -> bool {
    MOVE_MODE.load(Ordering::SeqCst)
}

/// What's saved on disk. Position in physical pixels (exact on screen),
/// size in logical pixels (so it looks the same if display scaling changes).
///
/// Every field has a default, so older or newer files still load. A file that
/// doesn't parse is ignored and the default spot is used.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub version: u32,
    pub x: i32,
    pub y: i32,
    pub width: f64,
    pub height: f64,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            version: LAYOUT_VERSION,
            x: DEFAULT_X as i32,
            y: DEFAULT_Y as i32,
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
        }
    }
}

/// A monitor's usable area (without the taskbar), in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
}

/// Where to put the window, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

fn overlap(a: (i64, i64, i64, i64), b: (i64, i64, i64, i64)) -> i64 {
    let w = (a.0 + a.2).min(b.0 + b.2) - a.0.max(b.0);
    let h = (a.1 + a.3).min(b.1 + b.3) - a.1.max(b.1);
    if w > 0 && h > 0 { w * h } else { 0 }
}

/// Keeps the overlay fully on a monitor.
///
/// It stays on the monitor that shows most of it. If it isn't on any monitor
/// (say a second screen was unplugged), it goes back to the default spot on
/// the first monitor, which should be the main one. It's shrunk if it's
/// bigger than the monitor.
pub fn fit_on_screen(layout: &Layout, screens: &[Screen]) -> Option<Placement> {
    let sane = |v: f64, min: f64, default: f64| {
        if v.is_finite() && v > 0.0 {
            v.max(min)
        } else {
            default
        }
    };
    let width = sane(layout.width, MIN_WIDTH, DEFAULT_WIDTH);
    let height = sane(layout.height, MIN_HEIGHT, DEFAULT_HEIGHT);

    let best = screens
        .iter()
        .map(|s| {
            let rect = (
                layout.x as i64,
                layout.y as i64,
                (width * s.scale) as i64,
                (height * s.scale) as i64,
            );
            let area = (s.x as i64, s.y as i64, s.width as i64, s.height as i64);
            (overlap(rect, area), s)
        })
        .max_by_key(|(area, _)| *area);

    let (screen, x, y) = match best {
        Some((area, s)) if area > 0 => (s, layout.x as i64, layout.y as i64),
        _ => {
            let s = screens.first()?;
            (
                s,
                s.x as i64 + (DEFAULT_X * s.scale) as i64,
                s.y as i64 + (DEFAULT_Y * s.scale) as i64,
            )
        }
    };

    let w = ((width * screen.scale).round() as i64).min(screen.width as i64);
    let h = ((height * screen.scale).round() as i64).min(screen.height as i64);
    let x = x.clamp(screen.x as i64, screen.x as i64 + screen.width as i64 - w);
    let y = y.clamp(screen.y as i64, screen.y as i64 + screen.height as i64 - h);
    Some(Placement {
        x: x as i32,
        y: y as i32,
        width: w as u32,
        height: h as u32,
    })
}

fn layout_path(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join(FILE_NAME))
}

fn load(app: &AppHandle) -> Option<Layout> {
    let text = fs::read_to_string(layout_path(app)?).ok()?;
    serde_json::from_str(&text).ok()
}

fn save(app: &AppHandle, layout: &Layout) {
    let Some(path) = layout_path(app) else { return };
    let result = (|| -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        // Write a temp file, then rename, so a crash never leaves a half-written file.
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(layout)?)?;
        fs::rename(&tmp, &path)
    })();
    if let Err(e) = result {
        eprintln!("Couldn't save the overlay position: {e}");
    }
}

fn screens(window: &WebviewWindow) -> Vec<Screen> {
    let mut monitors = window.available_monitors().unwrap_or_default();
    // Put the main monitor first, so a lost overlay goes back there.
    if let Ok(Some(primary)) = window.primary_monitor()
        && let Some(i) = monitors
            .iter()
            .position(|m| m.position() == primary.position())
    {
        let m = monitors.remove(i);
        monitors.insert(0, m);
    }
    monitors
        .iter()
        .map(|m| {
            let area = m.work_area();
            Screen {
                x: area.position.x,
                y: area.position.y,
                width: area.size.width,
                height: area.size.height,
                scale: m.scale_factor(),
            }
        })
        .collect()
}

/// The overlay's current spot, as it would be saved.
fn current(window: &WebviewWindow) -> tauri::Result<Layout> {
    let pos = window.outer_position()?;
    let size = window
        .inner_size()?
        .to_logical::<f64>(window.scale_factor()?);
    Ok(Layout {
        version: LAYOUT_VERSION,
        x: pos.x,
        y: pos.y,
        width: size.width,
        height: size.height,
    })
}

fn place(window: &WebviewWindow, layout: &Layout) -> tauri::Result<()> {
    if let Some(p) = fit_on_screen(layout, &screens(window)) {
        // Position first, so the size uses the scaling of the monitor it lands on.
        window.set_position(PhysicalPosition::new(p.x, p.y))?;
        window.set_size(PhysicalSize::new(p.width, p.height))?;
    }
    Ok(())
}

fn default_layout(window: &WebviewWindow) -> Layout {
    let (x, y, scale) = match screens(window).first() {
        Some(s) => (s.x, s.y, s.scale),
        None => (0, 0, 1.0),
    };
    Layout {
        x: x + (DEFAULT_X * scale) as i32,
        y: y + (DEFAULT_Y * scale) as i32,
        ..Layout::default()
    }
}

/// At startup: put the overlay where it was last saved, or the default spot.
pub fn restore(app: &AppHandle) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window("overlay") else {
        return Ok(());
    };
    window.set_min_size(Some(tauri::LogicalSize::new(MIN_WIDTH, MIN_HEIGHT)))?;
    let layout = load(app).unwrap_or_else(|| default_layout(&window));
    place(&window, &layout)
}

/// Before showing: pull the overlay back on screen in case monitors changed.
pub fn keep_on_screen(window: &WebviewWindow) -> tauri::Result<()> {
    place(window, &current(window)?)
}

/// Turns move mode on. Returns false if it can't (the overlay is off in League games).
pub fn start_moving(app: &AppHandle, allowed: bool) -> tauri::Result<bool> {
    let Some(window) = app.get_webview_window("overlay") else {
        return Ok(false);
    };
    if !allowed {
        return Ok(false);
    }
    if !window.is_visible()? {
        keep_on_screen(&window)?;
        window.show()?;
        app.emit("overlay-visibility", true)?;
    }
    window.set_resizable(true)?;
    window.set_ignore_cursor_events(false)?;
    MOVE_MODE.store(true, Ordering::SeqCst);
    let _ = window.set_focus();
    app.emit("overlay-move-mode", true)?;
    Ok(true)
}

/// Turns move mode off, saves where the overlay is, and makes it click-through again.
pub fn stop_moving(app: &AppHandle) -> tauri::Result<()> {
    if !MOVE_MODE.swap(false, Ordering::SeqCst) {
        return Ok(());
    }
    if let Some(window) = app.get_webview_window("overlay") {
        // Pull it back if it was dragged partly off screen, then save.
        let _ = keep_on_screen(&window);
        if let Ok(layout) = current(&window) {
            save(app, &layout);
        }
        window.set_ignore_cursor_events(true)?;
        window.set_resizable(false)?;
    }
    app.emit("overlay-move-mode", false)?;
    Ok(())
}

/// Puts the overlay back at the default spot and size, and forgets the saved one.
pub fn reset(app: &AppHandle) -> tauri::Result<()> {
    if let Some(path) = layout_path(app) {
        let _ = fs::remove_file(path);
    }
    if let Some(window) = app.get_webview_window("overlay") {
        place(&window, &default_layout(&window))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAIN: Screen = Screen {
        x: 0,
        y: 0,
        width: 1920,
        height: 1040,
        scale: 1.0,
    };
    const RIGHT: Screen = Screen {
        x: 1920,
        y: 0,
        width: 2560,
        height: 1400,
        scale: 1.5,
    };

    fn at(x: i32, y: i32, width: f64, height: f64) -> Layout {
        Layout {
            x,
            y,
            width,
            height,
            ..Layout::default()
        }
    }

    #[test]
    fn keeps_a_spot_that_fits() {
        let p = fit_on_screen(&at(100, 200, 320.0, 480.0), &[MAIN]).unwrap();
        assert_eq!(
            p,
            Placement {
                x: 100,
                y: 200,
                width: 320,
                height: 480
            }
        );
    }

    #[test]
    fn pulls_a_half_off_screen_overlay_back() {
        let p = fit_on_screen(&at(1800, 900, 320.0, 480.0), &[MAIN]).unwrap();
        assert_eq!(
            p,
            Placement {
                x: 1600,
                y: 560,
                width: 320,
                height: 480
            }
        );
    }

    #[test]
    fn moves_back_to_main_monitor_when_its_screen_is_gone() {
        // Saved on the right-hand monitor, which is now unplugged.
        let p = fit_on_screen(&at(2500, 300, 320.0, 480.0), &[MAIN]).unwrap();
        assert_eq!(
            p,
            Placement {
                x: 24,
                y: 140,
                width: 320,
                height: 480
            }
        );
    }

    #[test]
    fn uses_the_scaling_of_its_monitor() {
        let p = fit_on_screen(&at(2000, 100, 320.0, 480.0), &[MAIN, RIGHT]).unwrap();
        assert_eq!(
            p,
            Placement {
                x: 2000,
                y: 100,
                width: 480,
                height: 720
            }
        );
    }

    #[test]
    fn shrinks_an_overlay_bigger_than_the_screen() {
        let small = Screen {
            x: 0,
            y: 0,
            width: 800,
            height: 600,
            scale: 1.0,
        };
        let p = fit_on_screen(&at(0, 0, 1000.0, 900.0), &[small]).unwrap();
        assert_eq!(
            p,
            Placement {
                x: 0,
                y: 0,
                width: 800,
                height: 600
            }
        );
    }

    #[test]
    fn bad_sizes_fall_back_to_defaults_or_minimums() {
        let p = fit_on_screen(&at(0, 0, f64::NAN, 10.0), &[MAIN]).unwrap();
        assert_eq!((p.width, p.height), (320, 120));
    }

    #[test]
    fn no_monitors_means_no_change() {
        assert_eq!(fit_on_screen(&Layout::default(), &[]), None);
    }

    #[test]
    fn old_or_partial_files_still_load() {
        let l: Layout = serde_json::from_str(r#"{"x": 50, "y": 60}"#).unwrap();
        assert_eq!(l, at(50, 60, 320.0, 480.0));
        let l: Layout = serde_json::from_str(
            r#"{"version": 9, "x": 1, "y": 2, "width": 400, "height": 300, "extra": true}"#,
        )
        .unwrap();
        assert_eq!((l.x, l.y, l.width, l.height), (1, 2, 400.0, 300.0));
        assert!(serde_json::from_str::<Layout>("not json").is_err());
    }
}
