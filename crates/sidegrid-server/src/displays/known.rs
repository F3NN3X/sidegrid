//! Which devices are touchscreens, by their USB numbers, in `cache/`. One that has WinUSB looks like any other device with it, such as a
//! keyboard that got it by mistake. So what Windows said before that counts, and what a display was set up with.
use crate::log;
use crate::store::disk;
use std::collections::BTreeSet;
use std::path::Path;

const FILE: &str = "cache/touchscreens.json";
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
