//! Against a made-up Meld Studio on a port of its own.
use super::*;
use crate::onair::link::RETRY;
use crate::{Connection, Recorder, Running, start};
use futures_util::SinkExt;
use tokio::net::TcpListener;
use tokio::time::timeout;

const DESK: &str = "05731BDA0C5DE934359C8F7F24CE6C1B";
const PHONE: &str = "9DA5A633182EB0C0804E671B26A1B581";
const MIC: &str = "D4D3457F8AF5D1F5381A903A8C43BE27";

fn items(muted: bool) -> Value {
    json!({ "items": {
        PHONE: { "type": "scene", "index": 1, "name": "Desk", "current": false, "vertical": true },
        DESK: { "type": "scene", "index": 0, "name": "Desk", "current": true, "vertical": false },
        MIC: { "type": "track", "name": "Voice", "muted": muted, "monitoring": false },
        "0B": { "type": "track", "name": "Voice", "muted": !muted, "parent": DESK },
        "0C": { "type": "layer", "name": "Voice", "parent": DESK },
        "0D": "nonsense"
    }})
}

fn object(is_streaming: bool) -> Value {
    json!({
        "properties": [
            [1, "version", [], 3],
            [2, "isStreaming", [1, 5], is_streaming],
            [3, "isRecording", [1, 6], false],
            [4, "session", [1, 7], items(false)]
        ],
        "methods": [["showScene(QString)", 10], ["showScene", 10], ["toggleMute", 11], ["toggleRecord", 12],
            ["toggleStream", 13], ["sendCommandWithArgs", 14], ["sendCommand", 15], ["registerTrackObserver", 16]],
        "signals": [["gainUpdated(QString,double,bool)", 8]]
    })
}

/// Lets it in, and says what there is.
async fn greet(listener: &TcpListener, is_streaming: bool) -> Socket {
    let (tcp, _) = listener.accept().await.unwrap();
    let mut socket = tokio_tungstenite::accept_async(tcp).await.unwrap();
    assert_eq!(
        receive(&mut socket).await.unwrap(),
        json!({ "type": 3, "id": 1 })
    );
    let said = json!({ "type": 10, "id": 1, "data": { "meld": object(is_streaming) } });
    send(&mut socket, said).await.unwrap();
    assert_eq!(receive(&mut socket).await.unwrap(), json!({ "type": 4 }));
    socket
}

/// Says that these are others now, and hears that it was read.
async fn change(socket: &mut Socket, properties: Value) {
    let data = json!([{ "object": "meld", "signals": {}, "properties": properties }]);
    send(socket, json!({ "type": 2, "data": data }))
        .await
        .unwrap();
    assert_eq!(receive(socket).await.unwrap(), json!({ "type": 4 }));
}

async fn begin() -> (TcpListener, Arc<Recorder>, Running) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let recorder = Arc::new(Recorder::new());
    recorder.want_only(&["meld.state"]);
    let address = format!("http://{}", listener.local_addr().unwrap());
    let connection = Connection::new("one", "Meld Studio").with_address(&address);
    recorder.set_connections("meld", vec![connection.with_field("mic", "Voice")]);
    let running = start(Arc::new(Meld::default()), recorder.clone());
    (listener, recorder, running)
}

async fn until(recorder: &Recorder, name: &str, is_it: impl Fn(&Value) -> bool) {
    while !recorder.values().get(name).is_some_and(&is_it) {
        tokio::task::yield_now().await;
    }
}

fn ask(running: &Running, name: &str, with: Value) {
    let name = name.to_string();
    assert!(running.command(Command { name, with }));
}

/// The method that is called, by its number, and with what.
async fn called(socket: &mut Socket) -> (Value, Value) {
    let said = receive(socket).await.unwrap();
    assert_eq!(
        (&said["type"], &said["object"]),
        (&json!(6), &json!("meld"))
    );
    (said["method"].clone(), said["args"].clone())
}

#[tokio::test]
async fn it_reads_what_there_is_and_what_changes_and_does_what_is_asked() {
    timeout(Duration::from_secs(20), async {
        let (listener, recorder, running) = begin().await;
        let mut socket = greet(&listener, false).await;
        until(&recorder, "meld.connected", |v| *v == true).await;
        let values = recorder.values();
        let rows = json!([
            { "id": DESK, "name": "Desk", "state": "on" },
            { "id": PHONE, "name": "Desk (vertical)", "state": "off" }
        ]);
        assert_eq!(values["meld.scenes"], rows);
        assert_eq!(
            (&values["meld.state"], &values["meld.muted"]),
            (&json!("off"), &json!(false))
        );

        change(&mut socket, json!({ "2": true, "4": items(true) })).await;
        until(&recorder, "meld.since", Value::is_i64).await;
        until(&recorder, "meld.muted", |v| *v == true).await;
        assert_eq!(recorder.values()["meld.state"], "live");

        for (scene, id) in [(PHONE, PHONE), ("Desk", DESK), ("Desk (vertical)", PHONE)] {
            ask(&running, "meld.scene", json!({ "scene": scene }));
            assert_eq!(called(&mut socket).await, (json!(10), json!([id])));
        }
        // One that isn't there is nothing to send.
        ask(&running, "meld.scene", json!({ "scene": "Attic" }));
        for (name, sent) in [
            ("meld.mic", (json!(11), json!([MIC]))),
            ("meld.record", (json!(12), json!([]))),
            ("meld.stream", (json!(13), json!([]))),
            ("meld.replay", (json!(15), json!(["meld.recordClip"]))),
            ("meld.screenshot", (json!(15), json!(["meld.screenshot"]))),
        ] {
            ask(&running, name, Value::Null);
            assert_eq!(called(&mut socket).await, sent, "{name}");
        }

        // How far the fader is up is asked for only once somebody looks.
        recorder.want_only(&["meld.level"]);
        let listen = json!({ "type": 7, "object": "meld", "signal": 8 });
        assert_eq!(receive(&mut socket).await.unwrap(), listen);
        assert_eq!(
            called(&mut socket).await,
            (json!(16), json!(["sidegrid", MIC]))
        );
        let gain = json!({ "type": 1, "object": "meld", "signal": 8, "args": [MIC, 0.5, false] });
        send(&mut socket, gain).await.unwrap();
        until(&recorder, "meld.level", |v| *v == 50.0).await;

        // Words and numbers that mean nothing are nothing, and never a guess.
        change(
            &mut socket,
            json!({ "2": "yes", "4": [1], "99": true, "x": null }),
        )
        .await;
        until(&recorder, "meld.streaming", Value::is_null).await;
        let values = recorder.values();
        assert_eq!(
            (&values["meld.state"], &values["meld.scenes"]),
            (&json!("off"), &json!([]))
        );
        assert!(values["meld.since"].is_null() && values["meld.muted"].is_null());
        assert!(recorder.log().is_empty(), "{:?}", recorder.log());
        running.stop().await;
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn it_goes_and_comes_back_and_nothing_asked_in_between_goes_on_air() {
    timeout(Duration::from_secs(20), async {
        let (listener, recorder, running) = begin().await;
        let mut socket = greet(&listener, false).await;
        change(&mut socket, json!({ "2": true })).await;
        until(&recorder, "meld.since", Value::is_i64).await;
        // What can't be read ends it, as when it goes.
        socket.send(Message::text("{ nonsense")).await.unwrap();
        until(&recorder, "meld.connected", |v| *v == false).await;
        assert!(recorder.values()["meld.scenes"].is_null());
        ask(&running, "meld.stream", Value::Null);

        // Something else that listens there is no Meld Studio.
        let (tcp, _) = listener.accept().await.unwrap();
        let mut other = tokio_tungstenite::accept_async(tcp).await.unwrap();
        ask(&running, "meld.stream", Value::Null);
        send(&mut other, json!({ "type": 10, "id": 1, "data": [] }))
            .await
            .unwrap();
        ask(&running, "meld.stream", Value::Null);

        let mut socket = greet(&listener, true).await;
        until(&recorder, "meld.connected", |v| *v == true).await;
        // It was on air already, and nobody saw since when.
        let values = recorder.values();
        assert_eq!(values["meld.state"], "live");
        assert!(values["meld.since"].is_null());
        // The first that it hears is what is asked now.
        ask(&running, "meld.record", Value::Null);
        assert_eq!(called(&mut socket).await.0, 12);
        assert!(timeout(RETRY, receive(&mut socket)).await.is_err());
        // A crash would be in the log, and the source started again.
        assert!(recorder.log().is_empty(), "{:?}", recorder.log());
        running.stop().await;
    })
    .await
    .unwrap();
}

#[test]
fn a_track_that_is_no_track_any_more_is_left_alone() {
    let mut live = Live::begin(&json!([[4, "session", [], { "items": { MIC: "nonsense" } }]]));
    live.gain(&json!([MIC, 0.5, true]), Some(MIC));
    assert_eq!(live.level, Some(50.0));
}

#[test]
fn what_was_asked_is_kept_until_it_is_said_or_asked_for_anew() {
    let ago = |seconds| {
        let at = Instant::now() - Duration::from_secs(seconds);
        Turned(HashMap::from([(STREAM, (true, at))]))
    };
    // Slow to go live: one more would end it again.
    let late = ago(10);
    assert!(late.turns(STREAM, Some(false), Some(true)).is_err());
    assert!(!late.is_late() && ago(31).is_late());
}

#[tokio::test]
async fn what_this_meld_studio_does_not_have_is_never_taken_for_done() {
    timeout(Duration::from_secs(20), async {
        let (listener, recorder, running) = begin().await;
        let (tcp, _) = listener.accept().await.unwrap();
        let mut socket = tokio_tungstenite::accept_async(tcp).await.unwrap();
        receive(&mut socket).await.unwrap();
        let mut object = object(false);
        object["methods"] = json!([]);
        let said = json!({ "type": 10, "id": 1, "data": { "meld": object } });
        send(&mut socket, said).await.unwrap();
        until(&recorder, "meld.connected", |v| *v == true).await;
        for _ in 0..2 {
            let command = Command {
                name: "meld.mic".into(),
                with: json!({ "on": true }),
            };
            let hears = running.asks().ask(command).unwrap().unwrap();
            assert!(hears.await.unwrap().is_err());
        }
        running.stop().await;
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn told_to_be_on_it_is_turned_over_once_and_never_when_nobody_knows_what_it_is() {
    timeout(Duration::from_secs(20), async {
        let (listener, recorder, running) = begin().await;
        let mut socket = greet(&listener, false).await;
        until(&recorder, "meld.connected", |v| *v == true).await;
        let ask = |name: &str, on: bool| {
            let (name, with) = (name.to_string(), json!({ "on": on }));
            running.asks().ask(Command { name, with }).unwrap().unwrap()
        };
        // Twice before Meld Studio has said that it is muted now. The second would unmute it.
        assert_eq!(ask("meld.mic", true).await.unwrap(), Ok(()));
        assert_eq!(ask("meld.mic", true).await.unwrap(), Ok(()));
        assert_eq!(ask("meld.stream", false).await.unwrap(), Ok(()));
        assert_eq!(called(&mut socket).await, (json!(11), json!([MIC])));

        change(&mut socket, json!({ "2": "yes" })).await;
        until(&recorder, "meld.streaming", Value::is_null).await;
        assert!(ask("meld.stream", true).await.unwrap().is_err());
        // Nothing of the three went out: this is what comes next.
        ask("meld.record", true).await.unwrap().unwrap();
        assert_eq!(called(&mut socket).await.0, 12);
        // Until it says that it records, nobody knows what one more would do.
        assert!(ask("meld.record", true).await.unwrap().is_err());
        assert!(ask("meld.record", false).await.unwrap().is_err());
        change(&mut socket, json!({ "3": true })).await;
        until(&recorder, "meld.recording", |v| *v == true).await;
        assert_eq!(ask("meld.record", true).await.unwrap(), Ok(()));
        // Somebody ends it in Meld Studio itself: what was asked before says nothing any more.
        change(&mut socket, json!({ "3": false })).await;
        until(&recorder, "meld.recording", |v| *v == false).await;
        ask("meld.record", true).await.unwrap().unwrap();
        assert_eq!(called(&mut socket).await.0, 12);
        running.stop().await;
    })
    .await
    .unwrap();
}
