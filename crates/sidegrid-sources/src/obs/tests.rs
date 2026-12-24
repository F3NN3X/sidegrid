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
