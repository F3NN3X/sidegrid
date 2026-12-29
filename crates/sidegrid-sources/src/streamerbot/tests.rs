//! Against a stand-in on 127.0.0.1, never a real one.
use super::*;
use crate::{Recorder, start};
use std::sync::Arc;
use tokio::net::TcpListener;

const ONE: &str = "47da7c2c-1b7e-4ee7-9bbf-306bf18ff1b8";
const TWO: &str = "a0ff6f91-a51e-4b7d-948b-5e03ff4a82f0";

/// Lets somebody in, and says what they answered to the challenge.
async fn hello(listener: &TcpListener, asks: Value) -> Socket {
    let (tcp, _) = listener.accept().await.expect("somebody");
    let mut socket = tokio_tungstenite::accept_async(tcp)
        .await
        .expect("a socket");
    let hello = json!({ "request": "Hello", "info": { "name": "x" }, "authentication": asks });
    send(&mut socket, hello).await.expect("said");
    socket
}

async fn until(what: &str, done: impl Fn() -> bool) {
    for _ in 0..500 {
        if done() {
            return;
        }
        sleep(Duration::from_millis(10)).await;
    }
    panic!("{what}");
}

#[tokio::test]
async fn it_runs_only_an_action_that_is_there_and_only_for_who_knows_the_password() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = format!("http://{}", listener.local_addr().expect("one"));
    let host = Arc::new(Recorder::new());
    let connect = |id: &str, password: &str| {
        let own = Connection::new(id, "Streamer.bot").with_address(&address);
        let own = own.with_secret("password", password);
        host.set_connections("streamerbot", vec![own]);
    };
    let state = |id: &str| {
        let all = host.connection_states();
        let last = all.iter().rfind(|(of, _)| of == id);
        format!("{last:?}")
    };
    host.set_setting(ON, json!(true));
    let running = start(Arc::new(StreamerBot), host.clone());
    let asks = json!({ "salt": "salt", "challenge": "challenge" });

    // Another program at the port doesn't get to hear what the buttons do.
    connect("open", "secret");
    let _open = hello(&listener, Value::Null).await;
    until("refused", || {
        state("open").contains("doesn't ask for a password")
    })
    .await;

    connect("own", "secret");
    let mut socket = hello(&listener, asks).await;
    let said = receive(&mut socket).await.expect("an answer");
    assert_eq!(said["request"], "Authenticate");
    assert_eq!(said["authentication"], auth("secret", "salt", "challenge"));
    assert!(!said.to_string().contains("secret"));
    send(&mut socket, json!({ "status": "ok", "id": said["id"] }))
        .await
        .expect("said");
    let said = receive(&mut socket).await.expect("asked");
    assert_eq!(said["request"], "GetActions");
    let actions = json!([
        { "id": ONE, "name": "Wave \u{202e}hello", "group": "None", "enabled": true },
        { "id": TWO, "name": "Off", "group": "x", "enabled": false }, { "id": "../x", "name": "Odd", "enabled": true }
    ]);
    let list = json!({ "id": said["id"], "status": "ok", "count": 3, "actions": actions });
    send(&mut socket, list).await.expect("said");
    until("a list", || host.values()["streamerbot.actions"].is_array()).await;
    let row = json!([{ "id": ONE, "name": "Wave hello", "group": null }]);
    assert_eq!(host.values()["streamerbot.actions"], row);

    let run = |id: &str| {
        let with = json!({ "action": id });
        running
            .asks()
            .ask(Command {
                name: "streamerbot.run".into(),
                with,
            })
            .expect("asked")
            .expect("an answer")
    };
    assert_eq!(run(TWO).await.expect("heard"), Err(GONE.to_string()));
    let went = run(ONE);
    let said = receive(&mut socket).await.expect("asked");
    let wanted = json!({ "request": "DoAction", "id": said["id"], "action": { "id": ONE } });
    assert_eq!(said, wanted, "nothing beside its id");
    send(&mut socket, json!({ "status": "ok", "id": said["id"] }))
        .await
        .expect("said");
    assert_eq!(went.await.expect("heard"), Ok(()));

    // Sent, and then nothing more is heard: it can have run.
    let sent = run(ONE);
    receive(&mut socket).await.expect("asked");

    host.set_setting(ON, json!(false));
    assert_eq!(run(ONE).await.expect("heard"), Err(OFF.to_string()));
    // Lost: what was asked then isn't run later.
    drop(socket);
    assert_eq!(sent.await.expect("heard"), Err(UNSURE.to_string()));
    until("lost", || host.values()["streamerbot.connected"] == false).await;
    assert_eq!(host.values()["streamerbot.actions"], Value::Null);
    running.stop().await;
    assert!(!format!("{:?} {:?}", host.log(), host.states()).contains("secret"));
}
