//! Pictures from the internet, against a stand-in on this PC: only what a screen names is fetched, and what was fetched stays. That no address
//! leads to the user's own network is tried in `sidegrid-sources`, where the rules are.
use crate::plugin_stand_ins;
use crate::studio;
use crate::support;

use plugin_stand_ins::{StandIn, no};
use serde_json::{Value, json};
use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use studio::Studio;

fn path(address: &str) -> String {
    let query = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("address", address)
        .finish();
    format!("/api/outside-picture?{query}")
}

fn screen(back: &str, card: &str, page: &str) -> Value {
    json!({
        "format": 1, "title": "Desk", "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 2 },
        "theme": "sidegrid/classic", "background": { "picture": back },
        "pages": [{ "id": "one", "title": "One", "cards": [
            { "id": "a", "widget": "sidegrid/picture", "at": [0, 0, 1, 1], "settings": { "picture": card } },
            { "id": "b", "widget": "sidegrid/web-page", "at": [1, 0, 1, 1], "settings": { "url": page } }
        ] }]
    })
}

#[test]
fn only_a_picture_that_a_screen_names_is_fetched_and_the_last_good_one_stays() {
    let png = [
        &b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x07\0\0\0\x07"[..],
        &[7; 64],
    ]
    .concat();
    let (is_gone, picture) = (Arc::new(AtomicBool::default()), png.clone());
    let gone = Arc::clone(&is_gone);
    let internet = StandIn::start(move |asked| match asked.path.as_str() {
        _ if gone.load(Ordering::SeqCst) => no("500 Oops"),
        "/shut" => Some((
            "200 OK\r\nX-Frame-Options: SAMEORIGIN".into(),
            b"shut".to_vec(),
        )),
        "/goes" => Some((
            "302 Found\r\nLocation: https://www.example.com/shut".into(),
            Vec::new(),
        )),
        "/open" => Some(("200 OK".into(), vec![b'a'; 4_000_000])),
        "/wall" => Some(("403 Forbidden\r\nX-Frame-Options: DENY".into(), Vec::new())),
        "/drawn.svg" => Some(("200 OK".into(), b"<svg onload='alert(1)'/>".to_vec())),
        _ => Some((
            "200 OK\r\nSet-Cookie: who=me\r\nETag: \"1\"".into(),
            picture.clone(),
        )),
    });
    let studio = Studio::start("outside", internet.at, "clock");
    let put = |id: &str, doc: &Value| {
        let new = [("If-None-Match", "*")];
        let to = format!("/api/files/screens/{id}");
        let done = studio
            .server
            .as_app("PUT", &to, &new, doc.to_string().as_bytes());
        let said = String::from_utf8_lossy(&done.body).to_string();
        (done.status, said)
    };
    let (back, card) = (
        "https://img.example.com/back.png?a=1&b=2",
        "https://img.example.com/drawn.svg",
    );
    let (page, other) = (
        "https://page.example.com/",
        "https://img.example.com/other.png",
    );
    assert_eq!(put("desk", &screen(back, card, page)).0, 201);
    assert_eq!(put("other", &screen(other, card, page)).0, 201);
    for wrong in [
        "https://192.168.1.1/a.png",
        "https://nas.local/a.png",
        "http://img.example.com/a.png",
        "https://a.example.com/{clock.day}",
    ] {
        let (status, said) = put("wrong", &screen(wrong, card, page));
        assert_eq!(status, 422, "{wrong}: {said}");
    }

    let more = json!({ "title": "Desk", "screen": "mine/desk" });
    let key = format!("Bearer {}", studio.server.pair_with("displays", &more));
    let get = |address: &str| {
        studio
            .server
            .ask("GET", &path(address), &[("Authorization", &key)], b"")
    };
    let as_app = |address: &str| studio.server.as_app("GET", &path(address), &[], b"").status;

    let near = "https://img.example.com/back.png?a=1&b=3";
    let own = format!("http://127.0.0.1:{}/api/screen", studio.server.port);
    for unknown in [
        other,
        near,
        page,
        "https://192.168.1.1/a.png",
        &own,
        "",
        "files/a.png",
    ] {
        assert_eq!(get(unknown).status, 403, "{unknown}");
    }
    assert_eq!(as_app(near), 403);
    assert_eq!(studio.server.ask("GET", &path(back), &[], b"").status, 401);
    assert_eq!(internet.asked().len(), 0, "nobody was asked");

    for _ in 0..2 {
        let got = get(back);
        assert_eq!(
            (got.status, got.header("content-type"), &got.body),
            (200, Some("image/png"), &png)
        );
        assert_eq!(got.header("set-cookie"), None);
    }
    assert_eq!(internet.count("/back.png?a=1&b=2"), 1);
    let tag = get(back).header("etag").expect("a tag").to_string();
    let had = || {
        let with = [("Authorization", key.as_str()), ("If-None-Match", &tag)];
        studio.server.ask("GET", &path(back), &with, b"")
    };
    let again = had();
    assert_eq!((again.status, again.body), (304, Vec::new()));
    let asked = internet.asked().remove(0);
    for header in [
        "authorization",
        "cookie",
        "referer",
        "origin",
        "x-forwarded-for",
    ] {
        assert_eq!(asked.header(header), None, "{header}");
    }
    assert_eq!(
        asked.header("user-agent"),
        Some("Mozilla/5.0 (compatible; Sidegrid)")
    );
    assert_eq!(
        (get(card).status, get(card).status),
        (502, 502),
        "a drawing can hold a script"
    );
    assert_eq!(internet.count("/drawn.svg"), 1);
    assert_eq!(as_app(other), 200, "the app may have what any screen names");

    // Edit asks whether a page can be in a frame, and only it does.
    let of = |address: &str| path(address).replace("outside-picture", "web-page");
    let refuses = |address: &str| {
        let said = studio.server.as_app("GET", &of(address), &[], b"");
        assert_eq!(said.status, 200);
        support::told(&said)["refuses"].clone()
    };
    let own_key = [("Authorization", key.as_str())];
    let shut = "https://site.example.com/shut";
    let by_display = studio.server.ask("GET", &of(shut), &own_key, b"");
    assert_eq!(by_display.status, 401);
    let before = internet.asked().len();
    for unknown in [
        "https://192.168.1.1/shut",
        "https://nas.local/shut",
        "http://site.example.com/shut",
        "https://me:key@site.example.com/shut",
        &own,
    ] {
        assert_eq!(refuses(unknown), Value::Null, "{unknown}");
    }
    assert_eq!(internet.asked().len(), before, "nobody was asked");
    assert_eq!(refuses(shut), true);
    assert_eq!(refuses("https://example.com/goes"), true);
    assert_eq!(refuses("https://example.com/open"), false);
    assert_eq!(refuses("https://example.com/wall"), Value::Null);
    let asked = internet.asked();
    assert_eq!(asked.last().expect("asked").header("cookie"), None);

    // Long ago, and now there is no internet.
    let folder = studio.server.root.join("cache/pictures");
    for file in fs::read_dir(&folder).expect("the kept ones").flatten() {
        let bytes = fs::read(file.path()).expect("one");
        let end = bytes.iter().position(|b| *b == b'\n').expect("a line");
        let mut about: Value = serde_json::from_slice(&bytes[..end]).expect("JSON");
        about["asked"] = 0.into();
        let old = [about.to_string().as_bytes(), &bytes[end..]].concat();
        fs::write(file.path(), old).expect("written");
    }
    is_gone.store(true, Ordering::SeqCst);
    assert_eq!((get(back).status, get(back).body), (200, png));
    assert!(
        internet
            .asked()
            .last()
            .expect("asked")
            .header("if-none-match")
            .is_some()
    );

    // Off the screen it is refused, also to a display that has it.
    let desk = "/api/files/screens/desk";
    let found = studio.server.as_app("GET", desk, &[], b"");
    let from = [("If-Match", found.header("etag").expect("a version"))];
    let without = screen(other, card, page).to_string();
    let saved = studio.server.as_app("PUT", desk, &from, without.as_bytes());
    assert_eq!(saved.status, 200);
    assert_eq!(had().status, 403);
}
