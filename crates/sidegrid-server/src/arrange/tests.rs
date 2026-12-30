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

    async fn try_it(&self, next: Vec<One>) -> Result<Change, String> {
        let tried = self.arranging.arrange(next, pending());
        timeout(PATIENCE, tried).await.expect("in time")
    }
}

const PATIENCE: Duration = Duration::from_secs(20);

#[tokio::test]
async fn it_stays_only_when_somebody_says_so() {
    let desk = Desk::new("stays");
    let said = desk.try_it(alone()).await.expect_err("nobody can ask");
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
        let said = desk.try_it(alone()).await.expect_err(why);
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
    assert_eq!(
        said,
        "Example c and 1 more aren't connected or are off. Nothing was changed."
    );
    desk.made
        .change(|room| room.is_remote = true)
        .expect("written");
    let said = desk.try_it(alone()).await.expect_err("it is remote");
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
    mark::follow(&desk.root, &away);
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
