//! What another source may know and do of one program among those that Windows' media controls follow. Only while that one is the current
//! one: a press that is for Spotify must never get to a browser.
use super::{Act, Track};
use tokio::sync::{mpsc, watch};

/// Whether this is Spotify, by the id Windows has for a program: that of its installer, or of the Microsoft Store.
pub fn is_spotify(id: &str) -> bool {
    let id = id.to_ascii_lowercase();
    id == "spotify.exe" || id.starts_with("spotifyab.spotifymusic_")
}

/// What is really done on the session of the program with this id. Asked where the act is done, right before it.
pub fn for_program(act: Act, id: &str) -> Option<Act> {
    match act {
        Act::InSpotify(act) => is_spotify(id).then_some(*act),
        act => Some(act),
    }
}

/// Which track it is, and whether it plays.
pub type Seen = Option<(String, bool)>;

pub struct Beside {
    seen: watch::Sender<Seen>,
    asks: mpsc::UnboundedSender<Act>,
    asked: tokio::sync::Mutex<mpsc::UnboundedReceiver<Act>>,
}

impl Default for Beside {
    fn default() -> Self {
        let (asks, asked) = mpsc::unbounded_channel();
        Self {
            seen: watch::channel(None).0,
            asks,
            asked: tokio::sync::Mutex::new(asked),
        }
    }
}

impl Beside {
    /// What Windows says of Spotify. None: it isn't there, or something else is the current one.
    pub fn seen(&self) -> watch::Receiver<Seen> {
        self.seen.subscribe()
    }

    /// Has it done in Spotify. False: Spotify isn't the current one.
    pub fn ask(&self, act: Act) -> bool {
        let is_there = self.seen.borrow().is_some();
        is_there && self.asks.send(Act::InSpotify(Box::new(act))).is_ok()
    }

    pub(super) fn show(&self, track: Option<&Track>) {
        let own = track.filter(|track| track.in_spotify);
        let now = own.map(|track| (track.key.clone(), track.playing));
        self.seen.send_if_modified(|was| {
            let is_new = *was != now;
            *was = now;
            is_new
        });
    }

    pub(super) async fn asked(&self) -> Act {
        match self.asked.lock().await.recv().await {
            Some(act) => act,
            None => std::future::pending().await,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_for_spotify_never_reaches_another_program() {
        let next = || Act::InSpotify(Box::new(Act::Next));
        for id in [
            "Spotify.exe",
            "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify",
        ] {
            assert_eq!(for_program(next(), id), Some(Act::Next), "{id}");
        }
        for id in [
            "",
            "chrome.exe",
            "Not Spotify.exe",
            "Someone.SpotifyMusic_x!App",
        ] {
            assert_eq!(for_program(next(), id), None, "{id}");
            assert_eq!(for_program(Act::Next, id), Some(Act::Next));
        }
        let beside = Beside::default();
        let track = |in_spotify| Track {
            in_spotify,
            ..Track::default()
        };
        assert!(!beside.ask(Act::Next));
        beside.show(Some(&track(false)));
        assert!(!beside.ask(Act::Next));
        beside.show(Some(&track(true)));
        assert!(beside.ask(Act::Next));
    }
}
