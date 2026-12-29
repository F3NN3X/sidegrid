//! Which devices are touchscreens, by their USB numbers, in `cache/`. One that has WinUSB looks like any other device with it, such as a
//! keyboard that got it by mistake. So what Windows said before that counts, and what a display was set up with.
use crate::log;
use crate::store::disk;
use std::collections::BTreeSet;
use std::path::Path;

const FILE: &str = "cache/touchscreens.json";
/// Those that have WinUSB, as long as they do: the driver stays when a display no longer has its touchscreen, and also when Sidegrid is
/// uninstalled. The uninstaller asks whether there is such a file (desktop/installer.nsh).
const DRIVERS: &str = "cache/touch-drivers.json";
const MOST: usize = 200;

/// All that are known to be touchscreens.
pub fn read(root: &Path) -> BTreeSet<String> {
    let bytes = disk::read(root, &root.join(FILE)).ok().flatten();
    let known = bytes.and_then(|bytes| serde_json::from_slice(&bytes).ok());
    known.unwrap_or_default()
}

/// These are touchscreens. Gives all that are known to be.
pub fn touchscreens(root: &Path, now: impl IntoIterator<Item = String>) -> BTreeSet<String> {
    let mut known = read(root);
    let count = known.len();
    known.extend(now.into_iter().take(MOST.saturating_sub(count)));
    if known.len() > count {
        let bytes = serde_json::to_vec(&known).unwrap_or_default();
        if let Err(why) = disk::write(root, &root.join(FILE), &bytes) {
            log::say(&format!(
                "which touchscreens there are can't be kept: {why}"
            ));
        }
    }
    known
}

/// What was seen of the touchscreens that are plugged in: whether each has WinUSB. Of the others what was seen last stays.
pub fn drivers(root: &Path, seen: impl IntoIterator<Item = (String, bool)>) {
    let file = root.join(DRIVERS);
    let bytes = disk::read(root, &file).ok().flatten();
    let before: BTreeSet<String> = bytes
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let mut all = before.clone();
    for (usb, has) in seen {
        if !has {
            all.remove(&usb);
        } else if all.len() < MOST {
            all.insert(usb);
        }
    }
    if all == before {
        return;
    }
    let done = if all.is_empty() {
        disk::remove(root, &file)
    } else {
        disk::write(root, &file, &serde_json::to_vec(&all).unwrap_or_default())
    };
    if let Err(why) = done {
        log::say(&format!(
            "which touchscreens have WinUSB can't be kept: {why}"
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_driver_is_known_until_it_is_seen_to_be_gone() {
        let root = std::env::temp_dir().join(format!("sidegrid-drivers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("made");
        let file = root.join(DRIVERS);
        let see = |all: &[(&str, bool)]| {
            drivers(&root, all.iter().map(|(usb, has)| (usb.to_string(), *has)));
            file.exists()
        };
        assert!(!see(&[("222A:0001", false)]));
        assert!(see(&[("222A:0001", true), ("222A:0002", true)]));
        assert!(see(&[]), "unplugged");
        assert!(see(&[("222A:0001", false)]), "the other one has it still");
        assert!(!see(&[("222A:0002", false)]));
        std::fs::remove_dir_all(&root).expect("gone");
    }
}
