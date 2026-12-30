//! Wave Link against a stand-in connection with made-up messages.
use super::*;
use crate::{Command, Recorder, start};
use std::sync::{Arc, Mutex};

struct Made(Mutex<Vec<Connection>>);

impl Connector for Made {
    fn connect(
        &self,
    ) -> Pin<Box<dyn Future<Output = Result<Option<Connection>, String>> + Send + '_>> {
        Box::pin(async move {
            let mut waiting = self.0.lock().unwrap();
            Ok((!waiting.is_empty()).then(|| waiting.remove(0)))
        })
    }
}

/// Wave Link's side of the connection.
struct Far {
    to_source: mpsc::Sender<String>,
    from_source: mpsc::Receiver<String>,
}

impl Far {
    async fn next(&mut self) -> Value {
        let frame = tokio::time::timeout(Duration::from_secs(1), self.from_source.recv())
            .await
            .expect("a frame in time")
            .expect("the connection is open");
        serde_json::from_str(&frame).unwrap()
    }

    /// Says how a command went.
    async fn answer(&mut self, asked: &Value, error: Option<&str>) {
        let mut answer = json!({ "jsonrpc": "2.0", "id": asked["id"], "result": {} });
        if let Some(message) = error {
            answer =
                json!({ "jsonrpc": "2.0", "id": asked["id"], "error": { "message": message } });
        }
        self.to_source.send(answer.to_string()).await.unwrap();
    }

    /// Answers the three reads, as a made-up Wave Link.
    async fn answer_reads(&mut self) {
        for _ in 0..3 {
            let frame = self.next().await;
            let result = match frame["method"].as_str().unwrap() {
                "getChannels" => json!({ "channels": [
                    { "id": "c1", "name": "Channel one", "level": 0.5, "isMuted": false, "mixes": [{ "id": "m1", "level": 0.25, "isMuted": false }, { "id": "gone", "level": 1 }], "apps": [{ "id": "a", "name": "App One" }, { "id": "b", "name": "App Two" }] },
                    { "id": "c2", "name": "Channel two", "level": 1.0, "isMuted": true },
                    { "name": "No id" }
                ] }),
                "getMixes" => {
                    json!({ "mixes": [{ "id": "m1", "name": "Mix one", "level": 0.1, "isMuted": false }] })
                }
                "getInputDevices" => json!({ "inputDevices": [
                    { "id": "d1", "name": "Mic one", "inputs": [{ "id": "c1", "name": "Mic one", "isMuted": false,
                        "gain": { "value": 0.5, "min": 0, "max": 40, "lookUpTable": [[0, 0], [1, 40]] } }] },
                    { "id": "d2", "name": "Box", "inputs": [{ "id": "i2", "name": "Line", "gain": "bad" }, { "id": "i3", "name": "Two", "gain": { "value": 1, "lookUpTable": [] } }] }
                ] }),
                other => panic!("{other}"),
            };
            let answer = json!({ "jsonrpc": "2.0", "id": frame["id"], "result": result });
            self.to_source.send(answer.to_string()).await.unwrap();
        }
    }
}

async fn settle(milliseconds: u64) {
    tokio::time::sleep(Duration::from_millis(milliseconds)).await;
}

#[tokio::test(start_paused = true)]
async fn channels_and_mixes_are_read_leveled_and_metered_only_while_wanted() {
    let (to_source, incoming) = mpsc::channel(64);
    let (outgoing, from_source) = mpsc::channel(64);
    let mut far = Far {
        to_source,
        from_source,
    };
    let connection = Connection {
        incoming,
        outgoing,
        guard: Box::new(()),
    };
    let (to_second, incoming) = mpsc::channel(64);
    let (outgoing, from_second) = mpsc::channel(64);
    let second = Connection {
        incoming,
        outgoing,
        guard: Box::new(()),
    };
    let host = Arc::new(Recorder::new());
    host.set_wanted(false);
    let running = start(
        Arc::new(WaveLink::on(Made(Mutex::new(vec![connection, second])))),
        host.clone(),
    );
    far.answer_reads().await;
    settle(300).await;

    let values = host.values();
    assert_eq!(values["wavelink.connected"], json!(true));
    let channels = values["wavelink.channels"].as_array().unwrap();
    assert_eq!(channels.len(), 2);
    assert_eq!(channels[0]["level"], json!(50));
    assert_eq!(channels[0]["db"], json!(-13.12));
    assert_eq!(channels[0]["apps"], json!("App One, App Two"));
    assert_eq!(channels[1]["muted"], json!(true));
    assert_eq!(values["wavelink.muted"], Value::Null);
    assert_eq!(values["wavelink.mixes"][0]["db"], json!(-34.8));
    // Nobody looks: no meters are asked for, and a meter frame says nothing.
    let meters = json!({ "jsonrpc": "2.0", "method": "levelMeterChanged", "params": { "channels": [{ "id": "c1", "levelLeftPercentage": 0.5, "levelRightPercentage": 1.0 }] } });
    far.to_source.send(meters.to_string()).await.unwrap();
    settle(100).await;
    assert_eq!(host.values()["wavelink.channels"][0]["meter"], Value::Null);
    assert!(far.from_source.try_recv().is_err());

    host.set_wanted(true);
    settle(300).await;
    let ask = far.next().await;
    assert_eq!(ask["method"], json!("setSubscription"));
    assert_eq!(ask["params"]["levelMeterChanged"]["id"], json!("m1"));
    far.to_source.send(meters.to_string()).await.unwrap();
    settle(100).await;
    assert_eq!(
        host.values()["wavelink.channels"][0]["meter"],
        json!({ "left": 50, "right": 100 })
    );

    for (channel, value) in [
        ("c1", json!(30.4)),
        ("m1", json!(250)),
        ("gone", json!(1)),
        ("c2", json!("loud")),
    ] {
        running.command(Command {
            name: "wavelink.level".into(),
            with: json!({ "channel": channel, "value": value }),
        });
    }
    let (first, second) = (far.next().await, far.next().await);
    assert_eq!(
        (first["method"].as_str(), first["params"].clone()),
        (Some("setChannel"), json!({ "id": "c1", "level": 0.3 }))
    );
    assert_eq!(
        (second["method"].as_str(), second["params"].clone()),
        (Some("setMix"), json!({ "id": "m1", "level": 1.0 }))
    );
    far.answer(&first, None).await;
    far.answer(&second, None).await;
    let log = host.log().join("\n");
    assert!(log.contains("that channel is gone") && log.contains("it needs a number as value"));

    // Two presses are two changes, before Wave Link has said anything of the first.
    for channel in ["c1", "c1", "m1", "gone"] {
        running.command(Command {
            name: "wavelink.mute".into(),
            with: json!({ "channel": channel }),
        });
    }
    for (method, id, muted) in [
        ("setChannel", "c1", true),
        ("setChannel", "c1", false),
        ("setMix", "m1", true),
    ] {
        let asked = far.next().await;
        assert_eq!(asked["method"], json!(method));
        assert_eq!(asked["params"], json!({ "id": id, "isMuted": muted }));
        far.answer(&asked, None).await;
    }
    // What was changed is read again without a notification.
    far.answer_reads().await;
    settle(100).await;

    // A change is read again, once, however many notifications come.
    for _ in 0..3 {
        far.to_source
            .send(json!({ "jsonrpc": "2.0", "method": "channelChanged", "params": {} }).to_string())
            .await
            .unwrap();
    }
    far.answer_reads().await;
    // A meter that moved says nothing of the others: they keep what they were, and go quiet after a second.
    let one = json!({ "jsonrpc": "2.0", "method": "levelMeterChanged", "params": { "channels": [{ "id": "c2", "levelLeftPercentage": 0.25, "levelRightPercentage": 0.25 }] } });
    far.to_source.send(one.to_string()).await.unwrap();
    settle(100).await;
    let channels = host.values()["wavelink.channels"].clone();
    assert_eq!(channels[0]["meter"], json!({ "left": 50, "right": 100 }));
    assert_eq!(channels[1]["meter"], json!({ "left": 25, "right": 25 }));
    // A steady meter stays where it is while the connection is there: Wave Link does not send it again.
    settle(3000).await;
    assert_eq!(
        host.values()["wavelink.channels"][0]["meter"],
        json!({ "left": 50, "right": 100 })
    );
    // Off for a while, what was read then is too old when the meters go on again.
    host.set_wanted(false);
    settle(2500).await;
    assert_eq!(host.values()["wavelink.channels"][0]["meter"], Value::Null);
    let off = far.next().await["params"]["levelMeterChanged"].clone();
    assert_eq!(
        off,
        json!({ "type": "mix", "id": "m1", "isEnabled": false })
    );
    host.set_wanted(true);
    settle(400).await;
    assert_eq!(
        host.values()["wavelink.channels"][0]["meter"],
        json!({ "left": 0, "right": 0 })
    );

    // A read that is refused leaves the rows that there were.
    far.to_source
        .send(json!({ "jsonrpc": "2.0", "method": "channelChanged", "params": {} }).to_string())
        .await
        .unwrap();
    for _ in 0..3 {
        let mut frame = far.next().await;
        // The meters were turned on again meanwhile, and ask for the mix's.
        while frame["method"] == json!("setSubscription") {
            frame = far.next().await;
        }
        let answer = if frame["method"] == json!("getChannels") {
            json!({ "jsonrpc": "2.0", "id": frame["id"], "error": { "message": "no" } })
        } else if frame["method"] == json!("getInputDevices") {
            json!({ "jsonrpc": "2.0", "id": frame["id"], "result": null })
        } else {
            json!({ "jsonrpc": "2.0", "id": frame["id"], "result": { "mixes": [{ "id": "m1", "name": "Mix one", "level": 0.1 }] } })
        };
        far.to_source.send(answer.to_string()).await.unwrap();
    }
    settle(100).await;
    assert_eq!(
        host.values()["wavelink.channels"].as_array().unwrap().len(),
        2
    );
    // Wave Link says nothing of a mute here, so none is published.
    assert_eq!(host.values()["wavelink.mixes"][0]["muted"], Value::Null);

    // The connection is lost and the lists are emptied, and it is found again.
    drop(far);
    settle(100).await;
    assert_eq!(host.values()["wavelink.connected"], json!(false));
    let mut again = Far {
        to_source: to_second,
        from_source: from_second,
    };
    settle(5100).await;
    again.answer_reads().await;
    settle(100).await;
    assert_eq!(host.values()["wavelink.connected"], json!(true));
    assert_eq!(
        host.values()["wavelink.channels"].as_array().unwrap().len(),
        2
    );
    running.stop().await;
}

/// A microphone that is live must never look muted.
#[tokio::test(start_paused = true)]
async fn a_mute_shows_only_once_wave_link_says_so_and_whoever_pressed_hears_how_it_went() {
    let (to_source, incoming) = mpsc::channel(64);
    let (outgoing, from_source) = mpsc::channel(64);
    let mut far = Far {
        to_source,
        from_source,
    };
    let connection = Connection {
        incoming,
        outgoing,
        guard: Box::new(()),
    };
    let host = Arc::new(Recorder::new());
    host.set_wanted(false);
    let running = start(
        Arc::new(WaveLink::on(Made(Mutex::new(vec![connection])))),
        host.clone(),
    );
    far.answer_reads().await;
    settle(100).await;
    let press = |channel: &str| {
        let command = Command {
            name: "wavelink.mute".into(),
            with: json!({ "channel": channel }),
        };
        let hears = running.asks().ask(command).expect("it is taken");
        hears.expect("it says how it went")
    };
    let shown = || host.values()["wavelink.channels"][0]["muted"].clone();

    // Refused: the presser hears it, nothing showed it as muted, and the next press asks for the same again.
    let hears = press("c1");
    let asked = far.next().await;
    assert_eq!(asked["params"]["isMuted"], json!(true));
    far.answer(&asked, Some("no")).await;
    assert_eq!(hears.await, Ok(Err("Wave Link refused this.".into())));
    assert_eq!(shown(), json!(false));
    assert!(host.log().join("\n").contains("refused wavelink.mute"));
    far.answer_reads().await;
    settle(100).await;

    // A read that was under way when it was pressed says nothing any more.
    let changed = json!({ "jsonrpc": "2.0", "method": "channelChanged", "params": {} });
    far.to_source.send(changed.to_string()).await.unwrap();
    let (channels, mixes) = (far.next().await, far.next().await);
    assert_eq!(far.next().await["method"], json!("getInputDevices"));
    let hears = press("c1");
    let asked = far.next().await;
    assert_eq!(asked["params"]["isMuted"], json!(true));
    for (read, result) in [
        (&channels, json!({ "channels": [] })),
        (&mixes, json!({ "mixes": [] })),
    ] {
        let old = json!({ "jsonrpc": "2.0", "id": read["id"], "result": result });
        far.to_source.send(old.to_string()).await.unwrap();
    }
    far.answer(&asked, None).await;
    assert_eq!(hears.await, Ok(Ok(())));
    assert_eq!(shown(), json!(false), "it isn't read yet");
    let read = far.next().await;
    let muted = json!({ "channels": [{ "id": "c1", "name": "Channel one", "level": 0.5, "isMuted": true }] });
    let answer = json!({ "jsonrpc": "2.0", "id": read["id"], "result": muted });
    far.to_source.send(answer.to_string()).await.unwrap();
    settle(10).await;
    assert_eq!(shown(), json!(true));
    // It is told for a moment, and what was muted from the start never was.
    let just = || host.values()["wavelink.muted"].clone();
    assert_eq!(just(), json!("Channel one"));
    for _ in 0..2 {
        let read = far.next().await;
        far.answer(&read, None).await;
    }
    settle(9_500).await;
    assert_eq!(just(), json!("Channel one"));
    settle(1_000).await;
    assert_eq!(just(), Value::Null);

    // What isn't there, and what is lost with the connection.
    let gone = press("gone").await;
    assert_eq!(
        gone,
        Ok(Err("Wave Link can't do this: that channel is gone.".into()))
    );
    let hears = press("c1");
    assert_eq!(far.next().await["params"]["isMuted"], json!(false));
    drop(far);
    assert!(hears.await.is_err());
    running.stop().await;
}

#[tokio::test(start_paused = true)]
async fn wave_link_not_running_is_ok_and_not_connected() {
    let host = Arc::new(Recorder::new());
    let running = start(
        Arc::new(WaveLink::on(Made(Mutex::new(Vec::new())))),
        host.clone(),
    );
    settle(100).await;
    assert_eq!(host.values()["wavelink.connected"], json!(false));
    assert_eq!(host.values()["wavelink.channels"], json!([]));
    assert!(matches!(
        host.states().last(),
        Some((_, State::Ok { note: None }))
    ));
    running.stop().await;
}

#[tokio::test(start_paused = true)]
async fn an_input_and_a_solo_are_what_wave_link_is_asked_for_and_given_back() {
    let (to_source, incoming) = mpsc::channel(64);
    let (outgoing, from_source) = mpsc::channel(64);
    let mut far = Far {
        to_source,
        from_source,
    };
    let connection = Connection {
        incoming,
        outgoing,
        guard: Box::new(()),
    };
    let host = Arc::new(Recorder::new());
    let running = start(
        Arc::new(WaveLink::on(Made(Mutex::new(vec![connection])))),
        host.clone(),
    );
    far.answer_reads().await;
    settle(300).await;
    while far.from_source.try_recv().is_ok() {}
    let meters = json!({ "jsonrpc": "2.0", "method": "levelMeterChanged", "params": {
        "inputDevices": [{ "id": "d1", "subId": "c1", "levelLeftPercentage": 0.5, "levelRightPercentage": 0.25 }]
    } });
    far.to_source.send(meters.to_string()).await.unwrap();
    settle(100).await;
    let inputs = host.values()["wavelink.inputs"].clone();
    assert_eq!(
        inputs[0],
        json!({ "id": "c1", "name": "Mic one", "gain": 50, "db": 20, "muted": false, "meter": { "left": 50, "right": 25 }, "peak": -30 })
    );
    assert_eq!(
        (&inputs[1]["name"], &inputs[1]["gain"], &inputs[2]["db"]),
        (&json!("Box, Line"), &Value::Null, &Value::Null)
    );
    let press = |name: &str, with: Value| {
        let name = name.to_string();
        let hears = running.asks().ask(Command { name, with });
        hears.expect("it is taken").expect("it says how it went")
    };

    let hears = press(
        "wavelink.input.gain",
        json!({ "channel": "c1", "value": 25 }),
    );
    let asked = far.next().await;
    assert_eq!(asked["method"], json!("setInputDevice"));
    let gain = json!({ "id": "d1", "inputs": [{ "id": "c1", "gain": { "value": 0.25 } }] });
    assert_eq!(asked["params"], gain);
    far.answer(&asked, None).await;
    assert_eq!(hears.await, Ok(Ok(())));
    let hears = press("wavelink.input.mute", json!({ "channel": "c1" }));
    let asked = far.next().await;
    let muted = json!({ "id": "d1", "inputs": [{ "id": "c1", "isMuted": true }] });
    assert_eq!(asked["params"], muted);
    // The channel of a microphone has the same id. It is not muted because that is, and what is for it goes to it.
    for (name, with, wanted) in [
        (
            "wavelink.mute",
            json!({ "channel": "c1" }),
            json!({ "id": "c1", "isMuted": true }),
        ),
        (
            "wavelink.level",
            json!({ "channel": "c1", "value": 50 }),
            json!({ "id": "c1", "level": 0.5 }),
        ),
        // It is muted by now, and stays so.
        (
            "wavelink.mute",
            json!({ "channel": "c1", "on": true }),
            json!({ "id": "c1", "isMuted": true }),
        ),
        (
            "wavelink.mute",
            json!({ "channel": "c1" }),
            json!({ "id": "c1", "isMuted": false }),
        ),
    ] {
        let hears = press(name, with);
        let asked = far.next().await;
        assert_eq!(
            (&asked["method"], &asked["params"]),
            (&json!("setChannel"), &wanted)
        );
        far.answer(&asked, None).await;
        assert_eq!(hears.await, Ok(Ok(())));
    }
    far.answer(&asked, None).await;
    assert_eq!(hears.await, Ok(Ok(())));
    let hears = press(
        "wavelink.input.gain",
        json!({ "channel": "c2", "value": 25 }),
    );
    assert!(hears.await.is_ok_and(|went| went.is_err()));
    far.answer_reads().await;
    settle(100).await;

    // One is muted already: a solo of it is two changes, and whoever pressed hears of both.
    let hears = press("wavelink.solo", json!({ "channel": "c2" }));
    let (first, second) = (far.next().await, far.next().await);
    assert_eq!(first["params"], json!({ "id": "c1", "isMuted": true }));
    assert_eq!(second["params"], json!({ "id": "c2", "isMuted": false }));
    far.answer(&first, None).await;
    far.answer(&second, Some("no")).await;
    assert_eq!(hears.await, Ok(Err("Wave Link refused this.".into())));
    for _ in 0..3 {
        far.next().await;
    }
    // Again, and what was muted before it is muted.
    let hears = press("wavelink.solo", json!({ "channel": "c2" }));
    let asked = far.next().await;
    assert_eq!(asked["params"], json!({ "id": "c1", "isMuted": false }));
    far.answer(&asked, None).await;
    assert_eq!(hears.await, Ok(Ok(())));
    far.answer_reads().await;
    settle(100).await;
    assert_eq!(host.values()["wavelink.soloed"], Value::Null);
    running.stop().await;
}

/// A solo that came only halfway isn't on, and neither it nor the way back is lost.
#[tokio::test(start_paused = true)]
async fn a_solo_that_wave_link_refuses_can_be_asked_for_and_ended_again() {
    let (to_source, incoming) = mpsc::channel(64);
    let (outgoing, from_source) = mpsc::channel(64);
    let mut far = Far {
        to_source,
        from_source,
    };
    let connection = Connection {
        incoming,
        outgoing,
        guard: Box::new(()),
    };
    let host = Arc::new(Recorder::new());
    host.set_wanted(false);
    let running = start(
        Arc::new(WaveLink::on(Made(Mutex::new(vec![connection])))),
        host.clone(),
    );
    // How the two channels are now.
    let reads = async |far: &mut Far, one: Value, two: Value| {
        for _ in 0..3 {
            let frame = far.next().await;
            let channel = |id: &str, muted: &Value| match muted {
                Value::Null => json!({ "id": id, "level": 1 }),
                muted => json!({ "id": id, "level": 1, "isMuted": muted }),
            };
            let result = json!({ "channels": [channel("c1", &one), channel("c2", &two)], "mixes": [], "inputDevices": [] });
            let answer = json!({ "jsonrpc": "2.0", "id": frame["id"], "result": result });
            far.to_source.send(answer.to_string()).await.unwrap();
        }
        settle(100).await;
    };
    let press = |channel: &str, on: bool| {
        let command = Command {
            name: "wavelink.solo".into(),
            with: json!({ "channel": channel, "on": on }),
        };
        let hears = running.asks().ask(command);
        hears.expect("it is taken").expect("it says how it went")
    };
    let soloed = || host.values()["wavelink.soloed"].clone();
    // Nothing is read yet, as just after it was away.
    settle(10).await;
    for on in [true, false] {
        assert!(press("c1", on).await.unwrap().is_err());
    }
    // It doesn't say of the second whether it is muted: what it was couldn't come back.
    reads(&mut far, json!(false), Value::Null).await;
    assert!(press("c1", true).await.unwrap().is_err());
    reads(&mut far, json!(false), json!(true)).await;

    let set = |id: &str, muted: bool| json!({ "id": id, "isMuted": muted });
    let hears = press("c2", true);
    let (first, second) = (far.next().await, far.next().await);
    assert_eq!(
        (&first["params"], &second["params"]),
        (&set("c1", true), &set("c2", false))
    );
    far.answer(&first, None).await;
    far.answer(&second, Some("no")).await;
    assert!(hears.await.unwrap().is_err());
    reads(&mut far, json!(true), json!(true)).await;
    assert_eq!(soloed(), Value::Null);
    let hears = press("c2", true);
    let asked = far.next().await;
    assert_eq!(asked["params"], set("c2", false), "only what is missing");
    far.answer(&asked, None).await;
    assert_eq!(hears.await, Ok(Ok(())));
    reads(&mut far, json!(true), json!(false)).await;
    assert_eq!(soloed(), json!("c2"));

    // The way back is refused, and then done.
    let hears = press("c2", false);
    for error in [Some("no"), None] {
        let asked = far.next().await;
        far.answer(&asked, error).await;
    }
    assert!(hears.await.unwrap().is_err());
    reads(&mut far, json!(true), json!(true)).await;
    assert_eq!(soloed(), Value::Null);
    let hears = press("c2", false);
    let asked = far.next().await;
    assert_eq!(asked["params"], set("c1", false));
    far.answer(&asked, None).await;
    assert_eq!(hears.await, Ok(Ok(())));
    running.stop().await;
}

#[tokio::test(start_paused = true)]
async fn a_channel_in_one_mix_is_set_there_and_nowhere_else() {
    let (to_source, incoming) = mpsc::channel(64);
    let (outgoing, from_source) = mpsc::channel(64);
    let mut far = Far {
        to_source,
        from_source,
    };
    let connection = Connection {
        incoming,
        outgoing,
        guard: Box::new(()),
    };
    let host = Arc::new(Recorder::new());
    host.set_wanted(false);
    let running = start(
        Arc::new(WaveLink::on(Made(Mutex::new(vec![connection])))),
        host.clone(),
    );
    far.answer_reads().await;
    settle(300).await;
    // One that Wave Link doesn't list a mix for is not in it, and that is no level of 0.
    assert_eq!(
        host.values()["wavelink.sends"],
        json!([{ "id": "m1/c1", "channel": "c1", "mix": "m1", "name": "Channel one", "in": "Mix one", "level": 25, "db": -44.95, "muted": false }])
    );
    assert_eq!(host.values()["wavelink.mix"], json!("m1"));
    let press = |name: &str, with: Value| {
        let name = name.to_string();
        let hears = running.asks().ask(Command { name, with });
        hears.expect("it is taken").expect("it says how it went")
    };
    let to_mix = |more: Value| json!({ "id": "c1", "mixes": [more] });
    for (name, with, wanted) in [
        (
            "wavelink.send.level",
            json!({ "channel": "c1", "mix": "m1", "value": 60 }),
            to_mix(json!({ "id": "m1", "level": 0.6 })),
        ),
        (
            "wavelink.send.mute",
            json!({ "channel": "c1", "mix": "m1" }),
            to_mix(json!({ "id": "m1", "isMuted": true })),
        ),
        // Pressed again before Wave Link has said that it is muted.
        (
            "wavelink.send.mute",
            json!({ "channel": "c1", "mix": "m1" }),
            to_mix(json!({ "id": "m1", "isMuted": false })),
        ),
        // It is off already, and is told so again.
        (
            "wavelink.send.mute",
            json!({ "channel": "c1", "mix": "m1", "on": false }),
            to_mix(json!({ "id": "m1", "isMuted": false })),
        ),
    ] {
        let hears = press(name, with);
        let asked = far.next().await;
        assert_eq!(
            (&asked["method"], &asked["params"]),
            (&json!("setChannel"), &wanted)
        );
        far.answer(&asked, None).await;
        assert_eq!(hears.await, Ok(Ok(())));
    }
    let hears = press(
        "wavelink.send.mute",
        json!({ "channel": "c2", "mix": "m1" }),
    );
    assert!(hears.await.is_ok_and(|went| went.is_err()));
    running.stop().await;
}
