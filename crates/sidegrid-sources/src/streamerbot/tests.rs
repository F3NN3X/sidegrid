//! Against a stand-in on 127.0.0.1, never a real one.
use super::*;
use crate::onair::link::{AT_HOME, receive};
use crate::{Recorder, start};
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;

const ONE: &str = "47da7c2c-1b7e-4ee7-9bbf-306bf18ff1b8";
const TWO: &str = "a0ff6f91-a51e-4b7d-948b-5e03ff4a82f0";

async fn hello(listener: &TcpListener, asks: Value) -> Socket {
    let (tcp, _) = listener.accept().await.expect("somebody");
    let socket = tokio_tungstenite::accept_async(tcp).await;
    let mut socket = socket.expect("a socket");
    let hello = json!({ "request": "Hello", "info": { "name": "x" }, "authentication": asks });
    send(&mut socket, hello).await.expect("said");
    socket
}

/// As the program does it, for whatever is asked: no answer, and the line is closed.
async fn refuses(socket: &mut Socket, why: &'static str) {
    let (code, reason) = (NOT_IN.into(), why.into());
    let closed = socket.close(Some(CloseFrame { code, reason })).await;
    closed.expect("closed");
}

/// Lets one in that knows the password. `is_open`: Enforce is off, so it answers whoever asks.
async fn lets_in(listener: &TcpListener, is_open: bool) -> Socket {
    let asks = json!({ "salt": "salt", "challenge": "challenge" });
    let mut socket = hello(listener, asks.clone()).await;
    let said = receive(&mut socket).await.expect("an answer");
    assert_eq!(said["request"], "Authenticate");
    assert_eq!(said["authentication"], auth("secret", "salt", "challenge"));
    assert!(!said.to_string().contains("secret"));
    says(&mut socket, &said, json!({})).await;
    // It looks what somebody without the password gets.
    let mut other = hello(listener, asks).await;
    let said = receive(&mut other).await.expect("asked");
    assert_eq!(said["request"], "GetActions");
    if is_open {
        says(&mut other, &said, json!({ "actions": [] })).await;
    } else {
        refuses(&mut other, "Authentication required").await;
    }
    socket
}

async fn says(socket: &mut Socket, asked: &Value, mut more: Value) {
    more["id"] = asked["id"].clone();
    more["status"] = "ok".into();
    send(socket, more).await.expect("said");
}

/// Answers the first question for the actions there are.
async fn lists(socket: &mut Socket) {
    let said = receive(socket).await.expect("asked");
    assert_eq!(said["request"], "GetActions");
    let actions = json!([
        { "id": ONE.to_uppercase(), "name": "Wave \u{202e}hello", "group": "None", "enabled": true },
        { "id": TWO, "name": "Off", "group": "x", "enabled": false }, { "id": "../x", "name": "Odd", "enabled": true }
    ]);
    says(socket, &said, json!({ "count": 3, "actions": actions })).await;
}

struct Bench {
    listener: TcpListener,
    host: Arc<Recorder>,
    running: crate::Running,
}

impl Bench {
    async fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let host = Arc::new(Recorder::new());
        host.set_setting(ON, json!(true));
        let running = start(Arc::new(StreamerBot), host.clone());
        Self {
            listener,
            host,
            running,
        }
    }

    fn connect(&self, id: &str) {
        let address = format!("http://{}", self.listener.local_addr().expect("one"));
        let own = Connection::new(id, "Streamer.bot").with_address(&address);
        let own = own.with_secret("password", "secret");
        self.host.set_connections("streamerbot", vec![own]);
    }

    fn state(&self, id: &str) -> String {
        let all = self.host.connection_states();
        format!("{:?}", all.iter().rfind(|(of, _)| of == id))
    }

    fn run(&self, id: &str) -> tokio::sync::oneshot::Receiver<crate::reading::Went> {
        let command = Command {
            name: "streamerbot.run".into(),
            with: json!({ "action": id }),
        };
        let asked = self.running.asks().ask(command);
        asked.expect("asked").expect("an answer")
    }

    async fn until(&self, what: &str, done: impl Fn(&Self) -> bool) {
        for _ in 0..500 {
            if done(self) {
                return;
            }
            sleep(Duration::from_millis(10)).await;
        }
        panic!("{what}");
    }

    async fn listed(&self) {
        let is_there = |own: &Self| own.host.values()["streamerbot.actions"].is_array();
        self.until("a list", is_there).await;
    }
}

#[tokio::test]
async fn it_runs_only_an_action_that_is_there_and_only_for_who_knows_the_password() {
    let bench = Bench::new().await;
    // Another program at the port doesn't get to hear what the buttons do.
    bench.connect("own");
    let _open = hello(&bench.listener, Value::Null).await;
    let refused = |own: &Bench| own.state("own").contains("doesn't ask for a password");
    bench.until("refused", refused).await;

    // Once Authentication is on there it goes on by itself.
    let mut socket = lets_in(&bench.listener, true).await;
    lists(&mut socket).await;
    bench.listed().await;
    let row = json!([{ "id": ONE, "name": "Wave hello", "group": null }]);
    assert_eq!(bench.host.values()["streamerbot.actions"], row);
    let warned = |own: &Bench| own.state("own").contains("Any program on this PC");
    bench.until("it says that others get in too", warned).await;

    assert_eq!(bench.run(TWO).await.expect("heard"), Err(GONE.to_string()));
    let went = bench.run(ONE);
    let said = receive(&mut socket).await.expect("asked");
    let id = ONE.to_uppercase();
    let wanted = json!({ "request": "DoAction", "id": said["id"], "action": { "id": id } });
    assert_eq!(said, wanted, "nothing beside its id");
    says(&mut socket, &said, json!({})).await;
    assert_eq!(went.await.expect("heard"), Ok(()));

    // Sent, and then the connection is another one: it can have run.
    let sent = bench.run(ONE);
    receive(&mut socket).await.expect("asked");
    bench.connect("other");
    assert_eq!(sent.await.expect("heard"), Err(UNSURE.to_string()));
    // Lost while it signs in: that says nothing of the password.
    drop(hello(&bench.listener, json!({ "salt": "a", "challenge": "b" })).await);
    let lost = |own: &Bench| own.state("other").contains("isn't responding");
    bench.until("lost", lost).await;
    let mut wrong = hello(&bench.listener, json!({ "salt": "a", "challenge": "b" })).await;
    receive(&mut wrong).await.expect("signs in");
    refuses(&mut wrong, "Authentication failed").await;
    let wrong = |own: &Bench| own.state("other").contains("Check the password");
    bench.until("the password is wrong", wrong).await;

    let mut socket = lets_in(&bench.listener, false).await;
    lists(&mut socket).await;
    bench.listed().await;
    assert!(!bench.state("other").contains("Enforce"));
    bench.host.set_setting(ON, json!(false));
    assert_eq!(bench.run(ONE).await.expect("heard"), Err(OFF.to_string()));
    bench.running.stop().await;
    let told = format!("{:?} {:?}", bench.host.log(), bench.host.states());
    assert!(!told.contains("secret"));
}

#[tokio::test]
async fn what_has_no_answer_is_unsure_and_is_never_run_later() {
    let bench = Bench::new().await;
    bench.connect("own");
    let mut socket = lets_in(&bench.listener, false).await;
    lists(&mut socket).await;
    bench.listed().await;
    // It hangs, and reads nothing more.
    let began = Instant::now();
    let all = [bench.run(ONE), bench.run(ONE)];
    for went in all {
        assert_eq!(went.await.expect("heard"), Err(UNSURE.to_string()));
    }
    let took = began.elapsed();
    assert!(took < Duration::from_secs(5), "before the server gives up");
    let refused = bench.run(ONE).await.expect("heard");
    assert_eq!(refused, Err(NOT_CONNECTED.to_string()));
    assert!(receive(&mut socket).await.is_err(), "it went with the line");

    // This one is there, and never says what it has.
    let mut socket = lets_in(&bench.listener, false).await;
    let began = Instant::now();
    while receive(&mut socket).await.is_ok() {}
    assert!(began.elapsed() < 2 * LISTS);
    // It lets nobody in any more who is on the line.
    let mut socket = lets_in(&bench.listener, false).await;
    receive(&mut socket).await.expect("asked");
    refuses(&mut socket, "Authentication required").await;
    let wants = |own: &Bench| own.state("own").contains("asks for a password");
    bench.until("it wants a password", wants).await;
    lets_in(&bench.listener, false).await;
    bench.running.stop().await;
}

#[test]
fn the_first_by_name_are_listed_and_it_says_that_there_are_more() {
    let one = |n: usize| json!({ "id": format!("{n:08}-1b7e-4ee7-9bbf-306bf18ff1b8"), "name": format!("{:05}", 9999 - n) });
    let all: Vec<_> = (0..=MOST).map(one).collect();
    let actions = actions_of(&json!({ "actions": all })).expect("a list");
    assert_eq!((actions.all.len(), actions.is_cut), (MOST, true));
    assert_eq!(actions.all[0].name, "08999");
    let both = note(true, false, actions.note()).expect("a note");
    assert!(both.contains("Every device") && both.contains("Enforce") && both.contains("1,000"));
    let none = actions_of(&json!({ "count": 0, "actions": [], "status": "ok" })).expect("a list");
    assert_eq!(note(false, true, none.note()).as_deref(), Some(NONE_YET));
    assert_eq!(note(false, true, ""), None);
}

#[test]
fn only_an_answer_that_says_so_is_good() {
    let gone = json!({ "status": "error", "error": "The action 'x' was not found" });
    let why = "Streamer.bot: The action 'x' was not found";
    assert_eq!(went(&gone), Err(why.to_string()));
    assert_eq!(went(&json!({ "id": "do-1" })), Err(UNSURE.to_string()));
    assert_eq!(went(&json!({ "status": "ok" })), Ok(()));
}

/// Nobody is asked: it is refused by its number.
#[tokio::test]
async fn it_does_not_go_over_the_internet() {
    let away = Connection::new("away", "Streamer.bot").with_address("http://9.9.9.9:8080");
    assert_eq!(attempt(&away).await, Err(AT_HOME.to_string()));
}
