//! The sensor API source against a stand-in that plays a made-up PC, and what the source says when the API goes.
use serde_json::json;
use sidegrid_sources::{Recorder, SensorApi, State, start};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

const PC: &str = include_str!("fixtures/pc-sensors.json");

/// Answers every request with `body` and closes, and counts the requests.
async fn stand_in(body: &'static str) -> (String, Arc<AtomicUsize>, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = format!("http://{}", listener.local_addr().expect("an address"));
    let requests = Arc::new(AtomicUsize::new(0));
    let counted = requests.clone();
    let task = tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let counted = counted.clone();
            tokio::spawn(async move {
                let mut asked = [0u8; 2048];
                let _ = socket.read(&mut asked).await;
                counted.fetch_add(1, Ordering::SeqCst);
                let answer = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(answer.as_bytes()).await;
            });
        }
    });
    (address, requests, task)
}

/// Waits until `done` is true, and fails the test when it takes too long.
async fn until(what: &str, done: impl Fn() -> bool) {
    for _ in 0..250 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("{what} did not happen in five seconds");
}

#[tokio::test]
async fn a_made_up_pc_is_read_and_held_to_its_declarations() {
    let (address, requests, server) = stand_in(PC).await;
    let host = Arc::new(Recorder::new().with_setting("network.data.address", json!(address)));
    let running = start(
        Arc::new(SensorApi::every(Duration::from_millis(40))),
        host.clone(),
    );
    until("four requests", || requests.load(Ordering::SeqCst) >= 4).await;
    running.stop().await;
    server.abort();

    // Nothing was dropped for being undeclared, or for being something else than declared.
    assert_eq!(host.log(), Vec::<String>::new());
    // The same answer four times was published once.
    let (readings, calls) = host.counts()["sensor-api"];
    assert_eq!(calls, 1);
    assert!(readings > 100);
    // The three that followed said that it was still so, which starts the ages over.
    assert!(host.fresh() >= 2);

    let v = host.values();
    assert_eq!(v["cpu.load"], json!(37));
    assert_eq!(v["cpu.name"], json!("Acme Core 8"));
    assert_eq!(v["cpu.clock"], json!(4_100_000_000_i64));
    assert_eq!(v["cpu.peak"], json!(40));
    assert_eq!(v["cpu.cores"].as_array().map(Vec::len), Some(4));
    // The card, not the graphics in the processor; and its memory comes without a unit, in megabytes.
    assert_eq!(v["gpu.name"], json!("Acme Graphics X1"));
    assert_eq!(v["gpu.vram.total"], json!(8192_u64 * 1024 * 1024));
    assert_eq!(v["gpu.fan"], json!(1250));
    assert_eq!(v["mem.total"], json!(32_u64 * 1024 * 1024 * 1024));
    // Their KB/s is bytes a second, and the busiest adapter is the one that is shown.
    assert_eq!(v["net.down"], json!(125000));
    assert_eq!(v["net.name"], json!("Ethernet"));
    // Two drives with one name stay two rows, and a drive that says seventeen years has no hours.
    let drives = v["drives"].as_array().expect("drives");
    assert_eq!(drives.len(), 2);
    assert_ne!(drives[0]["name"], drives[1]["name"]);
    assert!(drives[0].get("hours").is_none());
    assert_eq!(v["drives.read"], json!(10000));
    // 0 frames a second is "not measured".
    assert_eq!(v["game.running"], json!(false));
    assert_eq!(v["game.fps"], json!(null));
    // No name is published by two sources: the sensor API leaves every name of the Windows source to it, the refresh rate too.
    assert!(
        sidegrid_sources::WINDOWS_NAMES
            .iter()
            .all(|name| !v.contains_key(*name)),
        "the sensor API publishes a name that the Windows source has"
    );

    // Every reading is described, and a unit nobody knows stays beside the number, and is listed.
    let described = host.described();
    assert!(described.values().all(|d| !d.label.is_empty()));
    assert_eq!(
        described["sensors.libre.acme-board-light"]
            .suffix
            .as_deref(),
        Some("lux")
    );
    assert_eq!(
        described["sensors.libre.acme-board-latency"].unit,
        Some("s")
    );
    assert!(
        host.states()
            .iter()
            .any(|(_, s)| matches!(s, State::Ok { note: Some(n) } if n.contains("lux")))
    );
    assert_eq!(v["sensors.libre.acme-board-latency"], json!(0.012));
}

/// What the program before had is not taken for its own, and it is no green light.
#[tokio::test]
async fn another_program_without_readings_is_told_from_the_one_before() {
    let (first, _, one) = stand_in(PC).await;
    let (second, _, two) = stand_in(r#"{ "sensors": {} }"#).await;
    let host = Arc::new(Recorder::new().with_setting("network.data.address", json!(first)));
    let api = SensorApi::every(Duration::from_millis(40));
    let running = start(Arc::new(api), host.clone());
    let last = || host.states().last().map(|(_, s)| s.clone());
    until("ok", || matches!(last(), Some(State::Ok { .. }))).await;
    assert!(!host.described().is_empty());
    host.set_setting("network.data.address", json!(second));
    until(
        "a stop",
        || matches!(last(), Some(State::Stopped { code, .. }) if code == "empty"),
    )
    .await;
    assert!(host.described().is_empty());
    // And back again, which is as at first.
    host.set_setting("network.data.address", json!(first));
    until("ok again", || matches!(last(), Some(State::Ok { .. }))).await;
    assert!(!host.described().is_empty());
    running.stop().await;
    one.abort();
    two.abort();
}

#[tokio::test]
async fn the_source_says_so_when_the_api_goes() {
    let (address, requests, server) = stand_in(PC).await;
    let host = Arc::new(Recorder::new().with_setting("network.data.address", json!(address)));
    let running = start(
        Arc::new(SensorApi::with_limits(
            Duration::from_millis(40),
            Duration::from_millis(200),
        )),
        host.clone(),
    );
    until("a request", || requests.load(Ordering::SeqCst) >= 1).await;
    server.abort();
    until("a stop", || {
        host.states()
            .iter()
            .any(|(_, s)| matches!(s, State::Stopped { .. }))
    })
    .await;
    running.stop().await;
    let stopped = host.states().into_iter().find_map(|(_, s)| match s {
        State::Stopped { code, say } => Some((code, say)),
        _ => None,
    });
    assert_eq!(stopped.map(|(code, _)| code), Some("gone".to_string()));
}

#[tokio::test]
async fn the_readings_are_back_soon_after_the_api_is() {
    let every = Duration::from_millis(40);
    // The port is held, and nothing answers at first: it is looked for until somebody does, without starting the source again.
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let at = listener.local_addr().expect("an address");
    let host = Arc::new(
        Recorder::new().with_setting("network.data.address", json!(format!("http://{at}"))),
    );
    let running = start(
        Arc::new(SensorApi::with_limits(every, Duration::from_millis(200))),
        host.clone(),
    );
    let last = || host.states().last().map(|(_, s)| s.clone());
    until("a stop", || matches!(last(), Some(State::Stopped { .. }))).await;
    // One answer, one that is dropped, and then the same answer again. The connections that were given up while nothing answered
    // wait first in the queue, and are skipped.
    let server = tokio::spawn(async move {
        let mut asked = 0;
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut request = [0u8; 2048];
            let _ = socket.read(&mut request).await;
            let mut more = [0u8; 1];
            let given_up = matches!(
                tokio::time::timeout(Duration::from_millis(10), socket.read(&mut more)).await,
                Ok(Ok(0) | Err(_))
            );
            if given_up {
                continue;
            }
            asked += 1;
            if asked == 2 {
                continue;
            }
            let answer = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{PC}",
                PC.len()
            );
            let _ = socket.write_all(answer.as_bytes()).await;
        }
    });
    // The same answer is published again: what it said may have been too old by then.
    until("the same answer twice", || {
        host.counts()
            .get("sensor-api")
            .is_some_and(|(_, calls)| *calls == 2)
    })
    .await;
    until("ok", || matches!(last(), Some(State::Ok { note: Some(_) }))).await;
    running.stop().await;
    server.abort();
}

#[tokio::test]
async fn a_redirect_is_not_followed() {
    let (other, hits, other_server) = stand_in(PC).await;
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = format!("http://{}", listener.local_addr().expect("an address"));
    let server = tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut asked = [0u8; 2048];
            let _ = socket.read(&mut asked).await;
            let answer = format!(
                "HTTP/1.1 302 Found\r\nLocation: {other}/api/sensors\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            let _ = socket.write_all(answer.as_bytes()).await;
        }
    });
    let host = Arc::new(Recorder::new().with_setting("network.data.address", json!(address)));
    let api = SensorApi::with_limits(Duration::from_millis(40), Duration::from_millis(200));
    let running = start(Arc::new(api), host.clone());
    until("a stop", || {
        host.states()
            .iter()
            .any(|(_, s)| matches!(s, State::Stopped { .. }))
    })
    .await;
    running.stop().await;
    server.abort();
    other_server.abort();
    assert_eq!(hits.load(Ordering::SeqCst), 0);
    assert!(host.values().is_empty());
}

/// Declared, and sent by nobody: each with the reason why.
const NOT_SENT: [(&str, &str); 0] = [];

/// The code that sends values, by file: without its tests and what is only said about it.
fn code() -> Vec<String> {
    fn read(folder: &std::path::Path, all: &mut Vec<String>) {
        for entry in std::fs::read_dir(folder).expect("a folder") {
            let path = entry.expect("an entry").path();
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if path.is_dir() && name != "tests" {
                read(&path, all);
            } else if name.ends_with(".rs") && !name.contains("tests") && name != "stand_in.rs" {
                let text = std::fs::read_to_string(&path).expect("a file");
                let text = text.replace("\r\n", "\n");
                let tests = text.find("#[cfg(test)]\nmod tests {").unwrap_or(text.len());
                let lines = text[..tests].lines();
                let lines = lines.filter(|line| !line.trim_start().starts_with("//"));
                all.push(lines.collect::<Vec<_>>().join("\n"));
            }
        }
    }
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut all = Vec::new();
    read(&here.join("src"), &mut all);
    read(&here.join("../sidegrid-server/src"), &mut all);
    all
}

/// Whether a file seems to write this name, whole or put together as in `"weather.{field}"`. Then what is put in has to be in the file too.
/// It reads the code and runs nothing, so a word that stands there for something else counts as well, and the fields of a list aren't looked
/// at.
fn writes(file: &str, name: &str) -> bool {
    let has = |word: &str| {
        let mut parts = file.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'));
        word == "*" || parts.any(|part| part == word)
    };
    // That somebody asks whether a value is wanted sends nothing.
    let file = file.replace("wanted(\"", "wanted(");
    file.split('"').any(|text| {
        let (own, parts): (Vec<&str>, Vec<&str>) =
            (text.split('.').collect(), name.split('.').collect());
        let is_put_in = |part: &str| part.starts_with('{') && part.ends_with('}');
        own.len() == parts.len()
            && !is_put_in(own[0])
            && own
                .iter()
                .zip(&parts)
                .all(|(a, b)| a == b || is_put_in(a) && has(b))
    })
}

/// A value that is declared and that nobody sends stays empty for ever, and a widget that shows it too.
#[tokio::test]
async fn every_value_that_is_declared_is_sent_by_somebody() {
    // The made-up PC with everything it has, and a game that starts while it is watched.
    let mut body: serde_json::Value = serde_json::from_str(PC).expect("json");
    let idle = body.to_string();
    let game = "plugins.Acme.FPS.fps.";
    for (name, reading) in [
        ("fps", json!({ "value": 144, "unit": "FPS" })),
        ("fps-low-1", json!({ "value": 90, "unit": "FPS" })),
        ("fps-low-0.1", json!({ "value": 60, "unit": "FPS" })),
        ("frametime", json!({ "value": 6.9, "unit": "ms" })),
        ("window-title", json!({ "text": "Some Game", "unit": "" })),
        ("gpu-limit", json!({ "text": "GPU bound", "unit": "" })),
        (
            "gpu-name",
            json!({ "text": "Acme Graphics X1", "unit": "" }),
        ),
        ("gpu-power-limit", json!({ "value": 300, "unit": "W" })),
        ("display-latency", json!({ "value": 21.5, "unit": "ms" })),
        ("graphics-api", json!({ "text": "Vulkan", "unit": "" })),
        (
            "game-resolution",
            json!({ "text": "1920 x 1080", "unit": "" }),
        ),
        (
            "frametime-history",
            json!({ "text": "-", "unit": "", "table": { "columns": ["ms"], "rows": [["6.90"], ["41,20 ms"]] } }),
        ),
    ] {
        body["sensors"][format!("{game}{name}")] = reading;
    }
    for engine in ["3d", "copy", "compute", "video_decode", "video_encode"] {
        body["sensors"][format!("libre.acme_graphics_x1_d3d_{engine}")] =
            json!({ "value": 12, "unit": "%" });
    }
    let volume = "plugins.drive-info-plugin.C.";
    for (name, reading) in [
        (
            "libre.acme_disk_data_read".to_string(),
            json!({ "value": 7000, "unit": "GB" }),
        ),
        (
            "libre.acme_disk_power_on_count".into(),
            json!({ "value": 812, "unit": "1" }),
        ),
        (
            format!("{volume}format"),
            json!({ "text": "NTFS", "unit": "" }),
        ),
        (
            format!("{volume}total_size"),
            json!({ "value": 1000, "unit": "GB" }),
        ),
    ] {
        body["sensors"][name] = reading;
    }
    let heart = "plugins.f3nn3x.themely.heartrate.heart.";
    for (name, reading) in [
        ("bpm", json!({ "value": 72, "unit": "bpm" })),
        ("min", json!({ "value": 58, "unit": "bpm" })),
        ("average", json!({ "value": 70, "unit": "bpm" })),
        ("max", json!({ "value": 121, "unit": "bpm" })),
        ("connected", json!({ "text": "yes", "unit": "" })),
    ] {
        body["sensors"][format!("{heart}{name}")] = reading;
    }
    let (address, requests, server) = stand_in(Box::leak(idle.into_boxed_str())).await;
    let host = Arc::new(Recorder::new().with_setting("network.data.address", json!(address)));
    let api = Arc::new(SensorApi::every(Duration::from_millis(40)));
    let running = start(api.clone(), host.clone());
    until("two requests", || requests.load(Ordering::SeqCst) >= 2).await;
    running.stop().await;
    server.abort();
    // The app that has the sensors is another one now, and what was seen before still counts.
    let (address, requests, server) = stand_in(Box::leak(body.to_string().into_boxed_str())).await;
    host.set_setting("network.data.address", json!(address));
    let running = start(api, host.clone());
    until("two requests", || requests.load(Ordering::SeqCst) >= 2).await;
    running.stop().await;
    server.abort();
    assert_eq!(host.log(), Vec::<String>::new());
    let sent = host.values();

    let (code, mut missing) = (code(), Vec::new());
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../builtin/sources");
    for source in std::fs::read_dir(folder).expect("the sources") {
        let source = source.expect("a folder");
        let text = std::fs::read_to_string(source.path().join("source.json")).expect("a source");
        let file: serde_json::Value = serde_json::from_str(&text).expect("json");
        let is_sensors = ["pc", "game", "heart"]
            .iter()
            .any(|of| source.file_name() == *of);
        for (name, def) in file["values"].as_object().into_iter().flatten() {
            // Of the sensors it is seen, field by field, and of the others it is read in the code.
            let is_seen = is_sensors && !sidegrid_sources::WINDOWS_NAMES.contains(&name.as_str());
            if !is_seen {
                if !code.iter().any(|file| writes(file, name)) {
                    missing.push(name.clone());
                }
                continue;
            }
            let one = name.replace('*', "acme-core-8");
            let value = sent.get(&one).filter(|v| !v.is_null());
            if value.is_none() {
                missing.push(name.clone());
            }
            for field in def["fields"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(f, _)| f)
            {
                let mut rows = value.and_then(|v| v.as_array()).into_iter().flatten();
                if !rows.any(|row| !row[field].is_null()) {
                    missing.push(format!("{name}.{field}"));
                }
            }
        }
    }
    missing.retain(|name| !NOT_SENT.iter().any(|(known, _)| known == name));
    assert_eq!(
        missing,
        Vec::<String>::new(),
        "declared, and sent by nobody"
    );
}
