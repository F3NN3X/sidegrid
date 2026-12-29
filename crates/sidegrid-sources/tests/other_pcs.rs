//! Rust Panel on other PCs, against stand-ins for their gates: what each says stays its own, and so does its key.
use serde_json::{Value, json};
use sidegrid_sources::{
    Connection, OtherPcs, Recorder, SensorApi, SensorShare, State, other_pcs, start,
};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n and more";
const HEART: &str = "plugins.f3nn3x.themely.heartrate.heart.";
const LOAD: &str = "libre.cpu-total";
const FAST: Duration = Duration::from_millis(40);
const IDLE: Duration = Duration::from_millis(300);

/// Another PC.
struct Pc {
    at: String,
    key: String,
    says: Arc<Mutex<String>>,
    /// Each request, whole.
    asked: Arc<Mutex<Vec<String>>>,
    task: JoinHandle<()>,
}

impl Pc {
    async fn start(name: &str, load: i64) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let at = format!("http://{}", listener.local_addr().expect("an address"));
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
        let (own, body, all) = (key.clone(), says.clone(), asked.clone());
        let task = tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                let mut part = [0u8; 4096];
                let n = socket.read(&mut part).await.unwrap_or(0);
                let line = String::from_utf8_lossy(&part[..n]).into_owned();
                let is_in = line.contains(&format!("Bearer {own}\r\n"));
                let (status, body) = match line.starts_with("GET /api/images/acme/") {
                    _ if !is_in => (401, br#"{ "error": "pair" }"#.to_vec()),
                    true => (200, PNG.to_vec()),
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

/// Whatever a program says it has: only so many pictures are held here, and none that nobody asks for.
#[tokio::test]
async fn pictures_are_let_go_also_those_of_the_main_source() {
    let pc = Pc::start("many", 11).await;
    let covers: serde_json::Map<_, _> = (0..120)
        .map(|n| {
            let text = format!("/api/images/acme/{n}");
            let one = json!({ "name": "Cover", "text": text, "unit": "" });
            (format!("plugins.cover{n}"), one)
        })
        .collect();
    *pc.says.lock().expect("held") = json!({ "sensors": covers }).to_string();
    for front in ["sensors", "sensors-pc.many"] {
        let host = Arc::new(Recorder::new().with_setting("network.data.address", json!(pc.at)));
        host.set_connections("rust-panel", vec![pc.connection("rp")]);
        host.set_connections(other_pcs::ID, vec![pc.connection("many")]);
        let (all, one) = (format!("{front}.*"), format!("{front}.plugins.cover7"));
        host.want_only(&[&one]);
        let running = match front {
            "sensors" => start(Arc::new(SensorApi::every(FAST)), host.clone()),
            _ => {
                let source = OtherPcs::new(Arc::default()).with_limits(FAST, IDLE);
                start(Arc::new(source), host.clone())
            }
        };
        until("one", || host.pictures() == [one.clone()]).await;
        // A list asks for all of them. The one that was shown stays.
        host.want_only(&[&all]);
        until("fifty", || host.pictures().len() == 50).await;
        tokio::time::sleep(FAST * 10).await;
        assert_eq!(host.pictures().len(), 50);
        assert!(host.pictures().contains(&one));
        host.want_only(&[&one]);
        until("one again", || host.pictures() == [one.clone()]).await;
        host.want_only(&["cpu.load"]);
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
    host.set_connections(other_pcs::ID, vec![pc.connection("many")]);
    let source = OtherPcs::new(Arc::default()).with_limits(FAST, IDLE);
    let running = start(Arc::new(source), host.clone());
    until("too much", || is_stopped(&host, "many", "unreadable")).await;
    running.stop().await;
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
