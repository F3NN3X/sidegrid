//! The sound source against a made-up machine.
use super::*;
use crate::{Command, Recorder, start};
use std::sync::Arc;
use std::sync::mpsc;

struct Made(Mutex<Option<Link>>);

impl Machine for Made {
    fn open(&self) -> Result<Link, Stop> {
        Ok(self.0.lock().unwrap().take().expect("opened once"))
    }
}

fn channel(id: &str, kind: Kind, level: u8, muted: bool, in_use: bool) -> Channel {
    Channel {
        id: id.into(),
        name: format!("Name of {id}"),
        kind,
        level,
        muted,
        in_use,
    }
}

async fn settle() {
    tokio::time::sleep(Duration::from_millis(5)).await;
}

#[tokio::test(start_paused = true)]
async fn a_made_up_machine_is_read_commanded_and_measured_only_while_wanted() {
    let (_channels, seen) = watch::channel(Some(vec![
        channel("output:one", Kind::Output, 40, false, true),
        channel("input:two", Kind::Input, 70, true, false),
        channel("app:a.exe", Kind::App, 100, false, false),
        channel("app:b.exe", Kind::App, 20, true, false),
    ]));
    let (levels, heard) = watch::channel(Levels::default());
    let (acts, asked) = mpsc::channel();
    let (measures, measured) = mpsc::channel();
    let link = Link {
        channels: seen,
        levels: heard,
        send: Box::new(move |act| acts.send(act).unwrap()),
        measure: Box::new(move |on| measures.send(on).unwrap()),
        hung: Box::new(|| false),
        guard: Box::new(()),
    };
    let host = Arc::new(Recorder::new());
    host.set_wanted(false);
    let running = start(
        Arc::new(Audio::on(Made(Mutex::new(Some(link))))),
        host.clone(),
    );
    tokio::time::sleep(Duration::from_millis(300)).await;

    let values = host.values();
    assert_eq!(values["audio.channels"].as_array().unwrap().len(), 4);
    assert_eq!(values["audio.outputs"].as_array().unwrap().len(), 1);
    assert_eq!(values["audio.apps"][1]["muted"], json!(true));
    assert_eq!(values["audio.device"], json!("Name of output:one"));
    // Nothing is wanted, so nothing is measured.
    assert_eq!(measured.try_iter().count(), 0);
    levels.send_replace(Levels {
        bands: vec![5.0],
        ..Levels::default()
    });
    settle().await;
    assert!(!host.values().contains_key("audio.devices"));

    host.set_wanted(true);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        measured.try_iter().collect::<Vec<_>>(),
        [Measure {
            meters: true,
            spectrum: true,
            pitch: vec!["output:one".into()],
        }]
    );
    levels.send_replace(Levels {
        devices: vec![Level {
            id: "output:one".into(),
            left: 1.0,
            right: 0.5,
            average: 0.75,
        }],
        bands: vec![5.0, 9.0],
        ..Levels::default()
    });
    settle().await;
    let values = host.values();
    assert_eq!(values["audio.spectrum"], json!([5.0, 9.0]));
    assert_eq!(
        values["audio.devices"][0]["meter"],
        json!({ "left": 100, "right": 50 })
    );
    assert_eq!(values["audio.devices"][0]["peak"], json!(0));
    assert_eq!(values["audio.devices"][0]["rms"], json!(-15));
    assert_eq!(values["audio.devices"][1]["kind"], json!("input"));
    assert_eq!(values["audio.id"], json!("output:one"));
    assert_eq!(values["audio.devices"].as_array().unwrap().len(), 2);

    let command = |name: &str, with| {
        running.command(Command {
            name: name.into(),
            with,
        });
    };
    command(
        "audio.level",
        json!({ "channel": "app:a.exe", "value": 250 }),
    );
    command("audio.mute", json!({ "channel": "app:b.exe" }));
    command("audio.solo", json!({ "channel": "app:a.exe" }));
    command("audio.use", json!({ "channel": "output:one" }));
    command("audio.use", json!({ "channel": "app:a.exe" }));
    command("audio.level", json!({ "channel": "app:gone", "value": 1 }));
    command("audio.level", json!({ "channel": "app:a.exe" }));
    settle().await;
    assert_eq!(
        asked.try_iter().collect::<Vec<_>>(),
        [
            Act::Level {
                id: "app:a.exe".into(),
                level: 100
            },
            Act::Mute {
                id: "app:b.exe".into(),
                muted: false
            },
            // What was asked is what b is, though Windows has not said so: the solo mutes it again.
            Act::Mute {
                id: "app:b.exe".into(),
                muted: true
            },
            Act::Use {
                id: "output:one".into()
            },
        ]
    );
    let log = host.log().join("\n");
    assert!(log.contains("an app cannot be the output in use"));
    assert!(log.contains("that channel is gone"));
    assert!(log.contains("it needs a number as value"));
    // Nobody wants the meters any more: they go off after a while, not at once, and leave nothing old.
    host.set_wanted(false);
    tokio::time::sleep(Duration::from_millis(1000)).await;
    assert_eq!(measured.try_iter().count(), 0);
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(
        measured.try_iter().collect::<Vec<_>>(),
        [Measure::default()]
    );
    assert_eq!(host.values()["audio.devices"][0].get("meter"), None);
    assert_eq!(host.values()["audio.spectrum"], json!([]));
    running.stop().await;
}

#[tokio::test(start_paused = true)]
async fn a_solo_pressed_twice_at_once_gives_back_what_was_and_follows_the_apps_that_come_and_go() {
    let app = |id: &str, muted| channel(id, Kind::App, 50, muted, false);
    let (channels, seen) = watch::channel(Some(vec![
        app("app:a", false),
        app("app:b", true),
        app("app:c", false),
    ]));
    let (_levels, heard) = watch::channel(Levels::default());
    let (acts, asked) = mpsc::channel();
    let link = Link {
        channels: seen,
        levels: heard,
        send: Box::new(move |act| acts.send(act).unwrap()),
        measure: Box::new(|_| {}),
        hung: Box::new(|| false),
        guard: Box::new(()),
    };
    let host = Arc::new(Recorder::new());
    let running = start(
        Arc::new(Audio::on(Made(Mutex::new(Some(link))))),
        host.clone(),
    );
    settle().await;
    let solo = || {
        running.command(Command {
            name: "audio.solo".into(),
            with: json!({ "channel": "app:a" }),
        });
    };
    let mute = |id: &str, muted| Act::Mute {
        id: id.into(),
        muted,
    };
    // Two presses before Windows has said anything: the second finds the first and gives everything back.
    solo();
    solo();
    settle().await;
    assert_eq!(
        asked.try_iter().collect::<Vec<_>>(),
        [
            mute("app:c", true),
            mute("app:a", false),
            mute("app:b", true),
            mute("app:c", false)
        ]
    );
    // An app that begins during a solo is silenced, and a soloed one that quits can still be turned off.
    solo();
    settle().await;
    asked.try_iter().for_each(drop);
    channels.send_replace(Some(vec![
        app("app:a", false),
        app("app:b", true),
        app("app:c", true),
        app("app:d", false),
    ]));
    settle().await;
    assert_eq!(asked.try_iter().collect::<Vec<_>>(), [mute("app:d", true)]);
    channels.send_replace(Some(vec![
        app("app:b", true),
        app("app:c", true),
        app("app:d", true),
    ]));
    settle().await;
    solo();
    settle().await;
    let back: Vec<Act> = asked.try_iter().collect();
    assert!(back.contains(&mute("app:d", false)) && back.contains(&mute("app:b", true)));
    running.stop().await;
}

#[tokio::test(start_paused = true)]
async fn a_chosen_output_is_heard_only_while_it_is_shown_and_comes_back_by_itself() {
    let id = |n: usize| format!("output:{{0.0.0.00000000}}.{{A{n}}}");
    let name = |n: usize| format!("audio.pitch.output-0-0-0-00000000-a{n}");
    let one = |n| channel(&id(n), Kind::Output, 50, false, n == 0);
    let mic = channel("input:mic", Kind::Input, 50, false, false);
    let all = || Some((0..6).map(one).chain([mic.clone()]).collect::<Vec<_>>());
    let (channels, seen) = watch::channel(all());
    let (levels, heard) = watch::channel(Levels::default());
    let (measures, measured) = mpsc::channel();
    let link = Link {
        channels: seen,
        levels: heard,
        send: Box::new(|_| {}),
        measure: Box::new(move |on: Measure| measures.send(on).unwrap()),
        hung: Box::new(|| false),
        guard: Box::new(()),
    };
    let host = Arc::new(Recorder::new());
    host.set_wanted(false);
    let running = start(
        Arc::new(Audio::on(Made(Mutex::new(Some(link))))),
        host.clone(),
    );
    let look = async |milliseconds| {
        tokio::time::sleep(Duration::from_millis(milliseconds)).await;
        let all: Vec<Measure> = measured.try_iter().collect();
        all.into_iter().map(|on| on.pitch).collect::<Vec<_>>()
    };
    assert!(look(600).await.is_empty(), "nobody looks");
    // One that is there, one that isn't, and a microphone, which is never opened.
    host.want_only(&[&name(1), &name(9), "audio.pitch.input-mic"]);
    assert_eq!(look(300).await, [vec![id(1)]]);
    levels.send_replace(Levels {
        pitch: vec![(id(1), vec![7.0])],
        ..Levels::default()
    });
    settle().await;
    assert_eq!(host.values()[&name(1)], json!([7.0]));
    assert!(!host.values().contains_key("audio.spectrum"));

    // Pulled out, and put in again.
    channels.send_replace(Some(vec![one(0)]));
    assert_eq!(look(300).await, [Vec::<String>::new()]);
    assert_eq!(host.values()[&name(1)], json!([]));
    channels.send_replace(all());
    assert_eq!(look(300).await, [vec![id(1)]]);

    // No more than a few at once, and those that were first stay.
    let many: Vec<String> = (0..6).map(name).collect();
    host.want_only(&many.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(look(300).await, [vec![id(1), id(0), id(2), id(3)]]);
    assert!(host.log().join("\n").contains("more than 4 outputs"));
    host.set_wanted(false);
    assert!(look(1000).await.is_empty(), "a page that comes and goes");
    assert_eq!(look(1500).await, [Vec::<String>::new()]);
    assert_eq!(host.values()[&name(1)], json!([]));
    running.stop().await;
}
