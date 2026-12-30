//! The server goes to another port while it runs: who is there goes along, who comes late is told, and what is left behind is good for
//! nothing. All of it on this PC alone.
use crate::support;

use serde_json::{Value, json};
use sidegrid_server::client::{self, Reply};
use sidegrid_server::http::usable_port;
use sidegrid_server::run_file;
use std::net::TcpListener;
use std::time::{Duration, Instant};
use support::{PATIENCE, Page, Server, code};

fn there(port: u16) -> std::io::Result<TcpListener> {
    TcpListener::bind(("127.0.0.1", port))
}

/// One that the server takes. Windows can also give out one that browsers don't open, where its own begin that low.
fn free() -> u16 {
    let port = || {
        let any = there(0).expect("a port");
        any.local_addr().expect("its address").port()
    };
    std::iter::repeat_with(port)
        .find(|port| usable_port(i64::from(*port)).is_ok())
        .expect("one of them")
}

/// Asks at a port, whether the server is there or was.
fn at(port: u16, method: &str, path: &str, key: &str) -> Reply {
    let headers = [("Authorization", key)];
    client::ask(port, method, path, &headers, b"", PATIENCE).expect("an answer")
}

/// Asks for it as the app does, which then finds the new port and token in the file.
fn go(server: &mut Server, port: u16) -> Reply {
    let body = json!({ "port": port, "others": false }).to_string();
    let done = server.as_app("POST", "/api/network", &[], body.as_bytes());
    let run = run_file::read(&server.root).expect("run.json");
    server.port = run.port;
    server.token = format!("Bearer {}", run.token);
    done
}

fn settings(server: &Server) -> Value {
    let read = server.as_app("GET", "/api/files/settings", &[], b"");
    serde_json::from_slice(&read.body).expect("JSON")
}

fn pair(server: &Server, title: &str) -> String {
    let (code, secret) = server.wait();
    let done = server.let_in("displays", &code, &json!({ "title": title }));
    assert_eq!(done.status, 201);
    let key = support::told(&server.fetch(&secret));
    format!("Bearer {}", key["key"].as_str().expect("a key"))
}

/// Whether this display is let in at this port.
fn is_known(port: u16, key: &str) -> bool {
    at(port, "GET", "/api/values", key).status == 200
}

fn until_free(port: u16) {
    let began = Instant::now();
    while there(port).is_err() {
        assert!(began.elapsed() < PATIENCE, "port {port} is free");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_port_that_is_taken_changes_nothing() {
    let mut server = Server::start("taken");
    let theirs = there(0).expect("a port");
    let port = theirs.local_addr().expect("its address").port();
    let (old, token) = (server.port, server.token.clone());
    let refused = go(&mut server, port);
    assert_eq!((refused.status, code(&refused).as_str()), (409, "taken"));
    assert_eq!(settings(&server), json!({ "format": 1 }));
    assert_eq!((server.port, &server.token), (old, &token));
    let unopened = go(&mut server, 6000);
    assert_eq!(code(&unopened), "port", "no browser goes there");
}

#[test]
fn whoever_comes_late_is_told_and_what_stays_behind_is_good_for_nothing() {
    let mut server = Server::start("moves");
    let (first, token) = (server.port, server.token.clone());
    let (awake, asleep) = (pair(&server, "Awake"), pair(&server, "Asleep"));
    assert!(is_known(first, &awake) && is_known(first, &asleep));
    let (_, waits) = server.wait();
    let mut page = Page::with(&server, &awake, "");
    assert!(page.until("event: open").is_some());

    // Twice, right after each other: who is there hears of the first, and who comes after that of the last.
    let (second, third) = (free(), free());
    let moved = Instant::now();
    assert_eq!(go(&mut server, second).status, 200);
    let told = page.until("\"from\":").expect("said");
    assert!(told.contains(&first.to_string()) && told.contains(&second.to_string()));
    let middle = server.token.clone();
    assert_eq!(go(&mut server, third).status, 200);
    assert_eq!(server.port, third);
    assert_eq!(settings(&server)["network"]["port"], third);
    assert!(token != middle && middle != server.token);

    for (port, key) in [(first, &awake), (first, &token), (second, &middle)] {
        let mut page = Page::at(port, key, "");
        let told = page.heard("\"from\":").expect("said");
        assert!(told.contains(&format!("\"to\":{third}")), "{told}");
        assert!(!told.contains("event: open"), "nothing else is said");
    }
    for (method, key) in [("POST", ""), ("GET", waits.as_str())] {
        let pair = at(first, method, "/api/pair", key);
        assert_eq!((pair.status, code(&pair).as_str()), (421, "moved"));
        let place = format!("http://127.0.0.1:{third}/");
        assert_eq!(pair.header("location"), Some(place.as_str()));
    }
    let ended = at(third, "GET", "/api/pair", &waits);
    assert_eq!((ended.status, code(&ended).as_str()), (404, "ended"));
    for (host, path) in [("127.0.0.1", "/?a=b"), ("studio.localhost", "/studio/")] {
        let named = format!("{host}:{first}");
        let headers = [("Host", named.as_str())];
        let page = client::ask(first, "GET", path, &headers, b"", PATIENCE).expect("an answer");
        let place = format!("http://{host}:{third}{path}");
        assert_eq!(page.header("location"), Some(place.as_str()));
        assert_eq!(page.status, 307);
    }
    // A page that is being loaded still gets the rest of it.
    assert_eq!(at(first, "GET", "/assets/none.js", "").status, 404);

    // The app saves what it has there. Its token is good at that port alone, and the new one is nowhere else.
    assert_eq!(at(first, "GET", "/api/files/settings", &token).status, 200);
    assert_eq!(at(third, "GET", "/api/files/settings", &token).status, 401);
    let new = at(first, "GET", "/api/files/settings", &server.token);
    assert_eq!((new.status, code(&new).as_str()), (421, "moved"));

    assert!(is_known(third, &awake));
    until_free(first);
    assert!(
        moved.elapsed() > Duration::from_secs(5),
        "a page tries again within four seconds"
    );
    until_free(second);
    assert!(is_known(third, &awake));
    let gone = at(third, "GET", "/api/values", &asleep);
    assert_eq!((gone.status, code(&gone).as_str()), (401, "paired"));
    let read = server.as_app("GET", "/api/files/displays", &[], b"");
    let read = support::told(&read);
    let has_key = |n: usize| read["displays"][n]["key"].is_string();
    assert_eq!([has_key(0), has_key(1)], [true, false]);
    assert_eq!(server.as_app("POST", "/api/stop", &[], b"").status, 202);
    assert_eq!(server.child.wait().expect("ended").code(), Some(0));
}

#[test]
fn it_can_go_back_to_a_port_it_has_not_left_yet() {
    let mut server = Server::start("back");
    let (first, token) = (server.port, server.token.clone());
    let asleep = pair(&server, "Asleep");
    let second = free();
    assert_eq!(go(&mut server, second).status, 200);
    assert_eq!(go(&mut server, first).status, 200);
    // Nobody else had it meanwhile.
    assert_eq!((server.port, &server.token), (first, &token));
    assert_eq!(at(second, "POST", "/api/pair", "").status, 421);
    until_free(second);
    assert!(is_known(first, &asleep));
    assert!(there(first).is_err(), "it stays there");
}

fn has_ended(server: &mut Server) {
    assert_eq!(server.as_app("POST", "/api/stop", &[], b"").status, 202);
    assert_eq!(server.child.wait().expect("ended").code(), Some(0));
}

/// Where each display's key was good last, as the studio is told.
fn left(server: &Server) -> Vec<Value> {
    let displays = support::told(&server.as_app("GET", "/api/displays", &[], b""));
    let all = displays["displays"].as_array().expect("a list").iter();
    all.map(|display| display["left"].clone()).collect()
}

/// Somebody else can have had the port before while the server was gone, and heard every key.
#[test]
fn at_a_start_at_another_port_no_display_is_let_in_with_its_key() {
    let mut first = Server::start("elsewhere");
    let key = pair(&first, "Desk");
    assert!(is_known(first.port, &key));
    has_ended(&mut first);

    let mut same = Server::at(first.root.clone(), first.port);
    assert!(is_known(same.port, &key) && left(&same) == [Value::Null]);
    has_ended(&mut same);

    let mut other = Server::at(first.root.clone(), free());
    assert!(!is_known(other.port, &key));
    assert_eq!(left(&other), [first.port]);
    let displays = std::fs::read_to_string(first.root.join("state/displays.json"));
    assert!(!displays.expect("the file").contains("sha256:"));
    has_ended(&mut other);

    // It is still said later, until it is let in again.
    let other = Server::at(first.root.clone(), other.port);
    assert_eq!(left(&other), [first.port]);
    let (typed, secret) = other.wait();
    let again = other.let_in("displays", &typed, &json!({ "display": "desk" }));
    assert_eq!(again.status, 201);
    let key = support::told(&other.fetch(&secret));
    let key = format!("Bearer {}", key["key"].as_str().expect("a key"));
    assert!(is_known(other.port, &key) && left(&other) == [Value::Null]);
}

/// A remote's key is as good as a display's: whoever has the port before hears it.
#[test]
fn a_remote_that_stays_behind_has_to_be_let_in_again() {
    let mut server = Server::start("remotes-move");
    let let_in = |server: &Server, title: &str| {
        let (code, secret) = server.wait();
        let done = server.let_in("remotes", &code, &json!({ "title": title }));
        assert_eq!(done.status, 201);
        let key = support::told(&server.fetch(&secret));
        format!("Bearer {}", key["key"].as_str().expect("a key"))
    };
    let is_in = |port, key: &str| at(port, "GET", "/api/control", key).status == 200;
    let left = |server: &Server| {
        let told = support::told(&server.as_app("GET", "/api/remotes", &[], b""));
        let all = told["remotes"].as_array().expect("a list").iter();
        all.map(|remote| remote["left"].clone()).collect::<Vec<_>>()
    };
    let (awake, asleep) = (let_in(&server, "Awake"), let_in(&server, "Asleep"));
    let first = server.port;
    assert!(is_in(first, &awake) && is_in(first, &asleep));
    assert_eq!(go(&mut server, free()).status, 200);
    assert!(is_in(server.port, &awake));
    until_free(first);
    assert!(is_in(server.port, &awake) && !is_in(server.port, &asleep));
    assert_eq!(left(&server), [Value::Null, first.into()]);
    let again = let_in(&server, "Asleep");
    assert!(is_in(server.port, &again));
    assert_eq!(left(&server), [Value::Null, Value::Null]);

    // Killed before the next port is given up: as with a display, nobody knows then who came along.
    let second = server.port;
    assert_eq!(go(&mut server, free()).status, 200);
    server.child.kill().expect("killed");
    server.child.wait().expect("ended");
    let last = Server::at(server.root.clone(), server.port);
    assert!(!is_in(last.port, &awake) && !is_in(last.port, &again));
    assert_eq!(left(&last), [Value::from(second), second.into()]);
    let away = last.as_app("DELETE", "/api/remotes/asleep", &[], b"");
    assert_eq!(away.status, 204);
    assert_eq!(left(&last), [second], "the other one is still told of");
    let kept = std::fs::read_to_string(server.root.join("state/remotes.json"));
    assert!(!kept.expect("the file").contains("sha256:"));
}

/// Stopped, and killed, before the port that it left is given up.
#[test]
fn who_has_not_come_along_when_the_server_ends_has_to_be_let_in_again() {
    let mut server = Server::start("ends");
    let (awake, asleep) = (pair(&server, "Awake"), pair(&server, "Asleep"));
    let first = server.port;
    assert_eq!(go(&mut server, free()).status, 200);
    assert!(is_known(server.port, &awake));
    has_ended(&mut server);

    let mut again = Server::at(server.root.clone(), server.port);
    assert!(is_known(again.port, &awake) && !is_known(again.port, &asleep));
    assert_eq!(left(&again), [Value::Null, first.into()]);

    assert_eq!(go(&mut again, free()).status, 200);
    again.child.kill().expect("killed");
    again.child.wait().expect("ended");
    let last = Server::at(server.root.clone(), again.port);
    assert!(!is_known(last.port, &awake));
}
