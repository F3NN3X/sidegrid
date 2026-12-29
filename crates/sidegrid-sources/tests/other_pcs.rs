//! Rust Panel on other PCs, against stand-ins for their gates: what each says stays its own, and so does its key.
use serde_json::{Value, json};
use sidegrid_sources::{
    Connection, OtherPcs, Recorder, Secret, SensorApi, SensorExtra, SensorShare, State, other_pcs,
    rust_panel, start,
};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n and more";
const INDEX: &[u8] = br#"{ "app": "rust-panel", "version": "1" }"#;
const HEART: &str = "plugins.f3nn3x.themely.heartrate.heart.";
const LOAD: &str = "libre.cpu-total";
const FAST: Duration = Duration::from_millis(40);
const IDLE: Duration = Duration::from_millis(300);

/// Another PC.
struct Pc {
    at: String,
    key: String,
    says: Arc<Mutex<String>>,
    /// What each of its pictures is.
    picture: Arc<Mutex<Vec<u8>>>,
    /// Each request, whole.
    asked: Arc<Mutex<Vec<String>>>,
    task: JoinHandle<()>,
}

impl Pc {
    async fn start(name: &str, load: i64) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let at = format!("http://{}", listener.local_addr().expect("an address"));
        // An open one wants no key, as on this PC.
        let is_open = name == "open";
        let key = format!("rpk_made-up-{name}");
        let mut sensors = json!({
            "libre.cpu_total": { "name": "CPU Total", "value": load, "unit": "%" },
            "plugins.cover": { "name": "Cover", "text": "/api/images/acme/cover", "unit": "" },
            "plugins.system-info-plugin.user_name": { "name": "User name", "text": "somebody", "unit": "" },
            "plugins.acme.file": { "name": "Last file", "text": "C:\\Users\\somebody\\a.txt", "unit": "" },
        });
        for entry in ["bpm", "min", "average", "max"] {
            sensors[format!("{HEART}{entry}")] =
                json!({ "name": "Beats", "value": 72, "unit": "bpm" });
        }
        let says = Arc::new(Mutex::new(json!({ "sensors": sensors }).to_string()));
        let asked = Arc::new(Mutex::new(Vec::new()));
        let picture = Arc::new(Mutex::new(PNG.to_vec()));
        let (own, body, all) = (key.clone(), says.clone(), asked.clone());
        let png = picture.clone();
        let task = tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut part = [0u8; 4096];
                let n = socket.read(&mut part).await.unwrap_or(0);
                let line = String::from_utf8_lossy(&part[..n]).into_owned();
                let is_in = is_open || line.contains(&format!("Bearer {own}\r\n"));
                let (status, body) = match line.starts_with("GET /api/images/acme/") {
                    _ if line.starts_with("GET /api ") => (200, INDEX.to_vec()),
                    _ if !is_in => (401, br#"{ "error": "pair" }"#.to_vec()),
                    true => (200, png.lock().expect("held").clone()),
                    false => (200, body.lock().expect("held").clone().into_bytes()),
                };
                all.lock().expect("held").push(line);
                let length = body.len();
                let head = format!(
                    "HTTP/1.1 {status} X\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
                );
                let _ = socket.write_all(&[head.as_bytes(), &body].concat()).await;
            }
        });
        Self {
            at,
            key,
            says,
            picture,
            asked,
            task,
        }
    }

    fn connection(&self, id: &str) -> Connection {
        Connection::new(id, "Some name")
            .with_address(&self.at)
            .with_secret("key", &self.key)
    }

    fn count(&self) -> usize {
        self.asked.lock().expect("held").len()
    }
}

async fn until(what: &str, done: impl Fn() -> bool) {
    for _ in 0..500 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("{what} did not happen in ten seconds");
}

fn last(host: &Recorder, id: &str) -> Option<State> {
    let all = host.connection_states().into_iter().rev();
    all.filter(|(own, _)| own == id).map(|(_, s)| s).next()
}

fn is_ok(host: &Recorder, id: &str) -> bool {
    matches!(last(host, id), Some(State::Ok { .. }))
}

fn is_stopped(host: &Recorder, id: &str, code: &str) -> bool {
    matches!(last(host, id), Some(State::Stopped { code: is, .. }) if is == code)
}

#[tokio::test]
async fn each_pc_keeps_its_values_its_key_and_its_trouble_to_itself() {
    let (gaming, office) = (Pc::start("gaming", 11).await, Pc::start("office", 37).await);
    let host = Arc::new(Recorder::new());
    host.want_only(&["cpu.load"]);
    let both = vec![gaming.connection("gaming"), office.connection("office")];
    host.set_connections(other_pcs::ID, both);
    let source = OtherPcs::new(Arc::default()).with_limits(FAST, IDLE);
    let running = start(Arc::new(source), host.clone());
    let now = |pc: &str| {
        host.values()
            .get(&format!("sensors-pc.{pc}.{LOAD}"))
            .cloned()
    };

    // Whether they are there is said, and then nobody is asked for nothing.
    until("both are there", || {
        is_ok(&host, "gaming") && is_ok(&host, "office")
    })
    .await;
    until("a rest", || host.described().is_empty()).await;
    let before = (gaming.count(), office.count());
    assert_eq!(before, (1, 1), "each is asked once");
    tokio::time::sleep(IDLE * 2).await;
    assert_eq!((gaming.count(), office.count()), before);
    assert!(host.values().is_empty());

    // Only the one whose value is asked for.
    host.want_only(&["sensors-pc.gaming.libre.cpu-total"]);
    until("a value", || now("gaming") == Some(json!(11))).await;
    assert_eq!(host.values().len(), 1);
    assert_eq!(office.count(), before.1);

    // All of both: the same names, and never each other's numbers. What is private there isn't here.
    host.want_only(&["sensors-pc.gaming.*", "sensors-pc.office.*"]);
    until("both", || {
        now("gaming") == Some(json!(11)) && now("office") == Some(json!(37))
    })
    .await;
    let cover = "sensors-pc.office.plugins.cover";
    until("its picture", || host.picture_of(cover).is_some()).await;
    until("where it is here", || host.values()[cover].is_string()).await;
    let all = format!("{:?} {:?}", host.values(), host.described());
    for private in [
        "Beats",
        "heart",
        "somebody",
        "/api/images",
        &office.at,
        &gaming.at,
    ] {
        assert!(!all.contains(private), "{private}: {all}");
    }

    // One is off, and the other goes on.
    gaming.task.abort();
    until("it is off", || is_stopped(&host, "gaming", "not-running")).await;
    let before = office.count();
    until("the other goes on", || office.count() > before + 3).await;
    assert!(is_ok(&host, "office"));

    // Nonsense, and more than anybody could show.
    let says = |text: String| *office.says.lock().expect("held") = text;
    says("<html>hello</html>".into());
    until("nonsense", || is_stopped(&host, "office", "unreadable")).await;
    let many: serde_json::Map<_, _> = (0..5000)
        .map(|n| {
            (
                format!("libre.x{n:04}"),
                json!({ "name": "X", "value": n, "unit": "%" }),
            )
        })
        .collect();
    says(json!({ "sensors": many }).to_string());
    until("as many as there can be", || {
        let own = |name: &String| name.starts_with("sensors-pc.office.libre.x");
        host.described().keys().filter(|name| own(name)).count() == 2000
    })
    .await;
    let note = match last(&host, "office") {
        Some(State::Ok { note }) => note.unwrap_or_default(),
        _ => String::new(),
    };
    assert_eq!(
        note,
        "Using the first 2000 readings of this PC. 3000 omitted."
    );

    // It is taken away, and what it had goes with it.
    host.set_connections(other_pcs::ID, Vec::new());
    until("nothing of it", || host.described().is_empty()).await;
    running.stop().await;
    for (pc, other) in [(&gaming, &office), (&office, &gaming)] {
        let asked = pc.asked.lock().expect("held").concat();
        assert!(!asked.contains(&other.key));
    }
    let said = format!(
        "{:?} {:?} {:?}",
        host.states(),
        host.connection_states(),
        host.log()
    );
    for hidden in [&gaming.key, &office.key, &gaming.at, &office.at] {
        assert!(!said.contains(hidden.as_str()), "{said}");
    }
}

/// Whatever a program says it has: only so many pictures are held here, those on a page first, and none for long that nobody asks for.
#[tokio::test]
async fn pictures_are_let_go_whichever_program_has_them() {
    let pc = Pc::start("open", 11).await;
    let covers: serde_json::Map<_, _> = (0..120)
        .map(|n| {
            let text = format!("/api/images/acme/{n}");
            let one = json!({ "name": "Cover", "text": text, "unit": "" });
            (format!("plugins.cover{n}"), one)
        })
        .collect();
    let says = |more: i64| {
        let mut all = covers.clone();
        all.insert(
            "libre.x".into(),
            json!({ "name": "X", "value": more, "unit": "%" }),
        );
        *pc.says.lock().expect("held") = json!({ "sensors": all }).to_string();
    };
    says(0);
    let stay = Duration::from_secs(1);
    for front in ["sensors", "sensors-pc.many", "sensors-rust-panel"] {
        let host = Arc::new(Recorder::new());
        host.set_connections(other_pcs::ID, vec![pc.connection("many")]);
        let all = format!("{front}.*");
        let cover = |n: usize| format!("{front}.plugins.cover{n}");
        let [one, two, late] = [7, 110, 111].map(cover);
        host.want_only(&[&one]);
        let running = match front {
            "sensors" => {
                host.set_setting("network.data.address", json!(pc.at));
                let main = SensorApi::every(FAST).with_stay(stay);
                start(Arc::new(main), host.clone())
            }
            "sensors-rust-panel" => {
                // The main one reads another program.
                host.set_setting("network.data.address", json!("http://127.0.0.1:1"));
                let own = SensorExtra::rust_panel(Arc::default());
                let own = own.with_limits(FAST, stay).at(&pc.at);
                start(Arc::new(own), host.clone())
            }
            _ => {
                let source = OtherPcs::new(Arc::default()).with_limits(FAST, stay);
                start(Arc::new(source), host.clone())
            }
        };
        let has = |name: &String| host.pictures().contains(name);
        until("one", || host.pictures() == [one.clone()]).await;
        // A list asks for all of them. The one on a page stays.
        host.want_only(&[&one, &all]);
        until("fifty", || host.pictures().len() == 50).await;
        tokio::time::sleep(FAST * 10).await;
        assert!(host.pictures().len() == 50 && has(&one));
        // Two displays have others then, and those come though the list holds as many as there can be.
        host.want_only(&[&two, &late, &all]);
        until("those of two displays", || has(&two) && has(&late)).await;
        assert!(host.pictures().len() <= 50);
        until("what is there", || host.values()[&two].is_string()).await;
        // More on pages than there can be.
        let many: Vec<_> = (0..60).map(cover).collect();
        let many: Vec<_> = many.iter().map(String::as_str).collect();
        host.want_only(&many);
        until("as many of those", || {
            let now = host.pictures();
            now.len() == 50 && now.iter().all(|name| many.contains(&name.as_str()))
        })
        .await;
        let is_said = |line: &&String| line.contains("more than 50 pictures");
        assert_eq!(host.log().iter().filter(is_said).count(), 1);

        // Another page, and back: it is still there, and after a while it isn't.
        host.want_only(&[&one]);
        until("only that one", || host.pictures() == [one.clone()]).await;
        let other = format!("{front}.libre.x");
        host.want_only(&[&other]);
        for n in 0..5 {
            says(n);
            tokio::time::sleep(FAST).await;
            assert!(has(&one), "{front}");
        }
        // Meanwhile it became another one, which comes after the return.
        let is = |png: &[u8]| host.picture_of(&one).is_some_and(|(_, bytes)| bytes == png);
        assert!(is(PNG));
        let new = [PNG, b" of now"].concat();
        *pc.picture.lock().expect("held") = new.clone();
        host.want_only(&[&one]);
        tokio::time::sleep(FAST * 3).await;
        assert!(has(&one) && host.values()[&one].is_string());
        until("the new one", || is(&new)).await;
        *pc.picture.lock().expect("held") = PNG.to_vec();
        host.want_only(&[&other]);
        until("none", || host.pictures().is_empty()).await;
        running.stop().await;
    }
    // Nor is one of a PC that is taken away.
    let host = Arc::new(Recorder::new());
    host.set_connections(other_pcs::ID, vec![pc.connection("many")]);
    host.want_only(&["sensors-pc.many.*"]);
    let source = OtherPcs::new(Arc::default()).with_limits(FAST, IDLE);
    let running = start(Arc::new(source), host.clone());
    until("some", || !host.pictures().is_empty()).await;
    host.set_connections(other_pcs::ID, Vec::new());
    until("none of it", || host.pictures().is_empty()).await;
    running.stop().await;
    // And more than any PC has to say is no list of sensors.
    *pc.says.lock().expect("held") = format!("{{\"sensors\":{{}}}}{}", " ".repeat(3 << 20));
    let code = Secret::new("ABCXYZ");
    // The main source has a little more room.
    assert!(other_pcs::key_of(&pc.at, Some(&code), None).await.is_err());
    assert!(rust_panel::key_of(&pc.at, Some(&code), None).await.is_ok());
    host.set_connections(other_pcs::ID, vec![pc.connection("many")]);
    let source = OtherPcs::new(Arc::default()).with_limits(FAST, IDLE);
    let running = start(Arc::new(source), host.clone());
    until("too much", || is_stopped(&host, "many", "too-large")).await;
    tokio::time::sleep(FAST * 10).await;
    running.stop().await;
    let is_large = |line: &&String| line.contains("more than Sidegrid can read (2 MB)");
    assert_eq!(host.log().iter().filter(is_large).count(), 1);

    // The same of the main source and of Rust Panel by its own name, which are read a little further. Also of one that was well before.
    for is_main in [true, false] {
        says(0);
        let host = Arc::new(Recorder::new());
        let running = if is_main {
            host.set_setting("network.data.address", json!(pc.at));
            start(Arc::new(SensorApi::every(FAST)), host.clone())
        } else {
            host.set_setting("network.data.address", json!("http://127.0.0.1:1"));
            let own = SensorExtra::rust_panel(Arc::default()).with_limits(FAST, IDLE);
            start(Arc::new(own.at(&pc.at)), host.clone())
        };
        let last = || host.states().pop().map(|(_, state)| state);
        until("well", || matches!(last(), Some(State::Ok { .. }))).await;
        *pc.says.lock().expect("held") = format!("{{\"sensors\":{{}}}}{}", " ".repeat(5 << 20));
        let is_large = |line: &String| {
            line.contains("Rust Panel sends more than Sidegrid can read (4 MB). Turn off some")
        };
        until("too much", || {
            matches!(last(), Some(State::Stopped { code, say }) if code == "too-large" && is_large(&say))
        })
        .await;
        tokio::time::sleep(FAST * 10).await;
        running.stop().await;
        let states = host.states();
        let is_other =
            |state: &State| matches!(state, State::Stopped { code, .. } if code != "too-large");
        assert!(
            !states.iter().any(|(_, state)| is_other(state)),
            "{states:?}"
        );
        assert_eq!(host.log().iter().filter(|line| is_large(line)).count(), 1);
    }
    pc.task.abort();
}

#[tokio::test]
async fn a_pc_that_is_the_main_source_too_isnt_asked_twice() {
    let pc = Pc::start("both", 11).await;
    let host = Arc::new(Recorder::new().with_setting("network.data.address", json!(pc.at)));
    host.set_connections("rust-panel", vec![pc.connection("rp")]);
    let name = format!("sensors-pc.both.{LOAD}");
    host.want_only(&[&name]);
    let share = Arc::new(SensorShare::default());
    let main = SensorApi::every(FAST).sharing(&share);
    let main = start(Arc::new(main), host.clone());
    until("the main one", || host.values().contains_key("cpu.load")).await;
    // Its own way is shut, so what comes is what the main one heard.
    let shut = Connection::new("both", "Both").with_address(&pc.at);
    host.set_connections(other_pcs::ID, vec![shut]);
    let other = OtherPcs::new(share).with_limits(Duration::from_secs(1), IDLE);
    let other = start(Arc::new(other), host.clone());
    until("the same", || host.values().get(&name) == Some(&json!(11))).await;
    other.stop().await;
    main.stop().await;
    pc.task.abort();
}

#[tokio::test]
async fn a_key_that_was_taken_back_is_said_and_no_other_is_sent() {
    let pc = Pc::start("shut", 11).await;
    let host = Arc::new(Recorder::new());
    let old = Connection::new("shut", "Shut")
        .with_address(&pc.at)
        .with_secret("key", "rpk_old");
    host.set_connections(other_pcs::ID, vec![old]);
    let source = OtherPcs::new(Arc::default()).with_limits(FAST, IDLE);
    let running = start(Arc::new(source), host.clone());
    until("a word on the key", || is_stopped(&host, "shut", "pair")).await;
    let Some(State::Stopped { say, .. }) = last(&host, "shut") else {
        panic!("it is stopped");
    };
    assert_eq!(say, "Access revoked. Get a new code in Rust Panel.");
    assert_eq!(
        host.values().get("sensors-pc.shut.libre.cpu-total"),
        None::<&Value>
    );
    running.stop().await;
    pc.task.abort();
}
