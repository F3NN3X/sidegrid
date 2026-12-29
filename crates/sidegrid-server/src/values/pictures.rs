//! The pictures that sources hand over, such as the cover of what is playing. They are only in memory. Of those that are files, such as
//! the covers of games, only the place is kept.
use crate::store::{Place, disk};
use axum::body::Bytes;
use sidegrid_formats::foreign::is_bound;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

/// The one that is shown, and the one before it: a page may still be fetching that.
const KEPT: usize = 2;

pub struct Picture {
    version: String,
    /// What its first bytes say it is.
    pub media_type: String,
    pub bytes: Bytes,
    /// Whether a page may keep it. Not what its service wants shown and never kept.
    pub may_stay: bool,
}

/// By the name of the value, the newest last.
#[derive(Default)]
pub struct Pictures {
    kept: Mutex<HashMap<String, Vec<Arc<Picture>>>>,
    /// Those that are files: the version of each, and where it is.
    places: Mutex<HashMap<String, (String, Place)>>,
}

impl Pictures {
    /// Its version, which changes with every byte.
    pub fn keep(&self, name: &str, bytes: Vec<u8>, media_type: &str) -> String {
        let version = disk::version(&bytes);
        let mut all = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let of_name = all.entry(name.to_string()).or_default();
        of_name.retain(|p| p.version != version);
        of_name.push(Arc::new(Picture {
            version: version.clone(),
            media_type: media_type.to_string(),
            bytes: bytes.into(),
            may_stay: !is_bound(name),
        }));
        if of_name.len() > KEPT {
            of_name.remove(0);
        }
        version
    }

    /// Lets go of those of the names below `under`, but for `kept`.
    pub fn leave(&self, under: &str, kept: &HashSet<String>) {
        let mut all = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let is_below = |name: &str| {
            let rest = name.strip_prefix(under);
            rest.is_some_and(|rest| rest.starts_with('.'))
        };
        all.retain(|name, _| !is_below(name) || kept.contains(name));
    }

    /// `may` says for the name of a value whether whoever asks may see it.
    pub fn find(&self, version: &str, may: impl Fn(&str) -> bool) -> Option<Arc<Picture>> {
        let all = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let all = all
            .iter()
            .filter(|(name, _)| may(name))
            .flat_map(|(_, p)| p);
        // The same one can be of two names.
        all.filter(|p| p.version == version)
            .min_by_key(|p| p.may_stay)
            .cloned()
    }

    /// Remembers where one is. `stamp` is another number when the file was written again.
    pub fn point(&self, name: &str, place: Place, stamp: u64) -> String {
        let version = disk::version(format!("{place:?} {stamp}").as_bytes());
        let mut all = self.places.lock().unwrap_or_else(PoisonError::into_inner);
        all.insert(name.to_string(), (version.clone(), place));
        version
    }

    /// Where the one with this version is, for whoever may see its value.
    pub fn place(&self, version: &str, may: impl Fn(&str) -> bool) -> Option<Place> {
        let all = self.places.lock().unwrap_or_else(PoisonError::into_inner);
        let mut all = all.iter().filter(|(name, _)| may(name));
        let found = all.find(|(_, (own, _))| own == version);
        found.map(|(_, (_, place))| place.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_are_kept_of_each_name() {
        let pictures = Pictures::default();
        let versions: Vec<_> = (0..3)
            .map(|n| pictures.keep("a", vec![n], "image/png"))
            .collect();
        pictures.keep("b", vec![9], "image/png");
        assert!(pictures.find(&versions[0], |_| true).is_none());
        assert!(pictures.find(&versions[1], |_| true).is_some());
        assert_eq!(
            pictures.find(&versions[2], |_| true).expect("kept").bytes,
            [2][..]
        );
        let cover = pictures.keep("spotify.cover", vec![2], "image/png");
        let is_kept = |version: &str| pictures.find(version, |_| true).expect("kept").may_stay;
        assert!(!is_kept(&cover), "also when another name has the same");
        assert!(is_kept(&versions[1]));
        pictures.keep("a", vec![1], "image/png");
        assert!(
            pictures.find(&versions[2], |_| true).is_some(),
            "the same one again pushes none out"
        );
    }
}
