//! What is installed as it will be once the packages that go in first are in: one from Themely comes with those it needs, and all of them are
//! looked at before the user is asked.
use super::list;
use super::swap::{Change, PACKAGES};
use crate::store::{Refused, Store};
use sidegrid_formats::Known;
use sidegrid_formats::installed::{List, Use, state};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub struct Here {
    pub list: List,
    /// Where the new ones lie until then, by their ids.
    new: BTreeMap<String, PathBuf>,
    /// All that go in together, also those that weren't looked at yet.
    pub together: BTreeSet<String>,
}

impl Here {
    pub fn now(store: &Store) -> Result<Self, Refused> {
        Ok(Self {
            list: store.within(list::read)?,
            new: BTreeMap::new(),
            together: BTreeSet::new(),
        })
    }

    /// This one goes in too.
    pub fn with(&mut self, change: &Change, folder: &Path) {
        change.on(&mut self.list);
        self.new.insert(change.id.clone(), folder.to_path_buf());
    }

    /// This one goes in too, after what is looked at now. It is asked about then, as the one it will be.
    pub fn is_to_come(&self, id: &str) -> bool {
        self.together.contains(id) && !self.new.contains_key(id)
    }

    pub fn state(&self, root: &Path, id: &str) -> Use {
        match self.new.contains_key(id) {
            true => Use::Yes,
            false => state(root, id),
        }
    }

    pub fn folder(&self, root: &Path, id: &str) -> PathBuf {
        let new = self.new.get(id).cloned();
        new.unwrap_or_else(|| root.join(PACKAGES).join(id))
    }

    pub fn read(&self, root: &Path, id: &str) -> Known {
        Known::read(&self.folder(root, id), id)
    }

    /// These, and those that their widgets were made from.
    pub fn and_behind(&self, root: &Path, mut given: Vec<Known>) -> Vec<Known> {
        let mut behind = Known::behind(root, &given);
        behind.retain(|own| !self.new.contains_key(&own.id));
        let new = self.new.keys().filter(|id| Known::is_behind(id, &given));
        behind.extend(new.map(|id| self.read(root, id)));
        given.extend(behind);
        given
    }
}
