//! What Spotify says it plays, as values.
use crate::reading::{Reading, finite};
use crate::words::{NAME, TITLE, clean};
use serde_json::{Value, json};

/// The most of what comes next that is shown.
const NEXT: usize = 10;
const DEVICES: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Repeat {
    #[default]
    Off,
    /// The album or the playlist.
    All,
    One,
}

impl Repeat {
    /// As Spotify writes it.
    pub fn sent(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::All => "context",
            Self::One => "track",
        }
    }

    fn read(said: &Value) -> Self {
        match said.as_str() {
            Some("context") => Self::All,
            Some("track") => Self::One,
            _ => Self::Off,
        }
    }

    /// What a press makes of it. One that Spotify doesn't allow is passed over.
    pub fn next(self, refused: &Refused) -> Self {
        let mut new = self;
        loop {
            new = match new {
                Self::Off => Self::All,
                Self::All => Self::One,
                Self::One => Self::Off,
            };
            match new {
                Self::All if refused.repeat_all => {}
                Self::One if refused.repeat_one => {}
                _ => return new,
            }
        }
    }

    fn shown(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::All => "all",
            Self::One => "one",
        }
    }
}

/// What can't be done with what plays, as Spotify says it. It wants the buttons for these gone.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Refused {
    pub next: bool,
    pub back: bool,
    pub seek: bool,
    pub shuffle: bool,
    pub repeat_all: bool,
    pub repeat_one: bool,
}

/// What plays, or is paused.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Now {
    /// `spotify:track:…` or `spotify:episode:…`. None: an ad, or a file of the user's own.
    pub uri: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub cover: Option<String>,
    pub is_episode: bool,
    pub explicit: bool,
    pub playing: bool,
    pub length: Option<f64>,
    pub position: Option<f64>,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub device: Option<String>,
    pub refused: Refused,
}

fn words(value: &Value, longest: usize) -> Option<String> {
    clean(value.as_str()?, longest)
}

fn seconds(ms: &Value) -> Option<f64> {
    ms.as_f64().filter(|ms| *ms >= 0.0).map(|ms| ms / 1000.0)
}

/// `spotify:track:<id>` and nothing else: it goes in an address, and to Windows.
pub fn is_uri(uri: &str) -> bool {
    is_of(uri, &["track", "episode"])
}

/// The same for what is one of these kinds.
pub fn is_of(uri: &str, kinds: &[&str]) -> bool {
    let parts: Vec<_> = uri.split(':').collect();
    matches!(parts[..], ["spotify", kind, id] if kinds.contains(&kind) && is_id(id))
}

pub fn is_id(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Who made it: the artists of a song, or the show of an episode.
pub fn by(item: &Value) -> Option<String> {
    let all = item["artists"].as_array().into_iter().flatten();
    let all: Vec<_> = all.filter_map(|one| words(&one["name"], NAME)).collect();
    if all.is_empty() {
        return words(&item["show"]["name"], TITLE);
    }
    clean(&all.join(", "), TITLE)
}

/// The largest cover that isn't more than anybody draws.
fn cover(item: &Value) -> Option<String> {
    let all = [&item["album"], item, &item["show"]].map(|of| of["images"].as_array());
    let all = all.into_iter().flatten().find(|all| !all.is_empty())?;
    let width = |one: &&Value| one["width"].as_u64().unwrap_or(0);
    let fits = all
        .iter()
        .filter(|one| width(one) <= 1000)
        .max_by_key(width);
    fits.or(all.first())?["url"].as_str().map(str::to_string)
}

impl Now {
    /// None: nothing plays anywhere.
    pub fn read(answer: Option<&Value>) -> Option<Self> {
        let said = answer.filter(|said| said.is_object())?;
        let item = &said["item"];
        let is_ad = said["currently_playing_type"] == "ad";
        if item.is_null() && !is_ad {
            return None;
        }
        let no = |what: &str| said["actions"]["disallows"][what] == true;
        let uri = item["uri"].as_str().filter(|uri| is_uri(uri));
        Some(Self {
            uri: uri.map(str::to_string),
            title: words(&item["name"], TITLE).or_else(|| is_ad.then(|| "Advertisement".into())),
            artist: by(item),
            album: words(&item["album"]["name"], TITLE),
            cover: cover(item),
            is_episode: item["type"] == "episode",
            explicit: item["explicit"] == true,
            playing: said["is_playing"] == true,
            length: seconds(&item["duration_ms"]).filter(|length| *length > 0.0),
            position: seconds(&said["progress_ms"]),
            shuffle: said["shuffle_state"] == true,
            repeat: Repeat::read(&said["repeat_state"]),
            device: words(&said["device"]["name"], NAME),
            refused: Refused {
                next: no("skipping_next") || is_ad,
                back: no("skipping_prev") || is_ad,
                seek: no("seeking") || is_ad,
                shuffle: no("toggling_shuffle"),
                repeat_all: no("toggling_repeat_context"),
                repeat_one: no("toggling_repeat_track"),
            },
        })
    }

    /// Which one it is. Another one has another cover, and is liked or not by itself.
    pub fn key(&self) -> (Option<&str>, Option<&str>, Option<&str>) {
        (
            self.uri.as_deref(),
            self.title.as_deref(),
            self.artist.as_deref(),
        )
    }

    fn text(name: &str, value: Option<&String>) -> Reading {
        value.map_or_else(|| Reading::empty(name), |text| Reading::new(name, &**text))
    }

    /// `None`: nothing plays. All but the cover, the position and what is asked by itself.
    pub fn readings(now: Option<&Self>) -> Vec<Reading> {
        let nothing = Self::default();
        let own = now.unwrap_or(&nothing);
        let known = |name: &str, value: Value| match now {
            Some(_) => Reading::new(name, value),
            None => Reading::empty(name),
        };
        vec![
            Reading::new("spotify.on", now.is_some()),
            Self::text("spotify.song", own.uri.as_ref()),
            Self::text("spotify.title", own.title.as_ref()),
            Self::text("spotify.artist", own.artist.as_ref()),
            Self::text("spotify.album", own.album.as_ref()),
            Self::text("spotify.device", own.device.as_ref()),
            known("spotify.playing", own.playing.into()),
            known("spotify.explicit", own.explicit.into()),
            known("spotify.episode", own.is_episode.into()),
            known("spotify.shuffle", own.shuffle.into()),
            known("spotify.repeat", own.repeat.shown().into()),
            known("spotify.can-next", (!own.refused.next).into()),
            known("spotify.can-back", (!own.refused.back).into()),
            known("spotify.can-seek", (!own.refused.seek).into()),
            known("spotify.can-shuffle", (!own.refused.shuffle).into()),
            known(
                "spotify.can-repeat",
                (!(own.refused.repeat_all && own.refused.repeat_one)).into(),
            ),
            Reading::new(
                "spotify.length",
                own.length.map_or(Value::Null, |s| finite(s.round())),
            ),
        ]
    }
}

/// What comes next. Spotify fills it up by beginning again from the start; `goes_round` says that it really does, or is mixed.
pub fn queue(answer: &Value, goes_round: bool) -> Value {
    let all = answer["queue"].as_array().map_or(&[][..], Vec::as_slice);
    let uri = |one: &Value| one["uri"].as_str().map(str::to_string);
    let uris: Vec<_> = all.iter().map(uri).collect();
    // A few at the end that are the same as the first can be what somebody put there twice.
    let again = |from: &usize| {
        let rest = &uris[*from..];
        rest.len() >= 3 && uris.starts_with(rest)
    };
    let end = if goes_round {
        None
    } else {
        (1..uris.len()).find(again)
    };
    let shown = all.iter().take(end.unwrap_or(all.len()).min(NEXT));
    let row = |(at, one): (usize, &Value)| {
        let title = words(&one["name"], TITLE)?;
        Some(json!({ "id": at.to_string(), "title": title, "artist": by(one) }))
    };
    shown.enumerate().filter_map(row).collect()
}

/// Where it can play. One that takes no orders from here is left out.
pub fn devices(answer: &Value) -> Value {
    let all = answer["devices"].as_array().into_iter().flatten();
    let one = |device: &Value| {
        let id = device["id"].as_str().filter(|id| is_device(id))?;
        let name = words(&device["name"], NAME)?;
        let is_free = device["is_restricted"] != true;
        is_free.then(|| json!({ "id": id, "name": name, "active": device["is_active"] == true }))
    };
    all.filter_map(one).take(DEVICES).collect()
}

pub fn is_device(id: &str) -> bool {
    let is_plain = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
    (1..=128).contains(&id.len()) && id.bytes().all(is_plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(all: &[&str], goes_round: bool) -> Vec<String> {
        let all = all
            .iter()
            .map(|one| json!({ "uri": format!("spotify:track:{one}"), "name": one }));
        let shown = queue(&json!({ "queue": all.collect::<Vec<_>>() }), goes_round);
        let shown = shown.as_array().expect("a list").iter();
        shown
            .map(|one| one["title"].as_str().expect("a title").to_string())
            .collect()
    }

    #[test]
    fn a_queue_ends_where_it_begins_again_and_a_song_twice_stays() {
        assert_eq!(titles(&["a", "b", "a", "b", "a", "b"], false), ["a", "b"]);
        assert_eq!(titles(&["a", "a", "a", "a"], false), ["a"]);
        assert_eq!(titles(&["a", "a", "b", "c"], false), ["a", "a", "b", "c"]);
        assert_eq!(titles(&["a", "b", "a"], false), ["a", "b", "a"]);
        assert_eq!(titles(&["a", "b", "a", "b", "a"], true).len(), 5);
        assert!(titles(&[], false).is_empty());
    }

    #[test]
    fn repeat_passes_over_what_spotify_refuses() {
        let round = |repeat_all, repeat_one| {
            let refused = Refused {
                repeat_all,
                repeat_one,
                ..Refused::default()
            };
            let first = Repeat::Off.next(&refused);
            [
                first,
                first.next(&refused),
                first.next(&refused).next(&refused),
            ]
        };
        use Repeat::{All, Off, One};
        assert_eq!(round(false, false), [All, One, Off]);
        assert_eq!(round(true, false), [One, Off, One]);
        assert_eq!(round(false, true), [All, Off, All]);
        assert_eq!(round(true, true), [Off, Off, Off]);
    }

    #[test]
    fn an_answer_without_much_in_it_makes_nothing_up() {
        assert_eq!(Now::read(None), None);
        assert_eq!(
            Now::read(Some(&json!({ "item": null, "is_playing": false }))),
            None
        );
        let ad = json!({ "currently_playing_type": "ad", "item": null, "is_playing": true });
        let ad = Now::read(Some(&ad)).expect("an ad");
        assert!(ad.refused.next && ad.uri.is_none() && ad.title.is_some());
        // A file of the user's own has no address at Spotify, and a wrong one never gets to Windows.
        for uri in [
            "spotify:local:a:b:c:12",
            "spotify:track:..\\x",
            "file:track:a",
            "spotify:track:",
        ] {
            assert!(!is_uri(uri), "{uri}");
        }
        assert!(is_uri("spotify:episode:4rOoJ6Egrf8K2IrywzwOMk"));
        let own = json!({ "item": { "uri": "spotify:local:a", "name": "Mine", "duration_ms": 0 }, "is_playing": true });
        let own = Now::read(Some(&own)).expect("a song");
        assert_eq!(
            (own.uri, own.length, own.position, own.device),
            (None, None, None, None)
        );
    }
}
