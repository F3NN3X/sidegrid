//! Searching: the words somebody typed on a display, and what Spotify finds. The answer goes to whoever asked, and never becomes a value.
use super::now::{by, is_of};
use crate::words::{TITLE, clean};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::time::Duration;
use tokio::time::Instant;

/// How they are called from the server, as `spotify.find` and `spotify.play-found`. No file declares them, so no display, rule or package can name them.
pub const FIND: &str = "find";
pub const PLAY: &str = "play-found";
/// What Spotify calls them, and we do.
const KINDS: [(&str, &str); 4] = [
    ("track", "song"),
    ("album", "album"),
    ("artist", "artist"),
    ("playlist", "playlist"),
];
pub const TYPES: &str = "track,album,artist,playlist";
/// Spotify gives no more of a kind.
const MOST: usize = 10;
/// Characters of what is typed.
const LONGEST: usize = 100;
/// The same words are asked for again after this, and so many searches are kept.
const STAYS: Duration = Duration::from_secs(300);
const KEPT: usize = 16;

/// What is asked for these. None: nothing was typed.
pub fn words(typed: &str) -> Option<String> {
    let plain: String = typed
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = plain.chars().take(LONGEST).collect();
    Some(short.trim_end().to_string()).filter(|words| !words.is_empty())
}

/// What is found and can be played, the songs first. Who made a playlist is a person's name, and isn't told.
pub fn found(answer: &Value) -> Value {
    let of = |(theirs, ours): (&str, &str)| {
        let all = answer[format!("{theirs}s")]["items"].as_array();
        let one = |item: &Value| {
            let uri = item["uri"].as_str().filter(|uri| is_of(uri, &[theirs]))?;
            let title = clean(item["name"].as_str()?, TITLE)?;
            let mut row = json!({ "kind": ours, "uri": uri, "title": title });
            if let Some(by) = by(item).filter(|_| theirs != "playlist") {
                row["by"] = by.into();
            }
            if item["explicit"] == true {
                row["explicit"] = true.into();
            }
            (item["is_playable"] != false).then_some(row)
        };
        let all = all.into_iter().flatten().take(MOST);
        all.filter_map(one).collect::<Vec<_>>()
    };
    KINDS.into_iter().flat_map(of).collect()
}

/// How the player is told to play one of them. None: it is none.
pub fn played(uri: &str) -> Option<Value> {
    if is_of(uri, &["track"]) {
        return Some(json!({ "uris": [uri] }));
    }
    is_of(uri, &["album", "artist", "playlist"]).then(|| json!({ "context_uri": uri }))
}

/// What was found lately. Only a print of the words is kept, which can't be read back.
#[derive(Default)]
pub struct Lately {
    salt: Option<[u8; 32]>,
    all: HashMap<[u8; 32], (Instant, Value)>,
}

impl Lately {
    /// None: there is no chance today, and nothing is kept.
    fn print(&mut self, words: &str) -> Option<[u8; 32]> {
        if self.salt.is_none() {
            let mut salt = [0; 32];
            getrandom::fill(&mut salt).ok()?;
            self.salt = Some(salt);
        }
        let salted = Sha256::new().chain_update(self.salt?);
        Some(salted.chain_update(words).finalize().into())
    }

    pub fn get(&mut self, words: &str) -> Option<Value> {
        self.let_go();
        let print = self.print(words)?;
        self.all.get(&print).map(|(_, found)| found.clone())
    }

    pub fn keep(&mut self, words: &str, found: &Value) {
        self.let_go();
        if self.all.len() >= KEPT {
            let oldest = self.all.iter().min_by_key(|(_, (at, _))| *at);
            let oldest = oldest.map(|(print, _)| *print);
            oldest.map(|print| self.all.remove(&print));
        }
        if let Some(print) = self.print(words) {
            self.all.insert(print, (Instant::now(), found.clone()));
        }
    }

    /// What is too old goes, also when nobody searches again.
    pub fn let_go(&mut self) {
        self.all.retain(|_, (at, _)| at.elapsed() < STAYS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_typed_is_short_and_plain() {
        assert_eq!(
            words(" low\u{0} \n tide\u{7f} ").as_deref(),
            Some("low tide")
        );
        assert_eq!((words(" \t"), words("")), (None, None));
        let long = words(&"å".repeat(300)).expect("words");
        assert_eq!(long.chars().count(), 100);
    }

    #[test]
    fn only_what_can_be_played_is_found() {
        let song =
            |uri: &str| json!({ "uri": uri, "name": "Rain", "artists": [{ "name": "Low Tide" }] });
        let mut gone = song("spotify:track:b");
        gone["is_playable"] = false.into();
        let list = json!({ "uri": "spotify:playlist:p", "name": "Mix", "owner": { "display_name": "Kari" } });
        let answer = json!({
            "tracks": { "items": [song("spotify:track:a"), gone, null, song("spotify:local:x"), song("spotify:album:a")] },
            "playlists": { "items": [null, list] }
        });
        assert_eq!(
            found(&answer),
            json!([
                { "kind": "song", "uri": "spotify:track:a", "title": "Rain", "by": "Low Tide" },
                { "kind": "playlist", "uri": "spotify:playlist:p", "title": "Mix" }
            ])
        );
        assert_eq!(
            played("spotify:track:a"),
            Some(json!({ "uris": ["spotify:track:a"] }))
        );
        let album = Some(json!({ "context_uri": "spotify:album:a" }));
        assert_eq!(played("spotify:album:a"), album);
        for odd in ["", "spotify:user:a", "spotify:track:a b", "https://x"] {
            assert_eq!(played(odd), None, "{odd}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn the_same_words_are_answered_from_memory_for_a_while() {
        let mut lately = Lately::default();
        let one = json!([{ "title": "Rain" }]);
        lately.keep("low tide", &one);
        assert_eq!(lately.get("low tide"), Some(one.clone()));
        assert_eq!(lately.get("low tid"), None);
        for i in 0..KEPT {
            tokio::time::sleep(Duration::from_secs(1)).await;
            lately.keep(&i.to_string(), &one);
        }
        assert_eq!((lately.get("low tide"), lately.all.len()), (None, KEPT));
        tokio::time::sleep(STAYS).await;
        lately.let_go();
        assert!(lately.all.is_empty());
    }
}
