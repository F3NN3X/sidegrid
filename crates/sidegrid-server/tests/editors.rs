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
const KINDS: [(&str, bool); 9] = [
    ("screens", true),
    ("widgets", true),
    ("themes", true),
    ("changes", true),
    ("library", true),
    ("settings", false),
    ("displays", false),
    ("connections", false),
    ("alerts", false),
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
    let web = widget(json!({ "view": { "col": [{ "web": "https://example.com/{cpu.load}" }] } }));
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
