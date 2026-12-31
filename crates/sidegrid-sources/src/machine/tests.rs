//! The source of what only Windows knows, against a made-up PC.
use super::*;
use crate::host::Host;
use crate::{Recorder, start};
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::watch;

#[derive(Default)]
struct Made {
    /// While it is set, the cards cannot be read.
    broken: Arc<AtomicBool>,
    /// Says which program is in front, while somebody follows it.
    front: Arc<Mutex<Option<watch::Sender<Option<String>>>>>,
}

impl Pc for Made {
    fn uptime(&self) -> Option<f64> {
        Some(90_061.7)
    }
    fn cards(&self) -> Option<Vec<Card>> {
        if self.broken.load(Ordering::SeqCst) {
            return None;
        }
        Some(vec![Card {
            name: "Card one".into(),
            description: Some("Example Ethernet".into()),
            kind: Some(Way::Cable),
            is_real: true,
            cost: Some(25),
            up: true,
            speed: Some(1_000_000_000),
            ip4: Some("192.0.2.7".into()),
            ip6: None,
        }])
    }
    fn display(&self) -> Option<Display> {
        Some(Display {
            width: 1920,
            height: 1080,
            hz: Some(59.94),
        })
    }
    fn processes(&self) -> Option<Vec<Process>> {
        let one = |pid, image: &str, memory| Process {
            pid,
            create: 1,
            image: image.into(),
            cpu: 0,
            memory,
            threads: 3,
        };
        Some(vec![
            one(1, "one.exe", 10),
            one(2, "one.exe", 20),
            one(3, "two.exe", 5),
        ])
    }
    fn front(&self) -> Option<Front> {
        let (say, now) = watch::channel(Some("Editor".to_string()));
        *self.front.lock().unwrap() = Some(say);
        Some(Front {
            now,
            guard: Box::new(()),
        })
    }
    fn identify(&self, process: &Process) -> (String, Option<String>) {
        (process.image.trim_end_matches(".exe").to_string(), None)
    }
}

#[tokio::test(start_paused = true)]
async fn the_pcs_own_things_are_published_and_the_programs_only_while_wanted() {
    let host = std::sync::Arc::new(Recorder::new());
    host.set_wanted(false);
    let running = start(
        std::sync::Arc::new(Machine::on(Made::default())),
        host.clone(),
    );
    tokio::time::sleep(Duration::from_millis(100)).await;
    let values = host.values();
    assert_eq!(values["pc.uptime"], json!(90061));
    // Only what is wanted is read: the uptime is the one thing that is said when nothing is.
    assert!(!values.contains_key("net.cards") && !values.contains_key("display.size"));
    assert!(!values.contains_key("programs"));

    host.set_wanted(true);
    tokio::time::sleep(Duration::from_secs(3)).await;
    let values = host.values();
    assert_eq!(values["net.cards"][0]["state"], json!("Up"));
    assert_eq!(values["net.kind"], json!("cable"));
    assert_eq!(values["display.size"], json!("1920x1080"));
    assert_eq!(values["display.hz"], json!(59.94));
    assert_eq!(values["programs"][0]["name"], json!("one"));
    assert_eq!(values["programs"][0]["count"], json!(2));
    assert_eq!(
        (&values["programs.count"], &values["programs.threads"]),
        (&json!(3), &json!(9))
    );
    // Nothing is published that this source does not say it publishes.
    assert!(values.keys().all(|name| NAMES.contains(&name.as_str())));
    // Nobody wants them any more: the list is emptied, and nothing old is left.
    host.set_wanted(false);
    tokio::time::sleep(Duration::from_secs(3)).await;
    let values = host.values();
    assert_eq!(values["programs"], json!([]));
    assert_eq!(values["programs.count"], json!(null));
    running.stop().await;
}

/// Each name's last value, and when it was published.
type Held = BTreeMap<String, (Value, Instant)>;

/// A host with the server's two rules: a value that is not published again within 12 s is empty, and `fresh` renews only the names
/// of the last `publish`. A page listens to the names it was given, whole, or to `programs.*`-like prefixes and `*`.
struct Server {
    listens: Vec<&'static str>,
    kept: Mutex<(Held, Vec<String>)>,
}

impl Server {
    fn listening(listens: &[&'static str]) -> Arc<Self> {
        Arc::new(Self {
            listens: listens.to_vec(),
            kept: Mutex::default(),
        })
    }

    /// What a page would see now.
    fn seen(&self, name: &str) -> Value {
        let kept = self.kept.lock().unwrap();
        match kept.0.get(name) {
            Some((value, at)) if at.elapsed() < Duration::from_secs(12) => value.clone(),
            _ => Value::Null,
        }
    }

    fn has(&self, name: &str) -> bool {
        self.kept.lock().unwrap().0.contains_key(name)
    }
}

impl Host for Server {
    fn publish(&self, _source: &str, readings: Vec<Reading>) {
        let mut kept = self.kept.lock().unwrap();
        kept.1 = readings.iter().map(|r| r.name.clone()).collect();
        for r in readings {
            kept.0.insert(r.name, (r.value, Instant::now()));
        }
    }
    fn fresh(&self, _source: &str) {
        let mut kept = self.kept.lock().unwrap();
        for name in kept.1.clone() {
            if let Some(held) = kept.0.get_mut(&name) {
                held.1 = Instant::now();
            }
        }
    }
    fn describe(&self, _source: &str, _values: Vec<crate::reading::Described>) {}
    fn state(&self, _source: &str, _state: State) {}
    fn setting(&self, _path: &str) -> Option<Value> {
        None
    }
    fn log(&self, _source: &str, _line: &str) {}
    fn wanted(&self, _source: &str, pattern: &str) -> bool {
        self.listens.iter().any(|l| {
            *l == "*"
                || *l == pattern
                || l.strip_suffix('*')
                    .is_some_and(|below| pattern.starts_with(below))
        })
    }
}

#[tokio::test(start_paused = true)]
async fn nothing_that_is_wanted_goes_empty_in_two_minutes_and_a_card_list_that_cannot_be_read_goes_after_a_minute()
 {
    let host = Server::listening(&["*"]);
    let made = Made::default();
    let broken = made.broken.clone();
    let running = start(Arc::new(Machine::on(made)), host.clone());
    for second in 0..120 {
        tokio::time::sleep(Duration::from_secs(1)).await;
        if second == 20 {
            broken.store(true, Ordering::SeqCst);
        }
        for name in NAMES {
            // The cards are the one thing that is allowed to go, and only once the minute since they were read is near.
            if name.starts_with("net.") && second >= 20 + 50 {
                continue;
            }
            assert_ne!(
                host.seen(name),
                Value::Null,
                "{name} is empty at {second} s"
            );
        }
    }
    assert_eq!(host.seen("net.cards"), Value::Null);
    assert_ne!(host.seen("display.size"), Value::Null);
    running.stop().await;
}

#[tokio::test(start_paused = true)]
async fn only_what_a_page_listens_to_is_read_and_published() {
    let host = Server::listening(&["programs.count"]);
    let running = start(Arc::new(Machine::on(Made::default())), host.clone());
    tokio::time::sleep(Duration::from_secs(40)).await;
    assert_eq!(host.seen("programs.count"), json!(3));
    for name in [
        "programs",
        "programs.threads",
        "net.cards",
        "net.kind",
        "display.size",
        "display.hz",
    ] {
        assert!(!host.has(name), "{name} was published");
    }
    running.stop().await;
}

#[tokio::test(start_paused = true)]
async fn the_program_in_front_is_followed_only_while_wanted_and_a_change_is_said_at_once() {
    let host = Arc::new(Recorder::new());
    host.set_wanted(false);
    let made = Made::default();
    let front = made.front.clone();
    let running = start(Arc::new(Machine::on(made)), host.clone());
    tokio::time::sleep(Duration::from_secs(4)).await;
    assert!(front.lock().unwrap().is_none(), "nobody asked for it");

    host.set_wanted(true);
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(host.values()["programs.front"], json!("Editor"));
    let say = |name: Option<&str>| {
        let front = front.lock().unwrap();
        front.as_ref().unwrap().send(name.map(String::from))
    };
    say(Some("Game")).unwrap();
    tokio::time::sleep(Duration::from_millis(1)).await;
    assert_eq!(host.values()["programs.front"], json!("Game"));
    // The desktop is no program.
    say(None).unwrap();
    tokio::time::sleep(Duration::from_millis(1)).await;
    assert_eq!(host.values()["programs.front"], json!(null));

    say(Some("Game")).unwrap();
    host.set_wanted(false);
    tokio::time::sleep(Duration::from_secs(4)).await;
    assert_eq!(host.values()["programs.front"], json!(null));
    assert!(say(Some("Editor")).is_err(), "it is still followed");
    running.stop().await;
}

#[tokio::test(start_paused = true)]
async fn whoever_opens_a_page_has_the_programs_at_once_and_their_percentages_a_second_later() {
    let host = Arc::new(Recorder::new());
    host.set_wanted(false);
    let running = start(Arc::new(Machine::on(Made::default())), host.clone());
    let cpu = |host: &Recorder| host.values()["programs"][0]["cpu"].clone();
    tokio::time::sleep(Duration::from_millis(2100)).await;
    for _ in 0..2 {
        host.want_only(&["programs", "programs.count"]);
        tokio::time::sleep(Duration::from_millis(50)).await;
        let values = host.values();
        assert_eq!(values["programs"][0]["name"], json!("one"));
        assert_eq!(values["programs.count"], json!(3));
        assert_eq!(cpu(&host), json!(null));
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(cpu(&host), json!(0));
        host.set_wanted(false);
        tokio::time::sleep(Duration::from_millis(2100)).await;
        assert_eq!(host.values()["programs"], json!([]));
    }
    // One that is only counted for another page isn't listed yet.
    host.want_only(&["programs.count"]);
    tokio::time::sleep(Duration::from_millis(50)).await;
    host.want_only(&["programs.count", "programs"]);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(host.values()["programs"][0]["name"], json!("one"));
    running.stop().await;
}
