//! What happens to a sign-in, and to what is read with it, when things go wrong or change. With stand-ins: nothing here leaves this PC.
#[path = "support/accounts.rs"]
mod services;
#[path = "support/studio.rs"]
mod studio;
mod support;

use serde_json::{Value, json};
use services::{Accounts, CLIENT_SECRET, ME, STEAM_KEY, accounts};
use sidegrid_formats::screen::screen;
use sidegrid_formats::{Kind, create};
use sidegrid_server::connections::Saved;
use sidegrid_server::store::Store;
use sidegrid_sources::accounts::NoToken;
use std::sync::Arc;
use std::time::{Duration, Instant};
use studio::{STAND_IN, Studio};
use support::{Page, told};

/// Not a test: the server itself, in a process that asks the stand-in instead of the internet. The tests start it.
#[test]
fn the_server_with_a_stand_in() {
    let Ok(at) = std::env::var(STAND_IN) else {
        return;
    };
    sidegrid_sources::stand_in(at.parse().expect("an address"));
    let _ = sidegrid_server::serve::run(None);
}

fn begin(studio: &Studio, id: &str) -> Value {
    let path = format!("/api/connections/{id}/sign-in");
    let (status, to_do) = studio.ask("POST", &path, &Value::Null);
    assert_eq!(status, 200, "{to_do}");
    to_do
}

/// Adds Twitch, and types the code in.
fn twitch(studio: &Studio, accounts: &Accounts) -> String {
    let id = studio.add(&json!({ "for": "twitch" }));
    accounts.state().is_typed = true;
    begin(studio, &id);
    studio.until(&id, "ok");
    id
}

fn google() -> Value {
    json!({ "for": "youtube", "fields": { "client": "cid" }, "secrets": { "secret": CLIENT_SECRET } })
}

fn says(studio: &Studio, id: &str) -> String {
    let all = studio.get("/api/connections");
    let mut all = all["connections"].as_array().expect("a list").iter();
    let own = all.find(|c| c["id"] == id).expect("it");
    own["say"].as_str().unwrap_or_default().to_string()
}

fn has(list: &Value, text: &str) -> bool {
    let rows = list.as_array().into_iter().flatten();
    rows.filter(|row| row["text"] == text).count() == 1
}

#[test]
fn the_chat_is_asked_while_shown_and_one_service_is_nothing_to_the_other() {
    let accounts = accounts();
    (accounts.state().chat, accounts.state().talk) = (vec!["m1 hi"], vec!["hello"]);
    let studio = Studio::start("chats", accounts.at, "twitch,youtube,chat");
    let twitch = twitch(&studio, &accounts);
    let youtube = studio.add(&google());
    let to_do = begin(&studio, &youtube);
    let (state, code) = accounts.say_yes(to_do["page"].as_str().expect("a page"));
    let back = format!("/sign-in/back?state={state}&code={code}");
    assert_eq!(studio.server.ask("GET", &back, &[], b"").status, 303);
    studio.until(&youtube, "ok");

    // The broadcast is known, but nobody shows its chat.
    let _page = Page::open(&studio.server, "twitch.*,youtube.*");
    studio.value("twitch.viewers", &|v| *v == 42);
    studio.value("youtube.viewers", &|v| *v == 7);
    accounts.state().asked.push("now it is shown".into());
    let _chat = Page::open(&studio.server, "chat");
    studio.value("chat", &|v| has(v, "hi") && has(v, "hello"));
    {
        let state = accounts.state();
        let at = |part: &str| state.asked.iter().position(|asked| asked.contains(part));
        let shown = at("now it is shown").expect("marked");
        assert!(at("liveChat").expect("asked") > shown);
        assert!(at("the chat of Twitch").expect("asked") > shown);
    }

    // Twitch is another one: YouTube's chat goes on from where it was, with all that was said.
    let first = || {
        let state = accounts.state();
        let asks = state.asked.iter().filter(|a| a.contains("liveChat"));
        asks.filter(|a| !a.contains("pageToken")).count()
    };
    assert_eq!(first(), 1);
    let nobody = json!({ "for": "twitch", "fields": { "channel": "nobody" } });
    let path = format!("/api/connections/{twitch}");
    assert_eq!(studio.ask("PUT", &path, &nobody).0, 204);
    let say = studio.until(&twitch, "wrong");
    assert_eq!(say, "Twitch channel not found. Check the name.");
    studio.value("chat", &|v| !has(v, "hi"));
    studio.value("chat", &|v| has(v, "hello"));
    assert_eq!(first(), 1);

    // The day's quota is used up. The chat says so too, and nothing is asked any more, whatever is saved.
    accounts.state().is_quota_used = true;
    let path = format!("/api/connections/{youtube}");
    let again = || {
        let same = json!({ "for": "youtube", "fields": { "client": "cid" } });
        assert_eq!(studio.ask("PUT", &path, &same).0, 204);
        assert!(studio.until(&youtube, "wrong").contains("daily limit"));
    };
    again();
    studio.value("services", &|v| {
        let mut rows = v.as_array().into_iter().flatten();
        let chat = rows.find(|row| row["id"] == "chat");
        let note = chat.and_then(|row| row["note"].as_str());
        note.is_some_and(|note| note.contains("daily limit reached") && note.contains(':'))
    });
    let asked = accounts.state().count("/youtube");
    again();
    assert_eq!(accounts.state().count("/youtube"), asked);
}

#[test]
fn a_code_outlives_an_outage_and_a_sign_in_ends_at_twitch_too() {
    let accounts = accounts();
    let studio = Studio::start("codes", accounts.at, "twitch");
    let id = studio.add(&json!({ "for": "twitch" }));
    accounts.state().answers = Some(500);
    let to_do = begin(&studio, &id);
    // The form was closed, and is open again.
    let path = format!("/api/connections/{id}/sign-in");
    assert_eq!(studio.get(&path), to_do);
    let polls = || accounts.state().count("device_code");
    studio.wait("it is asked again", || (polls() >= 2).then_some(()));
    // Twitch is there again, and the user has typed it in.
    (accounts.state().answers, accounts.state().is_typed) = (None, true);
    studio.until(&id, "ok");
    assert_eq!(studio.ask("GET", &path, &Value::Null).0, 404);

    // A new sign-in is stopped by another one, and the old one goes on.
    accounts.state().is_typed = false;
    begin(&studio, &id);
    let youtube = studio.add(&google());
    begin(&studio, &youtube);
    let say = studio.until(&id, "ok");
    assert!(
        say.contains("cancelled this attempt") && say.contains("still signed in"),
        "{say}"
    );
    // Not every error is a no.
    let page = begin(&studio, &youtube)["page"].to_string();
    let state = page
        .split("state=")
        .nth(1)
        .and_then(|s| s.split('&').next());
    let back = format!(
        "/sign-in/back?state={}&error=server_error",
        state.expect("one")
    );
    studio.server.ask("GET", &back, &[], b"");
    assert_eq!(
        says(&studio, &youtube),
        "Google couldn't sign you in. Try again."
    );

    // The access token ran out: it is renewed once, so that there is something to take back.
    accounts.state().run_out("tw");
    let path = format!("/api/connections/{id}");
    assert_eq!(
        studio.ask("DELETE", &path, &Value::Null),
        (204, Value::Null)
    );
    {
        let state = accounts.state();
        assert_eq!(state.count("grant_type=refresh_token"), 1);
        let last = state.asked.iter().rfind(|a| a.contains("/oauth2/revoke"));
        let given = state.given.iter().rfind(|t| t.starts_with("tw-access"));
        assert!(
            last.expect("asked")
                .contains(given.expect("a token").as_str())
        );
    }

    // Twitch doesn't do it. It is gone here all the same, and the user hears what is left to do.
    let id = twitch(&studio, &accounts);
    accounts.state().revoke_says = Some(500);
    let (status, said) = studio.ask("DELETE", &format!("/api/connections/{id}"), &Value::Null);
    let say = said["say"].as_str().unwrap_or_default();
    assert!(
        status == 200 && say.contains("Twitch Connections"),
        "{status} {say}"
    );
    let left = studio.get("/api/connections");
    assert_eq!(left["connections"].as_array().map(Vec::len), Some(1));
}

/// The channel that is typed is another one than that of who is signed in.
#[test]
fn a_button_for_streamers_needs_the_switch_the_rights_and_two_taps_and_is_for_ones_own_channel() {
    let accounts = accounts();
    let studio = Studio::start("buttons", accounts.at, "twitch");
    let id = studio.add(&json!({ "for": "twitch", "fields": { "channel": "somebody" } }));
    accounts.state().is_typed = true;
    let sign_in = || {
        let to_do = begin(&studio, &id);
        // It is over: signed in already, the state says nothing of that.
        let path = format!("/api/connections/{id}/sign-in");
        let began = Instant::now();
        while studio.ask("GET", &path, &Value::Null).0 == 200 {
            assert!(began.elapsed() < Duration::from_secs(20), "signed in");
            std::thread::sleep(Duration::from_millis(50));
        }
        studio.until(&id, "ok");
        to_do["say"].as_str().unwrap_or_default().to_string()
    };
    let press = |command: &str, with: Value, confirmed: bool| {
        let body = json!({ "do": command, "with": with, "confirmed": confirmed });
        let (status, said) = studio.ask("POST", "/api/do", &body);
        (
            status,
            said["error"]["say"]
                .as_str()
                .unwrap_or_default()
                .to_string(),
        )
    };
    let ad = |confirmed: bool| press("twitch.ad", json!({ "seconds": 60 }), confirmed);
    let sent = |part: &str| accounts.state().count(part);
    assert!(!sign_in().contains("run ads"));
    assert!(
        accounts
            .state()
            .asked
            .iter()
            .all(|asked| !asked.contains("commercial"))
    );
    assert_eq!(ad(true).0, 403, "it is off");

    let settings = json!({ "format": 1, "safety": { "twitch": true } }).to_string();
    let read = studio.server.as_app("GET", "/api/files/settings", &[], b"");
    let from = match read.header("etag") {
        Some(version) => ("If-Match", version),
        None => ("If-None-Match", "*"),
    };
    let done = studio
        .server
        .as_app("PUT", "/api/files/settings", &[from], settings.as_bytes());
    assert!(done.status < 300);
    assert_eq!(ad(false).0, 428, "one tap isn't enough");
    let (status, say) = ad(true);
    assert!(
        status >= 400 && say.contains("Sign in to Twitch again"),
        "{status} {say}"
    );
    assert_eq!(sent("/helix/channels/commercial"), 0);

    assert!(sign_in().contains("run ads"));
    assert!(ad(true).0 < 300);
    let info = json!({ "title": "Boats", "category": "harbour lights" });
    assert!(press("twitch.info", info, true).0 < 300);
    assert!(
        press(
            "twitch.info",
            json!({ "title": "No", "category": "Nothing" }),
            true
        )
        .1
        .contains("no category")
    );
    let (status, say) = press("twitch.shoutout", json!({ "channel": "friend" }), true);
    assert!(status < 300, "{status} {say}");
    let state = accounts.state();
    let asked =
        |part: &str| -> Vec<&String> { state.asked.iter().filter(|a| a.contains(part)).collect() };
    let ads = asked("/helix/channels/commercial");
    assert!(
        ads.len() == 1 && ads[0].contains(r#""broadcaster_id":"42""#),
        "{ads:?}"
    );
    let changes = asked("/helix/channels?");
    assert!(
        changes.len() == 1 && changes[0].contains("broadcaster_id=42"),
        "{changes:?}"
    );
    assert!(
        changes[0].contains(r#""game_id":"2""#) && changes[0].contains("Boats"),
        "{changes:?}"
    );
    let shouts = asked("/helix/chat/shoutouts");
    assert!(
        shouts[0].contains("from_broadcaster_id=42&to_broadcaster_id=77"),
        "{shouts:?}"
    );
    drop(state);

    // The search is for what the list of names doesn't have.
    let rare = json!({ "category": "rare one" });
    assert!(press("twitch.info", rare, true).0 < 300);
    let last = |part: &str| {
        let state = accounts.state();
        let found = state.asked.iter().rfind(|asked| asked.contains(part));
        found.cloned().unwrap_or_default()
    };
    assert!(last("/helix/channels?").contains(r#""game_id":"3""#));

    // Another channel that isn't there stops no button: they are for one's own.
    let nobody = json!({ "for": "twitch", "fields": { "channel": "nobody" } });
    let path = format!("/api/connections/{id}");
    assert!(studio.ask("PUT", &path, &nobody).0 < 300);
    let _page = Page::open(&studio.server, "twitch.*");
    studio.until(&id, "wrong");
    assert!(press("twitch.clip", json!({}), false).0 < 300);

    // What takes too long is said not to be known once it was sent, and isn't sent when it wasn't by then.
    let slow = |at: &'static str| {
        let mut state = accounts.state();
        (state.slow, state.slow_at) = (Duration::from_millis(6500), at);
    };
    slow("/helix/clips");
    let (_, say) = press("twitch.clip", json!({}), false);
    assert!(say.contains("Look on Twitch"), "{say}");
    slow("/helix/games");
    let before = sent("/helix/channels?");
    let (_, say) = press("twitch.info", json!({ "category": "rare one" }), true);
    assert!(say.contains("nothing was sent"), "{say}");
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(sent("/helix/channels?"), before);
    slow("");

    // A display sends only what stands in the rows of its own card, and the Studio leaves out what is empty there.
    let rows = json!({ "ads": false, "plans": [{ "name": "Boats", "title": "Boats {tonight}" }],
        "friends": [{ "channel": "friend" }, { "channel": "other" }] });
    let screen = json!({
        "format": 1, "title": "Desk", "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 2 },
        "theme": "sidegrid/classic", "pages": [{ "id": "one", "title": "One", "cards": [
            { "id": "a", "widget": "sidegrid/twitch-buttons", "at": [0, 0, 4, 1], "settings": rows },
            { "id": "b", "widget": "sidegrid/clock", "at": [0, 1, 4, 1] }] }]
    });
    let (server, new) = (&studio.server, [("If-None-Match", "*")]);
    let path = "/api/files/screens/desk";
    let done = server.as_app("PUT", path, &new, screen.to_string().as_bytes());
    assert_eq!(done.status, 201, "{}", String::from_utf8_lossy(&done.body));
    let (typed, secret) = server.wait();
    let more = json!({ "title": "Desk", "screen": "mine/desk" });
    assert_eq!(server.let_in("displays", &typed, &more).status, 201);
    let paired = told(&server.fetch(&secret));
    let key = format!("Bearer {}", paired["key"].as_str().expect("a key"));
    let tap = |card: &str, command: &str, with: Value| {
        let body = json!({ "do": command, "with": with, "confirmed": true, "card": card });
        let own = [("Authorization", key.as_str())];
        let body = body.to_string();
        server.ask("POST", "/api/do", &own, body.as_bytes()).status
    };
    let shout = |card, channel| tap(card, "twitch.shoutout", json!({ "channel": channel }));
    let title = |title| {
        tap(
            "a",
            "twitch.info",
            json!({ "title": title, "category": "" }),
        )
    };
    assert_eq!((shout("a", "other"), title("Boats {tonight}")), (202, 202));
    let refused = (
        shout("a", "stranger"),
        shout("b", "friend"),
        title("Mine now"),
    );
    assert_eq!(refused, (403, 403, 403));
    let ad = tap("a", "twitch.ad", json!({ "seconds": 60 }));
    assert_eq!(ad, 403, "it has no such button");
}

/// Not even with the widget that is made for it, and a copy has none of the words that somebody else wrote.
#[test]
fn the_screen_of_a_package_does_nothing_before_an_audience() {
    let accounts = accounts();
    let studio = Studio::start("audience", accounts.at, "twitch");
    let server = &studio.server;
    let made = server.root.join("made");
    std::fs::create_dir_all(&made).expect("made");
    let folder = create(Kind::Screen, "acme.desk", &made).expect("a package");
    let file = folder.join("screens/desk/screen.json");
    let text = std::fs::read_to_string(&file).expect("a screen");
    let mut doc: Value = serde_json::from_str(&text).expect("a screen");
    let rows = json!({ "plans": [{ "name": "a", "title": "Not mine" }], "friends": [{ "channel": "stranger" }] });
    doc["pages"][0]["cards"] = json!([{ "id": "a", "widget": "sidegrid/twitch-buttons", "at": [0, 0, 2, 2], "settings": rows }]);
    std::fs::write(&file, doc.to_string()).expect("written");
    let body = json!({ "folder": folder });
    let (_, offer) = studio.ask("POST", "/api/package-folder", &body);
    assert!(!offer["may"].to_string().contains("Twitch"), "{offer}");
    let path = format!(
        "/api/package-offers/{}",
        offer["offer"].as_str().expect("one")
    );
    assert_eq!(studio.ask("POST", &path, &json!({ "yes": true })).0, 204);
    let shown = screen(&server.root, "acme.desk/desk").expect("it is there");
    let sent = shown.uses.commands.iter().map(|sent| &*sent.command);
    assert_eq!(sent.filter(|name| name.starts_with("twitch.")).count(), 0);
    let copied = studio.ask(
        "POST",
        "/api/files/screens/mine-now/copy",
        &json!({ "from": "acme.desk/desk" }),
    );
    assert!(copied.0 < 300, "{copied:?}");
    let own = server.as_app("GET", "/api/files/screens/mine-now", &[], b"");
    let own = String::from_utf8_lossy(&own.body).to_string();
    assert!(
        own.contains("twitch-buttons") && !own.contains("stranger") && !own.contains("Not mine"),
        "{own}"
    );
}

#[test]
fn what_was_played_is_kept_and_goes_with_its_connection() {
    let accounts = accounts();
    accounts.state().plays = Some("Dota 2");
    let studio = Studio::start("played", accounts.at, "steam");
    let steam =
        json!({ "for": "steam", "fields": { "account": ME }, "secrets": { "key": STEAM_KEY } });
    let id = studio.add(&steam);
    let file = studio.server.root.join("state/source-steam.json");
    let kept = || std::fs::read_to_string(&file).unwrap_or_default();
    studio.wait("it is on the disk", || {
        kept().contains("Dota 2").then_some(())
    });
    let _page = Page::open(&studio.server, "steam.*");
    studio.value("steam.game", &|v| v == "Dota 2");

    // A restore doesn't stop for it: a backup says that nothing was left out but the key.
    let (_, made) = studio.ask("POST", "/api/backups", &Value::Null);
    assert_eq!(made["left"], json!(["state/secrets.json"]));

    // The key isn't taken any more, and what was read with it goes at once.
    accounts.state().is_key_gone = true;
    assert!(studio.until(&id, "wrong").contains("key"));
    studio.value("steam.name", &Value::is_null);
    assert!(kept().contains("Dota 2"));

    assert_eq!(
        studio
            .ask("DELETE", &format!("/api/connections/{id}"), &Value::Null)
            .0,
        204
    );
    assert!(!file.exists());
}

/// The last game is asked for too, though no page shows it.
#[test]
fn achievements_are_there_with_nothing_else_of_steam_on_a_page() {
    let accounts = accounts();
    accounts.state().has_played = true;
    let studio = Studio::start("reached", accounts.at, "steam");
    studio.add(
        &json!({ "for": "steam", "fields": { "account": ME }, "secrets": { "key": STEAM_KEY } }),
    );
    let _page = Page::open(&studio.server, "steam.achievements");
    studio.value("steam.achievements", &|v| v == 50.0);
}

/// A display asks nobody but Sidegrid for them, and gets only those of a list that is on it.
#[test]
fn a_picture_of_a_friend_is_fetched_once_and_from_steam_alone() {
    let accounts = accounts();
    accounts.state().has_friends = true;
    let studio = Studio::start("friends", accounts.at, "steam");
    let connection = studio.add(
        &json!({ "for": "steam", "fields": { "account": ME }, "secrets": { "key": STEAM_KEY } }),
    );
    // Names alone fetch no picture.
    let _names = Page::open(&studio.server, "steam.friends");
    studio.value("steam.friends", &|rows| {
        rows.as_array().is_some_and(|rows| rows.len() == 2)
    });
    let goes_on = || {
        let before = accounts.state().count("GetPlayerSummaries");
        studio.wait("it is asked again", || {
            (accounts.state().count("GetPlayerSummaries") > before + 1).then_some(())
        });
    };
    goes_on();
    assert_eq!(accounts.state().count("_full"), 0);
    let _page = Page::open(&studio.server, "steam.faces");
    let of = |rows: &Value, name: &Value| {
        let mut rows = rows.as_array().into_iter().flatten();
        rows.find(|row| row["id"] == *name)
            .map(|row| row["picture"].clone())
    };
    let now = studio.get("/api/values/now?names=steam.friends");
    let friends = now["set"]["steam.friends"].as_array().expect("a list");
    let id = |name: &str| {
        let mut all = friends.iter();
        all.find(|row| row["name"] == name).expect("a friend")["id"].clone()
    };
    let (pebble, marlow) = (id("Pebble"), id("Marlow"));
    let is_there = |rows: &Value| of(rows, &pebble).is_some_and(|picture| picture.is_string());
    studio.value("steam.faces", &is_there);
    let now = studio.get("/api/values/now?names=steam.faces");
    let rows = &now["set"]["steam.faces"];
    assert_eq!(of(rows, &marlow), Some(Value::Null));
    let picture = of(rows, &pebble).expect("a friend");
    let picture = picture.as_str().expect("an address");
    let got = studio.server.as_app("GET", picture, &[], b"");
    assert_eq!((got.status, &got.body[..]), (200, &b"GIF89a"[..]));
    let clock = studio.server.pair("displays");
    let bearer = format!("Bearer {clock}");
    let headers = [("Authorization", bearer.as_str())];
    assert_eq!(studio.server.ask("GET", picture, &headers, b"").status, 404);
    // Steam is asked again and again, and not for this.
    goes_on();
    let count = |name: &str| accounts.state().count(name);
    assert_eq!((count("pebble_full"), count("marlow_full")), (1, 0));
    // It goes with its connection.
    let path = format!("/api/connections/{connection}");
    assert_eq!(studio.ask("DELETE", &path, &Value::Null).0, 204);
    studio.wait("the picture goes", || {
        let got = studio.server.as_app("GET", picture, &[], b"");
        (got.status == 404).then_some(())
    });
}

#[test]
fn a_stop_waits_for_a_token_that_is_on_its_way() {
    let accounts = accounts();
    let mut studio = Studio::start("stops", accounts.at, "twitch");
    // Good for less than five minutes, so it is renewed as soon as somebody asks.
    accounts.state().lasts = 200;
    let _id = twitch(&studio, &accounts);
    let file = studio.server.root.join("state/secrets.json");
    let before = std::fs::read(&file).expect("there");
    // Longer than a stop waits for anything else.
    accounts.state().slow = Duration::from_millis(4500);
    let _page = Page::open(&studio.server, "twitch.*");
    let renews = || accounts.state().count("grant_type=refresh_token");
    studio.wait("it is asked", || (renews() == 1).then_some(()));
    let began = Instant::now();
    assert_eq!(studio.ask("POST", "/api/stop", &Value::Null).0, 202);
    studio.server.child.wait().expect("it ends");
    assert!(began.elapsed() < Duration::from_secs(14));
    let after = std::fs::read(&file).expect("there");
    assert!(after != before, "the new token is on the disk");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_token_is_renewed_early_and_goes_with_its_client_but_not_with_a_newer_sign_in() {
    let accounts = accounts();
    sidegrid_sources::stand_in(accounts.at);
    let root = std::env::temp_dir().join(format!("sidegrid-clients-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let own = Arc::new(Saved::new(Arc::new(Store::open(&root, "1"))));
    let typed = |json: Value| serde_json::from_value(json).expect("typed");
    let id = own.add(typed(google())).expect("added");
    let sign_in = async || {
        let to_do = Arc::clone(&own)
            .sign_in(&id, 1, false)
            .await
            .expect("begun");
        let (state, code) = accounts.say_yes(to_do.page.as_deref().expect("a page"));
        let back = vec![("state".into(), state), ("code".into(), code)];
        assert_eq!(Arc::clone(&own).came_back(back).await, Ok(()));
    };
    let token = async || Arc::clone(&own).token("youtube", &id, None).await;
    let count = |part: &str| accounts.state().count(part);
    let settled = async || own.settled(Instant::now(), Duration::from_secs(10)).await;

    // It still works for 200 seconds, and there is a new one already.
    accounts.state().lasts = 200;
    sign_in().await;
    accounts.state().lasts = 0;
    token().await.expect("a token");
    assert_eq!(count("grant_type=refresh_token"), 1);

    // Google would take back the new one with the old one.
    sign_in().await;
    settled().await;
    assert_eq!(count("/revoke"), 0);
    token().await.expect("a token");

    // They are of no use to another client.
    let mut other = google();
    other["fields"]["client"] = "other".into();
    own.change(&id, typed(other)).expect("changed");
    assert_eq!(token().await, Err(NoToken::SignedOut));
    let on_disk = std::fs::read_to_string(root.join("state/secrets.json")).expect("there");
    assert!(on_disk.contains("\"secret\"") && !on_disk.contains("\"refresh\""));
    settled().await;
    assert_eq!(count("/revoke"), 1);
    let _ = std::fs::remove_dir_all(&root);
}
