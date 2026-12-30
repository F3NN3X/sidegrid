//! InfoPanel 2 against a stand-in that says what the examples of its spec say (`spec/examples/api`, MIT: see
//! `fixtures/infopanel-2.LICENSE`), and a made-up PC beside them.
use serde_json::{Value, json};
use sidegrid_sources::{
    Connection, Recorder, SensorApi, SensorExtra, SensorShare, Source, State, start,
};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

/// The one of the example.
const KEY: &str = "ipi_q7R2mK9xT4vB8nL1cW6zY3pF5hJ0sD2gA7eU4iO9kXw";
const DENIED: &str = r#"{"key": "infopanel:/macos/power/package", "source": "infopanel.macos", "group": "Power", "name": "Package power", "unit": "W", "status": "denied", "type": "number"}"#;
const IMAGE: &str = r#"{"key": "infopanel:/now-playing/art", "source": "infopanel.now-playing", "group": "Now Playing", "name": "Cover Art", "unit": "", "status": "live", "type": "image", "provider": "now-playing"}"#;
const IMAGE_NOW: &str = r#"{"key": "infopanel:/now-playing/art", "now": 0, "min": 0, "max": 0, "avg": 0, "unit": "", "text": "3fa9c1d2e4b5a6f7", "status": "live"}"#;
const TEXT: &str = r#"{"key": "infopanel:/mock/system/now-playing", "source": "infopanel.mock", "group": "System", "name": "Now Playing", "unit": "", "status": "live", "type": "text"}"#;
const TEXT_OLD: &str = r#"{"key": "infopanel:/mock/system/now-playing", "now": 0, "min": 0, "max": 0, "avg": 0, "unit": "", "text": "Artist - Title", "status": "stale"}"#;
const NO_DRIVER: &str = r#"{"id": "libre", "state": "limited", "reason": {"code": "noDriver", "message": "The PawnIO driver isn't installed, so the CPU's temperatures, clocks and power and the board's fans and voltages aren't read"}, "sensors": 179, "driver": {"state": "missing", "version": null, "installer": "2.2.0", "lastInstall": null}}"#;

/// What the stand-in says now, and what it was asked.
#[derive(Default)]
struct Program {
    list: Vec<Value>,
    values: Vec<Value>,
    refuses: bool,
    /// What it says of its own source. None: it gives no answer to that.
    libre: Option<Value>,
    /// It never answers to that.
    hangs: bool,
    asked: Vec<String>,
}

type Shared = Arc<Mutex<Program>>;

fn add(program: &mut Program, key: &str, name: [&str; 3], kind: &str, now: &Value) {
    let [group, name, unit] = name;
    program.list.push(json!({ "key": key, "source": "libre", "group": group, "name": name, "unit": unit, "status": "live", "type": kind }));
    program.values.push(json!({ "key": key, "now": now, "min": 0, "max": 0, "avg": 0, "unit": unit, "status": "live" }));
}

/// A PC as InfoPanel 2 tells it, with the examples.
fn pc() -> Shared {
    let mut pc = Program {
        libre: Some(json!({ "id": "libre", "state": "running" })),
        ..Program::default()
    };
    let cpu = "Acme Core 8";
    let card = "Acme Graphics X1";
    for (key, name, now) in [
        ("libre:/amdcpu/0/load/0", [cpu, "CPU Total", "%"], 37.0),
        (
            "libre:/amdcpu/0/temperature/2",
            [cpu, "Core (Tctl/Tdie)", "°C"],
            61.5,
        ),
        ("libre:/amdcpu/0/power/0", [cpu, "Package", "W"], 88.0),
        (
            "libre:/gpu-nvidia/0/temperature/0",
            [card, "GPU Core", "°C"],
            55.0,
        ),
        ("libre:/gpu-nvidia/0/load/0", [card, "GPU Core", "%"], 0.0),
        (
            "libre:/gpu-nvidia/0/smalldata/2",
            [card, "GPU Memory Total", "MB"],
            8192.0,
        ),
        (
            "libre:/nic/a/throughput/8",
            ["Ethernet", "Download Speed", "B/s"],
            125000.0,
        ),
        (
            "hwinfo:-1:9:0:1",
            ["Network", "Current DL rate", "KB/s"],
            2.0,
        ),
        ("hwinfo:-1:9:0:2", ["Memory", "Used", " MB"], 1.0),
    ] {
        // A kind that isn't known is a number.
        let kind = if key.contains("power") {
            "gauge"
        } else {
            "number"
        };
        add(&mut pc, key, name, kind, &json!(now));
    }
    let example = |text: &str| serde_json::from_str::<Value>(text).expect("an example");
    pc.list.extend([DENIED, IMAGE, TEXT].map(example));
    pc.values.extend([IMAGE_NOW, TEXT_OLD].map(example));
    Arc::new(Mutex::new(pc))
}

fn answer(program: &Shared, request: &str) -> (u16, String) {
    let mut program = program.lock().expect("held");
    let line = request.lines().next().unwrap_or_default().to_string();
    let head = |name: &str| {
        let mut lines = request.lines().filter_map(|line| line.split_once(": "));
        lines.find_map(|(key, value)| key.eq_ignore_ascii_case(name).then(|| value.to_string()))
    };
    let key = head("authorization").unwrap_or_default();
    program.asked.push(line.clone());
    // Only an address of this PC is ever asked for.
    if !head("host").is_some_and(|host| host.starts_with("127.0.0.1:")) {
        return (400, String::new());
    }
    if line.starts_with("GET /healthz ") {
        assert_eq!(key, "", "who isn't known yet gets no key");
        return (200, "ok".into());
    }
    if program.refuses || key != format!("Bearer {KEY}") {
        return (401, r#"{"title":"Unauthorized","status":401}"#.into());
    }
    let path = line.split(' ').nth(1).unwrap_or_default();
    match path {
        "/api/session" => (
            200,
            json!({ "engineVersion": "2.0.0-beta.2", "protocol": 2, "mock": false }).to_string(),
        ),
        "/api/sensors" => (200, json!(program.list).to_string()),
        "/api/sensors/values" => (200, json!(program.values).to_string()),
        "/api/sensors/sources" => match &program.libre {
            Some(libre) => (200, json!([libre]).to_string()),
            None => (500, String::new()),
        },
        _ => (404, String::new()),
    }
}

async fn serve(program: Shared) -> (u16, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let port = listener.local_addr().expect("an address").port();
    let task = tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut asked = Vec::new();
            let mut part = [0u8; 4096];
            // The body comes with the head or right behind it.
            loop {
                let n = socket.read(&mut part).await.unwrap_or(0);
                asked.extend_from_slice(&part[..n]);
                let text = String::from_utf8_lossy(&asked);
                let whole =
                    text.contains("\r\n\r\n") && (!text.starts_with("POST") || text.ends_with('}'));
                if n == 0 || whole {
                    break;
                }
            }
            let is_of_sources = asked.starts_with(b"GET /api/sensors/sources ");
            if is_of_sources && program.lock().expect("held").hangs {
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_secs(60)).await;
                    drop(socket);
                });
                continue;
            }
            let (status, body) = answer(&program, &String::from_utf8_lossy(&asked));
            let said = format!(
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = socket.write_all(said.as_bytes()).await;
        }
    });
    (port, task)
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

#[tokio::test]
async fn infopanel_2_fills_what_rust_panel_does_and_is_found_again_at_another_port() {
    let program = pc();
    let (port, server) = serve(program.clone()).await;
    let ports = Arc::new(Mutex::new(vec![(port, 1)]));
    let host = Arc::new(Recorder::new());
    host.set_connections(
        "infopanel",
        vec![Connection::new("ip", "InfoPanel 2").with_secret("key", KEY)],
    );
    let api = SensorApi::every(Duration::from_millis(40)).with_infopanel(ports.clone());
    let running = start(Arc::new(api), host.clone());
    let last = || host.states().last().map(|(_, s)| s.clone());
    let is_ok = || matches!(last(), Some(State::Ok { .. }));
    let is_stopped =
        |code: &str| matches!(last(), Some(State::Stopped { code: is, .. }) if is == code);
    until("ok", is_ok).await;

    let v = host.values();
    assert_eq!(v["cpu.name"], json!("Acme Core 8"));
    assert_eq!(
        (&v["cpu.load"], &v["cpu.temp"], &v["cpu.power"]),
        (&json!(37), &json!(61.5), &json!(88))
    );
    // 0 is a reading, and this program says bytes a second as they are and thousands as what they are.
    assert_eq!(
        (&v["gpu.name"], &v["gpu.load"]),
        (&json!("Acme Graphics X1"), &json!(0))
    );
    assert_eq!(v["gpu.vram.total"], json!(8192_u64 * 1024 * 1024));
    assert_eq!(v["net.down"], json!(125000));
    assert_eq!(v["sensors.hwinfo.current-dl-rate"], json!(2048));
    assert_eq!(v["sensors.hwinfo.used"], json!(1024 * 1024));
    // A name that a screen made with Rust Panel has.
    assert_eq!(v["sensors.libre.acme-graphics-x1-gpu-core"], json!(55));
    // Denied: it is there and empty. A picture's reference isn't for anybody, and a text that was old at once isn't shown.
    let named = |part: &str| {
        host.described()
            .into_keys()
            .filter(|name| name.contains(part))
            .collect::<Vec<_>>()
    };
    assert_eq!(v[&named("power-package")[0]], Value::Null);
    assert!(named("art").is_empty() && named("now-playing").is_empty());
    let note = match last() {
        Some(State::Ok { note }) => note.unwrap_or_default(),
        _ => String::new(),
    };
    assert!(note.contains("omitted"), "{note}");

    // The list was asked for once, whatever number of answers came. A new sensor has it asked for again.
    let lists = || {
        let program = program.lock().expect("held");
        let of = |path: &str| {
            program
                .asked
                .iter()
                .filter(|line| line.contains(path))
                .count()
        };
        (of("/api/sensors "), of("/api/sensors/values "))
    };
    until("five answers", || lists().1 >= 5).await;
    assert_eq!(lists().0, 1);
    add(
        &mut program.lock().expect("held"),
        "hwinfo:-1:9:0:3",
        ["Fans", "Pump", "RPM"],
        "number",
        &json!(900),
    );
    until("the new one", || {
        host.values().contains_key("sensors.hwinfo.pump")
    })
    .await;
    assert_eq!(lists().0, 2);

    // Another start, another port.
    // "Which one Auto means" is chosen by the name in the list, and InfoPanel calls two that are alike the same.
    {
        let mut program = program.lock().expect("held");
        for (key, [group, name, unit]) in [
            ("libre:/amdcpu/1/load/0", ["Acme Core 8", "CPU Total", "%"]),
            (
                "libre:/gpu-nvidia/1/load/0",
                ["Acme Graphics X1", "GPU Core", "%"],
            ),
            (
                "libre:/gpu-nvidia/1/temperature/0",
                ["Acme Graphics X1", "GPU Core", "°C"],
            ),
            (
                "libre:/nic/b/throughput/8",
                ["Wi-Fi", "Download Speed", "B/s"],
            ),
        ] {
            add(&mut program, key, [group, name, unit], "number", &json!(9));
        }
    }
    for (setting, list, shown) in [
        ("pc.cpu", "cpus", "cpu.name"),
        ("pc.gpu", "gpus", "gpu.name"),
        ("pc.adapter", "net.adapters", "net.name"),
    ] {
        let names = || -> Vec<Value> {
            let values = host.values();
            let rows = values[list].as_array().into_iter().flatten();
            rows.map(|row| row["name"].clone()).collect()
        };
        until(list, || names().len() == 2).await;
        assert_ne!(names()[0], names()[1], "{list}");
        for name in names() {
            host.set_setting(setting, name.clone());
            until(shown, || host.values()[shown] == name).await;
        }
    }

    // The first port is another program's by then: whatever answers there isn't asked, but for a request that was on its way.
    let asked = || program.lock().expect("held").asked.len();
    ports.lock().expect("held").clear();
    let before = asked();
    until("a stop", || is_stopped("not-running")).await;
    assert!(asked() <= before + 1, "{before} {}", asked());
    server.abort();
    let (other, server) = serve(program.clone()).await;
    *ports.lock().expect("held") = vec![(other, 2)];
    until("ok again", is_ok).await;
    program.lock().expect("held").refuses = true;
    until("refused", || is_stopped("refused")).await;

    // Taken off: it isn't asked any more.
    host.set_connections("infopanel", Vec::new());
    until("nothing", || is_stopped("not-found")).await;
    let before = program.lock().expect("held").asked.len();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(program.lock().expect("held").asked.len(), before);
    running.stop().await;
    server.abort();
    // The key is in nothing that was said.
    let all = format!(
        "{:?} {:?} {:?} {:?}",
        host.log(),
        host.states(),
        host.values(),
        host.described()
    );
    assert!(!all.contains(KEY));
    // Nor is the port, as a number of its own: a longer one can have its digits by chance.
    let port = port.to_string();
    let mut numbers = all.split(|c: char| !c.is_ascii_digit());
    assert!(!numbers.any(|number| number == port), "{port}: {all}");
}

/// Without its driver InfoPanel says 0 of the processor and the board, and that this is live. 0 degrees must never be shown.
#[tokio::test]
async fn what_takes_the_driver_is_empty_without_it() {
    let program = pc();
    {
        let mut pc = program.lock().expect("held");
        pc.values.clear();
        pc.list.clear();
        for (key, name, now) in [
            ("libre:/intelcpu/0/load/0", ["Acme", "CPU Total", "%"], 0.0),
            (
                "libre:/intelcpu/0/temperature/0",
                ["Acme", "Package", "°C"],
                0.0,
            ),
            (
                "libre:/intelcpu/0/voltage/1",
                ["Acme", "Core VID", "V"],
                1.55,
            ),
            ("libre:/lpc/chip/0/fan/0", ["Board", "Fan", "RPM"], 0.0),
            ("libre:/gpu-amd/0/fan/0", ["Card", "Fan", "RPM"], 0.0),
        ] {
            add(&mut pc, key, name, "number", &json!(now));
        }
        pc.libre = Some(json!({ "id": "libre", "state": "starting" }));
    }
    let (port, server) = serve(program.clone()).await;
    let ports = Arc::new(Mutex::new(vec![(port, 1)]));
    let host = Arc::new(Recorder::new());
    let connection = Connection::new("ip", "InfoPanel 2").with_secret("key", KEY);
    host.set_connections("infopanel", vec![connection]);
    let start = || {
        let api = SensorApi::every(Duration::from_millis(40)).with_infopanel(ports.clone());
        start(Arc::new(api), host.clone())
    };
    let now = |id: &str| host.values().get(&format!("sensors.libre.{id}")).cloned();
    let is_empty = || {
        let guarded = ["acme-package", "acme-core-vid", "board-fan"];
        guarded.iter().all(|id| now(id) == Some(Value::Null))
    };
    let running = start();
    until("the readings", || now("card-fan") == Some(json!(0))).await;
    assert!(is_empty(), "{:?}", host.values());
    assert_eq!(now("acme-cpu-total"), Some(json!(0)));

    // The same readings, once it is known that it has its driver.
    program.lock().expect("held").libre = Some(json!({ "id": "libre", "state": "running" }));
    until("all of them", || now("acme-core-vid") == Some(json!(1.55))).await;
    running.stop().await;

    let no_driver = serde_json::from_str(NO_DRIVER).expect("an example");
    program.lock().expect("held").libre = Some(no_driver);
    let running = start();
    until("none of them", is_empty).await;
    let last = || host.states().last().map(|(_, state)| state.clone());
    until(
        "a word on it, and no error",
        || matches!(last(), Some(State::Ok { note: Some(note) }) if note.contains("PawnIO")),
    )
    .await;
    running.stop().await;

    // It doesn't say how it is doing, and then it doesn't even answer to that.
    program.lock().expect("held").libre = None;
    let running = start();
    until(
        "a word on that",
        || matches!(last(), Some(State::Ok { note: Some(note) }) if note.contains("Sensor status unavailable")),
    )
    .await;
    assert!(is_empty());
    running.stop().await;
    let reads = || {
        let program = program.lock().expect("held");
        let values = |line: &&String| line.contains("/values ");
        program.asked.iter().filter(values).count()
    };
    program.lock().expect("held").hangs = true;
    let (before, since) = (reads(), std::time::Instant::now());
    let running = start();
    until("ten readings", || reads() >= before + 10).await;
    // One request waits two seconds.
    assert!(since.elapsed() < Duration::from_millis(1900));
    assert!(is_empty());
    running.stop().await;
    server.abort();
}

const HEART: &str = "plugins.f3nn3x.themely.heartrate.heart.";

/// Rust Panel with one reading that InfoPanel has too, which is another number there, and a heart rate.
async fn rust_panel(
    load: Arc<Mutex<i64>>,
    asked: Arc<Mutex<usize>>,
    app: &str,
) -> (String, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let at = format!("http://{}", listener.local_addr().expect("an address"));
    let index = json!({ "app": app, "name": app, "version": "1" }).to_string();
    let task = tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut part = [0u8; 4096];
            let n = socket.read(&mut part).await.unwrap_or(0);
            let body = if part[..n].starts_with(b"GET /api/sensors ") {
                *asked.lock().expect("held") += 1;
                let load = *load.lock().expect("held");
                let mut sensors = json!({ "libre.acme_core_8_cpu_total": { "name": "CPU Total", "value": load, "unit": "%" } });
                for entry in ["bpm", "min", "average", "max"] {
                    sensors[format!("{HEART}{entry}")] =
                        json!({ "name": "Beats", "value": 72, "unit": "bpm" });
                }
                json!({ "sensors": sensors }).to_string()
            } else {
                index.clone()
            };
            let length = body.len();
            let said = format!(
                "HTTP/1.1 200 X\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
            );
            let _ = socket.write_all(said.as_bytes()).await;
        }
    });
    (at, task)
}

/// The same name in both, with the numbers 11 and 37.
const TOTAL: &str = "libre.acme-core-8-cpu-total";
const FAST: Duration = Duration::from_millis(40);
/// So long that the main one, which is asked more often, has said something in between.
const SLOWER: Duration = Duration::from_millis(120);

#[tokio::test]
async fn each_program_has_names_of_its_own_whichever_is_the_main_one() {
    let program = pc();
    for entry in ["bpm", "min", "average", "max"] {
        // As InfoPanel has the key of the same plugin.
        let key = format!("plugin:/f3nn3x.themely.heartrate/heart/{entry}");
        let names = ["Heart", "Beats", "bpm"];
        add(
            &mut program.lock().expect("held"),
            &key,
            names,
            "number",
            &json!(72),
        );
    }
    let (port, infopanel) = serve(program.clone()).await;
    let ports = Arc::new(Mutex::new(vec![(port, 1)]));
    let (load, asked) = (Arc::new(Mutex::new(11)), Arc::new(Mutex::new(0)));
    let (at, panel) = rust_panel(load.clone(), asked.clone(), "rust-panel").await;
    let host = Arc::new(Recorder::new().with_setting("network.data.address", json!(at)));
    let connection = Connection::new("ip", "InfoPanel 2").with_secret("key", KEY);
    host.set_connections("infopanel", vec![connection]);
    host.want_only(&["cpu.load"]);
    let share = Arc::new(SensorShare::default());
    let idle = Duration::from_millis(400);
    let sources: [Arc<dyn Source>; 3] = [
        Arc::new(
            SensorApi::every(FAST)
                .with_infopanel(ports.clone())
                .sharing(&share),
        ),
        Arc::new(
            SensorExtra::rust_panel(share.clone())
                .with_limits(SLOWER, idle)
                .at(&at),
        ),
        Arc::new(
            SensorExtra::infopanel(share)
                .with_limits(SLOWER, idle)
                .with_infopanel(ports.clone()),
        ),
    ];
    let running: Vec<_> = sources.map(|source| start(source, host.clone())).into();
    let now = |front: &str| host.values().get(&format!("{front}.{TOTAL}")).cloned();
    let last = |of: &str| {
        let states = host.states().into_iter().rev();
        let mut states = states.filter(|(id, _)| id == of);
        states.next().map(|(_, state)| state)
    };
    let is_ok = |of: &str| matches!(last(of), Some(State::Ok { .. }));
    let is_stopped = |of: &str| matches!(last(of), Some(State::Stopped { .. }));
    let infopanel_asked = || program.lock().expect("held").asked.len();
    let (own_panel, own_infopanel) = ("sensors-rust-panel", "sensors-infopanel");

    // Nobody needs the other one, so it isn't asked.
    until("the main one", || now("sensors") == Some(json!(11))).await;
    tokio::time::sleep(SLOWER * 3).await;
    assert_eq!(infopanel_asked(), 0);
    assert!(
        host.values()
            .keys()
            .all(|name| !name.starts_with("sensors-"))
    );

    // Both at once, and only what is asked for.
    let (one, other) = (
        format!("{own_panel}.{TOTAL}"),
        format!("{own_infopanel}.{TOTAL}"),
    );
    host.want_only(&[&one, &other]);
    until("both", || {
        (now(own_panel), now(own_infopanel)) == (Some(json!(11)), Some(json!(37)))
    })
    .await;
    assert_eq!(now("sensors"), Some(json!(11)));
    let named = host
        .values()
        .into_keys()
        .filter(|name| name.starts_with("sensors-"));
    assert_eq!(named.count(), 2);
    // What the main one reads isn't asked for twice.
    let before = *asked.lock().expect("held");
    let mains = || host.counts()["sensor-api"].1 + host.fresh();
    let (since, start_of) = (std::time::Instant::now(), mains());
    tokio::time::sleep(SLOWER * 4).await;
    let most = since.elapsed().as_millis() / FAST.as_millis() + 1;
    assert!((*asked.lock().expect("held") - before) as u128 <= most && mains() > start_of);

    // Whichever is the main one, each name stays with its program.
    host.set_setting(
        "network.data.address",
        json!(sidegrid_sources::infopanel::PLACE),
    );
    until("the other as the main one", || {
        now("sensors") == Some(json!(37))
    })
    .await;
    *load.lock().expect("held") = 12;
    until("the new number of the first", || {
        now(own_panel) == Some(json!(12))
    })
    .await;
    assert_eq!(
        (now("sensors"), now(own_infopanel)),
        (Some(json!(37)), Some(json!(37)))
    );

    // The main one goes, and the other goes on.
    program.lock().expect("held").refuses = true;
    until("no InfoPanel", || is_stopped(own_infopanel)).await;
    *load.lock().expect("held") = 13;
    until("the other goes on", || now(own_panel) == Some(json!(13))).await;
    assert!(is_ok(own_panel));
    program.lock().expect("held").refuses = false;
    until("InfoPanel again", || is_ok(own_infopanel)).await;

    // The other way round.
    panel.abort();
    until("no Rust Panel", || is_stopped(own_panel)).await;
    let before = infopanel_asked();
    until("InfoPanel goes on", || infopanel_asked() > before + 4).await;
    assert!(is_ok(own_infopanel));

    // The rates of a heart are nowhere but in what is private.
    host.want_only(&["sensors-rust-panel.*", "sensors-infopanel.*", "sensors.*"]);
    until("all of them", || {
        host.values()
            .keys()
            .filter(|name| name.starts_with(own_infopanel))
            .count()
            > 5
    })
    .await;
    for name in host
        .values()
        .into_keys()
        .chain(host.described().into_keys())
    {
        assert!(
            !name.starts_with("sensors") || !name.contains("heart"),
            "{name}"
        );
    }
    let labels = host.described().into_values().map(|one| one.label);
    assert!(labels.into_iter().all(|label| !label.contains("Beats")));

    // Nobody asks for it by its name any more, nor for the main one.
    host.set_setting("network.data.address", json!(at));
    host.want_only(&["cpu.load"]);
    until("a rest", || last(own_infopanel) == Some(State::Waiting)).await;
    let before = infopanel_asked();
    tokio::time::sleep(SLOWER * 3).await;
    assert_eq!(infopanel_asked(), before);
    // Nor is it there to be chosen.
    let is_own = |name: &String| name.starts_with(own_infopanel);
    assert!(!host.described().keys().any(is_own));
    for one in running {
        one.stop().await;
    }
    infopanel.abort();
    let said = format!("{:?} {:?}", host.states(), host.log());
    assert!(!said.contains(KEY) && !said.contains("127.0.0.1"), "{said}");
}

#[tokio::test]
async fn a_test_build_of_infopanel_is_no_rust_panel() {
    let (load, asked) = (Arc::new(Mutex::new(11)), Arc::new(Mutex::new(0)));
    let (at, panel) = rust_panel(load, asked.clone(), "InfoPanel").await;
    let host =
        Arc::new(Recorder::new().with_setting("network.data.address", json!("http://127.0.0.1:1")));
    let extra = SensorExtra::rust_panel(Arc::default())
        .with_limits(FAST, FAST)
        .at(&at);
    let running = start(Arc::new(extra), host.clone());
    until("a word on that", || {
        matches!(host.states().last(), Some((_, State::Stopped { .. })))
    })
    .await;
    running.stop().await;
    panel.abort();
    assert_eq!(*asked.lock().expect("held"), 0);
}

#[tokio::test]
async fn a_key_that_was_refused_stays_refused_when_nobody_asks_any_more() {
    let program = pc();
    program.lock().expect("held").refuses = true;
    let (port, server) = serve(program).await;
    let (at, panel) = rust_panel(Arc::default(), Arc::default(), "rust-panel").await;
    let host = Arc::new(Recorder::new().with_setting("network.data.address", json!(at)));
    let connection = Connection::new("ip", "InfoPanel 2").with_secret("key", KEY);
    host.set_connections("infopanel", vec![connection]);
    host.want_only(&["cpu.load"]);
    let share = Arc::new(SensorShare::default());
    let main = SensorApi::every(FAST).sharing(&share);
    let main = start(Arc::new(main), host.clone());
    until("the main one", || host.values().contains_key("cpu.load")).await;
    let ports = Arc::new(Mutex::new(vec![(port, 1)]));
    let extra = SensorExtra::infopanel(share).with_limits(FAST, SLOWER);
    let extra = start(Arc::new(extra.with_infopanel(ports)), host.clone());
    let is_refused = || {
        let last = host.connection_states().pop();
        matches!(last, Some((_, State::Stopped { code, .. })) if code == "refused")
    };
    host.want_only(&["sensors-infopanel.*"]);
    until("a word on the key", is_refused).await;
    host.want_only(&["cpu.load"]);
    until("a rest", || {
        host.states().last() == Some(&("sensors-infopanel".into(), State::Waiting))
    })
    .await;
    assert!(is_refused());
    extra.stop().await;
    main.stop().await;
    panel.abort();
    server.abort();
}

/// It is there, so nobody is told to start it.
#[tokio::test]
async fn an_answer_that_is_too_large_is_said_to_be_that() {
    for is_main in [true, false] {
        let program = pc();
        let (port, server) = serve(program.clone()).await;
        let host = Arc::new(Recorder::new());
        let connection = Connection::new("ip", "InfoPanel 2").with_secret("key", KEY);
        host.set_connections("infopanel", vec![connection]);
        let ports = Arc::new(Mutex::new(vec![(port, 1)]));
        let running = if is_main {
            let main = SensorApi::every(FAST).with_infopanel(ports);
            start(Arc::new(main), host.clone())
        } else {
            let own = SensorExtra::infopanel(Arc::default()).with_limits(FAST, SLOWER);
            start(Arc::new(own.with_infopanel(ports)), host.clone())
        };
        let last = || host.states().pop().map(|(_, state)| state);
        until("well", || matches!(last(), Some(State::Ok { .. }))).await;
        let much = json!({ "key": "libre:/x", "text": " ".repeat(5 << 20) });
        program.lock().expect("held").values.push(much);
        let is_large = |line: &str| {
            line.contains("InfoPanel 2 sends more than Sidegrid can read (4 MB). Turn off some")
        };
        let is_said = |state: Option<State>| matches!(state, Some(State::Stopped { code, say }) if code == "too-large" && is_large(&say));
        until("too much", || is_said(last())).await;
        until("at its connection too", || {
            is_said(host.connection_states().pop().map(|(_, state)| state))
        })
        .await;
        tokio::time::sleep(FAST * 10).await;
        running.stop().await;
        server.abort();
        assert_eq!(host.log().iter().filter(|line| is_large(line)).count(), 1);
    }
}

/// With Auto-detect the main one can have ended, and be started again only later.
#[tokio::test]
async fn both_are_read_while_there_is_no_main_one() {
    let (port, server) = serve(pc()).await;
    let load = Arc::new(Mutex::new(11));
    let (at, panel) = rust_panel(load, Arc::default(), "rust-panel").await;
    let host = Arc::new(Recorder::new());
    let connection = Connection::new("ip", "InfoPanel 2").with_secret("key", KEY);
    host.set_connections("infopanel", vec![connection]);
    let share = Arc::new(SensorShare::default());
    let ports = Arc::new(Mutex::new(vec![(port, 1)]));
    let one = SensorExtra::rust_panel(share.clone()).with_limits(FAST, FAST);
    let other = SensorExtra::infopanel(share).with_limits(FAST, FAST);
    let running = [
        start(Arc::new(one.at(&at)), host.clone()),
        start(Arc::new(other.with_infopanel(ports)), host.clone()),
    ];
    let now = |front: &str| host.values().get(&format!("{front}.{TOTAL}")).cloned();
    until("both", || {
        now("sensors-rust-panel") == Some(json!(11)) && now("sensors-infopanel") == Some(json!(37))
    })
    .await;
    for one in running {
        one.stop().await;
    }
    panel.abort();
    server.abort();
}
