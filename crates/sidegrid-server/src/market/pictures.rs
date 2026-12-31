//! The icons and pictures of the packages on Themely. No page goes there itself: they are fetched here, read, made again no larger than they
//! are shown, and kept for 30 days. Only those that Themely shows now.
use super::{Not, Shop, ask};
use crate::outside::Picture;
use crate::store::{Store, disk, made_again, picture};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

const FOLDER: &str = "cache/market/pictures";
const LARGEST: usize = 10 * 1024 * 1024;
const FRESH: Duration = Duration::from_secs(30 * 86_400);
/// So many are fetched at once.
pub const AT_ONCE: usize = 4;

fn name(address: &str) -> String {
    disk::hex(&Sha256::digest(address.as_bytes()))
}

fn kind(bytes: Vec<u8>) -> Option<Picture> {
    let kind = match picture::extension(&bytes)? {
        "png" => "image/png",
        "jpg" => "image/jpeg",
        "webp" => "image/webp",
        _ => return None,
    };
    Some((kind, bytes))
}

/// The one that is kept, and whether it is still fresh.
fn kept(store: &Store, file: &PathBuf) -> Option<(Picture, bool)> {
    let bytes = disk::read(store.root(), file).ok()??;
    let changed = std::fs::metadata(file).and_then(|about| about.modified());
    let is_fresh = changed.is_ok_and(|at| at.elapsed().is_ok_and(|since| since < FRESH));
    Some((kind(bytes)?, is_fresh))
}

/// Takes away those that nobody shows any more.
pub fn tidy(store: &Store, shown: &BTreeSet<String>) {
    let root = store.root();
    let wanted: BTreeSet<_> = shown.iter().map(|address| name(address)).collect();
    let folder = root.join(FOLDER);
    let names = disk::names(root, &folder).unwrap_or_default();
    for old in names.iter().filter(|own| !wanted.contains(*own)) {
        // One that is being written goes with the next start.
        if !disk::is_new(old) {
            let _ = disk::remove(root, &folder.join(old));
        }
    }
}

impl Shop {
    /// The picture at this address, when Themely shows it with one of its packages.
    pub async fn picture(&self, address: &str) -> Result<Picture, Not> {
        let seen = self.kept().await.ok_or(Not::Missing)?;
        let mut all = seen.shelf.values().flat_map(|own| own.pictures());
        if !all.any(|own| own == address) {
            return Err(Not::Missing);
        }
        let file = self.store.root().join(FOLDER).join(name(address));
        let _turn = self.fetching.acquire().await;
        let (store, own) = (Arc::clone(&self.store), file.clone());
        let last = tokio::task::spawn_blocking(move || kept(&store, &own)).await;
        let last = match last.ok().flatten() {
            Some((picture, true)) => return Ok(picture),
            last => last.map(|(picture, _)| picture),
        };
        if !self.is_on {
            return last.ok_or(Not::Missing);
        }
        let bytes = match ask::picture(address, LARGEST).await {
            Ok(bytes) => bytes,
            Err(why) => return last.ok_or(why),
        };
        let store = Arc::clone(&self.store);
        let made = tokio::task::spawn_blocking(move || {
            let (_, bytes) = made_again(&bytes).ok()?;
            // It can be shown all the same when there is no room for it.
            let _ = disk::write(store.root(), &file, &bytes);
            kind(bytes)
        });
        made.await.ok().flatten().or(last).ok_or(Not::Missing)
    }
}
