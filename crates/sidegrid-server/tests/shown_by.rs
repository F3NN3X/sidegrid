//! A display goes from Sidegrid to Rust Panel and back over the pipes. This test is Rust Panel, and has a stand-in for the app with its windows:
//! wherever it breaks off, both never show it.
mod support;

use serde_json::{Value, json};
use sidegrid_server::displays::keys;
use sidegrid_server::pc::shown_pipe;
use sidegrid_server::shown::words::{Answer, Ask, AskThem, Hello, Lines, Monitor};
use sidegrid_server::shown::words::{No, PROTOCOL, Panel, TheirAnswer, Whose};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use support::{PATIENCE, Server, code, command, told};
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient, NamedPipeServer};

const MONITOR: &str = r"\\?\DISPLAY#ABC1234#made-up";
const LOOK: Duration = Duration::from_millis(20);
const SLOW: Duration = Duration::from_secs(1);

/// What the two show, and how the app is.
#[derive(Default)]
struct Seen {
    /// The key of the app's window.
    window: Mutex<Option<String>>,
    /// The app has said that it has one.
    is_told: AtomicBool,
    is_panel: AtomicBool,
    were_both: AtomicBool,
    closes_nothing: AtomicBool,
    opens_nothing: AtomicBool,
    /// It never says that it has none any more.
    says_no_end: AtomicBool,
    is_over: AtomicBool,
}

impl Seen {
    fn has_window(&self) -> bool {
        self.window.lock().expect("it").is_some()
    }

    fn look(&self) {
        if self.has_window() && self.is_panel.load(SeqCst) {
            self.were_both.store(true, SeqCst);
        }
    }

    fn panel(&self, is_there: bool) {
        self.is_panel.store(is_there, SeqCst);
        self.look();
    }
}

struct Rig {
    server: Server,
    seen: Arc<Seen>,
    app: Option<JoinHandle<()>>,
    runtime: tokio::runtime::Runtime,
    ours: String,
    theirs: String,
}

/// Rust Panel's end of the pipe.
type Them = Lines<NamedPipeClient>;

/// As the app keeps its windows: it says which there are, closes what has to stay away, and opens what there should be with a new key.
fn app(port: u16, token: &str, seen: &Seen) {
    let ask = |method: &str, path: &str, body: &str| {
        let headers = [("Authorization", token)];
        sidegrid_server::client::ask(port, method, path, &headers, body.as_bytes(), PATIENCE).ok()
    };
    let mut number = 0;
    let mut is_quiet = false;
    while !seen.is_over.load(SeqCst) {
        // The real one looks every two seconds, so what it said before counts for a while.
        let is_slow = is_quiet && seen.says_no_end.load(SeqCst);
        std::thread::sleep(if is_slow { SLOW } else { LOOK });
        let Some(file) = ask("GET", "/api/files/displays", "") else {
            continue;
        };
        let file = told(&file);
        let own = &file["displays"][0];
        let key = seen.window.lock().expect("it").clone();
        // It says once that it has none, and nothing more until there is to be one.
        let has_none = own["kind"] != "window" && key.is_none();
        let is_said = is_quiet || seen.says_no_end.load(SeqCst);
        is_quiet = has_none;
        if has_none && is_said {
            continue;
        }
        let windows = if key.is_some() {
            json!([{ "display": "desk", "seen": true }])
        } else {
            json!([])
        };
        number += 1;
        let body = json!({ "app": 1, "number": number, "windows": windows }).to_string();
        let Some(said) = ask("PUT", "/api/windows", &body) else {
            continue;
        };
        seen.is_told.store(key.is_some(), SeqCst);
        let is_away = told(&said)["away"] == json!(["desk"]);
        let is_wanted = own["kind"] == "window" && !is_away;
        let is_good = key
            .as_ref()
            .is_none_or(|k| own["key"] == keys::hash(k).as_str());
        if key.is_some() && !(is_wanted && is_good) && !seen.closes_nothing.load(SeqCst) {
            *seen.window.lock().expect("it") = None;
        }
        // It asks also when it was told to stay away, as one that didn't hear it does.
        if key.is_none() && own["kind"] == "window" && !seen.opens_nothing.load(SeqCst) {
            let given = ask("POST", "/api/displays/desk/window", "");
            let given = given.filter(|given| given.status == 201);
            assert!(given.is_none() || !is_away || !seen.is_panel.load(SeqCst));
            let key = given.and_then(|given| told(&given)["key"].as_str().map(str::to_string));
            *seen.window.lock().expect("it") = key;
            seen.look();
        }
    }
}

fn wait(what: &str, is_so: impl Fn() -> bool) {
    let began = Instant::now();
    while !is_so() {
        assert!(began.elapsed() < 2 * PATIENCE, "never: {what}");
        std::thread::sleep(LOOK);
    }
}

impl Rig {
    /// Rust Panel's pipe. The one before can be there for a moment after it was dropped, until Sidegrid has closed its end too.
    fn their_pipe(&self) -> NamedPipeServer {
        let _in = self.runtime.enter();
        let began = Instant::now();
        loop {
            match shown_pipe::create(&self.theirs) {
                Ok(pipe) => return pipe,
                Err(e) => assert!(began.elapsed() < PATIENCE, "no pipe: {e}"),
            }
            std::thread::sleep(LOOK);
        }
    }

    /// With a display that is a window. `program` is the one that counts as Rust Panel.
    fn start(name: &str, program: &Path) -> Self {
        let rig = Self::on(name, program);
        let doc = json!({ "format": 1, "displays": [window()] }).to_string();
        let new = [("If-None-Match", "*")];
        let path = "/api/files/displays";
        let done = rig.server.as_app("PUT", path, &new, doc.as_bytes());
        assert_eq!(done.status, 201, "{}", String::from_utf8_lossy(&done.body));
        rig
    }

    /// With one that is a page, and its key.
    fn paired(name: &str) -> (Self, String) {
        let rig = Self::on(name, &this());
        let key = rig.server.pair("displays");
        (rig, key)
    }

    fn on(name: &str, program: &Path) -> Self {
        let root = std::env::temp_dir().join(format!("sidegrid-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let pipe = |whose| {
            format!(
                r"\\.\pipe\sidegrid-test-{name}-{whose}-{}",
                std::process::id()
            )
        };
        let (ours, theirs) = (pipe("ours"), pipe("theirs"));
        let mut command = command(&root);
        let given = format!("{ours}|{theirs}|{}", program.display());
        command.env("SIDEGRID_SHOWN_PIPES", given);
        let server = Server::by(root, command);
        let seen = Arc::new(Seen::default());
        let (port, token, of) = (server.port, server.token.clone(), Arc::clone(&seen));
        let app = std::thread::spawn(move || app(port, &token, &of));
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("a runtime");
        let app = Some(app);
        Self {
            server,
            seen,
            app,
            runtime,
            ours,
            theirs,
        }
    }

    fn open(&self) -> NamedPipeClient {
        let _in = self.runtime.enter();
        let began = Instant::now();
        loop {
            match ClientOptions::new().open(&self.ours) {
                Ok(pipe) => return pipe,
                Err(e) => assert!(began.elapsed() < PATIENCE, "no pipe: {e}"),
            }
            std::thread::sleep(LOOK);
        }
    }

    fn call(&self) -> Them {
        let mut lines = Lines::new(self.open());
        let hello = self.runtime.block_on(async {
            lines.say(&hello()).await.expect("said");
            lines.next::<Hello>(PATIENCE).await.expect("an answer")
        });
        assert!(hello.is_from("sidegrid"));
        lines
    }

    fn ask(&self, them: &mut Them, ask: &Ask) -> Answer {
        self.runtime.block_on(async {
            them.say(ask).await.expect("said");
            them.next(PATIENCE).await.expect("an answer")
        })
    }

    /// Whose it is, once that is sure.
    fn whose(&self) -> Whose {
        loop {
            match self.ask(&mut self.call(), &whose()) {
                Answer::Whose(whose) => return whose,
                Answer::No(No::Busy) => std::thread::sleep(LOOK),
                _ => panic!("no answer to that"),
            }
        }
    }

    fn display(&self) -> Value {
        let file = self.server.as_app("GET", "/api/files/displays", &[], b"");
        told(&file)["displays"][0].clone()
    }

    /// Another address for the display, for whoever is to show it: its key.
    fn address(&self) -> String {
        let path = "/api/displays/desk/address";
        let given = told(&self.server.as_app("POST", path, &[], b""));
        given["key"].as_str().expect("a key").to_string()
    }

    /// What this key opens.
    fn status(&self, key: &str) -> u16 {
        let key = format!("Bearer {key}");
        let headers = [("Authorization", key.as_str())];
        self.server.ask("GET", "/api/screen", &headers, b"").status
    }

    fn has_window(&self) {
        wait("the window", || self.seen.is_told.load(SeqCst));
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.seen.is_over.store(true, SeqCst);
        let ended = self.app.take().map(JoinHandle::join);
        if !std::thread::panicking() {
            assert!(ended.is_some_and(|ended| ended.is_ok()), "the app");
            assert!(!self.seen.were_both.load(SeqCst), "both showed it");
        }
    }
}

fn this() -> PathBuf {
    std::env::current_exe().expect("this program")
}

fn hello() -> Hello {
    Hello {
        protocol: PROTOCOL,
        app: "rust-panel".into(),
        version: "1.0.0".into(),
    }
}

fn window() -> Value {
    json!({ "id": "desk", "title": "Desk", "kind": "window", "monitor": "Example", "path": MONITOR })
}

fn whose() -> Ask {
    let display = "desk".into();
    Ask::Whose { display }
}

fn let_go(monitor: &str) -> Ask {
    let (display, monitor) = ("desk".into(), monitor.into());
    Ask::LetGo { display, monitor }
}

fn taken() -> Ask {
    let display = "desk".into();
    Ask::Taken { display }
}

fn back() -> Ask {
    let display = "desk".into();
    Ask::Back { display }
}

#[test]
fn rust_panel_takes_a_display_over_and_gives_it_back() {
    let rig = Rig::start("takes", &this());
    rig.has_window();
    let mut them = rig.call();
    let Answer::Shown(shown) = rig.ask(&mut them, &Ask::Shown) else {
        panic!("no list");
    };
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].monitor.path, MONITOR);
    // Not one that isn't there, and nothing out of turn.
    for (ask, no) in [
        (let_go("another"), No::NotThere),
        (taken(), No::NotThere),
        (back(), No::NotThere),
        (Ask::Unknown, No::Unknown),
    ] {
        assert!(rig.ask(&mut them, &ask) == Answer::No(no), "{ask:?}");
    }
    assert!(rig.seen.has_window());

    let Answer::LetGo { port, key } = rig.ask(&mut them, &let_go(&MONITOR.to_lowercase())) else {
        panic!("it wasn't let go");
    };
    assert!(!rig.seen.has_window());
    assert_eq!(port, rig.server.port);
    assert_eq!(rig.status(&key), 401, "it counts once it is taken");
    assert!(rig.ask(&mut them, &let_go(MONITOR)) == Answer::No(No::Busy));
    assert!(rig.ask(&mut them, &taken()) == Answer::Done {});
    rig.seen.panel(true);
    assert_ne!(rig.status(&key), 401);
    assert_eq!(rig.display()["path"], Value::Null);
    assert_eq!(rig.display()["taken"]["path"], MONITOR);
    let which = Ask::Which {
        keys: vec![keys::hash("nobody's"), keys::hash(&key)],
    };
    assert!(rig.ask(&mut them, &which) == Answer::Which(vec![None, Some("desk".into())]));

    // Its panel didn't come after all.
    rig.seen.panel(false);
    assert!(rig.ask(&mut them, &back()) == Answer::Done {});
    rig.has_window();
    assert_eq!(rig.status(&key), 401);
    assert_eq!(rig.display()["path"], MONITOR);
}

#[test]
fn one_that_went_to_somebody_else_isnt_given_back() {
    let rig = Rig::start("changed", &this());
    rig.has_window();
    let mut them = rig.call();
    let let_go = rig.ask(&mut them, &let_go(MONITOR));
    assert!(matches!(let_go, Answer::LetGo { .. }));
    assert!(rig.ask(&mut them, &taken()) == Answer::Done {});
    let other = rig.address();
    assert!(rig.ask(&mut them, &back()) == Answer::No(No::Changed));
    assert_eq!(rig.display()["kind"], "page");
    assert_ne!(rig.status(&other), 401);
}

#[test]
fn whoever_asks_on_and_on_doesnt_keep_a_window_away() {
    let rig = Rig::start("polls", &this());
    rig.has_window();
    let mut them = rig.call();
    let let_go = rig.ask(&mut them, &let_go(MONITOR));
    assert!(matches!(let_go, Answer::LetGo { .. }));
    let began = Instant::now();
    rig.runtime.block_on(async {
        while them.say(&Ask::Shown).await.is_some() && them.next::<Answer>(PATIENCE).await.is_some()
        {
            assert!(began.elapsed() < PATIENCE, "it goes on");
            tokio::time::sleep(LOOK).await;
        }
    });
    wait("the window", || rig.seen.has_window());
}

#[test]
fn wherever_it_breaks_off_one_of_them_shows_it() {
    let rig = Rig::start("breaks", &this());
    for cut in 0..5 {
        rig.has_window();
        let mut them = rig.call();
        let say = |them: &mut Them, ask: &Ask| {
            rig.runtime.block_on(them.say(ask)).expect("said");
        };
        match cut {
            0 => {}
            1 => say(&mut them, &let_go(MONITOR)),
            _ => assert!(matches!(
                rig.ask(&mut them, &let_go(MONITOR)),
                Answer::LetGo { .. }
            )),
        }
        match cut {
            3 => say(&mut them, &taken()),
            4 => assert!(rig.ask(&mut them, &taken()) == Answer::Done {}),
            _ => {}
        }
        drop(them);
        // It opens its panel only when it is told that the display is a page.
        let whose = rig.whose();
        match cut {
            0..=2 => assert_eq!(whose, Whose::Window, "{cut}"),
            4 => assert_eq!(whose, Whose::Page),
            _ => {}
        }
        if whose == Whose::Page {
            rig.seen.panel(true);
            assert!(!rig.seen.has_window(), "{cut}");
            rig.seen.panel(false);
            let mut own = rig.display();
            own["kind"] = "window".into();
            own["monitor"] = "Example".into();
            own["path"] = MONITOR.into();
            own.as_object_mut().expect("it").remove("taken");
            save(&rig.server, &[own]);
        }
    }
    rig.has_window();
}

/// As the studio saves them.
fn save(server: &Server, displays: &[Value]) {
    let path = "/api/files/displays";
    let version = server.as_app("GET", path, &[], b"");
    let version = version.header("etag").expect("a version").to_string();
    let doc = json!({ "format": 1, "displays": displays }).to_string();
    let done = server.as_app("PUT", path, &[("If-Match", &version)], doc.as_bytes());
    assert_eq!(done.status, 200, "{}", String::from_utf8_lossy(&done.body));
}

#[test]
fn a_window_that_doesnt_close_isnt_let_go() {
    let rig = Rig::start("stuck", &this());
    rig.has_window();
    rig.seen.closes_nothing.store(true, SeqCst);
    let mut them = rig.call();
    assert!(rig.ask(&mut them, &let_go(MONITOR)) == Answer::No(No::NotClosed));
    assert!(rig.ask(&mut them, &taken()) == Answer::No(No::NotThere));
    assert_eq!(rig.display()["kind"], "window");
}

#[test]
fn nobody_else_is_told_anything_or_can_stand_in_for_it() {
    let other = PathBuf::from(r"C:\Windows\System32\cmd.exe");
    let rig = Rig::start("strangers", &other);
    for _ in 0..2 {
        let mut them = Lines::new(rig.open());
        let heard = rig.runtime.block_on(async {
            let _ = them.say(&hello()).await;
            them.next::<Value>(PATIENCE).await
        });
        assert_eq!(heard, None);
    }
    let _in = rig.runtime.enter();
    assert!(shown_pipe::create(&rig.ours).is_err(), "it has the name");
    // And one that stands in for Rust Panel is asked nothing.
    let _theirs = rig.their_pipe();
    let shown = rig.server.as_app("GET", "/api/shown-by", &[], b"");
    assert_eq!(told(&shown), json!({ "panels": [], "silent": true }));
}

/// Is Rust Panel for one question of the studio: it shows the display, lets go of it, and gives back whether it was told that it is taken.
fn be_rust_panel(rig: &Rig) -> tokio::task::JoinHandle<bool> {
    let mut pipe = rig.their_pipe();
    let seen = Arc::clone(&rig.seen);
    seen.panel(true);
    rig.runtime.spawn(async move {
        let comes = tokio::time::timeout(PATIENCE, pipe.connect()).await;
        comes.expect("somebody comes").expect("connected");
        let mut them = Lines::new(&mut pipe);
        let theirs: Hello = them.next(PATIENCE).await.expect("a word");
        assert!(theirs.is_from("sidegrid"));
        them.say(&hello()).await.expect("said");
        let mut is_taken = false;
        while let Some(ask) = them.next::<AskThem>(2 * PATIENCE).await {
            let answer = match ask {
                AskThem::Shown => TheirAnswer::Shown(vec![Panel {
                    panel: "one".into(),
                    name: "Desk".into(),
                    display: "desk".into(),
                    monitor: Monitor {
                        title: "Example".into(),
                        path: MONITOR.into(),
                    },
                    fills: true,
                }]),
                AskThem::LetGo { monitor, .. } => {
                    assert_eq!(monitor, MONITOR);
                    seen.panel(false);
                    TheirAnswer::Done {}
                }
                AskThem::Taken { .. } => {
                    is_taken = true;
                    TheirAnswer::Done {}
                }
            };
            if them.say(&answer).await.is_none() {
                break;
            }
        }
        is_taken
    })
}

fn show_here(rig: &Rig, panel: &str) -> sidegrid_server::client::Reply {
    show(rig, &json!({ "panel": panel, "display": "desk" }))
}

/// Back to where it was, whoever has it.
fn show_back(rig: &Rig) -> sidegrid_server::client::Reply {
    show(rig, &json!({ "display": "desk" }))
}

fn show(rig: &Rig, body: &Value) -> sidegrid_server::client::Reply {
    let body = body.to_string();
    let server = &rig.server;
    let headers = [("Authorization", server.token.as_str())];
    let (path, patience) = ("/api/shown-by/sidegrid", 3 * PATIENCE);
    let port = server.port;
    let done =
        sidegrid_server::client::ask(port, "POST", path, &headers, body.as_bytes(), patience);
    done.expect("an answer")
}

#[test]
fn sidegrid_takes_a_display_over_from_rust_panel() {
    let (rig, old) = Rig::paired("here");
    assert_ne!(rig.status(&old), 401);
    assert_eq!(
        code(&show_here(&rig, "one")),
        "not-there",
        "nobody is there"
    );
    let them = be_rust_panel(&rig);
    let shown = told(&rig.server.as_app("GET", "/api/shown-by", &[], b""));
    assert_eq!(shown["panels"][0]["display"], "desk");
    assert!(!rig.runtime.block_on(them).expect("it ended"));

    let them = be_rust_panel(&rig);
    assert_eq!(code(&show_here(&rig, "another")), "not-there");
    assert!(!rig.runtime.block_on(them).expect("it ended"));

    let them = be_rust_panel(&rig);
    assert_eq!(show_here(&rig, "one").status, 204);
    assert!(rig.runtime.block_on(them).expect("it ended"));
    assert!(rig.seen.has_window());
    assert_eq!(rig.whose(), Whose::Window);
    assert_eq!(rig.status(&old), 401);
}

#[test]
fn rust_panel_can_ask_for_that_itself() {
    let (rig, _) = Rig::paired("asked");
    let ask = Ask::Take {
        panel: "one".into(),
        display: "desk".into(),
    };
    assert!(rig.ask(&mut rig.call(), &ask) == Answer::No(No::NotThere));
    let them = be_rust_panel(&rig);
    assert!(rig.ask(&mut rig.call(), &ask) == Answer::Done {});
    assert!(rig.runtime.block_on(them).expect("it ended"));
    assert!(rig.seen.has_window());
}

#[test]
fn a_display_that_is_put_on_another_monitor_leaves_rust_panel_first() {
    const OTHER: &str = r"\\?\DISPLAY#XYZ9876#made-up";
    let (rig, old) = Rig::paired("put");
    let touch = json!({ "port": "made-up" });
    let left = json!({ "id": "left", "title": "Left", "kind": "window", "monitor": "Other",
        "path": OTHER, "panel": touch });
    // It was there when the studio looked, and went elsewhere since.
    let moved = json!({ "id": "moved", "title": "Moved", "kind": "window", "monitor": "Third",
        "path": r"\\?\DISPLAY#THIRD00#made-up" });
    save(&rig.server, &[rig.display(), left, moved.clone()]);
    let on = |leaves: &[&str]| {
        let on = json!({ "monitor": "Other", "path": OTHER, "leaves": leaves });
        show(&rig, &json!({ "display": "desk", "on": on }))
    };
    let silent = rig.their_pipe();
    assert_eq!(code(&on(&["left"])), "silent");
    assert_eq!(code(&show_here(&rig, "one")), "silent");
    let shown = told(&rig.server.as_app("GET", "/api/shown-by", &[], b""));
    assert_eq!(shown, json!({ "panels": [], "silent": true }));
    drop(silent);
    assert_eq!(rig.display()["kind"], "page");
    // Another display has the monitor and wasn't named: the panel isn't closed for that.
    let them = be_rust_panel(&rig);
    assert_eq!(code(&on(&[])), "monitor-taken");
    assert_ne!(rig.status(&old), 401);
    them.abort();
    assert!(rig.runtime.block_on(them).is_err());

    let them = be_rust_panel(&rig);
    assert_eq!(on(&["left", "moved"]).status, 204);
    assert!(rig.runtime.block_on(them).expect("it ended"));
    let own = rig.display();
    assert_eq!((&own["path"], &own["panel"]), (&json!(OTHER), &touch));
    assert_eq!(rig.whose(), Whose::Window);
    assert_eq!(rig.status(&old), 401);
    let all = told(&rig.server.as_app("GET", "/api/files/displays", &[], b""));
    let left = &all["displays"][1];
    assert_eq!(
        (&left["kind"], &left["path"]),
        (&json!("page"), &Value::Null)
    );
    assert_eq!(left["panel"], Value::Null);
    assert_eq!(all["displays"][2]["path"], moved["path"]);
}

#[test]
fn it_goes_back_only_when_rust_panel_says_that_it_has_no_panel_or_is_gone() {
    let rig = Rig::start("back", &this());
    let take = || {
        rig.has_window();
        let mut them = rig.call();
        let Answer::LetGo { key, .. } = rig.ask(&mut them, &let_go(MONITOR)) else {
            panic!("it wasn't let go");
        };
        assert!(rig.ask(&mut them, &taken()) == Answer::Done {});
        (them, key)
    };
    let (them, key) = take();
    rig.seen.panel(true);
    // Nothing of its page is connected, and its panel is open all the same.
    assert_eq!(code(&show_back(&rig)), "busy");
    drop(them);
    assert_eq!(rig.whose(), Whose::Page);
    // It is there and says nothing.
    let silent = rig.their_pipe();
    assert_eq!(code(&show_back(&rig)), "silent");
    drop(silent);
    assert_eq!(rig.display()["kind"], "page");
    // The display's page is told nothing of the monitor.
    let token = format!("Bearer {key}");
    let headers = [("Authorization", token.as_str())];
    let told = rig.server.ask("GET", "/api/screen", &headers, b"");
    let told = String::from_utf8_lossy(&told.body).to_string();
    assert!(told.contains("desk") && !told.contains("ABC1234"), "{told}");
    // It says that it has a panel, so that goes first.
    let them = be_rust_panel(&rig);
    assert_eq!(show_back(&rig).status, 204);
    assert!(rig.runtime.block_on(them).expect("it ended"));

    // It is gone.
    drop(take());
    assert_eq!(rig.whose(), Whose::Page);
    assert_eq!(show_back(&rig).status, 204);
    rig.has_window();
    assert_eq!(code(&show_back(&rig)), "changed");
}

#[test]
fn a_monitor_that_another_display_has_only_by_its_name_is_taken() {
    let (rig, _) = Rig::paired("named");
    let named = json!({ "id": "old", "title": "Old", "kind": "window", "monitor": "Example" });
    save(&rig.server, &[rig.display(), named]);
    let them = be_rust_panel(&rig);
    assert_eq!(code(&show_here(&rig, "one")), "monitor-taken");
    assert!(!rig.runtime.block_on(them).expect("it ended"));
}

#[test]
fn a_window_that_never_comes_leaves_it_with_rust_panel() {
    // It had a window, and the last thing the app said is that it is there.
    let rig = Rig::start("never", &this());
    rig.has_window();
    rig.seen.says_no_end.store(true, SeqCst);
    rig.seen.opens_nothing.store(true, SeqCst);
    let old = rig.address();
    wait("no window", || !rig.seen.has_window());
    let them = be_rust_panel(&rig);
    assert_eq!(code(&show_here(&rig, "one")), "not-opened");
    assert!(!rig.runtime.block_on(them).expect("it ended"));
    assert_eq!(rig.whose(), Whose::Page);
    rig.seen.panel(true);
    assert_ne!(rig.status(&old), 401, "its address is good again");
}
