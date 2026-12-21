//! The notices source against a made-up Windows, and with made-up notifications.
use super::*;
use crate::{Recorder, start};
use serde_json::json;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Made {
    access: Mutex<Access>,
    /// The lists that are read, one at a time; None is a list that could not be read. The last one stays.
    lists: Mutex<Vec<Option<Vec<Notice>>>>,
    watching: AtomicUsize,
    unwatched: AtomicUsize,
}

impl Made {
    fn new(access: Access, lists: Vec<Option<Vec<Notice>>>) -> Arc<Self> {
        Arc::new(Self {
            access: Mutex::new(access),
            lists: Mutex::new(lists),
            watching: AtomicUsize::new(0),
            unwatched: AtomicUsize::new(0),
        })
    }
}

struct Shared(Arc<Made>);

impl Listener for Shared {
    fn access(&self) -> Access {
        *self.0.access.lock().unwrap()
    }
    fn watch(&self, _wake: Box<dyn Fn() + Send + Sync>) -> bool {
        self.0.watching.fetch_add(1, Ordering::SeqCst);
        true
    }
    fn unwatch(&self) {
        self.0.unwatched.fetch_add(1, Ordering::SeqCst);
    }
    fn list(&self, _apps: &[String]) -> Option<Vec<Notice>> {
        let mut lists = self.0.lists.lock().unwrap();
        if lists.len() > 1 {
            lists.remove(0)
        } else {
            lists[0].clone()
        }
    }
}

fn notice(id: &str, app: &str) -> Notice {
    Notice {
        id: id.into(),
        app: app.into(),
        title: "Made up".into(),
        text: "Made up".into(),
        at: 1,
    }
}

async fn wait(seconds: u64) {
    tokio::time::sleep(Duration::from_secs(seconds)).await;
}

fn run(made: &Arc<Made>, apps: Option<serde_json::Value>) -> (Arc<Recorder>, crate::Running) {
    let host = Recorder::new();
    let host = Arc::new(match apps {
        Some(apps) => host.with_setting("notices.apps", apps),
        None => host,
    });
    let running = start(Arc::new(Notices::on(Shared(made.clone()))), host.clone());
    (host, running)
}

#[tokio::test(start_paused = true)]
async fn nothing_is_asked_while_nothing_is_chosen_and_a_refusal_is_said_in_a_sentence() {
    let made = Made::new(Access::Allowed, vec![Some(vec![notice("1", "App one")])]);
    let (host, running) = run(&made, None);
    wait(10).await;
    assert!(matches!(
        host.states().last(),
        Some((_, State::Ok { note: Some(_) }))
    ));
    assert_eq!(made.watching.load(Ordering::SeqCst), 0);
    running.stop().await;

    let made = Made::new(Access::NotAllowed, vec![Some(vec![notice("1", "App one")])]);
    let (host, running) = run(&made, Some(json!(["App one"])));
    wait(10).await;
    assert!(
        matches!(host.states().last(), Some((_, State::Stopped { code, .. })) if code == "not-allowed")
    );
    assert_eq!(made.watching.load(Ordering::SeqCst), 0);
    running.stop().await;
}

#[tokio::test(start_paused = true)]
async fn the_old_ones_are_never_handed_over_not_even_when_the_first_list_fails() {
    // The first list cannot be read, the second has one that was there before, and then a new one comes.
    let made = Made::new(
        Access::Allowed,
        vec![
            None,
            Some(vec![notice("1", "App one")]),
            Some(vec![
                notice("1", "App one"),
                notice("2", "App one"),
                notice("3", "App two"),
            ]),
        ],
    );
    let (host, running) = run(&made, Some(json!(["app one"])));
    wait(70).await;
    let (handed, _) = host.notices();
    assert_eq!(
        handed.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(),
        ["2"]
    );
    assert!(host.log().iter().all(|l| !l.contains("Made up")));
    running.stop().await;
    // The event goes with the source, on a thread that may wait.
    for _ in 0..200 {
        if made.unwatched.load(Ordering::SeqCst) == 1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
        tokio::task::yield_now().await;
    }
    assert_eq!(made.unwatched.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn what_was_handed_over_is_gone_when_the_access_is_or_the_app_leaves_the_list_or_it_goes() {
    let made = Made::new(
        Access::Allowed,
        vec![
            Some(vec![]),
            Some(vec![notice("1", "App one"), notice("2", "App two")]),
        ],
    );
    let (host, running) = run(&made, Some(json!(["app one", "app two"])));
    wait(40).await;
    assert_eq!(host.notices().0.len(), 2);
    // Windows takes the access back: the sentence, the event off, and everything said to be gone.
    *made.access.lock().unwrap() = Access::NotAllowed;
    wait(40).await;
    assert!(matches!(
        host.states().last(),
        Some((_, State::Stopped { .. }))
    ));
    let mut gone = host.notices().1;
    gone.sort();
    assert_eq!(gone, ["1", "2"]);
    assert_eq!(made.unwatched.load(Ordering::SeqCst), 1);
    running.stop().await;
}
