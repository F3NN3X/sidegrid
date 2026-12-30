//! The monitors, as Windows' own settings read and arrange them.
#![allow(unsafe_code)]
use super::{Found, One, Screens, Signal};
use crate::pc::monitors::{are_remote, name_of, query};
use std::ptr::null;
use windows_sys::Win32::Devices::Display::{
    DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE,
    DISPLAYCONFIG_MODE_INFO_TYPE_TARGET, DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_RATIONAL,
    DISPLAYCONFIG_SOURCE_MODE, DISPLAYCONFIG_VIDEO_SIGNAL_INFO, QDC_ALL_PATHS,
    QDC_ONLY_ACTIVE_PATHS, SDC_APPLY, SDC_SAVE_TO_DATABASE, SDC_USE_DATABASE_CURRENT,
    SDC_USE_SUPPLIED_DISPLAY_CONFIG, SDC_VALIDATE, SET_DISPLAY_CONFIG_FLAGS, SetDisplayConfig,
};
use windows_sys::Win32::Foundation::LUID;

/// That a path has no mode of its own, and that it is on: `wingdi.h` has both.
const NO_MODE: u32 = u32::MAX;
const IS_ON: u32 = 1;

pub struct Windows;

/// Which end of which graphics card.
type End = (u32, i32, u32);

fn end(card: LUID, id: u32) -> End {
    (card.LowPart, card.HighPart, id)
}

/// Every way from a picture to a monitor that is there, with Windows' path of that monitor.
type Way = (DISPLAYCONFIG_PATH_INFO, String);

/// The ways to all monitors that are plugged in.
fn ways() -> Vec<Way> {
    let (paths, _) = query(QDC_ALL_PATHS);
    let mut names: Vec<(End, String)> = Vec::new();
    let mut all = Vec::new();
    for path in paths {
        let to = path.targetInfo;
        if to.targetAvailable == 0 {
            continue;
        }
        let at = end(to.adapterId, to.id);
        let known = names.iter().find(|(own, _)| *own == at);
        let name = match known {
            Some((_, name)) => name.clone(),
            None => {
                let name = name_of(to.adapterId, to.id).1;
                names.push((at, name.clone()));
                name
            }
        };
        if !name.is_empty() {
            all.push((path, name));
        }
    }
    all
}

/// Those that are on, as Windows says them.
fn now(paths: &[DISPLAYCONFIG_PATH_INFO], modes: &[DISPLAYCONFIG_MODE_INFO]) -> Option<Vec<One>> {
    let mut pictures: Vec<End> = Vec::new();
    let mut all = Vec::new();
    for path in paths {
        let (from, to) = (path.sourceInfo, path.targetInfo);
        let picture = end(from.adapterId, from.id);
        let number = pictures.iter().position(|own| *own == picture);
        let number = number.unwrap_or_else(|| {
            pictures.push(picture);
            pictures.len() - 1
        });
        // SAFETY: without the flag for virtual modes both of these are places in the list, and what lies there says what it is.
        let (source, signal) = unsafe {
            let source = modes.get(from.Anonymous.modeInfoIdx as usize)?;
            let signal = modes.get(to.Anonymous.modeInfoIdx as usize);
            if source.infoType != DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE {
                return None;
            }
            let signal = signal.filter(|mode| mode.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_TARGET);
            let signal =
                signal.map(|mode| signal_of(&mode.Anonymous.targetMode.targetVideoSignalInfo));
            (source.Anonymous.sourceMode, signal)
        };
        let (title, path) = name_of(to.adapterId, to.id);
        all.push(One {
            path,
            title,
            x: source.position.x,
            y: source.position.y,
            width: source.width,
            height: source.height,
            picture: number as u32,
            format: source.pixelFormat,
            rotation: to.rotation,
            scaling: to.scaling,
            lines: to.scanLineOrdering,
            refresh: (to.refreshRate.Numerator, to.refreshRate.Denominator),
            signal,
        });
    }
    Some(all)
}

fn signal_of(own: &DISPLAYCONFIG_VIDEO_SIGNAL_INFO) -> Signal {
    let two = |of: DISPLAYCONFIG_RATIONAL| (of.Numerator, of.Denominator);
    Signal {
        rate: own.pixelRate,
        across: two(own.hSyncFreq),
        down: two(own.vSyncFreq),
        active: (own.activeSize.cx, own.activeSize.cy),
        total: (own.totalSize.cx, own.totalSize.cy),
        // SAFETY: the other thing in there is the same number in parts.
        standard: unsafe { own.Anonymous.videoStandard },
        lines: own.scanLineOrdering,
    }
}

fn info_of(own: &Signal) -> DISPLAYCONFIG_VIDEO_SIGNAL_INFO {
    let rational = |(numerator, denominator): (u32, u32)| DISPLAYCONFIG_RATIONAL {
        Numerator: numerator,
        Denominator: denominator,
    };
    let mut info = DISPLAYCONFIG_VIDEO_SIGNAL_INFO {
        pixelRate: own.rate,
        ..Default::default()
    };
    (info.hSyncFreq, info.vSyncFreq) = (rational(own.across), rational(own.down));
    (info.activeSize.cx, info.activeSize.cy) = own.active;
    (info.totalSize.cx, info.totalSize.cy) = own.total;
    info.Anonymous.videoStandard = own.standard;
    info.scanLineOrdering = own.lines;
    info
}

type Config = (Vec<DISPLAYCONFIG_PATH_INFO>, Vec<DISPLAYCONFIG_MODE_INFO>);

/// What Windows is to be told for these. None: one of them isn't there, or its graphics card has no picture left for it.
fn config(all: &[One], ways: &[Way]) -> Option<Config> {
    let (mut paths, mut modes) = (Vec::new(), Vec::new());
    // Which end each picture comes from, and where its size is in the list.
    let mut pictures: Vec<(u32, End, u32)> = Vec::new();
    for one in all {
        let mine = ways
            .iter()
            .filter(|(_, name)| name.eq_ignore_ascii_case(&one.path));
        let from = |way: &Way| end(way.0.sourceInfo.adapterId, way.0.sourceInfo.id);
        let known = pictures.iter().find(|(number, ..)| *number == one.picture);
        let known = known.map(|(_, end, at)| (*end, *at));
        let (way, at) = match known {
            Some((end, at)) => (mine.into_iter().find(|way| from(way) == end)?, at),
            None => {
                let is_free = |way: &&Way| pictures.iter().all(|(_, end, _)| *end != from(way));
                let way = mine.into_iter().find(is_free)?;
                let at = modes.len() as u32;
                let mut mode = DISPLAYCONFIG_MODE_INFO {
                    infoType: DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE,
                    id: way.0.sourceInfo.id,
                    adapterId: way.0.sourceInfo.adapterId,
                    ..Default::default()
                };
                let mut size = DISPLAYCONFIG_SOURCE_MODE::default();
                (size.width, size.height, size.pixelFormat) = (one.width, one.height, one.format);
                (size.position.x, size.position.y) = (one.x, one.y);
                mode.Anonymous.sourceMode = size;
                modes.push(mode);
                pictures.push((one.picture, from(way), at));
                (way, at)
            }
        };
        let mut path = way.0;
        path.flags = IS_ON;
        path.sourceInfo.statusFlags = 0;
        path.sourceInfo.Anonymous.modeInfoIdx = at;
        let to = &mut path.targetInfo;
        to.statusFlags = 0;
        (to.rotation, to.scaling, to.scanLineOrdering) = (one.rotation, one.scaling, one.lines);
        (to.refreshRate.Numerator, to.refreshRate.Denominator) = one.refresh;
        to.Anonymous.modeInfoIdx = NO_MODE;
        if let Some(signal) = &one.signal {
            to.Anonymous.modeInfoIdx = modes.len() as u32;
            let mut mode = DISPLAYCONFIG_MODE_INFO {
                infoType: DISPLAYCONFIG_MODE_INFO_TYPE_TARGET,
                id: to.id,
                adapterId: to.adapterId,
                ..Default::default()
            };
            mode.Anonymous.targetMode.targetVideoSignalInfo = info_of(signal);
            modes.push(mode);
        }
        paths.push(path);
    }
    Some((paths, modes))
}

fn set(all: &[One], how: SET_DISPLAY_CONFIG_FLAGS) -> Result<(), String> {
    let gone = || "A monitor isn't connected or is off.".to_string();
    let (paths, modes) = config(all, &ways()).ok_or_else(gone)?;
    let flags = SDC_USE_SUPPLIED_DISPLAY_CONFIG | how;
    let (many, sizes) = (paths.len() as u32, modes.len() as u32);
    // SAFETY: both lists are as long as is said, and live through the call.
    let done = unsafe { SetDisplayConfig(many, paths.as_ptr(), sizes, modes.as_ptr(), flags) };
    match done {
        0 => Ok(()),
        code => Err(format!(
            "Windows can't arrange the monitors like this ({code})."
        )),
    }
}

impl Screens for Windows {
    fn find(&self) -> Result<Found, String> {
        let no = || "Windows didn't say how the monitors are.".to_string();
        let (paths, modes) = query(QDC_ONLY_ACTIVE_PATHS);
        let on = now(&paths, &modes).ok_or_else(no)?;
        if on.is_empty() || on.iter().any(|one| one.path.is_empty()) {
            return Err(no());
        }
        let mut there: Vec<_> = ways().into_iter().map(|(_, name)| name).collect();
        there.sort();
        there.dedup();
        Ok(Found {
            on,
            there,
            is_remote: are_remote(),
        })
    }

    fn test(&self, all: &[One]) -> Result<(), String> {
        set(all, SDC_VALIDATE)
    }

    // Never with leave to change it: Windows would choose another one and say nothing.
    fn show(&self, all: &[One], saves: bool) -> Result<(), String> {
        let saves = if saves { SDC_SAVE_TO_DATABASE } else { 0 };
        set(all, SDC_APPLY | saves)
    }

    fn last(&self) -> Result<(), String> {
        // SAFETY: with this flag Windows takes no lists.
        let done =
            unsafe { SetDisplayConfig(0, null(), 0, null(), SDC_APPLY | SDC_USE_DATABASE_CURRENT) };
        match done {
            0 => Ok(()),
            code => Err(format!(
                "Windows didn't bring its last arrangement back ({code})."
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A way from this picture of a card to this monitor.
    fn way(picture: u32, monitor: u32) -> Way {
        let mut path = DISPLAYCONFIG_PATH_INFO::default();
        path.sourceInfo.id = picture;
        path.targetInfo.id = monitor;
        path.targetInfo.targetAvailable = 1;
        (path, format!("m{monitor}"))
    }

    fn one(monitor: u32, picture: u32, x: i32) -> One {
        let signal = Signal {
            rate: 1000 + u64::from(monitor),
            ..Signal::default()
        };
        One {
            path: format!("M{monitor}"),
            x,
            width: 1920,
            height: 1080,
            picture,
            rotation: 1,
            refresh: (60, 1),
            signal: Some(signal),
            ..One::default()
        }
    }

    #[test]
    fn each_monitor_gets_a_picture_and_those_that_share_one_get_the_same() {
        let ways: Vec<_> = (0..3)
            .flat_map(|picture| (0..3).map(move |monitor| way(picture, monitor)))
            .collect();
        let all = [one(2, 0, 0), one(0, 1, 1920), one(1, 1, 1920)];
        let (paths, modes) = config(&all, &ways).expect("they are there");
        let ends: Vec<_> = paths
            .iter()
            .map(|path| (path.sourceInfo.id, path.targetInfo.id))
            .collect();
        assert_eq!(ends, [(0, 2), (1, 0), (1, 1)]);
        // Two pictures and three signals. What is told is read as the same again, but for the names.
        assert_eq!(modes.len(), 5);
        let read = now(&paths, &modes).expect("it is whole");
        for (own, read) in all.iter().zip(&read) {
            let path = own.path.clone();
            let read = One {
                path,
                ..read.clone()
            };
            assert_eq!(*own, read);
        }
        assert!(config(&[one(5, 0, 0)], &ways).is_none(), "it isn't there");
        let few: Vec<_> = (0..2).map(|monitor| way(0, monitor)).collect();
        assert!(config(&[one(0, 0, 0), one(1, 1, 1920)], &few).is_none());
    }

    /// Only looks, and says nothing of what it saw but how many: `cargo test -p sidegrid-server windows_is_told -- --ignored --nocapture`.
    #[test]
    #[ignore = "it reads the monitors of whoever runs it"]
    fn windows_is_told_what_it_says_itself() {
        let (paths, modes) = query(QDC_ONLY_ACTIVE_PATHS);
        let on = now(&paths, &modes).expect("it says so");
        let (told, sizes) = config(&on, &ways()).expect("they are there");
        let again = now(&told, &sizes).expect("it is whole");
        assert_eq!(on, again);
        assert_eq!((told.len(), sizes.len()), (paths.len(), modes.len()));
        let is_turned = on.iter().any(|one| one.width < one.height);
        println!(
            "{} monitors, one is higher than wide: {is_turned}",
            on.len()
        );
    }
}
