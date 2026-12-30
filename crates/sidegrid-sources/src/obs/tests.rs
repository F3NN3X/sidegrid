use super::*;
use crate::onair::link::{RETRY, socket_url};
use crate::reading::State;
use crate::{Recorder, start};
use futures_util::SinkExt;
use tokio::net::TcpListener;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, frame::coding::CloseCode};

async fn hello(listener: &TcpListener) -> (Socket, Value) {
    let (tcp, _) = listener.accept().await.unwrap();
    let mut socket = tokio_tungstenite::accept_async(tcp).await.unwrap();
    send(
        &mut socket,
        json!({"op":0,"d":{"authentication":{"salt":"salt","challenge":"challenge"}}}),
    )
    .await
    .unwrap();
    let identify = receive(&mut socket).await.unwrap();
    assert_eq!(identify["op"], 1);
    (socket, identify["d"]["authentication"].clone())
}

async fn ready(listener: &TcpListener) -> Socket {
    let (mut socket, answer) = hello(listener).await;
    assert_eq!(answer, auth("correct", "salt", "challenge"));
    send(&mut socket, json!({"op":2,"d":{"negotiatedRpcVersion":1}}))
        .await
        .unwrap();
    for expected in [
        "GetStreamStatus",
        "GetRecordStatus",
        "GetSceneList",
        "GetReplayBufferStatus",
    ] {
        assert_eq!(
            receive(&mut socket).await.unwrap()["d"]["requestType"],
            expected
        );
    }
    socket
}

async fn until(mut done: impl FnMut() -> bool) {
    while !done() {
        tokio::task::yield_now().await;
    }
}

#[tokio::test]
async fn wrong_password_scene_and_no_stream_replay_after_a_lost_reply() {
    timeout(Duration::from_secs(10), exercise()).await.unwrap();
}

async fn exercise() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let recorder = Arc::new(Recorder::new());
    let configure = |password: &str, id: &str| {
        recorder.set_connections(
            "obs",
            vec![
                Connection::new(id, "OBS")
                    .with_address(&format!("ws://{}", listener.local_addr().unwrap()))
                    .with_secret("password", password),
            ],
        );
    };
    configure("wrong", "one");
    let running = start(Arc::new(Obs::default()), recorder.clone());
    let (mut socket, answer) = hello(&listener).await;
    assert_ne!(answer, auth("correct", "salt", "challenge"));
    // OBS says so with a close code, and then the password is not tried again until it changes.
    socket
        .send(Message::Close(Some(CloseFrame {
            code: CloseCode::from(4009),
            reason: "Authentication failed.".into(),
        })))
        .await
        .unwrap();
    until(|| matches!(recorder.states().last(), Some((_, State::Stopped { .. })))).await;
    assert!(
        timeout(RETRY * 3, listener.accept()).await.is_err(),
        "the wrong password was tried again"
    );
    assert!(matches!(
        recorder.states().last(),
        Some((_, State::Stopped { .. }))
    ));
    configure("correct", "one");
    let mut socket = ready(&listener).await;
    let scene_list = json!({
        "op": 7,
        "d": {
            "requestStatus": {"result":true},
            "requestId":"GetSceneList",
            "responseData":{
                "currentProgramSceneName":"Desk",
                "scenes":[{"sceneName":"Desk","sceneUuid":"abc"}]
            }
        }
    });
    send(&mut socket, scene_list).await.unwrap();
    until(|| {
        recorder
            .values()
            .get("obs.scenes")
            .is_some_and(|v| v[0]["state"] == "on")
    })
    .await;
    let scene = || Command {
        name: "obs.scene".into(),
        with: json!({"scene":"Desk"}),
    };
    assert!(running.command(scene()));
    assert_eq!(
        receive(&mut socket).await.unwrap()["d"]["requestData"]["sceneUuid"],
        "abc"
    );
    let toggle = || Command {
        name: "obs.stream".into(),
        with: Value::Null,
    };
    assert!(running.command(toggle()));
    assert_eq!(
        receive(&mut socket).await.unwrap()["d"]["requestType"],
        "ToggleStream"
    );
    drop(socket);
    until(|| recorder.values()["obs.connected"] == false).await;
    assert!(running.command(toggle()));
    configure("correct", "two");
    let mut socket = ready(&listener).await;
    assert!(running.command(Command {
        name: "obs.replay".into(),
        with: Value::Null
    }));
    assert_eq!(
        receive(&mut socket).await.unwrap()["d"]["requestType"],
        "SaveReplayBuffer"
    );
    assert!(recorder.log().is_empty());
    running.stop().await;
}

#[test]
fn a_counter_that_began_anew_and_a_microphone_that_is_gone_say_nothing() {
    let mut live = live::Live::default();
    let mut rate = |time: Value, bytes: Value| {
        let data = json!({"outputActive":true,"outputDuration":time,"outputBytes":bytes});
        live.reply(&json!({"requestId":"GetStreamStatus","responseData":data}));
        let all = live.readings(true);
        let rate = all.into_iter().find(|one| one.name == "obs.bitrate");
        rate.unwrap().value
    };
    assert!(rate(json!(1000), json!(500_000)).is_null());
    assert_eq!(rate(json!(2000), json!(1_000_000)), 4_000_000.0);
    // The same moment told twice is no new one.
    assert_eq!(rate(json!(2000), json!(1_000_000)), 4_000_000.0);
    assert!(rate(json!(100), json!(2000)).is_null());
    assert_eq!(rate(json!(1100), json!(127_000)), 1_000_000.0);
    assert!(rate(Value::Null, Value::Null).is_null());
    assert!(rate(json!(2100), json!(252_000)).is_null());

    let row =
        |name: &str, peak: f64| json!({"inputName":name,"inputLevelsMul":[[0.0, peak, peak]]});
    live.meter(&json!([row("Desktop", 0.5)]), "Mic");
    assert_eq!(live.heard, None);
    // Silence is something that was measured.
    live.meter(&json!([row("Desktop", 0.5), row("Mic", 0.0)]), "Mic");
    assert_eq!(live.heard, Some(0.0));
}

#[test]
fn a_saved_address_is_http_and_ws_is_allowed_too() {
    let to = |a: &str| socket_url(Which::Obs, a).map(|u| u.to_string());
    assert_eq!(
        to("http://127.0.0.1:4455"),
        Ok("ws://127.0.0.1:4455/".into())
    );
    assert_eq!(to("ws://127.0.0.1:4455"), Ok("ws://127.0.0.1:4455/".into()));
    assert_eq!(to("http://studio.lan"), Ok("ws://studio.lan/".into()));
    // https and wss would need TLS, which this client does not have; it says what it needs, and nothing else is let in.
    for secure in ["https://studio.lan", "wss://studio.lan"] {
        assert_eq!(to(secure), Err("OBS needs an http:// or ws:// address."));
    }
    for bad in ["ftp://x", "http://user:pass@x", "http://x/#f", "nonsense"] {
        assert!(to(bad).is_err(), "{bad}");
    }
}

#[tokio::test]
async fn a_connection_lost_on_the_way_is_not_running_and_is_tried_again() {
    timeout(Duration::from_secs(10), async {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let recorder = Arc::new(Recorder::new());
        recorder.set_connections(
            "obs",
            vec![
                Connection::new("one", "OBS")
                    .with_address(&format!("http://{}", listener.local_addr().unwrap()))
                    .with_secret("password", "correct"),
            ],
        );
        let running = start(Arc::new(Obs::default()), recorder.clone());
        let (socket, _) = hello(&listener).await;
        drop(socket);
        until(|| {
            recorder
                .values()
                .get("obs.connected")
                .is_some_and(|v| *v == false)
        })
        .await;
        // It asks again, and this time the sign-in goes through.
        let _ready = ready(&listener).await;
        // Never said to be stopped on the way.
        assert!(
            recorder
                .states()
                .iter()
                .all(|(_, state)| !matches!(state, State::Stopped { .. }))
        );
        running.stop().await;
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn a_recording_beside_a_stream_says_when_it_began() {
    timeout(Duration::from_secs(10), async {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let recorder = Arc::new(Recorder::new());
        let address = format!("ws://{}", listener.local_addr().unwrap());
        let connection = Connection::new("one", "OBS").with_address(&address);
        recorder.set_connections("obs", vec![connection.with_secret("password", "correct")]);
        let running = start(Arc::new(Obs::default()), recorder.clone());
        let mut socket = ready(&listener).await;
        for (id, duration) in [("GetStreamStatus", 60_000), ("GetRecordStatus", 5_000)] {
            let data = json!({"outputActive":true,"outputDuration":duration});
            let reply = json!({"op":7,"d":{"requestStatus":{"result":true},"requestId":id,"responseData":data}});
            send(&mut socket, reply).await.unwrap();
        }
        until(|| recorder.values().get("obs.recording-since").is_some_and(|v| v.is_i64())).await;
        let values = recorder.values();
        assert!(values["obs.recording-since"].as_i64() > values["obs.since"].as_i64());
        running.stop().await;
    })
    .await
    .unwrap();
}

/// The next thing it was told to do. What it is only asked now and then is passed over.
async fn next_done(socket: &mut Socket) -> Value {
    loop {
        let said = receive(socket).await.unwrap()["d"].take();
        if said["requestId"]
            .as_str()
            .is_some_and(|id| id.starts_with("do-"))
        {
            return said;
        }
    }
}

#[tokio::test]
async fn told_to_be_on_or_off_it_never_turns_the_other_way_and_says_what_was_refused() {
    timeout(Duration::from_secs(10), async {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let recorder = Arc::new(Recorder::new());
        let address = format!("ws://{}", listener.local_addr().unwrap());
        let connection = Connection::new("one", "OBS").with_address(&address);
        recorder.set_connections("obs", vec![connection.with_secret("password", "correct")]);
        let running = start(Arc::new(Obs::default()), recorder.clone());
        let mut socket = ready(&listener).await;
        let ask = |name: &str, on: bool| {
            let (name, with) = (name.to_string(), json!({ "on": on }));
            running.asks().ask(Command { name, with }).unwrap().unwrap()
        };
        // It is off, and nobody has said so yet: what is asked is still what was meant.
        let hears = ask("obs.record", true);
        let asked = next_done(&mut socket).await;
        assert_eq!(asked["requestType"], "StartRecord");
        let reply = |code: u64, id: &Value| json!({"op":7,"d":{"requestStatus":{"result":code == 100,"code":code},"requestId":id}});
        send(&mut socket, reply(600, &asked["requestId"])).await.unwrap();
        assert_eq!(hears.await.unwrap(), Err("OBS refused this.".into()));

        let data = json!({"outputActive":false});
        let status = json!({"op":7,"d":{"requestStatus":{"result":true},"requestId":"GetStreamStatus","responseData":data}});
        send(&mut socket, status).await.unwrap();
        until(|| recorder.values().get("obs.streaming").is_some_and(|v| *v == false)).await;
        // Each is sent, whatever OBS said last: a stream that was just started isn't live yet, and has to be stopped all the same.
        for (name, on, sent, code, is_done) in [
            ("obs.stream", true, "StartStream", 100, true),
            // OBS calls it not running until it is live, which it would still become.
            ("obs.stream", false, "StopStream", 501, false),
            ("obs.stream", false, "StopStream", 100, true),
            ("obs.stream", false, "StopStream", 501, true),
            // It was so already.
            ("obs.record", true, "StartRecord", 500, true),
            ("obs.pause", true, "PauseRecord", 502, true),
            ("obs.pause", true, "PauseRecord", 501, false),
            ("obs.pause", false, "ResumeRecord", 503, true),
        ] {
            let hears = ask(name, on);
            let asked = next_done(&mut socket).await;
            assert_eq!(asked["requestType"], sent);
            send(&mut socket, reply(code, &asked["requestId"])).await.unwrap();
            assert_eq!(hears.await.unwrap().is_ok(), is_done, "{sent} {code}");
        }
        // Somebody else starts it: a toggle, a hotkey or OBS itself.
        for (state, is_done) in [("STARTING", false), ("STOPPED", true)] {
            let state = format!("OBS_WEBSOCKET_OUTPUT_{state}");
            let data = json!({"outputActive":false,"outputState":state});
            let event = json!({"op":5,"d":{"eventType":"StreamStateChanged","eventData":data}});
            send(&mut socket, event).await.unwrap();
            let hears = ask("obs.stream", false);
            let asked = next_done(&mut socket).await;
            send(&mut socket, reply(501, &asked["requestId"])).await.unwrap();
            assert_eq!(hears.await.unwrap().is_ok(), is_done, "{state}");
        }
        assert!(ask("obs.mic", true).await.unwrap().is_err(), "none was chosen");
        running.stop().await;
    })
    .await
    .unwrap();
}
