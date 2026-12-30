//! What another source may know and do of one program among those that Windows' media controls follow. Only while that one is the current
//! one: a press that is for Spotify must never get to a browser.
use super::{Act, Track};
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, timeout_at};

/// Whether this is Spotify, by the id Windows has for a program: that of its installer, or of the Microsoft Store.
pub fn is_spotify(id: &str) -> bool {
    let id = id.to_ascii_lowercase();
    id == "spotify.exe" || id.starts_with("spotifyab.spotifymusic_")
}

/// Whoever waits to hear how it went. Gone without a word: it wasn't done.
#[derive(Debug, Clone)]
pub struct Hears(mpsc::UnboundedSender<Did>);

impl Hears {
    pub fn new() -> (Self, mpsc::UnboundedReceiver<Did>) {
        let (hears, heard) = mpsc::unbounded_channel();
        (Self(hears), heard)
    }

    /// Whoever has given up was told that it wasn't done.
    pub fn is_gone(&self) -> bool {
        self.0.is_closed()
    }

    pub fn tell(&self, did: Did) {
        let _ = self.0.send(did);
    }
}

impl PartialEq for Hears {
    fn eq(&self, other: &Self) -> bool {
        self.0.same_channel(&other.0)
    }
}

/// Has an act done on the session of the program with this id, if it is for that one. Asked where the act is done, right before it.
pub fn for_program(act: Act, id: &str, done: impl FnOnce(Act) -> Did) -> Did {
    match act {
        Act::InSpotify(act, hears) => {
            if !is_spotify(id) || hears.is_gone() {
                return Did::Not;
            }
            let did = done(*act);
            hears.tell(did);
            did
        }
        act => done(act),
    }
}

/// How it went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Did {
    Done,
    /// No player is open. Of Spotify: it isn't the current one, or doesn't do what whoever asked believes.
    Not,
    /// The player says that it doesn't do this.
    Refused,
    /// Windows took too long to say.
    Unknown,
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

    /// Has it done in Spotify, and says how that went. `playing`: what whoever asks sees. When Windows sees something else, the music is on
    /// another device, and a press here would begin some of its own.
    pub async fn ask(&self, act: Act, playing: Option<bool>, by: Instant) -> Did {
        let seen = self.seen.borrow().as_ref().map(|(_, playing)| *playing);
        if seen.is_none_or(|seen| playing.is_some_and(|playing| playing != seen)) {
            return Did::Not;
        }
        let (hears, mut heard) = Hears::new();
        if self
            .asks
            .send(Act::InSpotify(Box::new(act), hears))
            .is_err()
        {
            return Did::Not;
        }
        match timeout_at(by, heard.recv()).await {
            Ok(Some(did)) => did,
            Ok(None) => Did::Not,
            Err(_) => Did::Unknown,
        }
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

    /// What is done of an act on the session of this program, and whether whoever asked hears so.
    fn on(id: &str) -> (Option<Act>, bool) {
        let (hears, mut heard) = Hears::new();
        let mut done = None;
        let act = Act::InSpotify(Box::new(Act::Next), hears);
        for_program(act, id, |act| {
            done = Some(act);
            Did::Done
        });
        (done, heard.try_recv() == Ok(Did::Done))
    }

    #[test]
    fn what_is_for_spotify_never_reaches_another_program() {
        for id in [
            "Spotify.exe",
            "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify",
        ] {
            assert_eq!(on(id), (Some(Act::Next), true), "{id}");
        }
        for id in [
            "",
            "chrome.exe",
            "Not Spotify.exe",
            "Someone.SpotifyMusic_x!App",
        ] {
            assert_eq!(on(id), (None, false), "{id}");
            let mut done = None;
            for_program(Act::Next, id, |act| {
                done = Some(act);
                Did::Done
            });
            assert_eq!(done, Some(Act::Next));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_press_is_for_what_windows_sees_too_and_hears_how_it_went() {
        let beside = Beside::default();
        let by = || Instant::now() + std::time::Duration::from_secs(5);
        let show = |in_spotify, playing| {
            beside.show(Some(&Track {
                in_spotify,
                playing,
                ..Track::default()
            }));
        };
        assert_eq!(beside.ask(Act::Next, None, by()).await, Did::Not);
        show(false, true);
        assert_eq!(beside.ask(Act::Next, None, by()).await, Did::Not);
        // The phone plays, and Spotify on this PC is paused.
        show(true, false);
        assert_eq!(beside.ask(Act::Pause, Some(true), by()).await, Did::Not);
        show(true, true);
        for (id, went) in [
            ("Spotify.exe", Did::Done),
            ("Spotify.exe", Did::Refused),
            ("chrome.exe", Did::Not),
        ] {
            let does = async {
                for_program(beside.asked().await, id, |act| {
                    assert_eq!(act, Act::Pause);
                    went
                });
            };
            let (did, ()) = tokio::join!(beside.ask(Act::Pause, Some(true), by()), does);
            assert_eq!(did, went, "{id}");
        }
        // Nobody says anything, and by the time it could be done whoever asked has given up.
        assert_eq!(beside.ask(Act::Pause, Some(true), by()).await, Did::Unknown);
        for_program(beside.asked().await, "Spotify.exe", |_| panic!("too late"));
    }
}
