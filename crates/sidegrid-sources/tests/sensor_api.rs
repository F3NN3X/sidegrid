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
    until("ok, waiting and ok again", || {
        host.states()
            .iter()
            .skip_while(|(_, s)| !matches!(s, State::Waiting))
            .any(|(_, s)| matches!(s, State::Ok { note: Some(_) }))
    })
    .await;
    running.stop().await;
    server.abort();
    // It was put right by the same answer, which is not published twice.
    assert_eq!(host.counts()["sensor-api"].1, 1);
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
