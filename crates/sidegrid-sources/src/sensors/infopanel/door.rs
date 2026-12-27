//! Where InfoPanel 2 listens on this PC, and the only way that a key goes there: right before each request it is looked whether the port
//! is still that same program's. A port that InfoPanel had can be anybody's once it has ended.
use super::super::programs::{Client, Miss, get};
use crate::connection::Secret;
use serde_json::Value;
use std::sync::{Arc, Mutex, PoisonError};

/// Other ports to look at, for stand-ins: `5000,5001`.
const GIVEN: &str = "SIDEGRID_INFOPANEL_PORTS";
#[cfg(windows)]
const PROGRAM: &str = "InfoPanel.exe";

/// A port, and the process that listens on it.
type Place = (u16, u32);
/// Where a stand-in listens now. None: the real program is looked for.
pub type StandIns = Option<Arc<Mutex<Vec<Place>>>>;

#[derive(Clone)]
pub(super) struct Door {
    place: Place,
    stand_ins: StandIns,
}

/// Each port that it listens on now.
pub(super) async fn all(stand_ins: &StandIns) -> Vec<Door> {
    let places = match given(stand_ins) {
        Some(given) => given,
        None => running().await,
    };
    let door = |place| Door {
        place,
        stand_ins: stand_ins.clone(),
    };
    places.into_iter().map(door).collect()
}

/// As with the others, a debug build never looks for the real program by itself. None: this one does.
fn given(stand_ins: &StandIns) -> Option<Vec<Place>> {
    if let Some(all) = stand_ins {
        return Some(all.lock().unwrap_or_else(PoisonError::into_inner).clone());
    }
    if let Some(given) = std::env::var_os(GIVEN) {
        let given = given.to_string_lossy();
        let all = given.split(',').filter_map(|port| port.trim().parse().ok());
        return Some(all.map(|port| (port, 0)).collect());
    }
    cfg!(any(debug_assertions, test, feature = "stand-in")).then(Vec::new)
}

#[cfg(windows)]
async fn running() -> Vec<Place> {
    let found = tokio::task::spawn_blocking(|| crate::win::ports::of(PROGRAM)).await;
    found.unwrap_or_default()
}

#[cfg(windows)]
async fn is_there((port, pid): Place) -> bool {
    let is = tokio::task::spawn_blocking(move || crate::win::ports::is(PROGRAM, port, pid)).await;
    is.unwrap_or(false)
}

#[cfg(not(windows))]
async fn running() -> Vec<Place> {
    Vec::new()
}

#[cfg(not(windows))]
async fn is_there(_: Place) -> bool {
    false
}

impl Door {
    pub fn port(&self) -> u16 {
        self.place.0
    }

    fn at(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port())
    }

    async fn is_its(&self) -> Result<(), Miss> {
        let is = match given(&self.stand_ins) {
            Some(given) => given.contains(&self.place),
            None => is_there(self.place).await,
        };
        let gone = || Miss::Gone("InfoPanel isn't at this port any more".into());
        is.then_some(()).ok_or_else(gone)
    }

    /// Whether something there says that all is well. Nobody gets the key who doesn't.
    pub async fn is_well(&self, client: &Client) -> Result<(), Miss> {
        let health = get(client, self.at("/healthz"), None).await?;
        (health == b"ok").then_some(()).ok_or(Miss::Nonsense)
    }

    pub async fn ask(&self, client: &Client, path: &str, key: &Secret) -> Result<Vec<u8>, Miss> {
        self.is_its().await?;
        get(client, self.at(path), Some(key)).await
    }

    pub async fn post(
        &self,
        client: &Client,
        path: &str,
        key: &Secret,
        what: &Value,
    ) -> Result<Vec<u8>, Miss> {
        self.is_its().await?;
        client.post(self.at(path), key, what).await
    }

    pub async fn delete(&self, client: &Client, path: &str, key: &Secret) -> Result<(), Miss> {
        self.is_its().await?;
        client.delete(self.at(path), key).await.map(|_| ())
    }
}
