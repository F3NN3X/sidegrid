//! The user's playlists and Liked Songs. Spotify wants no more than twenty at once, with a way to its app after them: so they are read in
//! pages, each when somebody opens it. A page goes by its name: `all-2` of the playlists, `liked` or `<playlist>-3` of songs.
use super::now::{by, is_id, is_uri};
use crate::reading::Reading;
use crate::words::{TITLE, clean};
use serde_json::{Value, json};
use std::collections::HashMap;
use tokio::time::Instant;

pub const LISTS: &str = "spotify.lists";
pub const SONGS: &str = "spotify.songs";
pub const LIKED: &str = "liked";
const ALL: &str = "all";
/// How many are on a page.
pub const PAGE: usize = 20;
/// Spotify counts no further than 100,000.
const PAGES: usize = 5000;
/// Displays can each have another one open.
const OPEN: usize = 12;

/// What a page is of.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Of {
    Lists,
    Liked,
    /// A playlist by its id in small letters, as it stands in a name.
    List(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Page {
    pub of: Of,
    /// The first is 0.
    pub at: usize,
}

impl Page {
    fn read(of: impl Fn(&str) -> Option<Of>, part: &str) -> Option<Self> {
        let (front, at) = match part.split_once('-') {
            Some((front, number)) => (front, number.parse::<usize>().ok()?.checked_sub(1)?),
            None => (part, 0),
        };
        let own = Self { of: of(front)?, at };
        // Each page has one name.
        (at < PAGES && own.part() == part).then_some(own)
    }

    pub fn of_lists(part: &str) -> Option<Self> {
        Self::read(|front| (front == ALL).then_some(Of::Lists), part)
    }

    pub fn of_songs(part: &str) -> Option<Self> {
        let of = |front: &str| match front {
            LIKED => Some(Of::Liked),
            _ => (is_id(front) && front == front.to_ascii_lowercase())
                .then(|| Of::List(front.into())),
        };
        Self::read(of, part)
    }

    fn part(&self) -> String {
        let front = match &self.of {
            Of::Lists => ALL,
            Of::Liked => LIKED,
            Of::List(id) => id,
        };
        match self.at {
            0 => front.into(),
            at => format!("{front}-{}", at + 1),
        }
    }

    pub fn offset(&self) -> usize {
        self.at * PAGE
    }

    fn name(&self, field: &str) -> String {
        let part = self.part();
        match self.of {
            Of::Lists => format!("spotify.lists.{part}.{field}"),
            _ => format!("spotify.songs.{part}.{field}"),
        }
    }

    fn beside(&self, at: usize) -> Value {
        let of = self.of.clone();
        Self { of, at }.part().into()
    }

    /// Nothing is known of it any more.
    pub fn empty(&self) -> Vec<Reading> {
        let title = (self.of != Of::Lists).then_some("title");
        let all = ["rows", "place", "before", "after", "says"].into_iter();
        let all = all.chain(title);
        all.map(|field| Reading::empty(self.name(field))).collect()
    }

    pub fn says(&self, say: &str) -> Reading {
        Reading::new(self.name("says"), say)
    }

    pub fn title(&self, title: &str) -> Reading {
        Reading::new(self.name("title"), title)
    }

    fn readings(&self, rows: Vec<Value>, total: usize) -> Vec<Reading> {
        // Only one that came can be empty.
        let nothing = match (&self.of, total > self.offset()) {
            (Of::Lists, false) => "No playlists yet.",
            (Of::Lists, true) => "The playlists on this page can't be shown here.",
            (_, false) => "No songs here.",
            (_, true) => "The songs on this page can't be shown here.",
        };
        let says = rows.is_empty().then_some(nothing);
        let says = says.map_or(Value::Null, Value::from);
        let (from, to) = (self.offset(), (self.offset() + PAGE).min(total));
        let place = (total > PAGE && from < to).then(|| format!("{}–{to} of {total}", from + 1));
        let before = (self.at > 0).then(|| self.beside(self.at - 1));
        let after = (to < total && self.at + 1 < PAGES).then(|| self.beside(self.at + 1));
        vec![
            Reading::new(self.name("rows"), Value::Array(rows)),
            Reading::new(self.name("place"), place.map_or(Value::Null, Value::from)),
            Reading::new(self.name("before"), before.unwrap_or_default()),
            Reading::new(self.name("after"), after.unwrap_or_default()),
            Reading::new(self.name("says"), says),
        ]
    }
}

/// The pages somebody asks for by these names, each once.
pub fn asked(lists: &[String], songs: &[String]) -> Vec<Page> {
    let part = |name: &str, under: &str| {
        let rest = name.strip_prefix(under)?.strip_prefix('.')?;
        Some(rest.split('.').next()?.to_string())
    };
    let lists = lists.iter().filter_map(|name| part(name, LISTS));
    let songs = songs.iter().filter_map(|name| part(name, SONGS));
    let lists = lists.filter_map(|part| Page::of_lists(&part));
    let songs = songs.filter_map(|part| Page::of_songs(&part));
    let mut all: Vec<Page> = Vec::new();
    for page in lists.chain(songs) {
        if !all.contains(&page) && all.len() < OPEN {
            all.push(page);
        }
    }
    all
}

/// A playlist the user has: its id as Spotify has it, and its title.
#[derive(Debug, Clone, PartialEq)]
pub struct Known {
    pub id: String,
    pub title: String,
}

/// One page that is open somewhere.
pub struct Held {
    /// When it is read again.
    pub next: Instant,
    pub seen: Instant,
    /// The songs on it, by their place in the list.
    pub songs: Vec<(usize, String)>,
}

/// What is open, and the playlists that were on a page. Only those can be opened: nobody reads another one through the user's sign-in.
#[derive(Default)]
pub struct Shelf {
    pub pages: HashMap<Page, Held>,
    pub known: HashMap<String, Known>,
}

impl Shelf {
    pub fn is_empty(&self) -> bool {
        self.pages.is_empty() && self.known.is_empty()
    }

    /// What Spotify opens for a page: the playlist it is of. For any other page there is none.
    pub fn address(&self, page: &str) -> Option<String> {
        let id = &self.known(&Page::of_songs(page)?.of)?.id;
        Some(format!("spotify:playlist:{id}"))
    }

    /// Whether a song is on this page more than once.
    pub fn is_twice(&self, page: &Page, uri: &str) -> bool {
        let songs = self
            .pages
            .get(page)
            .into_iter()
            .flat_map(|held| &held.songs);
        songs.filter(|(_, own)| own == uri).count() > 1
    }

    pub fn known(&self, of: &Of) -> Option<&Known> {
        match of {
            Of::List(id) => self.known.get(id),
            _ => None,
        }
    }

    /// The song of a row, unless another one is there by now.
    pub fn song(&self, page: &Page, row: &str) -> Option<(usize, &str)> {
        let songs = &self.pages.get(page)?.songs;
        let own = songs.iter().find(|(at, uri)| row_of(*at, uri) == row)?;
        Some((own.0, &own.1))
    }
}

/// What a row of songs goes by: a list can have a song twice, and another one in its place when it is read again.
fn row_of(at: usize, uri: &str) -> String {
    format!("{at}-{}", uri.rsplit(':').next().unwrap_or_default())
}

fn items(answer: &Value) -> impl Iterator<Item = (usize, &Value)> {
    let all = answer["items"].as_array().into_iter().flatten();
    all.take(PAGE).enumerate()
}

fn total(answer: &Value) -> usize {
    let total = answer["total"].as_u64().unwrap_or(0);
    usize::try_from(total).unwrap_or(usize::MAX)
}

/// A page of the playlists. Who made one is a person's name, and isn't told.
pub fn lists(page: &Page, answer: &Value) -> (Vec<Reading>, Vec<Known>) {
    let one = |(_, one): (usize, &Value)| {
        let id = one["id"].as_str().filter(|id| is_id(id))?;
        let title = clean(one["name"].as_str()?, TITLE)?;
        // It was `tracks` until 2026.
        let count = [&one["items"], &one["tracks"]].map(|of| of["total"].as_u64());
        let count = count.into_iter().flatten().next();
        let row = json!({ "id": id.to_ascii_lowercase(), "title": title, "count": count });
        let known = Known {
            id: id.into(),
            title,
        };
        Some((row, known))
    };
    let (rows, known) = items(answer).filter_map(one).unzip();
    (page.readings(rows, total(answer)), known)
}

/// A page of songs. A file of the user's own can't be started from here, and is left out.
pub fn songs(page: &Page, answer: &Value) -> (Vec<Reading>, Vec<(usize, String)>) {
    let one = |(at, one): (usize, &Value)| {
        let item = [&one["item"], &one["track"]].into_iter();
        let item = item.into_iter().find(|item| item.is_object())?;
        let uri = item["uri"].as_str().filter(|uri| is_uri(uri))?;
        let title = clean(item["name"].as_str()?, TITLE)?;
        let place = page.offset() + at;
        let row = json!({ "id": row_of(place, uri), "title": title, "artist": by(item),
            "explicit": item["explicit"] == true });
        (item["is_playable"] != false).then(|| (row, (place, uri.to_string())))
    };
    let (rows, songs) = items(answer).filter_map(one).unzip();
    (page.readings(rows, total(answer)), songs)
}

/// What is played of Liked Songs, which is no list that Spotify takes by its name: the song that was touched, and those after it.
pub fn from_here(answer: &Value, touched: Option<&str>) -> Vec<String> {
    let all = answer["items"].as_array().into_iter().flatten();
    let uris = all.filter_map(|one| one["track"]["uri"].as_str());
    let uris = uris.filter(|uri| is_uri(uri) && Some(*uri) != touched);
    touched
        .into_iter()
        .chain(uris)
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(all: &[Reading], name: &str) -> Value {
        let own = all.iter().find(|one| one.name == name);
        own.map(|one| one.value.clone()).expect(name)
    }

    #[test]
    fn a_page_has_one_name_and_only_pages_are_read() {
        let all = [
            "spotify.lists.all.rows",
            "spotify.lists.all.place",
            "spotify.lists.all-2.rows",
        ];
        let songs = [
            "spotify.songs.liked.rows",
            "spotify.songs.1a2b-3.title",
            // Not the name of a page, or a second one of the same.
            "spotify.songs.liked-1.rows",
            "spotify.songs.liked-02.rows",
            "spotify.songs.1A2B.rows",
            "spotify.songs.a/../b.rows",
            "spotify.songs.liked-99999.rows",
            "spotify.songs..rows",
            "spotify.songs.*.rows",
        ];
        let [all, songs] = [&all[..], &songs[..]].map(|all| {
            let all = all.iter().map(|one| one.to_string());
            all.collect::<Vec<_>>()
        });
        let parts: Vec<_> = asked(&all, &songs).iter().map(Page::part).collect();
        assert_eq!(parts, ["all", "all-2", "liked", "1a2b-3"]);
    }

    #[test]
    fn a_page_says_where_it_is_and_which_are_beside_it() {
        let page = Page::of_lists("all-2").expect("a page");
        let one = |id: &str| json!({ "id": id, "name": "Rain", "items": { "total": 7 } });
        let answer =
            json!({ "total": 41, "items": [one("Ab1"), one("../x"), { "id": "c" }, null] });
        let (all, known) = lists(&page, &answer);
        let get = |field: &str| value(&all, &format!("spotify.lists.all-2.{field}"));
        assert_eq!(
            get("rows"),
            json!([{ "id": "ab1", "title": "Rain", "count": 7 }])
        );
        assert_eq!((get("place"), known.len()), (json!("21–40 of 41"), 1));
        assert_eq!(
            (get("before"), get("after")),
            (json!("all"), json!("all-3"))
        );
        assert_eq!(known[0].id, "Ab1");
        // The last one, and one that is alone.
        let page = Page::of_songs("liked-3").expect("a page");
        let (all, _) = songs(&page, &json!({ "total": 41, "items": [] }));
        assert_eq!(value(&all, "spotify.songs.liked-3.after"), Value::Null);
        assert_eq!(value(&all, "spotify.songs.liked-3.place"), "41–41 of 41");
        let page = Page::of_songs("liked").expect("a page");
        let (all, _) = songs(&page, &json!({ "total": 3, "items": [] }));
        assert_eq!(value(&all, "spotify.songs.liked.place"), Value::Null);
    }

    #[test]
    fn a_page_with_nothing_to_show_is_not_called_empty() {
        let own = json!({ "item": { "uri": "spotify:local:a:b:c:1", "name": "Rain" } });
        let says = |page: &str, answer: Value| {
            let page = Page::of_songs(page).expect("a page");
            value(&songs(&page, &answer).0, &page.name("says"))
        };
        assert_eq!(
            says("ab1", json!({ "total": 5, "items": [own] })),
            "The songs on this page can't be shown here."
        );
        assert_eq!(
            says("ab1", json!({ "total": 0, "items": [] })),
            "No songs here."
        );
        // It got shorter since.
        assert_eq!(
            says("ab1-2", json!({ "total": 5, "items": [] })),
            "No songs here."
        );
    }

    #[test]
    fn only_the_page_of_a_playlist_opens_one() {
        let mut shelf = Shelf::default();
        let (id, title) = ("Ab1".to_string(), "Rain".to_string());
        shelf.known.insert("ab1".into(), Known { id, title });
        let address = shelf.address("ab1-2");
        assert_eq!(address.as_deref(), Some("spotify:playlist:Ab1"));
        for other in ["all", "all-2", "liked", "zz9"] {
            assert_eq!(shelf.address(other), None, "{other}");
        }
    }

    #[test]
    fn a_song_keeps_its_place_when_one_before_it_is_left_out() {
        let song =
            |uri: &str| json!({ "uri": uri, "name": "Rain", "artists": [{ "name": "Low Tide" }] });
        let gone = json!({ "uri": "spotify:track:c", "name": "Gone", "is_playable": false });
        let answer = json!({ "total": 24, "items": [
            { "item": song("spotify:local:a:b:c:1") }, { "track": song("spotify:track:b") }, { "item": gone },
            { "item": null, "track": null }, { "item": song("spotify:episode:e") }
        ] });
        let page = Page::of_songs("ab1-2").expect("a page");
        let (_, places) = songs(&page, &answer);
        let is = [(21, "spotify:track:b"), (24, "spotify:episode:e")];
        assert_eq!(places, is.map(|(at, uri)| (at, uri.to_string())));
    }

    #[test]
    fn liked_songs_begin_with_the_one_that_was_touched() {
        let one = |id: &str| json!({ "track": { "uri": format!("spotify:track:{id}") } });
        let answer = json!({ "items": [one("new"), one("b"), one("c"), { "track": { "uri": "spotify:local:x" } }] });
        // Another one was saved since the page was read.
        let all = from_here(&answer, Some("spotify:track:b"));
        assert_eq!(
            all,
            ["spotify:track:b", "spotify:track:new", "spotify:track:c"]
        );
        assert_eq!(from_here(&answer, None).len(), 3);
        assert!(from_here(&json!({}), None).is_empty());
    }
}
