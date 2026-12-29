//! Signing in to Spotify, what is read then, and the rules it has. With a stand-in for its website: nothing leaves this PC, and the
//! player of whoever runs this is neither looked for nor touched.
#[path = "support/accounts.rs"]
mod services;
#[path = "support/studio.rs"]
mod studio;
mod support;

use serde_json::{Value, json};
use services::{Accounts, accounts};
use sidegrid_formats::types::WireSignIn;
use std::time::{Duration, Instant};
use studio::{STAND_IN, Studio, which, with};
use support::Page;

const TITLE: &str = "Paper Boats 5519";

/// Not a test: the server itself, in a process that asks the stand-in instead of the internet. The test starts it.
#[test]
fn the_server_with_a_stand_in() {
    let Ok(at) = std::env::var(STAND_IN) else {
        return;
    };
    sidegrid_sources::stand_in(at.parse().expect("an address"));
    let _ = sidegrid_server::serve::run(None);
}

/// Through Spotify's page and back, as a browser does it.
fn sign_in(studio: &Studio, accounts: &Accounts, id: &str) {
    let path = format!("/api/connections/{id}/sign-in");
    let (status, said) = studio.ask("POST", &path, &Value::Null);
    let to_do: WireSignIn = serde_json::from_value(said).expect("as the schema has it");
    assert_eq!(status, 200);
    let page = to_do.page.expect("a page");
    assert!(
        page.starts_with("https://accounts.spotify.com/authorize?"),
        "{page}"
    );
    let (state, code) = accounts.say_yes(&page);
    let back = format!("/sign-in/back?state={state}&code={code}");
    let site = [("Sec-Fetch-Site", "cross-site")];
    assert_eq!(studio.server.ask("GET", &back, &site, b"").status, 303);
}

#[test]
fn from_a_sign_in_without_a_secret_to_a_long_break() {
    let accounts = accounts();
    accounts.state().player = json!({
        "is_playing": true, "progress_ms": 1000, "repeat_state": "off", "shuffle_state": false,
        "device": { "id": "d1", "name": "Shelf" }, "currently_playing_type": "track",
        "item": { "uri": "spotify:track:1a2b", "type": "track", "name": TITLE, "duration_ms": 200_000,
            "artists": [{ "name": "Low Tide" }], "album": { "name": "Harbour" } }
    });
    // Without the source of Windows' own media controls.
    let studio = Studio::start("spotify", accounts.at, "spotify");
    let id = studio.add(&json!({ "for": "spotify", "fields": { "client": "cid" } }));
    studio.until(&id, "out");
    let path = format!("/api/connections/{id}");
    sign_in(&studio, &accounts, &id);
    studio.until(&id, "ok");

    let _page = Page::open(&studio.server, "spotify.*");
    studio.value("spotify.title", &|v| *v == TITLE);
    studio.value("spotify.liked", &|v| *v == true);

    // Only a card has these. Not a scene, not a key of a page, and not a program with the token.
    let press = |body: Value| studio.ask("POST", "/api/do", &body);
    assert_eq!(press(json!({ "do": "spotify.next" })).0, 403);
    assert_eq!(accounts.state().count("player/next"), 0);
    let (status, said) = press(json!({ "do": "spotify.next", "card": "a" }));
    assert_eq!(status, 202, "{said}");
    assert_eq!(accounts.state().count("player/next"), 1);

    // The one that was touched isn't the one that plays by now.
    let unlike = |song: &str| {
        let with = json!({ "on": false, "song": song });
        press(json!({ "do": "spotify.like", "card": "a", "with": with })).0
    };
    assert!(unlike("spotify:track:9z") >= 400);
    assert_eq!(accounts.state().count("/v1/me/library?"), 0);
    assert_eq!(unlike("spotify:track:1a2b"), 202);
    assert_eq!(accounts.state().count("/v1/me/library?"), 1);

    // A press doesn't wait for a read that takes long.
    accounts.state().slow_player = Duration::from_secs(7);
    let reads = || accounts.state().count("/v1/me/player?");
    let before = reads();
    studio.wait("it is read", || (reads() > before).then_some(()));
    let began = Instant::now();
    assert_eq!(press(json!({ "do": "spotify.back", "card": "a" })).0, 202);
    assert!(began.elapsed() < Duration::from_secs(3), "{began:?}");
    accounts.state().slow_player = Duration::ZERO;

    // This token has run out, and another one takes longer than whoever pressed waits: they hear that it wasn't done, and it isn't, also
    // not later.
    accounts.state().run_out("sp");
    accounts.state().slow = Duration::from_millis(6500);
    let (status, said) = press(json!({ "do": "spotify.next", "card": "a" }));
    assert!(status >= 400, "{said}");
    assert!(said.to_string().contains("wasn't done"), "{said}");
    accounts.state().slow = Duration::ZERO;
    std::thread::sleep(Duration::from_secs(4));
    // The one that was done, and one that was refused for its old token.
    assert_eq!(accounts.state().count("player/next"), 2);

    // With the new one it is, and still without a secret.
    assert_eq!(press(json!({ "do": "spotify.play", "card": "a" })).0, 202);
    let asked = accounts.state().asked.join("\n");
    assert!(
        asked.contains("grant_type=refresh_token") && !asked.contains("secret"),
        "{asked}"
    );

    // A break of more than an hour is for every call, and no press asks in the middle of it.
    accounts.state().rests = Some(20_000);
    let (_, said) = press(json!({ "do": "spotify.shuffle", "card": "a" }));
    assert!(said.to_string().contains("wants a break until"), "{said}");
    studio.value("spotify.says", &|v| v.is_string());
    let count = || accounts.state().count("/v1/me/");
    let before = count();
    for what in ["spotify.next", "spotify.like", "spotify.look"] {
        let (status, _) = press(json!({ "do": what, "card": "a" }));
        assert!(status >= 400, "{what}");
    }
    // A list that didn't come isn't an empty one.
    studio.value("spotify.no-devices", &|v| {
        v.as_str().is_some_and(|v| v.contains("wants a break"))
    });
    assert_eq!(count(), before);

    studio.get("/api/report");
    let given = accounts.state().given.clone();
    let mut keys: Vec<_> = given.iter().map(String::as_str).collect();
    keys.push(TITLE);
    let mut found = Vec::new();
    assert!(with(&studio.server.root, &keys, &mut found) > 0);
    assert_eq!(found, [""; 0]);
    let heard = studio.heard.lock().expect("kept").clone();
    // The title is only among the values.
    assert_eq!(which(&heard, &keys).collect::<Vec<_>>(), [TITLE]);

    assert!(studio.ask("DELETE", &path, &Value::Null).0 < 300);
    studio.value("spotify.title", &Value::is_null);
}

#[test]
fn playlists_say_why_to_sign_in_again_and_play_from_a_song() {
    let accounts = accounts();
    let song = |id: &str| json!({ "uri": format!("spotify:track:{id}"), "name": id, "artists": [{ "name": "Low Tide" }] });
    {
        let mut state = accounts.state();
        // As one that signed in before there were playlists here.
        state.allowed = Some("user-read-playback-state user-library-read");
        let saved =
            json!({ "total": 2, "items": [{ "track": song("a1") }, { "track": song("b2") }] });
        state.spotify.insert("/me/tracks", saved);
        let list = json!({ "id": "Ab1", "name": "Rain", "items": { "total": 2 } });
        let closed = json!({ "id": "Cd2", "name": "Of the week", "items": { "total": 30 } });
        let all = json!({ "total": 2, "items": [list, closed] });
        state.spotify.insert("/me/playlists", all);
        let songs = ["c3", "d4", "c3"].map(|id| json!({ "item": song(id) }));
        let songs = json!({ "total": 3, "items": songs });
        state.spotify.insert("/playlists/Ab1/items", songs);
    }
    let studio = Studio::start("spotify-lists", accounts.at, "spotify");
    let id = studio.add(&json!({ "for": "spotify", "fields": { "client": "cid" } }));
    sign_in(&studio, &accounts, &id);
    studio.until(&id, "ok");
    let names = |under: &str| format!("spotify.{under}.rows,spotify.{under}.says");
    let is_there =
        |row: usize, title: &'static str| move |rows: &Value| rows[row]["title"] == title;
    let press = |body: Value| studio.ask("POST", "/api/do", &body);
    let start = |with: Value| press(json!({ "do": "spotify.start", "card": "a", "with": with }));
    let last = || {
        let asked = accounts.state().asked.clone();
        let plays = asked
            .iter()
            .rfind(|asked| asked.starts_with("/v1/me/player/play"));
        plays.cloned().unwrap_or_default()
    };

    // It says so, and asks for nothing. Liked Songs works as it did.
    let all = Page::open(&studio.server, &names("lists.all"));
    let _liked = Page::open(&studio.server, &names("songs.liked"));
    studio.value("spotify.lists.all.says", &|say| {
        say.as_str()
            .is_some_and(|say| say.contains("sign in to Spotify again"))
    });
    assert_eq!(accounts.state().count("/v1/me/playlists"), 0);
    studio.value("spotify.songs.liked.rows", &is_there(1, "b2"));
    assert_eq!(start(json!({ "from": "liked", "song": "1-b2" })).0, 202);
    assert!(
        last().contains(r#"{"uris":["spotify:track:b2""#),
        "{}",
        last()
    );

    // One that isn't among the user's own is never asked for.
    let _other = Page::open(&studio.server, &names("songs.zz9"));
    studio.value("spotify.songs.zz9.says", &Value::is_string);
    assert_eq!(accounts.state().count("zz9"), 0);

    accounts.state().allowed = None;
    sign_in(&studio, &accounts, &id);
    studio.value("spotify.lists.all.rows", &is_there(1, "Of the week"));
    studio.value("spotify.lists.all.says", &Value::is_null);
    let _songs = Page::open(&studio.server, &names("songs.ab1"));
    studio.value("spotify.songs.ab1.rows", &is_there(1, "d4"));
    assert_eq!(start(json!({ "from": "ab1", "song": "1-d4" })).0, 202);
    let asked = last();
    for part in ["spotify:playlist:Ab1", r#""uri":"spotify:track:d4""#] {
        assert!(asked.contains(part), "{asked}");
    }
    // The second of two that are the same.
    assert_eq!(start(json!({ "from": "ab1", "song": "2-c3" })).0, 202);
    assert!(last().contains(r#""offset":{"position":2}"#), "{}", last());

    // What plays ends, and what comes after it can't be read. The list that is open has nothing to do with it.
    drop(all);
    accounts.state().player = json!({
        "is_playing": true, "progress_ms": 0, "currently_playing_type": "track",
        "item": { "uri": "spotify:track:e5", "type": "track", "name": TITLE, "duration_ms": 3000 }
    });
    assert_eq!(start(json!({ "from": "ab1" })).0, 202);
    studio.value("spotify.title", &|title| *title == TITLE);
    accounts.state().player_says = Some(502);
    studio.value("spotify.title", &Value::is_null);
    assert_eq!(start(json!({ "from": "ab1", "song": "1-d4" })).0, 202);
    studio.value("spotify.songs.ab1.rows", &is_there(1, "d4"));
    studio.value("spotify.songs.ab1.says", &Value::is_null);
    accounts.state().player_says = None;

    // What Spotify made itself: it can't be looked into, and plays.
    let _closed = Page::open(&studio.server, &names("songs.cd2"));
    studio.value("spotify.songs.cd2.says", &|say| {
        say.as_str()
            .is_some_and(|say| say.contains("Play still works"))
    });
    assert_eq!(start(json!({ "from": "cd2" })).0, 202);
    assert!(last().contains("spotify:playlist:Cd2"));
    // A song that isn't on the page is none.
    assert!(start(json!({ "from": "ab1", "song": "1-c3" })).0 >= 400);
}
