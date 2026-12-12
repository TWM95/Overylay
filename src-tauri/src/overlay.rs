//! Where the overlay windows sit on screen, and "move mode".
//!
//! The overlay windows:
//!
//! - `overlay`: the League build card. It's click-through, so it can't be
//!   dragged. Move mode (Ctrl+Shift+M, or the button in the main window) lets
//!   it take the mouse until you press Done.
//! - `tft-comps`, `tft-items` and `tft-augments`: the TFT boxes, and
//!   `mayhem-augments`, the one box in ARAM: Mayhem games. Each is its own small window
//!   that takes the mouse only over its own area, so you can drag it by its
//!   title bar, resize it from its corner, scroll, hover and click in it, and
//!   minimize it to a small tab. They're saved as soon as you let go.
//!
//! Each window's spot, size (and for boxes, whether it's minimized) is saved in
//! the app's config folder: `overlay-layout.json` for the build card, and
//! `overlay-<label>.json` for each box.

use crate::saved;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow,
    WebviewWindowBuilder,
};

const LAYOUT_VERSION: u32 = 1;

/// The League build card (click-through).
pub const BUILD: &str = "overlay";
/// The TFT comps box.
pub const TFT_COMPS: &str = "tft-comps";
/// The TFT items box.
pub const TFT_ITEMS: &str = "tft-items";
/// The TFT augment tier box (your own letters).
pub const TFT_AUGMENTS: &str = "tft-augments";
pub const TFT_BOXES: [&str; 3] = [TFT_COMPS, TFT_ITEMS, TFT_AUGMENTS];
/// The Mayhem augment tier box (your own letters), next to the build card.
pub const MAYHEM_AUGMENTS: &str = "mayhem-augments";
/// What shows in an ARAM: Mayhem game.
pub const MAYHEM_WINDOWS: [&str; 2] = [BUILD, MAYHEM_AUGMENTS];
pub const ALL: [&str; 5] = [BUILD, TFT_COMPS, TFT_ITEMS, TFT_AUGMENTS, MAYHEM_AUGMENTS];

pub fn is_box(label: &str) -> bool {
    TFT_BOXES.contains(&label) || label == MAYHEM_AUGMENTS
}

/// Default spot and size, and the smallest size, in logical pixels (before Windows display scaling).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spec {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub min_width: f64,
    pub min_height: f64,
    pub minimized: bool,
}

pub const BUILD_SPEC: Spec = Spec {
    x: 24.0,
    y: 140.0,
    width: 320.0,
    height: 480.0,
    min_width: 200.0,
    min_height: 120.0,
    minimized: false,
};

const COMPS_SPEC: Spec = Spec {
    x: 24.0,
    y: 140.0,
    width: 340.0,
    height: 470.0,
    min_width: 240.0,
    min_height: 160.0,
    minimized: false,
};

/// The items box starts as a tab next to the comps box, since it's mostly a reference.
const ITEMS_SPEC: Spec = Spec {
    x: 376.0,
    y: 140.0,
    width: 300.0,
    height: 330.0,
    min_width: 220.0,
    min_height: 160.0,
    minimized: true,
};

/// The augment boxes start as a tab, since you open them when you need them.
/// The TFT one sits next to the items tab.
const TFT_AUGMENTS_SPEC: Spec = Spec {
    x: 516.0,
    y: 140.0,
    width: 300.0,
    height: 420.0,
    min_width: 220.0,
    min_height: 160.0,
    minimized: true,
};

/// The Mayhem one sits next to the build card.
const MAYHEM_AUGMENTS_SPEC: Spec = Spec {
    x: 356.0,
    ..TFT_AUGMENTS_SPEC
};

/// A minimized box is a small tab this size.
pub const TAB_SPEC: Spec = Spec {
    width: 132.0,
    height: 30.0,
    min_width: 132.0,
    min_height: 30.0,
    ..COMPS_SPEC
};

pub fn spec(label: &str) -> Spec {
    match label {
        TFT_COMPS => COMPS_SPEC,
        TFT_ITEMS => ITEMS_SPEC,
        TFT_AUGMENTS => TFT_AUGMENTS_SPEC,
        MAYHEM_AUGMENTS => MAYHEM_AUGMENTS_SPEC,
        _ => BUILD_SPEC,
    }
}

/// Whether move mode is on. Shared by the hotkey, the buttons and the watcher.
pub static MOVE_MODE: AtomicBool = AtomicBool::new(false);

pub fn moving() -> bool {
    MOVE_MODE.load(Ordering::SeqCst)
}

/// What's saved on disk. Position in physical pixels (exact on screen),
/// size in logical pixels (so it looks the same if display scaling changes).
/// For a minimized box, the size is the size it opens back up to.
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
    pub minimized: bool,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            version: LAYOUT_VERSION,
            x: BUILD_SPEC.x as i32,
            y: BUILD_SPEC.y as i32,
            width: BUILD_SPEC.width,
            height: BUILD_SPEC.height,
            minimized: false,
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

/// Keeps a window fully on a monitor.
///
/// It stays on the monitor that shows most of it. If it isn't on any monitor
/// (say a second screen was unplugged), it goes back to its default spot on
/// the first monitor, which should be the main one. It's shrunk if it's
/// bigger than the monitor. A minimized box is placed as its small tab.
pub fn fit_on_screen(layout: &Layout, screens: &[Screen], spec: &Spec) -> Option<Placement> {
    let sane = |v: f64, min: f64, default: f64| {
        if v.is_finite() && v > 0.0 {
            v.max(min)
        } else {
            default
        }
    };
    let (width, height) = if layout.minimized {
        (TAB_SPEC.width, TAB_SPEC.height)
    } else {
        (
            sane(layout.width, spec.min_width, spec.width),
            sane(layout.height, spec.min_height, spec.height),
        )
    };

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
                s.x as i64 + (spec.x * s.scale) as i64,
                s.y as i64 + (spec.y * s.scale) as i64,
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

/// Each box's layout as it is now, so moves and resizes can be saved, and a
/// minimized box remembers the size it opens back up to.
struct Boxes {
    layouts: HashMap<String, Layout>,
    /// Bumped on every move or resize, so only the last one in a burst saves.
    generation: HashMap<String, u64>,
}

static BOXES: LazyLock<Mutex<Boxes>> = LazyLock::new(|| {
    Mutex::new(Boxes {
        layouts: HashMap::new(),
        generation: HashMap::new(),
    })
});

fn file_name(label: &str) -> String {
    if label == BUILD {
        "overlay-layout.json".into()
    } else {
        format!("overlay-{label}.json")
    }
}

fn load(app: &AppHandle, label: &str) -> Option<Layout> {
    saved::read(app, &file_name(label))
}

fn save(app: &AppHandle, label: &str, layout: &Layout) {
    saved::write(app, &file_name(label), layout, true, "the overlay position");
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

/// A window's current spot, as it would be saved. A box keeps its remembered
/// open size and minimized state; only its spot comes from the window.
fn current(window: &WebviewWindow) -> tauri::Result<Layout> {
    let pos = window.outer_position()?;
    let label = window.label();
    if is_box(label)
        && let Some(saved) = BOXES.lock().unwrap().layouts.get(label).copied()
    {
        let mut layout = Layout {
            x: pos.x,
            y: pos.y,
            ..saved
        };
        if !saved.minimized {
            let size = window
                .inner_size()?
                .to_logical::<f64>(window.scale_factor()?);
            layout.width = size.width;
            layout.height = size.height;
        }
        return Ok(layout);
    }
    let size = window
        .inner_size()?
        .to_logical::<f64>(window.scale_factor()?);
    Ok(Layout {
        version: LAYOUT_VERSION,
        x: pos.x,
        y: pos.y,
        width: size.width,
        height: size.height,
        minimized: false,
    })
}

fn set_min_size(window: &WebviewWindow, layout: &Layout) -> tauri::Result<()> {
    let s = if layout.minimized {
        TAB_SPEC
    } else {
        spec(window.label())
    };
    window.set_min_size(Some(tauri::LogicalSize::new(s.min_width, s.min_height)))
}

fn place(window: &WebviewWindow, layout: &Layout) -> tauri::Result<()> {
    let label = window.label();
    if is_box(label) {
        BOXES
            .lock()
            .unwrap()
            .layouts
            .insert(label.to_string(), *layout);
    }
    set_min_size(window, layout)?;
    if let Some(p) = fit_on_screen(layout, &screens(window), &spec(label)) {
        // Position first, so the size uses the scaling of the monitor it lands on.
        window.set_position(PhysicalPosition::new(p.x, p.y))?;
        window.set_size(PhysicalSize::new(p.width, p.height))?;
    }
    Ok(())
}

fn default_layout(window: &WebviewWindow) -> Layout {
    let s = spec(window.label());
    let (x, y, scale) = match screens(window).first() {
        Some(m) => (m.x, m.y, m.scale),
        None => (0, 0, 1.0),
    };
    Layout {
        version: LAYOUT_VERSION,
        x: x + (s.x * scale) as i32,
        y: y + (s.y * scale) as i32,
        width: s.width,
        height: s.height,
        minimized: s.minimized,
    }
}

/// The overlay window with this label. It's only created the first time it's
/// needed (from its settings in tauri.conf.json), hidden, where it was last saved.
pub fn ensure(app: &AppHandle, label: &str) -> tauri::Result<WebviewWindow> {
    if let Some(window) = app.get_webview_window(label) {
        return Ok(window);
    }
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == label)
        .ok_or(tauri::Error::WindowNotFound)?
        .clone();
    let window = WebviewWindowBuilder::from_config(app, &config)?.build()?;
    let layout = load(app, label).unwrap_or_else(|| default_layout(&window));
    place(&window, &layout)?;
    // The build card lets clicks pass through to the game. Boxes take the
    // mouse over their own area.
    window.set_ignore_cursor_events(label == BUILD)?;
    Ok(window)
}

/// Closes the overlay windows not in `keep`, so a League game doesn't hold the
/// TFT boxes in memory (and the other way round). They come back when needed.
pub fn close_others(app: &AppHandle, keep: &[&str]) {
    for label in ALL {
        if !keep.contains(&label)
            && let Some(window) = app.get_webview_window(label)
        {
            let _ = window.destroy();
        }
    }
}

/// Before showing: pull a window back on screen in case monitors changed.
pub fn keep_on_screen(window: &WebviewWindow) -> tauri::Result<()> {
    place(window, &current(window)?)
}

/// Whether a box is minimized now.
pub fn is_minimized(label: &str) -> bool {
    BOXES
        .lock()
        .unwrap()
        .layouts
        .get(label)
        .is_some_and(|l| l.minimized)
}

/// Minimizes a box to a small tab, or opens it back up, and saves it.
pub fn set_minimized(
    app: &AppHandle,
    window: &WebviewWindow,
    minimized: bool,
) -> tauri::Result<()> {
    let label = window.label().to_string();
    if !is_box(&label) {
        return Ok(());
    }
    let mut layout = current(window)?;
    if layout.minimized == minimized {
        return Ok(());
    }
    layout.minimized = minimized;
    place(window, &layout)?;
    save(app, &label, &layout);
    app.emit_to(label.as_str(), "box-minimized", minimized)?;
    Ok(())
}

/// A box was moved or resized (by dragging it): remember it, and save once
/// it stops moving.
pub fn box_changed(window: &WebviewWindow) {
    let label = window.label().to_string();
    if !is_box(&label) {
        return;
    }
    let Ok(layout) = current(window) else { return };
    let generation = {
        let mut boxes = BOXES.lock().unwrap();
        boxes.layouts.insert(label.clone(), layout);
        let g = boxes.generation.entry(label.clone()).or_insert(0);
        *g += 1;
        *g
    };
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(600)).await;
        let latest = {
            let boxes = BOXES.lock().unwrap();
            (boxes.generation.get(&label) == Some(&generation))
                .then(|| boxes.layouts.get(&label).copied())
                .flatten()
        };
        if let Some(layout) = latest {
            save(&app, &label, &layout);
        }
    });
}

/// Turns move mode on for the given windows (showing them if they're hidden).
/// Returns false if there's nothing to move (the overlay is off).
pub fn start_moving(app: &AppHandle, labels: &[&str]) -> tauri::Result<bool> {
    if labels.is_empty() {
        return Ok(false);
    }
    let mut shown_now = false;
    for label in labels {
        let window = ensure(app, label)?;
        if !window.is_visible()? {
            keep_on_screen(&window)?;
            window.show()?;
            shown_now = true;
        }
        if *label == BUILD {
            window.set_resizable(true)?;
            window.set_ignore_cursor_events(false)?;
            let _ = window.set_focus();
        }
    }
    if shown_now {
        app.emit("overlay-visibility", true)?;
    }
    MOVE_MODE.store(true, Ordering::SeqCst);
    app.emit("overlay-move-mode", true)?;
    Ok(true)
}

/// Turns move mode off, saves where the windows are, and makes the build card click-through again.
pub fn stop_moving(app: &AppHandle) -> tauri::Result<()> {
    if !MOVE_MODE.swap(false, Ordering::SeqCst) {
        return Ok(());
    }
    for label in ALL {
        let Some(window) = app.get_webview_window(label) else {
            continue;
        };
        if !window.is_visible().unwrap_or(false) {
            continue;
        }
        // Pull it back if it was dragged partly off screen, then save.
        let _ = keep_on_screen(&window);
        if let Ok(layout) = current(&window) {
            save(app, label, &layout);
        }
        if label == BUILD {
            window.set_ignore_cursor_events(true)?;
            window.set_resizable(false)?;
        }
    }
    app.emit("overlay-move-mode", false)?;
    Ok(())
}

/// Puts every overlay window back at its default spot and size, and forgets the saved ones.
pub fn reset(app: &AppHandle) -> tauri::Result<()> {
    for label in ALL {
        saved::remove(app, &file_name(label));
        if let Some(window) = app.get_webview_window(label) {
            let layout = default_layout(&window);
            place(&window, &layout)?;
            if is_box(label) {
                app.emit_to(label, "box-minimized", layout.minimized)?;
            }
        }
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

    const RIGHT_ONLY: Screen = Screen {
        x: 0,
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
        let p = fit_on_screen(&at(100, 200, 320.0, 480.0), &[MAIN], &BUILD_SPEC).unwrap();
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
        let p = fit_on_screen(&at(1800, 900, 320.0, 480.0), &[MAIN], &BUILD_SPEC).unwrap();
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
        let p = fit_on_screen(&at(2500, 300, 320.0, 480.0), &[MAIN], &BUILD_SPEC).unwrap();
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
        let p = fit_on_screen(&at(2000, 100, 320.0, 480.0), &[MAIN, RIGHT], &BUILD_SPEC).unwrap();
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
        let p = fit_on_screen(&at(0, 0, 1000.0, 900.0), &[small], &BUILD_SPEC).unwrap();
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
        let p = fit_on_screen(&at(0, 0, f64::NAN, 10.0), &[MAIN], &BUILD_SPEC).unwrap();
        assert_eq!((p.width, p.height), (320, 120));
    }

    #[test]
    fn no_monitors_means_no_change() {
        assert_eq!(fit_on_screen(&Layout::default(), &[], &BUILD_SPEC), None);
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
        assert!(!l.minimized);
    }

    #[test]
    fn a_minimized_box_is_a_small_tab_that_remembers_its_size() {
        let l = Layout {
            minimized: true,
            ..at(500, 300, 340.0, 470.0)
        };
        let p = fit_on_screen(&l, &[RIGHT_ONLY], &spec(TFT_COMPS)).unwrap();
        // Tab size at 150% scaling.
        assert_eq!((p.width, p.height), (198, 45));
        assert_eq!((p.x, p.y), (500, 300));
        // The saved open size is untouched.
        assert_eq!((l.width, l.height), (340.0, 470.0));
    }

    #[test]
    fn boxes_have_their_own_defaults() {
        // A box lost off screen goes back to its own default spot.
        let p = fit_on_screen(&at(9000, 9000, 300.0, 330.0), &[MAIN], &spec(TFT_ITEMS)).unwrap();
        assert_eq!((p.x, p.y), (376, 140));
        assert!(spec(TFT_ITEMS).minimized);
        assert!(!spec(TFT_COMPS).minimized);
        assert!(is_box(TFT_COMPS) && is_box(TFT_ITEMS) && !is_box(BUILD));
        assert!(is_box(TFT_AUGMENTS) && is_box(MAYHEM_AUGMENTS));
        assert!(spec(TFT_AUGMENTS).minimized && spec(MAYHEM_AUGMENTS).minimized);
    }
}
