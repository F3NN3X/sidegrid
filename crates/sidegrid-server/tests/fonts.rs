//! A font from Google, with a server on this PC in Google's place: only a font is kept, only what the list has is asked for, and a display
//! has it from here.
#[path = "support/studio.rs"]
mod studio;
mod support;

use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener};
use std::sync::{Arc, Mutex};
use studio::{STAND_IN, Studio};
use support::{Server, told};

const USUAL: &[u8] = include_bytes!("../../../tests/fixtures/fonts/rajdhani-400.ttf");
const BOLD: &[u8] = include_bytes!("../../../tests/fixtures/fonts/rajdhani-700.ttf");

/// What the server in Google's place does with a file that it is asked for.
#[derive(Clone, Copy)]
enum Gives {
    Fonts,
    Page,
    TooMuch,
    Elsewhere,
}

struct Google {
    gives: Arc<Mutex<Gives>>,
    asked: Arc<Mutex<Vec<String>>>,
    at: SocketAddr,
}

/// Not a test: the server itself, in a process that asks the stand-in instead of the internet. The test starts it.
#[test]
fn the_server_with_a_stand_in() {
    let Ok(at) = std::env::var(STAND_IN) else {
        return;
    };
    sidegrid_sources::stand_in(at.parse().expect("an address"));
    let _ = sidegrid_server::serve::run(None);
}

fn google() -> Google {
    // All other stand-ins are at 127.0.0.1. Windows gives a port again, and who still asks at one that was another test's never comes here.
    let listener = TcpListener::bind("[::1]:0").expect("a port");
    let at = listener.local_addr().expect("its address");
    let gives = Arc::new(Mutex::new(Gives::Fonts));
    let asked = Arc::new(Mutex::new(Vec::new()));
    let own = (Arc::clone(&gives), Arc::clone(&asked));
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream);
            let mut head = String::new();
            while reader.read_line(&mut head).is_ok_and(|n| n > 2) {}
            let path = head.split(' ').nth(1).unwrap_or_default().to_string();
            own.1.lock().expect("kept").push(head.to_lowercase());
            let face = |weight| {
                format!(
                    "@font-face {{ font-weight: {weight}; src: url(https://fonts.gstatic.com/s/{weight}.ttf); }}\n"
                )
            };
            let gives = *own.0.lock().expect("said");
            let (line, body) = if path.starts_with("/css2?") {
                ("200 OK", [face(400), face(700)].concat().into_bytes())
            } else {
                match gives {
                    Gives::Fonts if path == "/s/400.ttf" => ("200 OK", USUAL.to_vec()),
                    Gives::Fonts => ("200 OK", BOLD.to_vec()),
                    // The first is right, and nothing of it may be kept.
                    _ if path == "/s/400.ttf" => ("200 OK", USUAL.to_vec()),
                    Gives::Page => ("200 OK", b"<html>Sign in to this network</html>".to_vec()),
                    Gives::TooMuch => ("200 OK", vec![0; 21 * 1024 * 1024]),
                    Gives::Elsewhere => {
                        ("302 Found\r\nlocation: http://localhost/a.ttf", Vec::new())
                    }
                }
            };
            let head = format!(
                "HTTP/1.1 {line}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                body.len()
            );
            // Who has heard enough of what is too much goes.
            let _ = reader
                .get_mut()
                .write_all(&[head.as_bytes(), &body].concat());
        }
    });
    Google { gives, asked, at }
}

fn library(server: &Server) -> Vec<Value> {
    let list = told(&server.as_app("GET", "/api/library", &[], b""));
    list["files"].as_array().expect("a list").clone()
}

#[test]
fn a_font_from_google_is_fetched_once_and_only_when_it_is_one() {
    let google = google();
    let studio = Studio::start("fonts", google.at, "clock");
    let server = &studio.server;
    let get = |name: &str| {
        let body = json!({ "google": name }).to_string();
        let reply = server.as_app("POST", "/api/fonts", &[], body.as_bytes());
        (reply.status, told(&reply))
    };
    let asked = || google.asked.lock().expect("kept").len();

    assert_eq!(get("Rajdhani&family=Roboto").0, 502);
    let heard = google.asked.lock().expect("kept").clone();
    assert_eq!(heard, Vec::<String>::new(), "it isn't in the list");
    for (gives, why) in [
        (Gives::Page, "Invalid font"),
        (Gives::TooMuch, "too large"),
        (Gives::Elsewhere, "redirects"),
    ] {
        *google.gives.lock().expect("said") = gives;
        let (status, said) = get("Rajdhani");
        assert_eq!(status, 502, "{said}");
        assert!(said.to_string().contains(why), "{why}: {said}");
        assert_eq!(library(server), Vec::<Value>::new(), "{said}");
    }

    *google.gives.lock().expect("said") = Gives::Fonts;
    google.asked.lock().expect("kept").clear();
    assert_eq!(
        get("Rajdhani"),
        (201, json!({ "name": "rajdhani.woff2", "had": false }))
    );
    let heard = google.asked.lock().expect("kept").join("\n");
    assert!(
        heard.starts_with("get /css2?family=rajdhani:wght@300;400;500;600;700 "),
        "{heard}"
    );
    assert!(
        !heard.contains("cookie") && !heard.contains("referer"),
        "{heard}"
    );
    let before = asked();
    assert_eq!(
        get("Rajdhani"),
        (200, json!({ "name": "rajdhani.woff2", "had": true }))
    );
    assert_eq!(asked(), before, "it is here already");

    // One font with two files, and its licence.
    let all = library(server);
    let font = &all[0]["font"];
    assert_eq!(
        (all.len(), &font["family"]),
        (1, &json!("Rajdhani")),
        "{all:?}"
    );
    assert_eq!(font["licence"], "SIL Open Font License 1.1");
    assert_eq!(
        (&font["lacks"], &font["free"]),
        (&json!("ÆØÅæøåÄÖÜäöüßé"), &json!(true))
    );
    let bold = fs::read(server.root.join("mine/files/rajdhani-700.woff2")).expect("beside it");
    assert!(bold.starts_with(b"wOF2") && bold.len() < BOLD.len());

    // What the user has as a TTF is the same kind of file, and is their own.
    let own = server.as_app("POST", "/api/library?name=Mine.ttf", &[], USUAL);
    assert_eq!(told(&own)["name"], "mine.woff2");

    // A display gets the font that a part of its theme was given, and no other.
    let new = [("If-None-Match", "*")];
    let put = |path: &str, doc: Value| {
        let done = server.as_app("PUT", path, &new, doc.to_string().as_bytes());
        assert_eq!(done.status, 201, "{}", told(&done));
    };
    put(
        "/api/files/screens/desk",
        json!({
            "format": 1, "title": "Desk", "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 2 },
            "theme": "sidegrid/classic", "pages": [{ "id": "one", "title": "One", "cards": [] }]
        }),
    );
    put(
        "/api/files/changes/sidegrid%2Fclassic",
        json!({
            "format": 1, "theme": "sidegrid/classic", "styles": { "number": { "text": { "font": "mine/rajdhani" } } }
        }),
    );
    let (typed, secret) = server.wait();
    let more = json!({ "title": "Desk", "screen": "mine/desk" });
    assert_eq!(server.let_in("displays", &typed, &more).status, 201);
    let key = told(&server.fetch(&secret))["key"]
        .as_str()
        .expect("a key")
        .to_string();
    let bearer = format!("Bearer {key}");
    let ask =
        |method: &str, path: &str| server.ask(method, path, &[("Authorization", &bearer)], b"{}");
    let faces = told(&ask("GET", "/api/fonts/rajdhani"));
    assert_eq!(
        faces["faces"][1],
        json!({ "file": "rajdhani-700.woff2", "weight": "700", "slant": false })
    );
    assert_eq!(
        ask("GET", "/api/fonts/rajdhani/rajdhani-700.woff2").body,
        bold
    );
    assert_eq!(ask("GET", "/api/fonts/mine").status, 403);
    assert_eq!(ask("GET", "/api/fonts/rajdhani/mine.woff2").status, 404);
    assert!(matches!(ask("POST", "/api/fonts").status, 401 | 403));

    // It goes with both files when that was told, and comes back with both.
    let used = library(server)
        .into_iter()
        .find(|own| own["name"] == "rajdhani.woff2")
        .expect("it");
    assert_eq!(used["uses"][0]["kind"], "changes");
    let version = format!("\"{}\"", used["version"].as_str().expect("one"));
    let from = [("If-Match", version.as_str())];
    let path = "/api/library/rajdhani.woff2";
    assert_eq!(server.as_app("DELETE", path, &from, b"").status, 409);
    let path = format!("{path}?told={}", used["told"].as_str().expect("told"));
    assert_eq!(server.as_app("DELETE", &path, &from, b"").status, 204);
    assert_eq!(library(server).len(), 1);
    assert_eq!(
        server
            .as_app("POST", "/api/library/rajdhani.woff2/back", &from, b"")
            .status,
        204
    );
    let back = library(server)
        .into_iter()
        .find(|own| own["name"] == "rajdhani.woff2")
        .expect("it");
    assert_eq!(back["font"]["faces"].as_array().map(Vec::len), Some(2));
}
