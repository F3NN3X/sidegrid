//! Where Rust Panel is on another PC, with the key it gave. It is kept like a connection, so its key is sealed for that address and goes
//! into a backup as the others do. It is none in the lists: which program the sensors come from is in the settings alone.
//!
//! There can be two for a moment: a code is traded before the choice is saved, and until then the one before keeps its key.
use super::kinds::own;
use super::one::One;
use super::typed::origin;
use super::{Not, Saved, Typed, lock};
use crate::log;
use crate::store::written;
use serde_json::{Map, Value};
use sidegrid_sources::rust_panel::{ID, KEY};
use sidegrid_sources::{Secret, infopanel};
use std::sync::Arc;
use std::time::{Duration, Instant};
use url::Url;

/// What comes after the host and the port. A key is for the whole of those, so it is apart from the address.
const PATH: &str = "path";
/// So long the choice may take that a code was typed for. The studio saves it at once.
const SOON: Duration = Duration::from_secs(60);

/// Where each is, as a key is held to it, and since when it waits to be chosen.
pub(super) type Fresh = Vec<(String, Instant)>;

/// One that is kept.
pub struct Panel {
    id: String,
    /// What its key is held to. It is of the address alone: a path that was changed in the file can't make another host of it.
    at: Option<String>,
    pub address: String,
    /// None: it needs none, or it doesn't open on this PC.
    pub key: Option<Secret>,
}

impl Panel {
    fn of(one: &One) -> Option<Self> {
        let address = one.address.as_ref()?;
        let key = one.own.as_ref().and_then(|own| own.secrets.get(KEY));
        let path = Some(one.field(PATH)).filter(|path| path.starts_with('/'));
        Some(Self {
            id: one.id.clone(),
            at: origin(address),
            address: format!("{address}{}", path.unwrap_or_default()),
            key: key.cloned(),
        })
    }
}

fn typed(address: &str) -> Result<Typed, Not> {
    let wrong = || Not::Typed("The address has to start with http:// or https://.".into());
    let url = Url::parse(address.trim()).map_err(|_| wrong())?;
    let path = url.path().trim_end_matches('/');
    let fields = Map::from_iter([(PATH.to_string(), Value::from(path))]);
    Ok(Typed::at(ID, &url.origin().ascii_serialization(), fields))
}

impl Saved {
    fn panels(&self) -> Vec<Panel> {
        let known = Arc::clone(&lock(&self.known));
        let own = known.iter().filter(|one| one.belongs == ID);
        own.filter_map(Panel::of).collect()
    }

    /// The one at this address. Its key is good for whatever has the same host and port, and for nothing else.
    pub fn panel_at(&self, address: &str) -> Option<Panel> {
        let at = origin(address)?;
        let mut all = self.panels().into_iter();
        all.find(|panel| panel.at.as_ref() == Some(&at))
    }

    /// Whether there is a key here for the same address as this connection has.
    pub fn has_panel_key_of(&self, id: &str) -> bool {
        let known = Arc::clone(&lock(&self.known));
        let own = known.iter().find(|one| one.id == id);
        let panel = own.and_then(|one| self.panel_at(one.address.as_deref()?));
        panel.is_some_and(|panel| panel.key.is_some())
    }

    /// The one that is chosen, or else was the last time: a newer one was never saved as the choice.
    pub fn panel(&self, chosen: Option<&str>) -> Option<Panel> {
        let now = chosen.and_then(|chosen| self.panel_at(chosen));
        now.or_else(|| self.panels().into_iter().next())
    }

    /// Whether this can be an address of it, before a code is spent on it.
    pub fn could_be_panel(&self, address: &str) -> Result<(), Not> {
        let kind = own(ID).ok_or(Not::Missing)?;
        let typed = typed(address)?.check(&kind);
        typed.map(|_| ()).map_err(Not::Typed)
    }

    /// What the settings say now, and not what was read of them before.
    fn chosen(&self) -> Option<String> {
        let settings = serde_json::to_value(written(self.store.root())?).ok()?;
        let address = settings["network"]["data"]["address"].as_str();
        address.map(str::to_string)
    }

    /// Keeps this address, with this key when there is a new one. Any other stays until this one is chosen.
    pub fn keep_panel(&self, address: &str, key: Option<Secret>) -> Result<(), Not> {
        let mut fresh = lock(&self.panels);
        let mut typed = typed(address)?;
        if let Some(key) = key {
            typed.put_secret(KEY, key);
        }
        match self.panel_at(address) {
            Some(panel) => self.change(&panel.id, typed)?,
            None => _ = self.add(typed)?,
        }
        let at = origin(address);
        fresh.retain(|(own, _)| Some(own) != at.as_ref());
        // Chosen already, nothing will say that it is.
        if at != self.chosen().as_deref().and_then(origin) {
            fresh.extend(at.map(|at| (at, Instant::now())));
        }
        Ok(())
    }

    /// One was let in, and its choice was never saved. Its time is over.
    pub fn forget_late(&self) {
        let mut fresh = lock(&self.panels);
        let before = fresh.len();
        fresh.retain(|(_, since)| since.elapsed() < SOON);
        let is_late = fresh.len() < before;
        drop(fresh);
        if is_late {
            self.moved();
        }
    }

    /// Another address was chosen in the settings. What is kept of Rust Panel anywhere else goes, but not one that was let in just now:
    /// its choice is being saved, maybe in another window. All stays while the sensors come from InfoPanel 2, or from whatever is found.
    pub fn moved(&self) {
        let mut fresh = lock(&self.panels);
        // Without a slash at the end, as it is read.
        let chosen = self.chosen();
        let chosen = chosen.filter(|at| at.trim_end_matches('/') != infopanel::PLACE);
        let Some(at) = chosen.as_deref().and_then(origin) else {
            return;
        };
        fresh.retain(|(own, since)| *own != at && since.elapsed() < SOON);
        let stays = |panel: &Panel| {
            let own = panel.at.as_ref();
            own.is_some_and(|own| *own == at || fresh.iter().any(|(fresh, _)| fresh == own))
        };
        for panel in self.panels().iter().filter(|panel| !stays(panel)) {
            if self.remove(&panel.id).is_err() {
                log::say("the key of a Rust Panel that isn't chosen any more can't be thrown away");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::scratch;
    use super::*;

    #[test]
    fn a_path_in_the_file_makes_no_other_host_of_it() {
        let (root, saved) = scratch("panel-path");
        let key = Some(Secret::new("rpk_made-up"));
        saved.keep_panel("http://nas/panel", key).expect("kept");
        let file = root.0.join(super::super::FILES[0]);
        let was = std::fs::read_to_string(&file).expect("there");
        assert!(was.contains("\"/panel\""), "{was}");
        std::fs::write(&file, was.replace("\"/panel\"", "\".evil.example\"")).expect("written");
        *lock(&saved.files) = None;
        saved.look();
        assert!(saved.panel_at("http://nas.evil.example").is_none());
        assert_eq!(
            saved.panel(None).map(|p| p.address),
            Some("http://nas".into())
        );
    }

    #[test]
    fn a_key_goes_once_another_address_is_chosen_and_not_before() {
        let (root, saved) = scratch("panels");
        let [one, two, three] = [1, 2, 3].map(|n| format!("http://10.0.0.{n}:39210/panel"));
        let keep = |address: &str| {
            let key = Some(Secret::new(format!("rpk_{address}")));
            saved.keep_panel(address, key).expect("kept");
        };
        let choose = |address: &str| {
            let settings =
                serde_json::json!({ "format": 1, "network": { "data": { "address": address } } });
            let file = root.0.join("state/settings.json");
            std::fs::write(file, settings.to_string()).expect("written");
            saved.moved();
        };
        let has = |address: &str| {
            let panel = saved.panel_at(address);
            panel.is_some_and(|p| p.address == address && p.key.is_some())
        };
        keep(&one);
        choose(&one);
        // A code was traded, and its choice isn't saved.
        keep(&two);
        assert!(has(&one) && has(&two));
        // Another window chooses a third, and then this one is saved too.
        keep(&three);
        choose(&three);
        assert!(!has(&one) && has(&two) && has(&three));
        choose(&two);
        assert!(has(&two) && !has(&three));
        // What was heard of late counts as it is now.
        saved.moved();
        choose(infopanel::PLACE);
        assert!(has(&two));
        choose(&format!("{}/", infopanel::PLACE));
        assert!(has(&two));
        assert_eq!(saved.panel(None).map(|p| p.address), Some(two));
    }
}
