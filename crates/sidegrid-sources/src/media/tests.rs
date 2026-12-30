//! The media source against a made-up session.
use super::*;
use crate::{Command, Recorder, start};
use serde_json::json;
use std::sync::Mutex;
use std::sync::mpsc;

struct Made(Mutex<Option<Link>>);

impl Machine for Made {
    fn open(&self) -> Result<Link, Stop> {
        Ok(self.0.lock().unwrap().take().expect("opened once"))
    }
}

const PNG: [u8; 10] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0];

fn track(title: &str, position: f64, cover: u64) -> Track {
    Track {
        key: title.into(),
        title: title.into(),
        artist: "Somebody".into(),
        app: "Player".into(),
        playing: true,
        length: Some(180.0),
        position: Some(position),
        cover: (cover, (cover > 0).then(|| Arc::new(PNG.to_vec()))),
        tint: (cover > 0).then(|| "#c82828".into()),
        ..Track::default()
    }
}

async fn settle() {
    tokio::time::sleep(Duration::from_millis(5)).await;
}

#[tokio::test(start_paused = true)]
async fn what_plays_is_published_and_the_position_moves_on_by_itself() {
    let (tracks, seen) = watch::channel(None);
    let (acts, asked) = mpsc::channel();
    let link = Link {
        tracks: seen,
        send: Box::new(move |act, hears| {
            hears.into_iter().for_each(|hears| hears.tell(Did::Done));
            acts.send(act).unwrap();
        }),
        hung: Box::new(|| false),
        guard: Box::new(()),
    };
    let host = Arc::new(Recorder::new());
    let running = start(
        Arc::new(Media::on(Made(Mutex::new(Some(link))))),
        host.clone(),
    );
    settle().await;
    // No session: empty, and ok.
    assert_eq!(host.values()["media.title"], Value::Null);
    assert_eq!(host.values()["media.playing"], json!(false));

    tracks.send_replace(Some(track("First", 10.0, 1)));
    settle().await;
    let values = host.values();
    assert_eq!(values["media.title"], json!("First"));
    assert_eq!(values["media.position"], json!(10));
    assert_eq!(values["media.tint"], json!("#c82828"));
    assert!(
        values["media.cover"]
            .as_str()
            .unwrap()
            .starts_with("/pictures/media.cover")
    );
    tokio::time::sleep(Duration::from_millis(3100)).await;
    assert_eq!(host.values()["media.position"], json!(13));

    // A small step off where it leads is not a jump; a large one is, and is published at once.
    tracks.send_replace(Some(track("First", 13.4, 1)));
    settle().await;
    assert_eq!(host.values()["media.position"], json!(13));
    tracks.send_replace(Some(track("First", 90.0, 1)));
    settle().await;
    assert_eq!(host.values()["media.position"], json!(90));

    // Twice as fast from here on, as a podcast is heard.
    let fast = Track {
        rate: Some(2.0),
        ..track("First", 91.0, 1)
    };
    tracks.send_replace(Some(fast));
    settle().await;
    tokio::time::sleep(Duration::from_millis(3100)).await;
    assert_eq!(host.values()["media.position"], json!(97));

    // The next track has no cover yet: not the last one's.
    tracks.send_replace(Some(track("Second", 0.0, 0)));
    settle().await;
    assert_eq!(host.values()["media.title"], json!("Second"));
    assert_eq!(host.values()["media.cover"], Value::Null);
    assert_eq!(host.values()["media.tint"], Value::Null);

    for (name, with) in [
        ("media.seek", json!({ "value": 500 })),
        ("media.seek", json!({ "value": "far" })),
        ("media.play", json!({})),
        // It plays already, as far as anybody said.
        ("media.play", json!({ "on": true })),
    ] {
        running.command(Command {
            name: name.into(),
            with,
        });
    }
    settle().await;
    assert_eq!(
        asked.try_iter().collect::<Vec<_>>(),
        [Act::Seek(180.0), Act::PlayPause, Act::Play]
    );
    assert!(
        host.log()
            .iter()
            .any(|l| l.contains("media.seek: it needs a number"))
    );
    running.stop().await;
}

/// What a button does next must not begin when this came to nothing.
#[tokio::test(start_paused = true)]
async fn whoever_presses_hears_what_the_player_made_of_it() {
    let (_tracks, seen) = watch::channel(None);
    let (asks, asked) = mpsc::channel::<(Act, Option<Hears>)>();
    let link = Link {
        tracks: seen,
        send: Box::new(move |act, hears| asks.send((act, hears)).unwrap()),
        hung: Box::new(|| false),
        guard: Box::new(()),
    };
    let host = Arc::new(Recorder::new());
    let running = start(Arc::new(Media::on(Made(Mutex::new(Some(link))))), host);
    settle().await;
    let press = |name: &str, with: Value| {
        let name = name.to_string();
        let hears = running.asks().ask(Command { name, with });
        hears.expect("it is taken").expect("it says how it went")
    };
    let off = || json!({ "on": false });
    for (name, with, did, is_done) in [
        ("media.next", json!({}), Some(Did::Done), true),
        ("media.next", json!({}), Some(Did::Not), false),
        ("media.next", json!({}), Some(Did::Refused), false),
        ("media.next", json!({}), None, false),
        ("media.play", off(), Some(Did::Not), true),
        ("media.play", off(), Some(Did::Refused), false),
    ] {
        let hears = press(name, with);
        settle().await;
        let (_, windows) = asked.try_recv().expect("Windows is asked");
        let windows = windows.expect("somebody waits");
        did.into_iter().for_each(|did| windows.tell(did));
        assert_eq!(hears.await.unwrap().is_ok(), is_done, "{name} {did:?}");
        assert!(windows.is_gone());
    }
    let hears = press("media.seek", json!({ "value": 5 }));
    assert!(hears.await.unwrap().is_err(), "nobody knows in what");
    assert!(asked.try_recv().is_err());
    running.stop().await;
}

#[tokio::test(start_paused = true)]
async fn a_call_that_hangs_makes_the_source_say_waiting_and_ok_when_it_is_back() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let hung = Arc::new(AtomicBool::new(false));
    let (_tracks, seen) = watch::channel(None);
    let link = Link {
        tracks: seen,
        send: Box::new(|_, _| {}),
        hung: Box::new({
            let hung = hung.clone();
            move || hung.load(Ordering::SeqCst)
        }),
        guard: Box::new(()),
    };
    let host = Arc::new(Recorder::new());
    let running = start(
        Arc::new(Media::on(Made(Mutex::new(Some(link))))),
        host.clone(),
    );
    settle().await;
    hung.store(true, Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(matches!(host.states().last(), Some((_, State::Waiting))));
    hung.store(false, Ordering::SeqCst);
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(matches!(host.states().last(), Some((_, State::Ok { .. }))));
    running.stop().await;
}
