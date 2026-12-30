//! The sound source against a made-up machine.
use super::*;
use crate::{Command, Recorder, start};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

/// It only counts how often Windows' settings were asked for: a test never opens them.
struct Made(Mutex<Option<Link>>, Arc<AtomicUsize>);

impl Made {
    fn of(link: Link) -> Self {
        Self(Mutex::new(Some(link)), Arc::default())
    }
}

impl Machine for Made {
    fn open(&self) -> Result<Link, Stop> {
        Ok(self.0.lock().unwrap().take().expect("opened once"))
    }

    fn settings(&self) {
        self.1.fetch_add(1, Ordering::SeqCst);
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
        for_calls: in_use,
    }
}

/// A Windows that does all it is asked.
fn does(acts: mpsc::Sender<Act>) -> Box<dyn Fn(Vec<Act>, Option<Hears>) + Send + Sync> {
    Box::new(move |all, hears| {
        if let Some(hears) = hears {
            let _ = hears.send(vec![Ok(()); all.len()]);
        }
        all.into_iter().for_each(|act| acts.send(act).unwrap());
    })
}

/// What was muted for a solo stays known until Windows has given it back.
#[tokio::test(start_paused = true)]
async fn a_solo_is_never_lost_on_its_way_back() {
    let app = |id: &str, muted| channel(id, Kind::App, 50, muted, false);
    let (acts, asked) = mpsc::channel();
    let link = |b: bool| {
        let (channels, seen) = watch::channel(Some(vec![app("app:a", b), app("app:b", b)]));
        let (levels, heard) = watch::channel(Levels::default());
        let acts = acts.clone();
        Link {
            channels: seen,
            levels: heard,
            send: Box::new(move |all, hears| acts.send((all, hears)).unwrap()),
            measure: Box::new(|_| {}),
            hung: Box::new(|| false),
            guard: Box::new((channels, levels)),
        }
    };
    let audio = Arc::new(Audio::on(Made::of(link(false))));
    let host = Arc::new(Recorder::new());
    let mut running = start(audio.clone(), host.clone());
    settle().await;
    let press = |running: &crate::Running, id: &str, on: bool| {
        let with = json!({ "channel": id, "on": on });
        let name = "audio.solo".to_string();
        let hears = running.asks().ask(Command { name, with });
        hears.expect("it is taken").expect("it says how it went")
    };
    let next = async || {
        settle().await;
        let (acts, windows) = asked.try_recv().expect("Windows is asked");
        let mute = |act: &Act| match act {
            Act::Mute { id, muted, .. } => (id.clone(), *muted),
            other => panic!("{other:?}"),
        };
        (
            acts.iter().map(mute).collect::<Vec<_>>(),
            windows.expect("somebody waits"),
        )
    };
    let of = |id: &str, muted| (id.to_string(), muted);
    let before = [of("app:a", false), of("app:b", false)];
    let hears = press(&running, "app:a", true);
    let (acts, windows) = next().await;
    assert_eq!(acts, [of("app:b", true)]);
    windows.send(vec![Ok(())]).unwrap();
    assert_eq!(hears.await, Ok(Ok(())));

    // Windows' sound is away. Then the source ends before the answer.
    let hears = press(&running, "app:a", false);
    let (acts, windows) = next().await;
    assert_eq!(acts, before);
    windows.send(vec![Err(No::Refused); 2]).unwrap();
    assert!(hears.await.unwrap().is_err());
    let hears = press(&running, "app:a", false);
    let (acts, _waits) = next().await;
    assert_eq!(acts, before);
    running.stop().await;
    assert!(hears.await.is_err());
    *audio.machine.0.lock().unwrap() = Some(link(true));
    running = start(audio.clone(), host);
    settle().await;

    // It takes long, and another solo begins: what that one gives back is how it was before both.
    let _hears = press(&running, "app:a", false);
    let (acts, _slow) = next().await;
    assert_eq!(acts, before);
    tokio::time::sleep(SETTLING * 2).await;
    let hears = press(&running, "app:b", true);
    let (acts, windows) = next().await;
    windows.send(vec![Ok(()); acts.len()]).unwrap();
    assert_eq!(hears.await, Ok(Ok(())));
    let hears = press(&running, "app:b", false);
    let (acts, windows) = next().await;
    assert_eq!(acts, before);
    // Both were closed by then, so there is nothing left to give back, and nothing for a later one.
    windows.send(vec![Err(No::Gone); 2]).unwrap();
    assert_eq!(hears.await, Ok(Ok(())));
    assert!(audio.solos().is_empty());
    running.stop().await;
}

/// What a button does next must not begin before Windows has done this: it can be to record, with this microphone.
#[tokio::test(start_paused = true)]
async fn a_mute_is_done_only_once_windows_says_so_and_a_volume_holds_nobody_up() {
    let (_channels, seen) = watch::channel(Some(vec![
        channel("input:mic", Kind::Input, 70, false, true),
        channel("app:a", Kind::App, 70, false, false),
        channel("app:b", Kind::App, 70, false, false),
    ]));
    let (_levels, heard) = watch::channel(Levels::default());
    let (acts, asked) = mpsc::channel();
    let link = Link {
        channels: seen,
        levels: heard,
        send: Box::new(move |all, hears| acts.send((all, hears)).unwrap()),
        measure: Box::new(|_| {}),
        hung: Box::new(|| false),
        guard: Box::new(()),
    };
    let host = Arc::new(Recorder::new());
    let running = start(Arc::new(Audio::on(Made::of(link))), host.clone());
    settle().await;
    let press = async |name: &str, with: Value| {
        let name = name.to_string();
        let hears = running.asks().ask(Command { name, with });
        let hears = tokio::spawn(hears.expect("it is taken").expect("it says how it went"));
        settle().await;
        let (acts, windows) = asked.try_recv().expect("Windows is asked");
        assert!(!hears.is_finished(), "it isn't done yet");
        let hears = async { hears.await.unwrap().expect("an answer") };
        (hears, acts, windows.expect("somebody waits"))
    };
    let mic = || json!({ "channel": "input:mic" });
    let (hears, _, windows) = press("audio.mute", mic()).await;
    windows.send(vec![Err(No::Refused)]).unwrap();
    let why = "Windows didn't mute Name of input:mic.";
    assert_eq!(hears.await, Err(why.into()));
    // It isn't muted, so the next press asks for the same.
    let (hears, acts, windows) = press("audio.mute", mic()).await;
    assert!(matches!(acts[..], [Act::Mute { muted: true, .. }]));
    windows.send(vec![Ok(())]).unwrap();
    assert_eq!(hears.await, Ok(()));
    let (hears, _, windows) = press("audio.mute", mic()).await;
    assert!(hears.await.is_err_and(|why| why.contains("didn't answer")));
    assert!(windows.is_closed(), "it isn't done later");

    let with = json!({ "channel": "input:mic", "value": 3 });
    let (hears, _, _windows) = press("audio.level", with).await;
    let began = Instant::now();
    assert_eq!(hears.await, Ok(()));
    assert!(began.elapsed() < Duration::from_millis(100));

    // A solo that Windows refuses isn't on, and is asked for again.
    let on = || json!({ "channel": "app:a", "on": true });
    for (went, alone) in [(Err(No::Refused), Value::Null), (Ok(()), json!("app:a"))] {
        let (hears, acts, windows) = press("audio.solo", on()).await;
        assert!(matches!(&acts[0], Act::Mute { id, muted: true, by: By::Solo } if id == "app:b"));
        windows.send(vec![went; acts.len()]).unwrap();
        assert_eq!(hears.await.is_ok(), went.is_ok());
        settle().await;
        assert_eq!(host.values()["audio.soloed"], alone);
    }
    running.stop().await;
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
        send: does(acts),
        measure: Box::new(move |on| measures.send(on).unwrap()),
        hung: Box::new(|| false),
        guard: Box::new(()),
    };
    let host = Arc::new(Recorder::new());
    host.set_wanted(false);
    let running = start(Arc::new(Audio::on(Made::of(link))), host.clone());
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
            ..Level::default()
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
    // It is on already.
    command("audio.solo", json!({ "channel": "app:a.exe", "on": true }));
    command("audio.mute", json!({ "channel": "app:b.exe", "on": true }));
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
                muted: false,
                by: By::Person,
            },
            // What was asked is what b is, though Windows has not said so: the solo mutes it again.
            Act::Mute {
                id: "app:b.exe".into(),
                muted: true,
                by: By::Solo,
            },
            // And so again: it is told what to be, not to turn over.
            Act::Mute {
                id: "app:b.exe".into(),
                muted: true,
                by: By::Person,
            },
            Act::Use {
                id: "output:one".into()
            },
        ]
    );
    let log = host.log().join("\n");
    assert!(log.contains("an app cannot be chosen as the output or microphone"));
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
        send: does(acts),
        measure: Box::new(|_| {}),
        hung: Box::new(|| false),
        guard: Box::new(()),
    };
    let host = Arc::new(Recorder::new());
    let running = start(Arc::new(Audio::on(Made::of(link))), host.clone());
    settle().await;
    let solo = || {
        running.command(Command {
            name: "audio.solo".into(),
            with: json!({ "channel": "app:a" }),
        });
    };
    let of = |id: &str, muted, by| Act::Mute {
        id: id.into(),
        muted,
        by,
    };
    let mute = |id: &str, muted| of(id, muted, By::Back);
    let solo_mute = |id: &str| of(id, true, By::Solo);
    // Two presses before Windows has said anything: the second finds the first and gives everything back.
    solo();
    solo();
    settle().await;
    assert_eq!(
        asked.try_iter().collect::<Vec<_>>(),
        [
            solo_mute("app:c"),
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
    assert_eq!(asked.try_iter().collect::<Vec<_>>(), [solo_mute("app:d")]);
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
async fn told_to_mute_everything_else_it_does_so_when_only_the_apps_were_muted_for_it() {
    let (_channels, seen) = watch::channel(Some(vec![
        channel("app:a", Kind::App, 50, false, false),
        channel("app:b", Kind::App, 50, false, false),
        channel("input:mic", Kind::Input, 50, false, true),
    ]));
    let (_levels, heard) = watch::channel(Levels::default());
    let (acts, asked) = mpsc::channel();
    let link = Link {
        channels: seen,
        levels: heard,
        send: does(acts),
        measure: Box::new(|_| {}),
        hung: Box::new(|| false),
        guard: Box::new(()),
    };
    let host = Arc::new(Recorder::new());
    let running = start(Arc::new(Audio::on(Made::of(link))), host.clone());
    settle().await;
    for name in ["audio.solo", "audio.solo-all"] {
        running.command(Command {
            name: name.into(),
            with: json!({ "channel": "app:a", "on": true }),
        });
    }
    settle().await;
    let mute = |id: &str| Act::Mute {
        id: id.into(),
        muted: true,
        by: By::Solo,
    };
    assert_eq!(
        asked.try_iter().collect::<Vec<_>>(),
        [mute("app:b"), mute("input:mic")]
    );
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
        send: Box::new(|_, _| {}),
        measure: Box::new(move |on: Measure| measures.send(on).unwrap()),
        hung: Box::new(|| false),
        guard: Box::new(()),
    };
    let host = Arc::new(Recorder::new());
    host.set_wanted(false);
    let running = start(Arc::new(Audio::on(Made::of(link))), host.clone());
    let look = async |milliseconds| {
        tokio::time::sleep(Duration::from_millis(milliseconds)).await;
        let all: Vec<Measure> = measured.try_iter().collect();
        all.into_iter().map(|on| on.pitch).collect::<Vec<_>>()
    };
    assert!(look(600).await.is_empty(), "nobody looks");
    // One that is there, and one that isn't.
    host.want_only(&[&name(1), &name(9)]);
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
    assert!(host.log().join("\n").contains("more than 4 devices"));
    host.set_wanted(false);
    assert!(look(1000).await.is_empty(), "a page that comes and goes");
    assert_eq!(look(1500).await, [Vec::<String>::new()]);
    assert_eq!(host.values()[&name(1)], json!([]));
    running.stop().await;
}

/// A made-up microphone: that it is one of those that are measured is what opens a real one.
#[tokio::test(start_paused = true)]
async fn a_microphone_is_open_only_while_a_page_names_it_and_never_while_it_is_muted() {
    let mic = |muted| channel("input:mic", Kind::Input, 50, muted, false);
    let output = channel("output:one", Kind::Output, 50, false, true);
    let (channels, seen) = watch::channel(Some(vec![output.clone(), mic(false)]));
    let (levels, heard) = watch::channel(Levels::default());
    let (measures, measured) = mpsc::channel();
    let link = Link {
        channels: seen,
        levels: heard,
        send: Box::new(|_, _| {}),
        measure: Box::new(move |on: Measure| measures.send(on).unwrap()),
        hung: Box::new(|| false),
        guard: Box::new(()),
    };
    let host = Arc::new(Recorder::new());
    let audio = Audio::on(Made::of(link));
    let running = start(Arc::new(audio), host.clone());
    let look = async || {
        tokio::time::sleep(Duration::from_millis(300)).await;
        let last = measured.try_iter().last();
        last.map(|on: Measure| on.pitch)
    };
    const MIC: &str = "audio.microphone.input-mic";
    let on = Some(vec!["input:mic".to_string()]);
    // Everything is wanted, as by a wide name or a rule, and no page names it.
    assert_eq!(look().await, Some(vec!["output:one".to_string()]));
    host.want_only(&["audio.spectrum"]);
    look().await;
    host.want_only(&["audio.pitch.input-mic"]);
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(look().await, Some(vec![]), "that name is an output's");
    host.want_only(&[MIC]);
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(look().await, on);
    levels.send_replace(Levels {
        pitch: vec![("input:mic".into(), vec![7.0])],
        refused: true,
        ..Levels::default()
    });
    settle().await;
    assert_eq!(host.values()[MIC], json!([7.0]));
    let note = || match host.states().pop() {
        Some((_, State::Ok { note })) => note,
        other => panic!("{other:?}"),
    };
    assert!(note().is_some_and(|say| say.contains("microphone")));

    // Muted, it is closed and silent, and heard again after it.
    channels.send_replace(Some(vec![output.clone(), mic(true)]));
    assert_eq!(look().await, Some(vec![]));
    assert_eq!(host.values()[MIC], json!(vec![0.0; spectrum::BANDS]));
    assert_eq!(note(), None);
    channels.send_replace(Some(vec![output, mic(false)]));
    assert_eq!(look().await, on);
    // Nobody looks: at once, and not after a while as with an output.
    host.set_wanted(false);
    assert_eq!(look().await, Some(vec![]));
    assert_eq!(host.values()[MIC], json!([]));
    running.stop().await;
}

/// A PC whose sound can't be read.
struct Broken(Arc<AtomicUsize>);

impl Machine for Broken {
    fn open(&self) -> Result<Link, Stop> {
        Err(Stop::new(
            "unavailable",
            "No audio system available. Check Windows sound settings.",
        ))
    }

    fn settings(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[tokio::test(start_paused = true)]
async fn windows_page_for_sound_is_opened_also_when_its_sound_cant_be_read() {
    let opened = Arc::new(AtomicUsize::new(0));
    let audio = Arc::new(Audio::on(Broken(opened.clone())));
    let running = start(audio, Arc::new(Recorder::new()));
    settle().await;
    // What is sent with it is nothing that it looks at.
    let asked = |name: &str| Command {
        name: name.into(),
        with: json!({ "channel": "app:a", "page": "privacy" }),
    };
    assert!(running.asks().at_once(&asked("audio.settings")));
    assert!(!running.asks().at_once(&asked("audio.mute")));
    assert_eq!(opened.load(Ordering::SeqCst), 1);
    running.stop().await;
}

/// Windows can use one microphone for calls and another for everything else. Nothing here is a real one.
#[tokio::test(start_paused = true)]
async fn a_microphone_is_chosen_as_an_output_is_and_the_one_for_calls_is_told_apart() {
    let input = |id: &str, in_use, for_calls| Channel {
        for_calls,
        ..channel(id, Kind::Input, 70, false, in_use)
    };
    let (channels, seen) = watch::channel(Some(vec![
        channel("output:one", Kind::Output, 40, false, false),
        input("input:desk", true, false),
        input("input:head", false, true),
    ]));
    let (_levels, heard) = watch::channel(Levels::default());
    let (acts, asked) = mpsc::channel();
    let link = Link {
        channels: seen,
        levels: heard,
        send: does(acts),
        measure: Box::new(|_| {}),
        hung: Box::new(|| false),
        guard: Box::new(()),
    };
    let host = Arc::new(Recorder::new());
    let running = start(Arc::new(Audio::on(Made::of(link))), host.clone());
    settle().await;
    let values = host.values();
    assert_eq!(values["audio.input.id"], json!("input:desk"));
    assert_eq!(
        values["audio.input.calls.name"],
        json!("Name of input:head")
    );
    // A microphone in use is no output in use.
    assert_eq!(values["audio.id"], Value::Null);

    running.command(Command {
        name: "audio.use".into(),
        with: json!({ "channel": "input:head" }),
    });
    settle().await;
    assert_eq!(
        asked.try_iter().collect::<Vec<_>>(),
        [Act::Use {
            id: "input:head".into()
        }]
    );
    let desk = input("input:desk", false, false);
    channels.send_replace(Some(vec![input("input:head", true, true), desk]));
    settle().await;
    assert_eq!(host.values()["audio.input.id"], json!("input:head"));
    tokio::time::sleep(TAKES * 2).await;
    assert!(host.log().is_empty(), "Windows took it");
    // One that Windows doesn't take, such as one unplugged just then, is said once, and not which.
    running.command(Command {
        name: "audio.use".into(),
        with: json!({ "channel": "input:desk" }),
    });
    tokio::time::sleep(TAKES * 3).await;
    let log = host.log();
    assert!(log.len() == 1 && log[0].contains("didn't take") && !log[0].contains("desk"));
    channels.send_replace(Some(Vec::new()));
    settle().await;
    assert_eq!(host.values()["audio.input.calls.id"], Value::Null);
}
