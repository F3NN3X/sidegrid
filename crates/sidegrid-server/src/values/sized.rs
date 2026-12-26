//! The pictures of [`super::pictures`] that are files, as they were made for a page: few are made at once, and the last ones are kept.
use axum::body::Bytes;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// All that are kept, in bytes. A cover as a wall shows it has some 20 to 90 KB, by how wide it is drawn, so 500 of them fit.
const MOST: usize = 64 * 1024 * 1024;
/// How many are read and made at once. Whoever wants another one waits, before anything of it is read.
const AT_ONCE: usize = 2;

/// How its file ends, and its bytes.
pub type Made = (&'static str, Bytes);

#[derive(Default)]
struct Kept {
    /// By the version and the width, with when each was last asked for, as a number that only goes up.
    all: HashMap<(String, u32), (Made, u64)>,
    size: usize,
    asked: u64,
}

pub struct Sized {
    kept: Mutex<Kept>,
    turns: Arc<Semaphore>,
}

impl Default for Sized {
    fn default() -> Self {
        Self {
            kept: Mutex::default(),
            turns: Arc::new(Semaphore::new(AT_ONCE)),
        }
    }
}

impl Sized {
    /// Waits until one may be made. Whoever has gone by then waits no longer, and theirs is never made.
    pub async fn turn(&self) -> Option<OwnedSemaphorePermit> {
        Arc::clone(&self.turns).acquire_owned().await.ok()
    }

    pub fn find(&self, version: &str, wide: u32) -> Option<Made> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.asked += 1;
        let now = kept.asked;
        let (made, asked) = kept.all.get_mut(&(version.to_string(), wide))?;
        *asked = now;
        Some(made.clone())
    }

    /// Keeps this one, and lets go of those that nobody has asked for the longest.
    pub fn keep(&self, version: &str, wide: u32, made: Made) {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = &mut *kept;
        if made.1.len() > MOST {
            return;
        }
        kept.asked += 1;
        kept.size += made.1.len();
        let key = (version.to_string(), wide);
        if let Some((old, _)) = kept.all.insert(key, (made, kept.asked)) {
            kept.size -= old.1.len();
        }
        while kept.size > MOST {
            let oldest = kept.all.iter().min_by_key(|(_, (_, asked))| *asked);
            let Some(key) = oldest.map(|(key, _)| key.clone()) else {
                break;
            };
            if let Some((old, _)) = kept.all.remove(&key) {
                kept.size -= old.1.len();
            }
        }
    }
}

#[test]
fn it_keeps_what_was_asked_for_last_and_has_an_end() {
    let sized = Sized::default();
    let third = || ("jpg", Bytes::from(vec![0; MOST / 3]));
    for wide in [1, 2, 3] {
        sized.keep("a", wide, third());
    }
    assert!(sized.find("a", 1).is_some());
    sized.keep("b", 1, third());
    assert!(sized.find("a", 2).is_none() && sized.find("a", 1).is_some());
    sized.keep("b", 2, ("jpg", Bytes::from(vec![0; MOST + 1])));
    assert!(sized.find("b", 2).is_none() && sized.find("b", 1).is_some());
}
