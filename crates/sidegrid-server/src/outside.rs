//! The pictures from the internet that a screen names. They are fetched here and kept in `cache/pictures/`, so no page goes there itself, and
//! the last good one is there when the internet isn't. Who may ask for which is looked at before anybody comes here.
use crate::clock;
use crate::store::{Store, disk, picture};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sidegrid_formats::{can_be_drawn, outside};
use sidegrid_sources::Net;
use sidegrid_sources::asking::{Answer, Got, Reach, Validators};
use std::collections::HashMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

const FOLDER: &str = "cache/pictures";
/// No larger than one of the user's own can be.
const LARGEST: usize = 20 * 1024 * 1024;
const ACCEPT: &str = "image/webp, image/png, image/jpeg";
/// So many are fetched at once. One address always waits for the same place, so it is never fetched twice at a time.
const AT_ONCE: usize = 4;
/// How long one is shown without asking whether there is a newer one.
const FRESH: Duration = Duration::from_secs(3600);
/// How long one isn't asked for again that is no picture.
const PAUSE: Duration = Duration::from_secs(300);
/// All of them together, and how long one stays that no page asks for.
const MOST: u64 = 200 * 1024 * 1024;
const OLDEST: Duration = Duration::from_secs(30 * 86_400);
/// How exactly it is known when one was asked for last.
const DAY: Duration = Duration::from_secs(86_400);
const NOT_ONE: &str = "What is at this address is no picture that can be used: a PNG, JPEG or WebP, at most 8192 pixels a side.";

/// What stands before the picture in its file, on a line of its own.
#[derive(Default, Serialize, Deserialize)]
struct About {
    /// When its server was asked last, in milliseconds since 1970.
    asked: u64,
    etag: Option<String>,
    modified: Option<String>,
}

struct Kept {
    about: About,
    bytes: Vec<u8>,
}

impl Kept {
    fn is_fresh(&self) -> bool {
        let since = clock::millis().checked_sub(self.about.asked);
        since.is_some_and(|since| u128::from(since) < FRESH.as_millis())
    }
}

/// A picture, and what its first bytes say it is.
pub type Picture = (&'static str, Vec<u8>);

fn read(bytes: Vec<u8>) -> Option<Picture> {
    let end = picture::extension(&bytes).filter(|end| can_be_drawn(&bytes, end))?;
    let kind = match end {
        "png" => "image/png",
        "jpg" => "image/jpeg",
        _ => "image/webp",
    };
    Some((kind, bytes))
}

pub struct Outside {
    store: Arc<Store>,
    turns: [tokio::sync::Mutex<()>; AT_ONCE],
    /// The files of those that were no picture, and since when.
    wrong: Mutex<HashMap<PathBuf, Instant>>,
}

impl Outside {
    pub fn new(store: Arc<Store>) -> Self {
        Self {
            store,
            turns: Default::default(),
            wrong: Mutex::default(),
        }
    }

    async fn files<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Path) -> T + Send + 'static,
    ) -> Option<T> {
        let store = Arc::clone(&self.store);
        let done = tokio::task::spawn_blocking(move || store.within(work)).await;
        done.ok()
    }

    async fn kept(&self, file: &Path) -> Option<Kept> {
        let file = file.to_path_buf();
        self.files(move |root| kept(root, &file)).await?
    }

    /// The picture at an address that a screen names, or why there is none.
    pub async fn picture(&self, address: &str) -> Result<Picture, String> {
        let url = outside::picture(address)?;
        let sum = Sha256::digest(address.as_bytes());
        let file = self.store.root().join(FOLDER).join(disk::hex(&sum));
        if let Some(kept) = self.kept(&file).await.filter(Kept::is_fresh) {
            return read(kept.bytes).ok_or_else(|| NOT_ONE.into());
        }
        let _turn = self.turns[usize::from(sum[0]) % AT_ONCE].lock().await;
        // Somebody else may have fetched it meanwhile.
        let kept = self.kept(&file).await;
        if kept.as_ref().is_some_and(Kept::is_fresh) || self.is_wrong(&file) {
            let last = kept.and_then(|kept| read(kept.bytes));
            return last.ok_or_else(|| NOT_ONE.into());
        }
        let known = kept.as_ref().map(|kept| Validators {
            etag: kept.about.etag.clone(),
            modified: kept.about.modified.clone(),
        });
        let net = Net::outside()?;
        let answer = net.get(&url, Reach::Public, ACCEPT, known.as_ref(), LARGEST);
        let last = kept.and_then(|kept| read(kept.bytes));
        let (found, validators) = match (answer.await, last) {
            (
                Ok(Answer::New(Got {
                    body, validators, ..
                })),
                last,
            ) => match (read(body), last) {
                (Some(found), _) => (found, validators),
                (None, last) => {
                    self.set_wrong(file);
                    return last.ok_or_else(|| NOT_ONE.into());
                }
            },
            (Ok(Answer::Same { .. }), Some(last)) => (last, known.unwrap_or_default()),
            (Ok(Answer::Same { .. }), None) => return Err(NOT_ONE.into()),
            (Err(_), Some(last)) => return Ok(last),
            (Err(fail), None) => return Err(fail.plain()),
        };
        let about = About {
            asked: clock::millis(),
            etag: validators.etag,
            modified: validators.modified,
        };
        let (kind, bytes) = found;
        let bytes = self.files(move |root| {
            // It can be shown all the same when there is no room for it.
            if keep(root, &file, &about, &bytes).is_ok() {
                tidy(root);
            }
            bytes
        });
        let bytes = bytes.await.ok_or("Something went wrong.")?;
        Ok((kind, bytes))
    }

    fn is_wrong(&self, file: &Path) -> bool {
        let wrong = self.wrong.lock().unwrap_or_else(PoisonError::into_inner);
        wrong.get(file).is_some_and(|since| since.elapsed() < PAUSE)
    }

    fn set_wrong(&self, file: PathBuf) {
        let mut wrong = self.wrong.lock().unwrap_or_else(PoisonError::into_inner);
        wrong.retain(|_, since| since.elapsed() < PAUSE);
        wrong.insert(file, Instant::now());
    }
}

/// The one that is in this file. Its file says with its time when that was wanted last.
fn kept(root: &Path, file: &Path) -> Option<Kept> {
    let mut bytes = disk::read(root, file).ok()??;
    let end = bytes.iter().position(|byte| *byte == b'\n')?;
    let about = serde_json::from_slice(&bytes[..end]).ok()?;
    bytes.drain(..=end);
    let last = fs::metadata(file).and_then(|about| about.modified()).ok()?;
    if last.elapsed().is_ok_and(|since| since > DAY) {
        let _ = File::options()
            .write(true)
            .open(file)
            .and_then(|file| file.set_modified(SystemTime::now()));
        tidy(root);
    }
    Some(Kept { about, bytes })
}

fn keep(root: &Path, file: &Path, about: &About, picture: &[u8]) -> std::io::Result<()> {
    let mut bytes = serde_json::to_vec(about)?;
    bytes.push(b'\n');
    bytes.extend(picture);
    disk::write(root, file, &bytes)
}

/// Takes away what nobody wanted for long, and then the oldest until the rest has room.
fn tidy(root: &Path) {
    let folder = root.join(FOLDER);
    let names = disk::names(root, &folder).unwrap_or_default();
    let one = |name: String| {
        let file = folder.join(name);
        let about = fs::metadata(&file).ok()?;
        Some((about.modified().ok()?, about.len(), file))
    };
    let mut all: Vec<_> = names.into_iter().filter_map(one).collect();
    all.sort_by(|a, b| b.cmp(a));
    let mut size = 0;
    for (last, length, file) in all {
        size += length;
        if size > MOST || last.elapsed().is_ok_and(|since| since > OLDEST) {
            let _ = disk::remove(root, &file);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_that_is_huge_once_it_is_drawn_is_none() {
        let png = |side: u32| {
            let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
            bytes.extend([side.to_be_bytes(), side.to_be_bytes()].concat());
            bytes
        };
        assert!(read(png(8_192)).is_some());
        assert!(read(png(22_000)).is_none());
        assert!(read(png(8_192)[..18].to_vec()).is_none());
    }

    #[test]
    fn what_nobody_wanted_for_long_goes_and_the_rest_has_an_end() {
        let root = std::env::temp_dir().join(format!("sidegrid-outside-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let folder = root.join(FOLDER);
        fs::create_dir_all(&folder).expect("made");
        let put = |name: &str, days: u64, size: u64| {
            let file = File::create(folder.join(name)).expect("made");
            file.set_len(size).expect("as large");
            let last = SystemTime::now() - Duration::from_secs(days * 86_400);
            file.set_modified(last).expect("as old");
        };
        put("new", 0, MOST / 2);
        put("older", 2, MOST / 3);
        put("too-much", 3, MOST / 3);
        put("too-old", 31, 1);
        tidy(&root);
        let left = disk::names(&root, &folder).expect("listed");
        assert_eq!(left, ["new", "older"]);
        fs::remove_dir_all(root).expect("it goes");
    }
}
