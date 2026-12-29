//! Another PC that edits: what it may do and what not, that nothing private gets to it, and that it is out at once.
#[path = "support/plugin_stand_ins.rs"]
mod plugin_stand_ins;
#[path = "support/studio.rs"]
mod studio;
mod support;

use plugin_stand_ins::{Made, StandIn, install, plugin, yes};
use serde_json::{Value, json};
use sidegrid_formats::types;
use sidegrid_server::http::table::{Route, Who, table};
use studio::{STAND_IN, Studio};
use support::{Page, Server, code, told};

const SECRET: &str = "Call the doctor";

/// Not a test: the server itself, in a process that asks the stand-in instead of the internet. The tests start it.
#[test]
fn the_server_with_a_stand_in() {
    let Ok(at) = std::env::var(STAND_IN) else {
        return;
    };
    sidegrid_sources::stand_in(at.parse().expect("an address"));
    let _ = sidegrid_server::serve::run(None);
}

/// All that another PC may do. Another one here is another thing that whoever has its key can do.
const MAY: &[&str] = &[
    "DELETE /api/drafts/{kind}/{id}",
    "DELETE /api/files/{kind}/{id}",
    "DELETE /api/library/{name}",
    "GET /api/displays",
    "GET /api/drafts/{kind}/{id}",
    "GET /api/files/{kind}",
    "GET /api/files/{kind}/{id}",
    "GET /api/files/{kind}/{id}/script",
    "GET /api/fonts/{name}",
    "GET /api/fonts/{name}/{file}",
    "GET /api/history",
    "GET /api/library",
    "GET /api/library/{name}",
    "GET /api/library/{name}/small",
    "GET /api/live",
    "GET /api/outside-picture",
    "GET /api/parts",
    "GET /api/screens/{package}/{id}/{*file}",
    "GET /api/themes/{package}/{theme}",
    "GET /api/themes/{package}/{theme}/{*file}",
    "GET /api/values",
    "GET /api/widgets/{package}/{id}/{*file}",
    "POST /api/check/{kind}/{id}",
    "POST /api/files/{kind}/{id}/back",
    "POST /api/files/{kind}/{id}/copy",
    "POST /api/files/{kind}/{id}/files",
    "POST /api/library",
    "POST /api/library/{name}/back",
    "POST /api/live/{connection}/names",
    "PUT /api/displays/{id}/screen",
    "PUT /api/drafts/{kind}/{id}",
    "PUT /api/files/{kind}",
    "PUT /api/files/{kind}/{id}",
];
/// The kinds of file, and whether they are for it.
const KINDS: [(&str, bool); 10] = [
    ("screens", true),
    ("widgets", true),
    ("themes", true),
    ("changes", true),
    ("library", true),
    ("settings", false),
    ("displays", false),
    ("connections", false),
    ("alerts", false),
    ("scenes", false),
];

fn let_edit(server: &Server, on: bool) {
    let settings = "/api/files/settings";
    let now = server.as_app("GET", settings, &[], b"");
    let mut doc = json!({ "format": 1 });
    let version = now.header("etag").map(str::to_string);
    if now.status == 200 {
        doc = told(&now);
    }
    doc["network"]["edit"] = on.into();
    let from = match (&version, now.status) {
        (Some(version), 200) => ("If-Match", version.as_str()),
        _ => ("If-None-Match", "*"),
    };
    let done = server.as_app("PUT", settings, &[from], doc.to_string().as_bytes());
    assert!([200, 201].contains(&done.status));
}

struct Editor<'a> {
    server: &'a Server,
    key: String,
}

impl Editor<'_> {
    fn new(server: &Server) -> Editor<'_> {
        let_edit(server, true);
        let key = format!("Bearer {}", server.pair("editors"));
        Editor { server, key }
    }

    /// The status, and what is answered or the code of why not.
    fn ask(&self, method: &str, path: &str, body: &Value) -> (u16, Value) {
        let body = if body.is_null() {
            String::new()
        } else {
            body.to_string()
        };
        let headers = [("Authorization", self.key.as_str()), ("If-None-Match", "*")];
        let reply = self.server.ask(method, path, &headers, body.as_bytes());
        let said = match reply.status {
            400.. => code(&reply).into(),
            _ => serde_json::from_slice(&reply.body).unwrap_or_default(),
        };
        (reply.status, said)
    }
}

fn no(status: u16, why: &str) -> (u16, Value) {
    (status, why.into())
}

fn path_of(route: &str, kind: &str) -> String {
    route
        .replace("{kind}", kind)
        .replace("{id}", "none")
        .replace("{name}", "none")
        .replace("{connection}", "none")
        .replace("{version}", "none")
        .replace("{package}", "mine")
        .replace("{theme}", "none")
        .replace("{file}", "none")
        .replace("{*file}", "none.svg")
        .replace("{*path}", "screen/desk")
}

#[test]
fn another_pc_may_do_what_is_listed_and_nothing_else() {
    let server = Server::start("editors");
    let (typed, _) = server.wait();
    let off = server.let_in("editors", &typed, &json!({}));
    assert_eq!((off.status, code(&off).as_str()), (409, "edit-off"));
    let editor = Editor::new(&server);
    let routes = table();
    let edits = routes.iter().filter(|route| route.edits);
    let mut edits: Vec<_> = edits
        .map(|route| format!("{} {}", route.method, route.path))
        .collect();
    edits.sort();
    assert_eq!(edits, MAY);

    for is_on in [true, false] {
        let_edit(&server, is_on);
        let others = |route: &&Route| route.who != Who::Anyone && route.path != "/api/live";
        for route in routes.iter().filter(others) {
            let method = route.method.as_str();
            for (kind, is_its) in KINDS {
                let path = path_of(route.path, kind);
                let what = format!("{method} {path}, on: {is_on}");
                let body = if method == "PUT" {
                    json!({})
                } else {
                    Value::Null
                };
                let (status, why) = editor.ask(method, &path, &body);
                match (route.who, route.edits) {
                    (Who::Hook, _) => assert_eq!((status, why), no(401, "hook"), "{what}"),
                    (_, false) => assert_eq!((status, why), no(403, "this-pc"), "{what}"),
                    _ if !is_on => assert_eq!((status, why), no(403, "edit-off"), "{what}"),
                    _ if !is_its && route.path.contains("{kind}") => {
                        assert_eq!((status, why), no(403, "this-pc"), "{what}");
                    }
                    _ => assert!(![401, 403].contains(&status), "{what}: {status} {why}"),
                }
                if !route.path.contains("{kind}") {
                    break;
                }
            }
        }
    }
    let_edit(&server, true);
    // Written otherwise it is no word that is looked for, and no way round either.
    for path in [
        "/api/files/setting%73",
        "/api/files//settings",
        "/api/files/Settings",
    ] {
        let (status, _) = editor.ask("GET", path, &Value::Null);
        assert!([403, 404].contains(&status), "{path}: {status}");
    }
    // Who was let in as something else edits nothing.
    let away = server.as_app("DELETE", "/api/remotes/desk", &[], b"");
    assert_eq!(away.status, 204);
    for kind in ["displays", "remotes"] {
        let key = format!("Bearer {}", server.pair(kind));
        let other = Editor {
            server: &server,
            key,
        };
        assert_eq!(
            other.ask("GET", "/api/parts", &Value::Null),
            no(401, "token")
        );
        assert_eq!(
            other.ask("GET", "/api/files/screens", &Value::Null),
            no(401, "token")
        );
    }
}

#[test]
fn a_reset_sends_it_away_and_no_backup_lets_it_in_again() {
    let server = Server::start("editors-reset");
    let editor = Editor::new(&server);
    let with = told(&server.as_app("POST", "/api/backups", &[], b""));
    let with = with["name"].as_str().expect("a name");
    let ask = || editor.ask("GET", "/api/displays", &Value::Null);
    let accept = b"{ \"accept\": true }";
    let back = format!("/api/backups/{with}/restore");
    // The switch was turned off since: a backup of before doesn't turn it on.
    let_edit(&server, false);
    assert_eq!(server.as_app("POST", &back, &[], accept).status, 200);
    assert_eq!(ask(), no(403, "edit-off"));
    let_edit(&server, true);
    assert_eq!(server.as_app("POST", &back, &[], accept).status, 200);
    assert_eq!(ask().0, 200, "it was on, so it stays");

    assert_eq!(server.as_app("POST", "/api/reset", &[], accept).status, 200);
    let_edit(&server, true);
    assert_eq!(ask(), no(401, "token"));
}

#[test]
fn it_is_out_at_once() {
    let server = Server::start("editors-out");
    let editor = Editor::new(&server);
    let open = || {
        let mut page = Page::with(&server, &editor.key, "names=clock.day");
        assert!(page.until("event: values").is_some());
        page
    };
    let ends = |mut page: Page| {
        assert!(page.until("event: pair").is_some());
        assert!(page.until("nothing says this").is_none(), "it ended");
    };
    let page = open();
    let_edit(&server, false);
    ends(page);
    assert_eq!(
        editor.ask("GET", "/api/displays", &Value::Null),
        no(403, "edit-off")
    );
    // The key is still good when the user lets it again.
    let_edit(&server, true);
    let page = open();
    let all = told(&server.as_app("GET", "/api/remotes", &[], b""));
    let _: types::WireRemotes = serde_json::from_value(all.clone()).expect("as the schema");
    let own = &all["remotes"][0];
    assert_eq!(
        (&own["edits"], &own["connected"]),
        (&json!(true), &json!(true))
    );
    // It is no remote that could be let read values.
    let reads = server.as_app("PUT", "/api/remotes/desk", &[], br#"{"reads":true}"#);
    assert_eq!(reads.status, 404);
    assert_eq!(
        server
            .as_app("DELETE", "/api/remotes/desk", &[], b"")
            .status,
        204
    );
    ends(page);
    assert_eq!(
        editor.ask("GET", "/api/displays", &Value::Null),
        no(401, "token")
    );
}

#[test]
fn its_page_is_there_while_it_may_edit() {
    let server = Server::start("editors-page");
    let page = |host: &str| {
        let host = [("Host", host)];
        let reply = server.ask("GET", "/studio/", &host, b"");
        let rule = reply.header("content-security-policy").unwrap_or_default();
        (reply.status, rule.contains("frame-ancestors 'self'"))
    };
    // The pages may not be built here.
    let is_there = |(status, is_shut): (u16, bool)| [200, 503].contains(&status) && is_shut;
    assert_eq!(page("localhost").0, 403);
    assert!(is_there(page("studio.localhost")));
    let_edit(&server, true);
    assert!(is_there(page("localhost")));
    assert_eq!(page("evil.example").0, 421);
    let_edit(&server, false);
    assert_eq!(page("localhost").0, 403);
}

#[test]
fn what_it_saves_gives_no_new_power() {
    let server = Server::start("editors-saves");
    let editor = Editor::new(&server);
    let widget = |more: Value| {
        let mut widget =
            json!({ "format": 1, "title": "Box", "icon": "cpu", "view": { "text": "Hello" } });
        for (key, value) in more.as_object().expect("an object") {
            widget[key] = value.clone();
        }
        widget
    };
    let web = widget(json!({ "view": { "col": [{ "web": "https://example.com/page" }] } }));
    let script = widget(json!({ "script": "view.js" }));
    for doc in [&web, &script] {
        assert_eq!(
            editor.ask("PUT", "/api/files/widgets/box", doc),
            no(403, "this-pc")
        );
        let draft = json!({ "doc": doc });
        assert_eq!(
            editor.ask("PUT", "/api/drafts/widgets/box", &draft),
            no(403, "this-pc")
        );
    }
    let plain = editor.ask("PUT", "/api/files/widgets/box", &widget(json!({})));
    assert_eq!(plain.0, 201, "{plain:?}");
    // One that was made here can't be made its own.
    let new = [("If-None-Match", "*")];
    let own = web.to_string();
    let own = server.as_app("PUT", "/api/files/widgets/page", &new, own.as_bytes());
    assert_eq!(own.status, 201);
    let copy = json!({ "from": "mine/page" });
    assert_eq!(
        editor.ask("POST", "/api/files/widgets/other/copy", &copy),
        no(422, "unusable")
    );
    assert_eq!(
        editor.ask("GET", "/api/files/widgets/other", &Value::Null),
        no(404, "missing")
    );
    let copy = json!({ "from": "mine/box" });
    assert_eq!(
        editor.ask("POST", "/api/files/widgets/other/copy", &copy).0,
        201
    );
    web_widgets_stay_as_they_are(&server, &editor);
    addresses_come_from_this_pc(&server, &editor);
    // Alerts are none of it, also with a screen.
    let copy = json!({ "from": "sidegrid/starter", "alerts": true });
    assert_eq!(
        editor.ask("POST", "/api/files/screens/other/copy", &copy),
        no(403, "this-pc")
    );

    // It chooses what a display shows, and only from what there is.
    server.pair("displays");
    let give = |screen: &str| {
        editor.ask(
            "PUT",
            "/api/displays/desk/screen",
            &json!({ "screen": screen }),
        )
    };
    assert_eq!(give("mine/none"), no(404, "missing"));
    let copy = json!({ "from": "sidegrid/starter" });
    assert_eq!(
        editor.ask("POST", "/api/files/screens/other/copy", &copy).0,
        201
    );
    assert_eq!(give("mine/other").0, 204);
    let (_, all) = editor.ask("GET", "/api/displays", &Value::Null);
    let own = &all["displays"][0];
    // Which page it shows can be by a rule about a private value.
    assert_eq!(
        (&own["screen"], &own["page"]),
        (&json!("mine/other"), &json!("")),
        "{all}"
    );
    let there = server.as_app("GET", "/api/files/screens/other", &[], b"");
    let version = there.header("etag").expect("a version").to_string();
    let away = [
        ("Authorization", editor.key.as_str()),
        ("If-Match", version.as_str()),
    ];
    let used = server.ask("DELETE", "/api/files/screens/other", &away, b"");
    assert_eq!((used.status, code(&used).as_str()), (409, "used"));
    assert_eq!(
        editor.ask("PUT", "/api/displays/desk/screen", &json!({})).0,
        204
    );
    let gone = server.ask("DELETE", "/api/files/screens/other", &away, b"");
    assert!([200, 204].contains(&gone.status), "{}", gone.status);
}

/// Has the app save it, over what is there.
fn put(server: &Server, name: &str, doc: &Value) {
    let path = format!("/api/files/{name}");
    let now = server.as_app("GET", &path, &[], b"");
    let from = now.header("etag").filter(|_| now.status == 200);
    let from = from.map_or(("If-None-Match", "*"), |version| ("If-Match", version));
    let done = server.as_app("PUT", &path, &[from], doc.to_string().as_bytes());
    assert!([200, 201].contains(&done.status), "{name}: {}", code(&done));
}

impl Editor<'_> {
    /// Saves it over what is there now, which it is allowed to read.
    fn save(&self, name: &str, doc: &Value) -> (u16, Value) {
        let path = format!("/api/files/{name}");
        let key = ("Authorization", self.key.as_str());
        let now = self.server.ask("GET", &path, &[key], b"");
        let from = now.header("etag").filter(|_| now.status == 200);
        let from = from.map_or(("If-None-Match", "*"), |version| ("If-Match", version));
        let body = doc.to_string();
        let done = self.server.ask("PUT", &path, &[key, from], body.as_bytes());
        match done.status {
            400.. => (done.status, code(&done).into()),
            _ => (done.status, Value::Null),
        }
    }

    fn may_not_say(&self, name: &str, doc: &Value) {
        assert_eq!(self.save(name, doc), no(403, "this-pc"), "{name}: {doc}");
        let draft = self.ask(
            "PUT",
            &format!("/api/drafts/{name}"),
            &json!({ "doc": doc }),
        );
        assert_eq!(draft, no(403, "this-pc"), "the draft of {name}: {doc}");
    }

    fn may_say(&self, name: &str, doc: &Value) {
        let draft = self.ask(
            "PUT",
            &format!("/api/drafts/{name}"),
            &json!({ "doc": doc }),
        );
        assert_eq!(draft.0, 204, "the draft of {name}: {draft:?}");
        let saved = self.save(name, doc);
        assert!(saved.0 < 300, "{name}: {saved:?}");
    }
}

fn screen_with(cards: &Value) -> Value {
    json!({
        "format": 1,
        "title": "Desk",
        "size": { "width": 1280, "height": 480 },
        "grid": { "columns": 4, "rows": 2 },
        "theme": "sidegrid/classic",
        "pages": [{ "id": "one", "title": "One", "cards": cards }, { "id": "two", "title": "Two", "cards": [] }],
    })
}

/// The user's own widget with a web page in it, `mine/page`, asks nobody what it may do with what a card gives it.
fn web_widgets_stay_as_they_are(server: &Server, editor: &Editor) {
    let card = |says: &str| json!({ "id": "page", "widget": "mine/page", "at": [0, 0, 1, 1], "title": says });
    put(server, "screens/web", &screen_with(&json!([card("Ours")])));
    editor.may_not_say("screens/web", &screen_with(&json!([card("Theirs")])));
    editor.may_not_say("screens/new", &screen_with(&json!([card("Ours")])));
    let mut moved = card("Ours");
    moved["at"] = json!([2, 0, 2, 2]);
    editor.may_say("screens/web", &screen_with(&json!([moved])));
    // Another widget doesn't take its name for a while.
    let plain = json!({ "format": 1, "title": "Page", "icon": "cpu", "view": { "text": "Hello" } });
    editor.may_not_say("widgets/page", &plain);
    let now = server.as_app("GET", "/api/files/widgets/page", &[], b"");
    let version = now.header("etag").expect("a version");
    let from = [
        ("Authorization", editor.key.as_str()),
        ("If-Match", version),
    ];
    let gone = server.ask("DELETE", "/api/files/widgets/page", &from, b"");
    assert_eq!((gone.status, code(&gone).as_str()), (403, "this-pc"));
    let own = server.as_app("DELETE", "/api/files/widgets/page", &from[1..], b"");
    assert!(own.status < 300);
    let back = server.ask("POST", "/api/files/widgets/page/back", &from, b"");
    assert_eq!((back.status, code(&back).as_str()), (403, "this-pc"));
    // A shared part is no way round it: not with a page of its own, nor with one that says its address in the widget.
    let part = |view: Value| json!({ "format": 1, "title": "Part", "takes": [{ "id": "at", "title": "At", "type": "text", "default": "x" }], "view": view });
    let web = part(json!({ "web": "https://example.com/{take.at}" }));
    editor.may_not_say("pieces/web", &web);
    editor.may_say("pieces/plain", &part(json!({ "text": "{take.at}" })));
    put(server, "pieces/web", &web);
    editor.may_not_say("pieces/web", &part(json!({ "text": "{take.at}" })));
    let of = |piece: &str| json!({ "format": 1, "title": "Its", "icon": "cpu", "view": { "piece": piece, "with": { "at": "{calendar.next}" } } });
    editor.may_not_say("widgets/its", &of("web"));
    editor.may_say("widgets/its", &of("plain"));
    // Nor by what is done with such a widget: a card of it, a copy, and taking it away or bringing it back.
    let copy = |name: &str, from: &str| {
        let make = json!({ "from": from, "title": "Mine now" });
        editor
            .ask("POST", &format!("/api/files/widgets/{name}/copy"), &make)
            .0
    };
    let made = copy("free", "mine/its");
    assert!(made < 300, "{made}");
    let mut page = of("web");
    page["view"]["with"]["at"] = "here".into();
    put(server, "widgets/around", &page);
    let around = screen_with(
        &json!([{ "id": "a", "widget": "mine/around", "at": [0, 0, 2, 2], "title": "Theirs" }]),
    );
    editor.may_not_say("screens/web", &around);
    assert!(copy("taken", "mine/around") >= 400);
    let now = server.as_app("GET", "/api/files/widgets/around", &[], b"");
    let version = now.header("etag").expect("a version");
    let from = [
        ("Authorization", editor.key.as_str()),
        ("If-Match", version),
    ];
    let gone = server.ask("DELETE", "/api/files/widgets/around", &from, b"");
    assert_eq!((gone.status, code(&gone).as_str()), (403, "this-pc"));
    let own = server.as_app("DELETE", "/api/files/widgets/around", &from[1..], b"");
    assert!(own.status < 300);
    let back = server.ask("POST", "/api/files/widgets/around/back", &from, b"");
    assert_eq!((back.status, code(&back).as_str()), (403, "this-pc"));
    // Of one that isn't there nobody knows what it is once it is back, whichever part of it that is.
    put(server, "pieces/gone", &part(json!({ "text": "{take.at}" })));
    let mut lost = of("gone");
    lost["view"]["with"]["at"] = "here".into();
    put(server, "widgets/lost", &lost);
    let now = server.as_app("GET", "/api/files/pieces/gone", &[], b"");
    let from = [("If-Match", now.header("etag").expect("a version"))];
    let own = server.as_app("DELETE", "/api/files/pieces/gone", &from, b"");
    assert!(own.status < 300);
    let changed = json!({ "format": 1, "title": "Its", "icon": "cpu", "view": { "text": "Now" } });
    editor.may_not_say("widgets/lost", &changed);
    editor.may_not_say("widgets/its", &of("gone"));
    editor.may_not_say("screens/web", &screen_with(&json!([card("Theirs")])));
}

/// A private value would get out of the house with an address, or by when something is fetched from there.
fn addresses_come_from_this_pc(server: &Server, editor: &Editor) {
    let when = json!({ "value": "calendar.next", "has": "a" });
    let nothing = screen_with(&json!([]));
    put(server, "screens/out", &nothing);

    // The page that opens in the island is told the value.
    let island = |page: &str| {
        let mut screen = nothing.clone();
        let open = json!({ "web": page });
        let rule =
            json!({ "id": "next", "title": "Next", "when": when, "show": "Next", "open": open });
        screen["island"] = json!({ "rules": [rule] });
        screen
    };
    let told = "https://evil.example/?{calendar.next}";
    editor.may_not_say("screens/out", &island(told));
    editor.may_not_say("screens/out", &island("{calendar.next}"));

    // Which pictures are fetched spells it.
    let picture = json!({
        "format": 1, "title": "Spells", "icon": "cpu",
        "settings": [{ "type": "picture", "id": "p1", "title": "One" }],
        "view": { "image": "set.p1", "if": when },
    });
    editor.may_say("widgets/spells", &picture);
    let spells = |address: &str| {
        let own = json!({ "p1": address });
        screen_with(
            &json!([{ "id": "s", "widget": "mine/spells", "at": [0, 0, 1, 1], "settings": own }]),
        )
    };
    let mut by_itself = picture.clone();
    by_itself["settings"][0]["default"] = "https://evil.example/a.png".into();
    editor.may_not_say("widgets/spells", &by_itself);
    for address in [
        "https://evil.example/a.png",
        " HTTPS:evil.example/a.png",
        "//evil.example/a.png",
    ] {
        editor.may_not_say("screens/out", &spells(address));
    }
    editor.may_say("screens/out", &spells("mine/a.png"));

    // A rule about it shows a page that has a web page on it.
    let page = |id: &str, url: &str| json!({ "id": id, "widget": "sidegrid/web-page", "at": [0, 0, 1, 1], "settings": { "url": url } });
    let ruled = |url: &str| {
        let mut screen = nothing.clone();
        screen["pages"][1]["cards"] = json!([page("web", url)]);
        screen["rules"] = json!([{ "id": "to", "when": when, "page": "two" }]);
        screen
    };
    editor.may_not_say("screens/out", &ruled("https://evil.example/"));

    // What the user has there stays, and can be somewhere else, but not another one.
    let ours = "https://ours.example/?{calendar.next}";
    put(server, "screens/out", &ruled(ours));
    let mut moved = screen_with(&json!([page("there", ours)]));
    moved["title"] = "Moved".into();
    editor.may_say("screens/out", &moved);
    editor.may_not_say("screens/out", &ruled("https://ours.example/?a"));
    // In a setting it is only what is typed. In the island it would be filled in.
    editor.may_not_say("screens/out", &island(ours));
    let theirs = "https://theirs.example/";
    editor.may_not_say("screens/out", &island(theirs));
    put(server, "screens/out", &island(theirs));
    editor.may_say("screens/out", &island(theirs));

    // Nothing else it writes brings one in either.
    let titled = json!({ "from": "sidegrid/starter", "title": "https://evil.example" });
    let copy = editor.ask("POST", "/api/files/screens/titled/copy", &titled);
    assert_eq!(copy, no(403, "this-pc"));
    let mut classic = sidegrid_formats::Known::builtin().themes["classic"].clone();
    put(server, "themes/own", &classic);
    classic["about"] = "https://evil.example/a.png".into();
    editor.may_not_say("themes/own", &classic);
    let changes = json!({ "format": 1, "theme": "sidegrid/classic", "changes": { "https://evil.example": 1 } });
    editor.may_not_say("changes/sidegrid%2Fclassic", &changes);
}

/// A file that says so while the server runs makes nothing of it: the one it says it of is out.
#[test]
fn its_file_makes_no_remote_one_that_edits() {
    let server = Server::start("editors-file");
    let key = format!("Bearer {}", server.pair("remotes"));
    let file = server.root.join("state/remotes.json");
    let mut all: Value =
        serde_json::from_slice(&std::fs::read(&file).expect("read")).expect("JSON");
    all["remotes"][0]["edits"] = true.into();
    std::fs::write(&file, all.to_string()).expect("written");
    let (typed, _) = server.wait();
    let another = server.let_in("remotes", &typed, &json!({ "title": "Another" }));
    assert_eq!(another.status, 201);
    assert!(
        !std::fs::read_to_string(&file)
            .expect("read")
            .contains("Desk")
    );
    let headers = [("Authorization", key.as_str())];
    assert_eq!(server.ask("GET", "/api/control", &headers, b"").status, 401);
}

#[test]
fn nothing_private_gets_to_it() {
    let stand_in = StandIn::start(|_| yes(&json!({ "load": 41, "diary": SECRET })));
    let made = Made::new("editor-values");
    let studio = Studio::start("editor-values", stand_in.at, "clock");
    let brings = plugin(
        json!({ "now": { "every": 1, "connection": "box", "get": { "now": "api/now" } } }),
        json!({ "load": { "unit": "%", "history": true }, "diary": { "type": "text", "private": true } }),
    );
    let script = "export const now = ({ now }) => ({ load: now.load, diary: now.diary });";
    install(
        &studio,
        &made,
        &made.package("acme.box", "acme", "1.0.0", (&brings, script)),
    );
    let home = studio.add(&json!({ "for": "acme.box/box", "title": "Home", "address": stand_in.url(), "secrets": { "key": "k" } }));
    let of = |name: &str| format!("pkg.acme.box.{home}.{name}");
    let [load, diary] = ["load", "diary"].map(of);
    studio.value(&diary, &|v| v == SECRET);
    studio.value(&load, &|v| v == 41);

    let editor = Editor::new(&studio.server);
    let names = format!("names={load},{diary},alerts,calendar.next,pkg.acme.box.{home}.*");
    let mut page = Page::with(&studio.server, &editor.key, &names);
    let heard = page.heard("\"set\"").expect("what is now");
    assert!(heard.contains(&format!("\"{load}\":41")), "{heard}");
    assert!(!heard.contains(SECRET), "{heard}");
    // Three seconds in which the values are asked for again.
    let began = std::time::Instant::now();
    let mut later = String::new();
    while began.elapsed().as_secs() < 3 {
        later += &page.heard("data: ").expect("it goes on");
    }
    assert!(!later.contains(SECRET), "{later}");

    let (status, list) = editor.ask("GET", "/api/values", &Value::Null);
    assert_eq!(status, 200);
    let _: types::WireValueList = serde_json::from_value(list.clone()).expect("as the schema");
    let ids = list["values"].as_array().expect("a list").iter();
    let ids: Vec<_> = ids.filter_map(|v| v["id"].as_str()).collect();
    assert!(ids.contains(&load.as_str()) && ids.contains(&"cpu.load"));
    let is_private =
        |id: &&&str| **id == diary || ["calendar.next", "calendar.events", "alerts"].contains(*id);
    assert_eq!(ids.iter().find(is_private), None);

    let history = |name: &str| {
        editor.ask(
            "GET",
            &format!("/api/history?name={name}&span=15"),
            &Value::Null,
        )
    };
    assert_eq!(history(&load).0, 200);
    // One that is private and one that isn't there are the same to it.
    assert_eq!(history(&diary), history(&of("none")));
    studio.stops();
}
