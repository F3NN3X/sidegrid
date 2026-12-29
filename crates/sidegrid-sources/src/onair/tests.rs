use super::*;
use crate::{Recorder, start};
use futures_util::{SinkExt, StreamExt};
use serde_json::json;

fn says(which: Which, is: &[&str]) -> Vec<Reading> {
    let id = which.id();
    let all = ["connected", "streaming", "recording"].into_iter();
    let mut all: Vec<_> = all
        .map(|what| Reading::new(format!("{id}.{what}"), is.contains(&what)))
        .collect();
    all.push(Reading::new(format!("{id}.level"), 40));
    all
}

#[test]
fn it_follows_who_is_on_air_then_who_records_then_who_is_there() {
    let air = Air::default();
    for (obs, meld, followed) in [
        (&[][..], &[][..], "obs"),
        (&[], &["connected"], "meld"),
        (&["connected"], &["connected"], "obs"),
        (&["connected"], &["connected", "recording"], "meld"),
        (
            &["connected", "recording"],
            &["connected", "recording"],
            "obs",
        ),
        (
            &["connected", "recording"],
            &["connected", "streaming"],
            "meld",
        ),
        (
            &["connected", "streaming"],
            &["connected", "streaming", "recording"],
            "obs",
        ),
    ] {
        air.tell(Which::Obs, &says(Which::Obs, obs));
        air.tell(Which::Meld, &says(Which::Meld, meld));
        let readings = air.readings();
        let get = |name: &str| {
            readings
                .iter()
                .find(|r| r.name == name)
                .unwrap()
                .value
                .clone()
        };
        assert_eq!(get("onair.auto.program"), followed, "{obs:?} {meld:?}");
        let connected = get(&format!("onair.{followed}.connected"));
        assert_eq!(get("onair.auto.connected"), connected);
        // How far a fader is up is not how loud it is.
        assert!(get("onair.meld.level").is_null() && get("onair.obs.level") == 40);
    }
}

#[tokio::test]
async fn a_key_goes_to_the_program_that_was_shown_or_to_none() {
    let air = Arc::new(Air::default());
    let recorder = Arc::new(Recorder::new());
    let running = start(Arc::new(OnAir::new(Arc::clone(&air))), recorder.clone());
    let ask = async |name: &str, program: &str| {
        let with = json!({ "program": program, "scene": "Desk" });
        let name = name.to_string();
        let hears = running.asks().ask(Command { name, with }).unwrap().unwrap();
        hears.await.unwrap()
    };
    assert!(ask("onair.stream", "obs").await.is_err(), "nobody is there");

    let ((to_obs, mut obs), (to_meld, mut meld)) = (mpsc::channel(4), mpsc::channel(4));
    air.open(Which::Obs, to_obs);
    air.open(Which::Meld, to_meld);
    // Meld Studio is on air by now, and the card still showed OBS.
    air.tell(Which::Obs, &says(Which::Obs, &["connected"]));
    air.tell(Which::Meld, &says(Which::Meld, &["connected", "streaming"]));
    // Whoever pressed hears what the program itself said.
    let (went, sent) = tokio::join!(ask("onair.scene", "obs"), async {
        let asked = obs.recv().await.unwrap();
        let sent = asked.command.clone();
        asked.answer(Err("OBS refused this.".into()));
        sent
    });
    assert_eq!(went, Err("OBS refused this.".into()));
    assert_eq!(
        (sent.name.as_str(), sent.with),
        ("obs.scene", json!({ "scene": "Desk" }))
    );
    assert!(meld.try_recv().is_err());

    for (name, program) in [
        ("onair.pause", "meld"),
        ("onair.replay", "meld"),
        ("onair.stream", "auto"),
        ("onair.stream", ""),
    ] {
        assert!(ask(name, program).await.is_err(), "{name} {program}");
    }
    // Its session is over. It doesn't go to the other one, and doesn't wait for the next.
    drop(obs);
    assert!(ask("onair.stream", "obs").await.is_err());
    assert!(meld.try_recv().is_err());
    assert!(recorder.log().is_empty(), "{:?}", recorder.log());
    running.stop().await;
}

/// It is on air, and crashes.
struct Crashes;
impl link::Program for Crashes {
    const WHICH: Which = Which::Meld;
    type Greeting = ();
    async fn greet(_: &mut link::Socket, _: &crate::Connection) -> Result<(), link::Fail> {
        Ok(())
    }
    async fn session(
        desk: &mut link::Desk<'_>,
        _: &mut link::Socket,
        _: Option<&str>,
        (): (),
    ) -> Result<(), ()> {
        desk.publish(says(Which::Meld, &["connected", "streaming"]));
        panic!("on purpose");
    }
    fn nothing() -> Vec<Reading> {
        says(Which::Meld, &[])
    }
}
struct Crashing(Arc<Air>);
impl Source for Crashing {
    fn id(&self) -> &'static str {
        "meld"
    }
    fn declares(&self) -> &'static [&'static str] {
        &["meld"]
    }
    fn run<'a>(&'a self, ctx: &'a Context) -> Run<'a> {
        Box::pin(link::keep::<Crashes>(ctx, &self.0))
    }
}

#[tokio::test]
async fn one_that_crashed_is_not_on_air_any_more() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (air, recorder) = (Arc::new(Air::default()), Arc::new(Recorder::new()));
    let address = format!("http://{}", listener.local_addr().unwrap());
    let connection = crate::Connection::new("one", "Meld Studio").with_address(&address);
    recorder.set_connections("meld", vec![connection]);
    let running = start(Arc::new(Crashing(Arc::clone(&air))), recorder.clone());
    let (tcp, _) = listener.accept().await.unwrap();
    let _socket = tokio_tungstenite::accept_async(tcp).await.unwrap();
    while recorder.log().is_empty() {
        tokio::task::yield_now().await;
    }
    assert_eq!(recorder.values()["meld.streaming"], true, "it was on air");
    let streaming = |r: &&Reading| r.name == "onair.meld.streaming";
    assert_eq!(air.readings().iter().find(streaming).unwrap().value, false);
    running.stop().await;
}

#[test]
fn a_recording_is_on_until_its_program_says_it_is_over() {
    let air = Air::default();
    let is_on = air.watch();
    air.forget(Which::Meld);
    let says = |recording: Option<bool>| {
        let values = [
            Reading::new("obs.streaming", recording.map(|_| false)),
            Reading::new("obs.recording", recording),
        ];
        air.tell(Which::Obs, &values);
        *is_on.borrow()
    };
    assert!(!says(Some(false)) && says(Some(true)));
    // The line is cut, and the other program says that it does nothing.
    assert!(says(None));
    let other = ["streaming", "recording"].map(|what| Reading::new(format!("meld.{what}"), false));
    air.tell(Which::Meld, &other);
    assert!(*is_on.borrow());
    assert!(!says(Some(false)));
    says(Some(true));
    air.forget(Which::Obs);
    assert!(!*is_on.borrow());
}

#[test]
fn as_long_as_a_program_has_not_answered_it_can_be_recording() {
    let air = Air::default();
    let is_on = air.watch();
    let is_on = || *is_on.borrow();
    assert!(is_on(), "nobody has looked yet");
    let nothing =
        ["streaming", "recording"].map(|what| Reading::new(format!("obs.{what}"), Value::Null));
    air.forget(Which::Meld);
    assert!(is_on(), "OBS hasn't been looked for");
    air.expect(Which::Obs);
    air.tell(Which::Obs, &nothing);
    assert!(is_on(), "it is saved, and says nothing");
    air.not_running(Which::Obs);
    assert!(!is_on());
    // One that recorded when it was last heard isn't over because it can't be found.
    air.tell(Which::Obs, &[Reading::new("obs.recording", true)]);
    air.tell(Which::Obs, &nothing);
    air.not_running(Which::Obs);
    assert!(is_on());
}

#[tokio::test]
async fn one_that_answers_nothing_can_be_on_and_one_that_is_not_there_is_not() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (air, recorder) = (Arc::new(Air::default()), Arc::new(Recorder::new()));
    air.forget(Which::Obs);
    let address = format!("http://{}", listener.local_addr().unwrap());
    let connection = crate::Connection::new("one", "Meld Studio").with_address(&address);
    recorder.set_connections("meld", vec![connection]);
    let mut is_on = air.watch();
    let running = start(
        Arc::new(crate::Meld::new(Arc::clone(&air))),
        recorder.clone(),
    );
    // It takes the line and says nothing, until it is gone.
    drop(listener.accept().await.unwrap());
    tokio::time::sleep(link::RETRY / 2).await;
    assert!(*is_on.borrow());
    drop(listener);
    let is_off = is_on.wait_for(|is_on| !is_on);
    let limit = std::time::Duration::from_secs(8);
    assert!(tokio::time::timeout(limit, is_off).await.is_ok());
    running.stop().await;
}

#[test]
fn only_a_line_that_lasted_is_tried_again_soon() {
    let again = |seconds| link::again(std::time::Duration::from_secs(seconds));
    assert_eq!((again(0), again(29)), (link::RETRY, link::RETRY));
    assert!(again(30) < link::RETRY);
}

/// Lets us in when it is told "welcome", and then does nothing until the line is cut.
struct Idle;
impl link::Program for Idle {
    const WHICH: Which = Which::Meld;
    type Greeting = ();
    async fn greet(socket: &mut link::Socket, _: &crate::Connection) -> Result<(), link::Fail> {
        match socket.next().await {
            Some(Ok(said)) if said.to_text().is_ok_and(|said| said == "welcome") => Ok(()),
            Some(Ok(_)) => Err(link::Fail::Stays("The password is wrong.")),
            _ => Err(link::Fail::Lost),
        }
    }
    async fn session(
        desk: &mut link::Desk<'_>,
        socket: &mut link::Socket,
        _: Option<&str>,
        (): (),
    ) -> Result<(), ()> {
        desk.publish(says(Which::Meld, &["connected"]));
        while let Some(Ok(_)) = socket.next().await {}
        Err(())
    }
    fn nothing() -> Vec<Reading> {
        let nothing = says(Which::Meld, &[]).into_iter();
        nothing.map(|one| Reading::empty(one.name)).collect()
    }
}
struct Idling(Arc<Air>);
impl Source for Idling {
    fn id(&self) -> &'static str {
        "meld"
    }
    fn declares(&self) -> &'static [&'static str] {
        &["meld"]
    }
    fn run<'a>(&'a self, ctx: &'a Context) -> Run<'a> {
        Box::pin(link::keep::<Idle>(ctx, &self.0))
    }
}

#[tokio::test]
async fn one_that_did_nothing_can_be_on_again_once_it_does_not_answer() {
    let limit = Duration::from_secs(8);
    // What it says at the next try: that the password is wrong, or nothing.
    for next in [Some("no"), None] {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (air, recorder) = (Arc::new(Air::default()), Arc::new(Recorder::new()));
        air.forget(Which::Obs);
        let address = format!("http://{}", listener.local_addr().unwrap());
        let connection = crate::Connection::new("one", "Meld Studio").with_address(&address);
        recorder.set_connections("meld", vec![connection]);
        let mut is_on = air.watch();
        let running = start(Arc::new(Idling(Arc::clone(&air))), recorder.clone());
        let line = async || {
            let (tcp, _) = listener.accept().await.unwrap();
            tokio_tungstenite::accept_async(tcp).await.unwrap()
        };
        let mut first = line().await;
        first.send("welcome".into()).await.unwrap();
        let is_off = tokio::time::timeout(limit, is_on.wait_for(|is_on| !is_on));
        assert!(is_off.await.is_ok(), "it says that it does nothing");
        let ended = std::time::Instant::now();
        drop(first);
        let mut second = line().await;
        assert!(ended.elapsed() >= link::RETRY, "it did not last");
        if let Some(says) = next {
            second.send(says.into()).await.unwrap();
        }
        drop(second);
        tokio::time::sleep(link::RETRY / 2).await;
        assert!(*is_on.borrow(), "it can record by now: {next:?}");
        running.stop().await;
    }
}
