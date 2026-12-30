//! Where the windows are and how large. It is kept when they close, and fitted to the monitors there are when they open again.
use crate::server::Keeper;
use sidegrid_server::log;
use sidegrid_server::store::{self, disk};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use tauri::{LogicalSize, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};
use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, IsZoomed};

/// Safe to delete: the windows then open as at first.
const FILE: &str = "cache/windows.json";

/// Left, top, width and height, in the monitors' own pixels. Of what is seen: Windows keeps a few more round it, to pull at.
type Rect = (i32, i32, u32, u32);

/// By the window's name: where it is when it isn't maximised, and whether it is.
pub struct Places {
    root: PathBuf,
    all: Mutex<BTreeMap<String, (Rect, bool)>>,
}

impl Places {
    pub fn read(root: PathBuf) -> Self {
        let json = disk::read(&root, &root.join(FILE)).ok().flatten();
        let all = json.and_then(|json| serde_json::from_slice(&json).ok());
        Self {
            root,
            all: Mutex::new(all.unwrap_or_default()),
        }
    }

    #[allow(unsafe_code)]
    pub fn remember(&self, window: &WebviewWindow) {
        let (Ok(handle), Ok(at), Ok(size)) =
            (window.hwnd(), window.inner_position(), window.inner_size())
        else {
            return;
        };
        // Windows itself: what Tauri says of this is still the old when the window has moved already.
        // SAFETY: both only look, and say no for a window that is gone.
        let (hidden, full) = unsafe { (IsIconic(handle.0) != 0, IsZoomed(handle.0) != 0) };
        // Minimised it is far outside of every monitor.
        if hidden {
            return;
        }
        let now = (at.x, at.y, size.width, size.height);
        let mut all = self.all.lock().unwrap_or_else(PoisonError::into_inner);
        let place = all.entry(window.label().to_owned()).or_insert((now, full));
        *place = (if full { below(place.0, now) } else { now }, full);
    }

    pub fn write(&self) {
        let all = self.all.lock().unwrap_or_else(PoisonError::into_inner);
        let json = serde_json::to_vec(&*all).unwrap_or_default();
        if let Err(e) = disk::write(&self.root, &self.root.join(FILE), &json) {
            log::say(&format!("where the windows are can't be kept: {e}"));
        }
    }
}

/// Puts a new window where it was, or in the middle of the main monitor in its usual size.
pub fn put(
    window: &WebviewWindow,
    usual: LogicalSize<f64>,
    least: LogicalSize<f64>,
) -> tauri::Result<()> {
    let places = window.state::<Places>();
    let (settings, _) = store::settings(window.state::<Keeper>().root(), Duration::ZERO);
    let keeps = settings.start.and_then(|start| start.bounds) != Some(false);
    let before = {
        let all = places.all.lock().unwrap_or_else(PoisonError::into_inner);
        all.get(window.label()).copied().filter(|_| keeps)
    };
    // The main one first.
    let main = window.primary_monitor()?;
    let monitors = main.iter().cloned().chain(window.available_monitors()?);
    let areas: Vec<Rect> = monitors
        .map(|monitor| {
            let area = monitor.work_area();
            let (at, size) = (area.position, area.size);
            (at.x, at.y, size.width, size.height)
        })
        .collect();
    let scale = main.map_or(1.0, |main| main.scale_factor());
    let size: PhysicalSize<u32> = usual.to_physical(scale);
    let place = fitted(
        before.map(|(rect, _)| rect),
        (size.width, size.height),
        &areas,
    );
    if let Some((x, y, width, height)) = place {
        // First to its monitor: on one with another scale Windows changes the size on the way.
        window.set_position(PhysicalPosition::new(x, y))?;
        // Windows only holds the user's hand to the least size, and here it counts as the monitor has it.
        let least: PhysicalSize<u32> = least.to_physical(window.scale_factor()?);
        let least = (least.width, least.height);
        let (x, y, width, height) = at_least((x, y, width, height), least, &areas);
        let (seen, all) = (window.inner_position()?, window.outer_position()?);
        let (x, y) = (x + all.x - seen.x, y + all.y - seen.y);
        window.set_position(PhysicalPosition::new(x, y))?;
        window.set_size(PhysicalSize::new(width, height))?;
    }
    places.remember(window);
    if before.is_some_and(|(_, full)| full) {
        window.maximize()?;
        places.remember(window);
    }
    Ok(())
}

/// The place of a window that is maximised, for when it isn't any more: Windows moves it from monitor to monitor like that too.
fn below(place: Rect, full: Rect) -> Rect {
    let middle = |at: i32, long: u32| i64::from(at) + i64::from(long) / 2;
    let is_in =
        |at: i64, from: i32, long: u32| (0..i64::from(long)).contains(&(at - i64::from(from)));
    let stays = is_in(middle(place.0, place.2), full.0, full.2)
        && is_in(middle(place.1, place.3), full.1, full.3);
    if stays {
        place
    } else {
        (full.0, full.1, place.2.min(full.2), place.3.min(full.3))
    }
}

/// The same place, no smaller than this, and still whole on its monitor: one with less room than that has all of it.
fn at_least(place: Rect, least: (u32, u32), areas: &[Rect]) -> Rect {
    let (x, y, width, height) = place;
    let is_in = |at: i32, from: i32, long: u32| {
        (0..i64::from(long)).contains(&(i64::from(at) - i64::from(from)))
    };
    let own = areas
        .iter()
        .find(|area| is_in(x, area.0, area.2) && is_in(y, area.1, area.3));
    let larger = (x, y, width.max(least.0), height.max(least.1));
    own.and_then(|own| fitted(Some(larger), least, &[*own]))
        .unwrap_or(larger)
}

/// Where a window goes: where it was, whole on the monitor that had most of it. When it had no place, or its monitor is gone, it goes to
/// the middle of the first one. `areas` are the monitors without their taskbars. None without a monitor.
fn fitted(before: Option<Rect>, usual: (u32, u32), areas: &[Rect]) -> Option<Rect> {
    let along = |a: i32, long: u32, b: i32, wide: u32| {
        let (a, b) = (i64::from(a), i64::from(b));
        ((a + i64::from(long)).min(b + i64::from(wide)) - a.max(b)).max(0)
    };
    let shared = |rect: Rect, area: Rect| {
        along(rect.0, rect.2, area.0, area.2) * along(rect.1, rect.3, area.1, area.3)
    };
    let on = before.and_then(|rect| {
        let had = areas.iter().map(|area| (shared(rect, *area), *area));
        had.filter(|(much, _)| *much > 0)
            .max_by_key(|(much, _)| *much)
            .map(|(_, area)| (rect, area))
    });
    let (at, size, area) = match on {
        Some((rect, area)) => (Some((rect.0, rect.1)), (rect.2, rect.3), area),
        None => (None, before.map_or(usual, |r| (r.2, r.3)), *areas.first()?),
    };
    let one = |at: Option<i32>, long: u32, from: i32, wide: u32| {
        let long = long.min(wide);
        let room = (wide - long).cast_signed();
        let at = at.map_or(from + room / 2, |at| at.clamp(from, from + room));
        (at, long)
    };
    let (x, width) = one(at.map(|at| at.0), size.0, area.0, area.2);
    let (y, height) = one(at.map(|at| at.1), size.1, area.1, area.3);
    Some((x, y, width, height))
}

#[test]
fn a_window_opens_where_it_can_be_seen() {
    const MAIN: Rect = (0, 0, 1920, 1040);
    /// Left of it, and higher.
    const LEFT: Rect = (-2560, -400, 2560, 1400);
    const USUAL: (u32, u32) = (1440, 900);
    let both = |before| fitted(Some(before), USUAL, &[MAIN, LEFT]);
    // The first time, also on a monitor that is smaller than it.
    assert_eq!(fitted(None, USUAL, &[MAIN]), Some((240, 70, 1440, 900)));
    let small = (0, 0, 1280, 680);
    assert_eq!(fitted(None, USUAL, &[small]), Some(small));
    // Where it was, on either.
    for stays in [(100, 80, 1200, 700), (-2000, -300, 1600, 1000), LEFT] {
        assert_eq!(both(stays), Some(stays));
    }
    // Partly outside, or between the two: whole on the one that has most of it.
    assert_eq!(both((1500, 900, 1000, 700)), Some((920, 340, 1000, 700)));
    assert_eq!(both((-900, 0, 1000, 700)), Some((-1000, 0, 1000, 700)));
    // Its monitor is gone, or has fewer pixels now.
    let gone = fitted(Some((-2000, -300, 1600, 1000)), USUAL, &[MAIN]);
    assert_eq!(gone, Some((160, 20, 1600, 1000)));
    let less = fitted(Some((100, 80, 3000, 2000)), USUAL, &[MAIN]);
    assert_eq!(less, Some(MAIN));
    // Moved to the other monitor while it was maximised.
    assert_eq!(below((100, 80, 1200, 700), MAIN), (100, 80, 1200, 700));
    assert_eq!(below((100, 80, 1200, 700), LEFT), (-2560, -400, 1200, 700));
    let large = below((1400, 100, 2200, 1200), small);
    assert_eq!(large, small, "as large as the smaller one at most");
    // Its least size has more pixels at a higher scale: it stays on the monitor it is on, also beside another.
    let right = (1920, 0, 1920, 1040);
    let grown = |place| at_least(place, (1440, 900), &[MAIN, right]);
    assert_eq!(grown((900, 300, 1000, 700)), (480, 140, 1440, 900));
    assert_eq!(grown((100, 80, 1600, 950)), (100, 80, 1600, 950));
    let all = at_least((900, 300, 1000, 700), (1920, 1200), &[MAIN, right]);
    assert_eq!(all, MAIN);
    // A file that somebody wrote anything into.
    let far = (i32::MAX, i32::MIN, u32::MAX, 0);
    assert_eq!(both(far), Some((0, 520, 1920, 0)));
    assert_eq!(fitted(None, USUAL, &[]), None);
}
