//! Where Rust Panel is on another PC, with the key it gave. It is kept like a connection, so its key is sealed for that address and goes
//! into a backup as the others do. It is none in the lists: which program the sensors come from is in the settings alone.
use super::kinds::own;
use super::typed::origin;
use super::{Not, Saved, Typed, lock};
use crate::log;
use sidegrid_sources::rust_panel::{ID, KEY};
use sidegrid_sources::{Secret, infopanel};
use std::sync::Arc;

/// The one that is kept.
pub struct Panel {
    id: String,
    pub address: String,
    /// None: it needs none, or it doesn't open on this PC.
    pub key: Option<Secret>,
}

impl Panel {
    /// Whether this address is where it is. Its key is good for no other.
    pub fn is_at(&self, address: &str) -> bool {
        origin(&self.address).is_some_and(|own| origin(address) == Some(own))
    }
}

impl Saved {
    pub fn panel(&self) -> Option<Panel> {
        let known = Arc::clone(&lock(&self.known));
        let one = known.iter().find(|one| one.belongs == ID)?;
        let ready = one.own.as_ref();
        Some(Panel {
            id: one.id.clone(),
            address: one.address.clone()?,
            key: ready.and_then(|own| own.secrets.get(KEY).cloned()),
        })
    }

    /// Whether this can be an address of it, before a code is spent on it.
    pub fn could_be_panel(&self, address: &str) -> Result<(), Not> {
        let kind = own(ID).ok_or(Not::Missing)?;
        let typed = Typed::at(ID, address).check(&kind);
        typed.map(|_| ()).map_err(Not::Typed)
    }

    /// Keeps this address, with this key when there is a new one. A key for another address goes.
    pub fn keep_panel(&self, address: &str, key: Option<Secret>) -> Result<(), Not> {
        let mut typed = Typed::at(ID, address);
        if let Some(key) = key {
            typed.put_secret(KEY, key);
        }
        match self.panel() {
            Some(panel) => self.change(&panel.id, typed),
            None => self.add(typed).map(|_| ()),
        }
    }

    /// Another address was chosen in the settings. When Rust Panel is somewhere else now, what was kept for it goes. It stays while the
    /// sensors come from InfoPanel 2, or from whatever is found.
    pub fn moved(&self, chosen: Option<&str>) {
        let Some(chosen) = chosen.filter(|address| *address != infopanel::PLACE) else {
            return;
        };
        let Some(panel) = self.panel().filter(|panel| !panel.is_at(chosen)) else {
            return;
        };
        if self.remove(&panel.id).is_err() {
            log::say("the key of a Rust Panel that isn't chosen any more can't be thrown away");
        }
    }
}
