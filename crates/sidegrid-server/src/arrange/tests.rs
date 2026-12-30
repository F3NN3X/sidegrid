//! With monitors that are only in a file: nothing reaches those of this PC.
use super::made::{Made, Room};
use super::*;
use std::future::pending;

struct Desk {
    arranging: Arc<Arranging>,
    made: Made,
    root: PathBuf,
}

impl Drop for Desk {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn one(path: &str, x: i32) -> One {
    One {
        path: path.into(),
        title: format!("Example {path}"),
        x,
        width: 1920,
        height: 1080,
        rotation: 1,
        refresh: (60, 1),
        ..One::default()
    }
}

/// Both beside each other, and one of them alone.
fn both() -> Vec<One> {
    vec![one("a", 0), one("b", 1920)]
}

fn alone() -> Vec<One> {
    vec![one("b", 0)]
}

impl Desk {
    fn new(name: &str) -> Self {
        let name = format!("sidegrid-monitors-{name}-{}", std::process::id());
        let root = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&root).expect("a folder");
        let file = root.join("made.json");
        let room = Room {
            on: both(),
            saved: both(),
            there: vec!["a".into(), "b".into()],
            ..Room::default()
        };
        std::fs::write(&file, serde_json::to_vec(&room).expect("plain")).expect("written");
        let arranging = Arranging {
            screens: Arc::new(Made(file.clone())),
            waits: Waits {
                app: Duration::from_millis(300),
                shown: Duration::from_millis(300),
                answer: Duration::from_millis(300),
                again: Duration::from_millis(50),
            },
            guard: None,
            ..Arranging::new(root.clone())
        };
        Self {
            arranging: Arc::new(arranging),
            made: Made(file),
            root,
        }
    }

    fn on(&self) -> Vec<One> {
        self.made.read().expect("a room").on
    }

    fn has_mark(&self) -> bool {
        self.root.join("state/monitors-before.json").exists()
    }

    /// An app that is there. It has the question on the monitors, and somebody answers so.
    fn app(&self, shows: bool, answers: Option<bool>) -> tokio::task::JoinHandle<()> {
        let own = Arc::clone(&self.arranging);
        tokio::spawn(async move {
            loop {
                let Some(asked) = own.question(0, Duration::from_millis(50)).await else {
                    continue;
                };
                if shows {
                    own.is_shown(asked.id);
                }
                if let Some(keeps) = answers {
                    own.answer(asked.id, keeps);
                }
                while own.question(asked.id, PATIENCE).await.is_some() {}
            }
        })
    }

    async fn try_it(&self, next: Vec<One>) -> Result<Change, No> {
        let tried = self.arranging.arrange(next, pending());
        timeout(PATIENCE, tried).await.expect("in time")
    }
}

const PATIENCE: Duration = Duration::from_secs(20);

#[tokio::test]
async fn it_stays_only_when_somebody_says_so() {
    let desk = Desk::new("stays");
    let said = desk.try_it(alone()).await.expect_err("nobody can ask");
    let said = said.say;
    assert!(said.contains("app has to run"), "{said}");
    assert!(desk.made.read().expect("a room").shown.is_empty());

    for (shows, answers, why) in [
        (true, None, "Nobody chose Keep"),
        (true, Some(false), "as they were"),
        (false, None, "couldn't be shown"),
    ] {
        let app = desk.app(shows, answers);
        desk.arranging
            .until(PATIENCE, |asked| asked.listens > 0)
            .await;
        let said = desk.try_it(alone()).await.expect_err(why).say;
        assert!(said.contains(why), "{said}");
        assert_eq!(desk.on(), both());
        let shown = desk.made.read().expect("a room").shown;
        assert!(shown.iter().all(|(_, saves)| !saves), "{shown:?}");
        assert!(!desk.has_mark());
        app.abort();
        let _ = app.await;
    }

    let app = desk.app(true, Some(true));
    desk.arranging
        .until(PATIENCE, |asked| asked.listens > 0)
        .await;
    let change = Change {
        before: both(),
        left: alone(),
    };
    assert_eq!(desk.try_it(alone()).await, Ok(change));
    let room = desk.made.read().expect("a room");
    assert_eq!((&room.on, &room.saved), (&alone(), &alone()));
    // It is so already, so nobody is asked.
    let count = room.shown.len();
    assert!(desk.try_it(alone()).await.is_ok());
    assert_eq!(desk.made.read().expect("a room").shown.len(), count);
    app.abort();
}

#[tokio::test]
async fn nothing_is_changed_while_a_monitor_is_away_or_somebody_is_elsewhere() {
    let desk = Desk::new("away");
    let _app = desk.app(true, Some(true));
    desk.arranging
        .until(PATIENCE, |asked| asked.listens > 0)
        .await;
    let more = vec![one("b", 0), one("c", 1920), one("d", 3840)];
    let said = desk.try_it(more).await.expect_err("it is away");
    // A display that runs a scene isn't told what the monitors are called.
    assert_eq!(
        said.say,
        "A monitor isn't connected or is off. Nothing was changed."
    );
    assert_eq!(
        said.named.as_deref(),
        Some("Example c and 1 more aren't connected or are off. Nothing was changed.")
    );
    desk.made
        .change(|room| room.is_remote = true)
        .expect("written");
    let said = desk.try_it(alone()).await.expect_err("it is remote").say;
    assert!(said.contains("Remote Desktop"), "{said}");
    assert!(desk.made.read().expect("a room").shown.is_empty());
}

#[tokio::test]
async fn it_goes_back_when_sidegrid_is_to_stop() {
    let desk = Desk::new("stops");
    let _app = desk.app(true, None);
    desk.arranging
        .until(PATIENCE, |asked| asked.listens > 0)
        .await;
    let is_asked = desk.arranging.until(PATIENCE, |asked| asked.is_open);
    let ends = async {
        is_asked.await;
    };
    let said = desk.arranging.arrange(alone(), ends).await;
    assert!(said.is_err());
    assert_eq!(desk.on(), both());
    assert!(!desk.has_mark());
}

/// As when the session is locked while the question stands.
#[tokio::test]
async fn what_cant_go_back_is_tried_until_it_can_and_nothing_else_is_begun() {
    let desk = Desk::new("stuck");
    let app = desk.app(true, None);
    desk.arranging
        .until(PATIENCE, |asked| asked.listens > 0)
        .await;
    let stuck = desk.made.stuck();
    let locks = async {
        let is_shown = |asked: &Asked| asked.shown.is_some();
        assert!(desk.arranging.until(PATIENCE, is_shown).await);
        std::fs::write(&stuck, b"").expect("written");
    };
    let (said, ()) = tokio::join!(desk.try_it(alone()), locks);
    let returns = Err(No::from(RETURNS));
    assert_eq!(said, returns);
    let mark = mark::read(&desk.root).expect("read").expect("there");
    // The one that nobody kept is no "before".
    assert_eq!(desk.try_it(both()).await, returns);
    let tries = || std::fs::metadata(&stuck).expect("there").len();
    let (began, had) = (Instant::now(), tries());
    while tries() < had + 10 {
        assert!(began.elapsed() < PATIENCE, "it is tried again");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(desk.on(), alone());
    assert_eq!(mark::read(&desk.root).expect("read"), Some(mark));

    std::fs::remove_file(&stuck).expect("removed");
    let turn = timeout(PATIENCE, desk.arranging.turn.lock()).await;
    drop(turn.expect("it is done"));
    assert_eq!(desk.on(), both());
    assert!(!desk.has_mark());
    app.abort();
}

#[tokio::test]
async fn at_a_start_while_it_cant_go_back_it_is_tried_from_then_on() {
    let desk = Desk::new("start");
    mark::write(&desk.root, &both(), &alone()).expect("written");
    let done = desk.made.change(|room| {
        room.on = alone();
        room.is_remote = true;
    });
    done.expect("written");
    desk.arranging.follow_mark();
    assert!(desk.has_mark(), "nothing is known over Remote Desktop");
    let goes_on = tokio::spawn(Arc::clone(&desk.arranging).go_on());
    let returns = |asked: &Asked| asked.returns;
    assert!(desk.arranging.until(PATIENCE, returns).await);
    let done = desk.made.change(|room| room.is_remote = false);
    done.expect("written");
    let done = timeout(PATIENCE, goes_on).await.expect("it ends");
    done.expect("it holds");
    assert_eq!(desk.on(), both());
    assert!(!desk.has_mark());
}

/// A mark of yesterday, and somebody has arranged them by hand since.
#[tokio::test]
async fn an_old_mark_is_nothing_once_somebody_arranged_them_also_after_a_look_in_vain() {
    let own = vec![one("a", 0), one("b", -1920)];
    for stops in [false, true] {
        let desk = Desk::new(if stops { "old-stops" } else { "old" });
        mark::write(&desk.root, &both(), &alone()).expect("written");
        let file = desk.root.join("state/monitors-before.json");
        let text = std::fs::read(&file).expect("there");
        let mut old: serde_json::Value = serde_json::from_slice(&text).expect("JSON");
        old["at"] = (old["at"].as_u64().expect("a time") - 86_400_000).into();
        std::fs::write(&file, old.to_string()).expect("written");
        let done = desk.made.change(|room| {
            room.on = own.clone();
            room.is_remote = true;
        });
        done.expect("written");
        let goes_on = tokio::spawn(Arc::clone(&desk.arranging).go_on());
        let returns = |asked: &Asked| asked.returns;
        assert!(desk.arranging.until(PATIENCE, returns).await);
        let here = || desk.made.change(|room| room.is_remote = false);
        if stops {
            // Still over Remote Desktop, so what is left is for the next start.
            desk.arranging.finish().await;
            assert!(desk.has_mark());
            here().expect("written");
            desk.arranging.finish().await;
        } else {
            here().expect("written");
        }
        let done = timeout(PATIENCE, goes_on).await.expect("it ends");
        done.expect("it holds");
        assert_eq!(desk.on(), own);
        assert!(!desk.has_mark());
    }
}

/// Windows, which takes its time to show them: until it is told to go on.
struct Slow(
    PathBuf,
    std::sync::mpsc::SyncSender<()>,
    Mutex<std::sync::mpsc::Receiver<()>>,
);

impl Screens for Slow {
    fn find(&self) -> Result<Found, String> {
        Made(self.0.clone()).find()
    }

    fn test(&self, all: &[One]) -> Result<(), String> {
        Made(self.0.clone()).test(all)
    }

    fn show(&self, all: &[One], saves: bool) -> Result<(), String> {
        if all == alone() {
            self.1.send(()).expect("somebody waits");
            let goes_on = self.2.lock().expect("one");
            goes_on.recv().expect("somebody says so");
        }
        Made(self.0.clone()).show(all, saves)
    }

    fn last(&self) -> Result<(), String> {
        Made(self.0.clone()).last()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn when_sidegrid_stops_while_windows_is_at_it_they_go_back_after_it() {
    let desk = Desk::new("slow");
    let ((shows, is_at_it), (go_on, goes_on)) = (
        std::sync::mpsc::sync_channel(1),
        std::sync::mpsc::sync_channel(1),
    );
    let slow = Slow(desk.made.0.clone(), shows, Mutex::new(goes_on));
    let arranging = Arc::new(Arranging {
        screens: Arc::new(slow),
        guard: None,
        ..Arranging::new(desk.root.clone())
    });
    arranging.change(|asked| asked.listened = Some(Instant::now()));
    let own = Arc::clone(&arranging);
    // A scene does it, and whoever ran it isn't told of the end.
    let tries = tokio::spawn(async move { own.arrange(alone(), pending()).await });
    let is_at_it = tokio::task::spawn_blocking(move || is_at_it.recv_timeout(PATIENCE));
    is_at_it.await.expect("it holds").expect("it shows them");
    let own = Arc::clone(&arranging);
    let ends = tokio::spawn(async move { own.finish().await });
    assert!(arranging.until(PATIENCE, |asked| asked.ends).await);
    assert!(desk.has_mark(), "it isn't over");
    go_on.send(()).expect("it waits");
    timeout(PATIENCE, ends)
        .await
        .expect("it ends")
        .expect("it holds");
    assert_eq!(desk.on(), both());
    assert!(!desk.has_mark());
    let said = tries.await.expect("it holds");
    assert_eq!(said, Err(No::from(CLOSING)));
    // Nothing is begun any more.
    assert!(arranging.arrange(alone(), pending()).await.is_err());
    assert_eq!(desk.on(), both());
}

#[test]
fn a_try_that_was_cut_short_goes_back_at_the_next_start() {
    let desk = Desk::new("cut");
    let shows = |all: Vec<One>| {
        let done = desk.made.change(|room| room.on = all);
        done.expect("written");
    };
    mark::write(&desk.root, &both(), &alone()).expect("written");
    shows(alone());
    desk.arranging.follow_mark();
    assert_eq!(desk.on(), both());
    assert!(!desk.has_mark());

    // The old one can't be shown any more, so it is what Windows had last.
    mark::write(&desk.root, &[one("gone", 0)], &alone()).expect("written");
    shows(alone());
    desk.arranging.follow_mark();
    assert_eq!(desk.on(), both());
    assert!(!desk.has_mark());

    // Nothing is touched without a mark.
    shows(alone());
    desk.arranging.follow_mark();
    assert_eq!(desk.on(), alone());

    // It is tried again the next time.
    mark::write(&desk.root, &both(), &alone()).expect("written");
    let broken = desk.root.join("other");
    let away = Made(broken);
    assert!(!mark::follow(&desk.root, &away, By::Finder));
    assert!(desk.has_mark());
}

#[test]
fn only_the_app_of_the_user_reaches_windows() {
    let made = || Some(PathBuf::from("made.json"));
    for (is_debug, has_folder, made) in [
        (true, false, None),
        (false, true, None),
        (false, true, made()),
        (true, true, made()),
    ] {
        assert!(chosen(is_debug, has_folder, made).find().is_err());
    }
}
