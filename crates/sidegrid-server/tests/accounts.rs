//! Signing in to Twitch, Google and Steam, staying signed in, and what is read then. With stand-ins: nothing here leaves this PC, and no
//! browser is opened.
#[path = "support/accounts.rs"]
mod services;
#[path = "support/studio.rs"]
mod studio;
mod support;

use serde_json::{Value, json};
use services::{CLIENT_SECRET, ME, STEAM_KEY, accounts, steam_says};
use sidegrid_formats::types::WireSignIn;
use sidegrid_server::connections::Saved;
use sidegrid_server::store::Store;
use sidegrid_sources::accounts::NoToken;
use std::path::Path;
use std::sync::Arc;
use studio::{STAND_IN, Studio, which, with};
use support::Page;

/// Not a test: the server itself, in a process that asks the stand-in instead of the internet. The tests start it.
#[test]
fn the_server_with_a_stand_in() {
    let Ok(at) = std::env::var(STAND_IN) else {
        return;
    };
    sidegrid_sources::stand_in(at.parse().expect("an address"));
    let _ = sidegrid_server::serve::run(None);
}

fn sign_in(studio: &Studio, id: &str) -> WireSignIn {
    let path = format!("/api/connections/{id}/sign-in");
    let (status, said) = studio.ask("POST", &path, &Value::Null);
    assert_eq!(status, 200, "{said}");
    serde_json::from_value(said).expect("as the schema has it")
}

/// The browser goes to this address, with no token. What it shows then.
fn browse(studio: &Studio, path: &str) -> (u16, String) {
    let site = [("Sec-Fetch-Site", "cross-site")];
    let reply = studio.server.ask("GET", path, &site, b"");
    // What came with it stays in no history: it is sent on to a page with nothing in its address.
    assert_eq!(
        (reply.status, reply.header("location")),
        (303, Some("/sign-in/done"))
    );
    assert!(reply.body.is_empty());
    let reply = studio.server.ask("GET", "/sign-in/done", &site, b"");
    studio.heard.lock().expect("kept").extend(&reply.body);
    (reply.status, String::from_utf8_lossy(&reply.body).into())
}

fn texts(list: &Value) -> Vec<&str> {
    let rows = list.as_array().into_iter().flatten();
    rows.filter_map(|row| row["text"].as_str()).collect()
}

#[test]
fn from_sign_in_to_values_and_no_token_is_seen_anywhere() {
    let accounts = accounts();
    let studio = Studio::start("accounts", accounts.at, "twitch,youtube,steam,chat");
    let own = |id: &str| {
        let all = studio.get("/api/connections");
        let mut all = all["connections"].as_array().expect("a list").iter();
        all.find(|c| c["id"] == id).expect("it").clone()
    };

    // Twitch, with a code. Its page is not asked for before the button is pressed.
    let twitch = studio.add(&json!({ "for": "twitch" }));
    assert_eq!(studio.until(&twitch, "out"), "Sign in.");
    assert_eq!(accounts.state().asked, [""; 0]);
    let to_do = sign_in(&studio, &twitch);
    assert_eq!(to_do.code.as_deref(), Some("ABCD-1234"));
    let page = to_do.page.expect("a page");
    assert!(page.starts_with("https://www.twitch.tv/"));
    studio.until(&twitch, "out");
    assert_eq!(own(&twitch)["signIn"], true);
    {
        let mut state = accounts.state();
        state.chat = vec!["m1 hello", "m2 <b>https://x.example</b>"];
        state.is_typed = true;
    }
    assert!(studio.until(&twitch, "ok").contains("when a page uses it"));
    assert_eq!(accounts.state().count("/helix"), 0, "nobody shows it");
    let _page = Page::open(
        &studio.server,
        "twitch.*,youtube.*,chat,chat.channel,steam.*",
    );
    studio.value("twitch.viewers", &|v| *v == 42);
    studio.value("twitch.live", &|v| *v == true);

    // The chat is text, whatever is in it. Lost and back, no message is there twice.
    let all = ["hello", "<b>https://x.example</b>"];
    studio.value("chat", &|v| texts(v) == all);
    {
        let mut state = accounts.state();
        state.chat.push("m3 back");
        state.end_chats();
    }
    studio.value("chat", &|v| texts(v) == [&all[..], &["back"]].concat());

    // YouTube, over the browser. A wrong `state` takes nothing, and ends nothing.
    let youtube = json!({ "for": "youtube", "fields": { "client": "cid" }, "secrets": { "secret": CLIENT_SECRET } });
    let forged = json!({ "for": "youtube", "fields": { "client": "cid" },
        "secrets": { "secret": CLIENT_SECRET, "access": "typed" } });
    assert_eq!(studio.ask("POST", "/api/connections", &forged).0, 422);
    let youtube_id = studio.add(&youtube);
    let to_do = sign_in(&studio, &youtube_id);
    let (state, code) = accounts.say_yes(&to_do.page.expect("a page"));
    for wrong in [
        format!("/sign-in/back?code={code}"),
        format!("/sign-in/back?state=&code={code}"),
        format!(
            "/sign-in/back?state={}&code={code}",
            "0".repeat(state.len())
        ),
        format!("/sign-in/back?state={state}&state={state}&code={code}"),
    ] {
        let (status, page) = browse(&studio, &wrong);
        assert!(status == 400 && page.contains("wasn't requested"), "{page}");
    }
    assert_eq!(accounts.state().count("google-code"), 0, "no code goes on");
    let good = format!("/sign-in/back?state={state}&code={code}");
    let (status, page) = browse(&studio, &good);
    assert!(
        status == 200 && page.contains("You are signed in"),
        "{page}"
    );
    assert!(!page.contains("cid") && !page.contains("channel"));
    assert_eq!(browse(&studio, &good).0, 400, "it is good once");
    studio.value("youtube.viewers", &|v| *v == 7);
    studio.value("youtube.channel", &|v| v == "My channel");

    // The quota is used up: nothing is known, and it says until when.
    accounts.state().is_quota_used = true;
    let path = format!("/api/connections/{youtube_id}");
    let same = json!({ "for": "youtube", "fields": { "client": "cid" } });
    assert_eq!(studio.ask("PUT", &path, &same).0, 204);
    let say = studio.until(&youtube_id, "wrong");
    assert!(say.contains("daily limit") && say.contains(':'), "{say}");
    studio.value("youtube.live", &Value::is_null);

    // Steam says who the user is. Their profile is closed, so nearly everything is empty, and nothing is 0.
    let steam = studio.add(&json!({ "for": "steam", "secrets": { "key": STEAM_KEY } }));
    assert!(studio.until(&steam, "out").contains("Sign in"));
    let to_do = sign_in(&studio, &steam);
    let back = steam_says(&to_do.page.expect("a page"));
    let forged = back.replacen("state=", "state=0", 1);
    assert_eq!(browse(&studio, &forged).0, 400);
    assert_eq!(accounts.state().count("/openid"), 0);
    let more = format!("{back}&openid.more=1&other=2");
    assert_eq!(browse(&studio, &more).0, 200);
    let sent = {
        let state = accounts.state();
        let sent = state.asked.iter().find(|a| a.starts_with("/openid"));
        sent.expect("Steam is asked").clone()
    };
    assert!(sent.contains("openid.sig=") && !sent.contains("more") && !sent.contains("other"));
    studio.value("steam.name", &|v| v == "Me");
    assert_eq!(own(&steam)["fields"]["account"], ME);
    studio.wait("it says what is hidden", || {
        let say = own(&steam)["say"].as_str().unwrap_or_default().to_string();
        (say.contains("your games") && say.contains("your friends")).then_some(())
    });
    let now = studio.get("/api/values/now?names=steam.*");
    let shown = now["set"].as_object().expect("values").iter();
    let shown: Vec<_> = shown
        .filter(|(_, v)| !v.is_null())
        .map(|(n, _)| n)
        .collect();
    assert_eq!(shown, ["steam.name"]);

    // Twitch signs the user out: it says so, and nothing more is asked.
    {
        let mut state = accounts.state();
        state.sign_out("tw");
        state.end_chats();
    }
    assert_eq!(studio.until(&twitch, "out"), "Sign in again.");
    studio.value("chat", &|v| texts(v).is_empty());
    assert_eq!(accounts.state().count("grant_type=refresh_token"), 1);

    // The whole folder, the log and a backup in it, and all that was ever answered.
    assert_eq!(studio.ask("POST", "/api/backups", &Value::Null).0, 201);
    let mut keys = accounts.state().given.clone();
    keys.extend([CLIENT_SECRET.into(), STEAM_KEY.into()]);
    let keys: Vec<_> = keys.iter().map(String::as_str).collect();
    let mut found = Vec::new();
    let looked = with(&studio.server.root, &keys, &mut found);
    assert!(looked > 5 && found.is_empty(), "{looked}: {found:?}");
    // The studio gets the `state`, in the page it opens. It is on no disk, and no message of the chat is.
    let others = [state.as_str(), "hello", "x.example"];
    with(&studio.server.root, &others, &mut found);
    assert_eq!(found, [""; 0]);
    let answers = studio.heard.lock().expect("kept").clone();
    assert_eq!(which(&answers, &keys).collect::<Vec<_>>(), [""; 0]);

    // Taken away, Google hears of it.
    assert_eq!(studio.ask("DELETE", &path, &Value::Null).0, 204);
    studio.wait("it is revoked", || {
        (accounts.state().count("/revoke token=yt-refresh") == 1).then_some(())
    });
}

fn saved(root: &Path) -> Arc<Saved> {
    Arc::new(Saved::new(Arc::new(Store::open(root, "1"))))
}

/// What the one connection says.
fn says(saved: &Saved) -> Value {
    saved.told(|_| None)["connections"][0]["say"].clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refresh_runs_once_is_written_first_and_outlives_a_failure_and_a_restart() {
    let accounts = accounts();
    sidegrid_sources::stand_in(accounts.at);
    let root = std::env::temp_dir().join(format!("sidegrid-tokens-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let own = saved(&root);
    let typed = json!({ "for": "youtube", "fields": { "client": "cid" }, "secrets": { "secret": CLIENT_SECRET } });
    let id = own.add(serde_json::from_value(typed).expect("typed"));
    let id = id.expect("added");
    let token = async |own: &Arc<Saved>, refused: Option<_>| {
        Arc::clone(own)
            .token("youtube", &id, refused.as_ref())
            .await
    };
    assert_eq!(token(&own, None).await, Err(NoToken::SignedOut));

    let to_do = Arc::clone(&own)
        .sign_in(&id, 1, false)
        .await
        .expect("begun");
    let (state, code) = accounts.say_yes(&to_do.page.expect("a page"));
    let back = vec![("state".into(), state), ("code".into(), code)];
    let done = Arc::clone(&own).came_back(back).await;
    assert_eq!(done, Ok(()));
    let first = token(&own, None).await.expect("a token");
    let since = own.signed_in(&id).expect("today");
    let refreshes = || accounts.state().count("grant_type=refresh_token");
    assert_eq!(refreshes(), 0);

    // Started again it is still signed in. Without a network the old one is good while it lasts.
    let own = saved(&root);
    assert_eq!(token(&own, None).await, Ok(first.clone()));
    let on_disk = || std::fs::read(root.join("state/secrets.json")).expect("there");
    let before = on_disk();
    // Not a 500: after one of those Google isn't asked at all for a while.
    accounts.state().answers = Some(403);
    let later = token(&own, Some(first.clone())).await;
    assert!(matches!(later, Err(NoToken::Later(_))), "{later:?}");
    assert_eq!(token(&own, None).await, Ok(first.clone()));
    assert!(on_disk() == before && own.of("youtube").len() == 1);
    accounts.state().answers = None;

    // Two at once are one, and both get the new one, which is on the disk by then.
    let own = saved(&root);
    let asked = refreshes();
    let refused = || Some(first.clone());
    let (one, two) = tokio::join!(
        async { (token(&own, refused()).await, on_disk()) },
        token(&own, refused())
    );
    let ((one, written), two) = (one, two.expect("a token"));
    assert_eq!((one, refreshes()), (Ok(two.clone()), asked + 1));
    assert!(two != first && written != before);
    // A stop right after it loses nothing.
    let own = saved(&root);
    assert_eq!(token(&own, None).await, Ok(two.clone()));
    // The day of the sign-in stays: some end so long after it, however often they were renewed.
    assert_eq!(own.signed_in(&id), Some(since));

    // While another program holds the file the new one is kept in memory, and written as soon as it can be.
    let held = {
        use std::os::windows::fs::OpenOptionsExt;
        let mut alone = std::fs::OpenOptions::new();
        alone.read(true).share_mode(0);
        alone.open(root.join("state/secrets.json")).expect("held")
    };
    let three = token(&own, Some(two)).await.expect("a token");
    drop(held);
    own.look();
    let own = saved(&root);
    assert_eq!(token(&own, None).await, Ok(three.clone()));

    // Google signs the user out. Nothing is asked after that, also not after a restart.
    accounts.state().sign_out("yt");
    assert_eq!(token(&own, Some(three)).await, Err(NoToken::SignedOut));
    assert_eq!(says(&own), "Sign in again.");
    let asked = accounts.state().asked.len();
    for own in [&own, &saved(&root)] {
        assert_eq!(token(own, None).await, Err(NoToken::SignedOut));
        assert!(own.of("youtube").is_empty() && says(own) == "Sign in again.");
    }
    assert_eq!(accounts.state().asked.len(), asked);
    let _ = std::fs::remove_dir_all(&root);
}
