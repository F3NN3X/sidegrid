//! From what the studio sends to the values on a page, with stand-ins for every service: nothing here leaves this PC.
#[path = "support/stand_ins.rs"]
mod stand_ins;
mod support;

use serde_json::{Value, json};
use sidegrid_formats::types::{WireConnectionKinds, WireConnections, WirePlaces, WireTried};
use stand_ins::{ANSWER, BERGEN, LINK_KEY, OTHER_KEY, PASSWORD, obs, services};
use std::net::SocketAddr;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use support::{PATIENCE, Server, told};

const STAND_IN: &str = "SIDEGRID_TEST_STAND_IN";
const WRONG_PASSWORD: &str = "obs-wrong-2208";

/// Not a test: the server itself, in a process that asks the stand-in instead of the internet. The tests start it.
#[test]
fn the_server_with_a_stand_in() {
    let Ok(at) = std::env::var(STAND_IN) else {
        return;
    };
    sidegrid_sources::stand_in(at.parse().expect("an address"));
    let _ = sidegrid_server::serve::run(None);
}

fn start(name: &str, stand_in: SocketAddr) -> Server {
    let root = std::env::temp_dir().join(format!("sidegrid-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let mut command = Command::new(std::env::current_exe().expect("this program"));
    command
        .args(["--exact", "the_server_with_a_stand_in", "--nocapture"])
        .env(STAND_IN, stand_in.to_string())
        .env("SIDEGRID_DATA_DIR", &root)
        .env("SIDEGRID_PORT", "0")
        .env("SIDEGRID_SOURCES", "weather,calendar,obs")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    Server::by(root, command)
}

/// The studio, with all it was ever told.
struct Studio {
    server: Server,
    heard: Mutex<Vec<u8>>,
}

impl Studio {
    fn ask(&self, method: &str, path: &str, body: &Value) -> (u16, Value) {
        let body = if body.is_null() {
            String::new()
        } else {
            body.to_string()
        };
        let reply = self.server.as_app(method, path, &[], body.as_bytes());
        self.heard.lock().expect("kept").extend(&reply.body);
        let said = if reply.body.is_empty() {
            Value::Null
        } else {
            told(&reply)
        };
        (reply.status, said)
    }

    fn get(&self, path: &str) -> Value {
        let (status, said) = self.ask("GET", path, &Value::Null);
        assert_eq!(status, 200, "{path}: {said}");
        said
    }

    fn add(&self, connection: &Value) -> String {
        let (status, said) = self.ask("POST", "/api/connections", connection);
        assert_eq!(status, 201, "{said}");
        said["id"].as_str().expect("an id").to_string()
    }

    fn attempt(&self, connection: &Value) -> (bool, String) {
        let (status, said) = self.ask("POST", "/api/connection-try", connection);
        assert_eq!(status, 200, "{said}");
        let WireTried { ok, say } = serde_json::from_value(said).expect("as the schema has it");
        (ok, say)
    }

    /// Asks until the connection is doing this, and gives what it says.
    fn until(&self, id: &str, state: &str) -> String {
        self.wait(&format!("{id} is {state}"), || {
            let all = self.get("/api/connections");
            let _: WireConnections = serde_json::from_value(all.clone()).expect("as the schema");
            let mut all = all["connections"].as_array().expect("a list").iter();
            let own = all.find(|c| c["id"] == id)?;
            (own["state"] == state).then(|| own["say"].as_str().unwrap_or_default().to_string())
        })
    }

    fn value(&self, name: &str, is: &dyn Fn(&Value) -> bool) {
        self.wait(name, || {
            let now = self.get(&format!("/api/values/now?names={name}"));
            is(&now["set"][name]).then_some(())
        });
    }

    fn wait<T>(&self, what: &str, look: impl Fn() -> Option<T>) -> T {
        let began = Instant::now();
        loop {
            if let Some(found) = look() {
                return found;
            }
            assert!(began.elapsed() < PATIENCE, "{what}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// Every file below a folder that has one of these in it.
fn with(folder: &Path, keys: &[&str], found: &mut Vec<String>) -> usize {
    let mut looked = 0;
    for entry in std::fs::read_dir(folder).expect("a folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            looked += with(&path, keys, found);
            continue;
        }
        // SQLite holds its files, and lets them be read. One that went in between has nothing in it.
        let bytes = std::fs::read(&path).unwrap_or_default();
        looked += 1;
        let name = path.display();
        found.extend(which(&bytes, keys).map(|key| format!("{key} is in {name}")));
    }
    looked
}

fn which<'a>(bytes: &[u8], keys: &'a [&str]) -> impl Iterator<Item = &'a str> {
    let is_in = |key: &&&str| bytes.windows(key.len()).any(|part| part == key.as_bytes());
    let found: Vec<_> = keys.iter().filter(is_in).copied().collect();
    found.into_iter()
}

#[test]
fn from_add_to_values_without_a_restart_and_no_key_is_seen_again() {
    let services = services();
    let (obs_at, answers) = obs();
    let (elsewhere, never) = obs();
    let studio = Studio {
        server: start("connections", services.at),
        heard: Mutex::default(),
    };
    let count = |part: &str| {
        let asked = services.asked.lock().expect("kept");
        asked.iter().filter(|path| path.contains(part)).count()
    };

    let kinds = studio.get("/api/connection-kinds");
    let kinds: WireConnectionKinds = serde_json::from_value(kinds).expect("as the schema has it");
    let kinds: Vec<_> = kinds.kinds.iter().map(|k| k.for_.as_str()).collect();
    assert_eq!(kinds, ["calendar", "obs", "weather"]);
    assert_eq!(count("/"), 0, "nothing goes out before somebody asks");

    let found = studio.get("/api/places?name=Oslo");
    let found: WirePlaces = serde_json::from_value(found).expect("as the schema has it");
    let place = &found.places[0];
    assert_eq!((place.name.as_str(), count("/v1/search")), ("Oslo", 1));
    let place = json!({ "for": "weather", "fields": {
        "place": place.name, "latitude": place.latitude, "longitude": place.longitude,
        "timezone": place.timezone, "service": "open-meteo" } });
    let link = format!("webcal://cal.example/{LINK_KEY}/basic.ics");
    let calendar = json!({ "for": "calendar", "title": "Work", "address": link });
    let gone = json!({ "for": "calendar", "address": "https://cal.example/nothing.ics" });
    let mut obs = json!({ "for": "obs", "address": obs_at, "secrets": { "password": PASSWORD } });

    // Trying says what is wrong, and saves nothing.
    assert_eq!(studio.attempt(&place), (true, "It works.".into()));
    assert!(studio.attempt(&calendar).0);
    let (ok, say) = studio.attempt(&gone);
    assert!(!ok && say.contains("nothing at this address"), "{say}");
    assert_eq!(studio.attempt(&gone), (false, say), "asked again");
    assert!(studio.attempt(&obs).0);
    obs["secrets"]["password"] = WRONG_PASSWORD.into();
    let (ok, say) = studio.attempt(&obs);
    assert!(!ok && say.contains("password"), "{say}");
    assert_eq!(studio.get("/api/connections")["connections"], json!([]));
    assert!(!studio.server.root.join("state/secrets.json").exists());

    // Each goes from what was typed to its values.
    let oslo = studio.add(&place);
    let work = studio.add(&calendar);
    let own = studio.add(&obs);
    assert!(studio.until(&own, "wrong").contains("password"));
    obs["secrets"]["password"] = PASSWORD.into();
    let path = format!("/api/connections/{own}");
    assert_eq!(studio.ask("PUT", &path, &obs).0, 204);
    for id in [&oslo, &work, &own] {
        studio.until(id, "ok");
    }
    studio.value("weather.temp", &|v| *v == 21.5);
    studio.value(&format!("weather.{oslo}.temp"), &|v| *v == 21.5);
    studio.value("calendar.next", &|v| v == "Standup");
    studio.value("obs.connected", &|v| v == true);
    let (status, said) = studio.ask("POST", "/api/connections", &obs);
    assert_eq!((status, &said["error"]["code"]), (409, &json!("one")));

    // Saved again it is asked again: also after a failure, and what is known of it stays until then.
    let work_at = format!("/api/connections/{work}");
    let change = |path: &str, to: &Value| assert_eq!(studio.ask("PUT", path, to).0, 204);
    let same = json!({ "for": "calendar", "title": "Work" });
    services.is_away.store(true, Ordering::SeqCst);
    change(&work_at, &same);
    assert!(studio.until(&work, "wrong").contains("nothing at this"));
    studio.value("calendar.next", &|v| v == "Standup");
    services.is_away.store(false, Ordering::SeqCst);
    change(&work_at, &same);
    studio.until(&work, "ok");

    // Another link, and another place. That one says nothing of the last one while it is asked.
    let link = format!("https://cal.example/{OTHER_KEY}/basic.ics");
    change(&work_at, &json!({ "for": "calendar", "address": link }));
    studio.value("calendar.next", &|v| v == "Review");
    let mut bergen = place.clone();
    bergen["fields"]["place"] = "Bergen".into();
    bergen["fields"]["latitude"] = BERGEN.into();
    let held = services.gate.lock().expect("held");
    change(&format!("/api/connections/{oslo}"), &bergen);
    let state = || {
        let all = studio.get("/api/connections");
        let mut all = all["connections"].as_array().expect("a list").iter();
        all.find(|c| c["id"] == oslo.as_str()).expect("it")["state"].clone()
    };
    studio.wait("it is asked", || {
        (count(&format!("latitude={BERGEN}")) > 0).then_some(())
    });
    assert_eq!(state(), "waiting");
    drop(held);
    studio.until(&oslo, "ok");
    studio.value("weather.temp", &|v| *v == 8.5);

    // Off and on again, and to another address, which has to be given its own key.
    let off = |off: bool| {
        studio
            .ask("PUT", &format!("{path}/off"), &json!({ "off": off }))
            .0
    };
    assert_eq!(off(true), 204);
    studio.until(&own, "off");
    studio.value("obs.connected", &|v| v == false);
    assert_eq!(off(false), 204);
    studio.until(&own, "ok");
    let moved = json!({ "for": "obs", "address": elsewhere });
    assert_eq!(studio.ask("PUT", &path, &moved).0, 204);
    studio.until(&own, "key");
    studio.value("obs.connected", &|v| v == false);
    assert!(never.lock().expect("kept").is_empty(), "nobody was asked");
    assert!(answers.lock().expect("kept").iter().any(|a| a == ANSWER));

    // What can't be read is refused without what it was.
    let odd = json!({ "for": "obs", "secrets": PASSWORD });
    assert_eq!(studio.ask("POST", "/api/connections", &odd).0, 400);
    assert_eq!(
        studio
            .ask(
                "PUT",
                &path,
                &json!({ "for": "obs", "address": obs_at, "fields": { "password": PASSWORD } })
            )
            .0,
        422
    );

    // The whole folder, the log and a backup in it, and all that was ever answered.
    assert_eq!(studio.ask("POST", "/api/backups", &Value::Null).0, 201);
    studio.get("/api/files/connections");
    let keys = [LINK_KEY, OTHER_KEY, PASSWORD, WRONG_PASSWORD];
    let mut found = Vec::new();
    let looked = with(&studio.server.root, &keys, &mut found);
    let mut others = Vec::new();
    with(&studio.server.root, &["cal.example"], &mut others);
    assert!(!others.is_empty(), "what isn't a secret is found this way");
    assert!(looked > 5 && found.is_empty(), "{looked}: {found:?}");
    let heard = studio.heard.lock().expect("kept").clone();
    assert_eq!(which(&heard, &keys).collect::<Vec<_>>(), [""; 0]);

    // Gone, and its values with it.
    assert_eq!(studio.ask("DELETE", &work_at, &Value::Null).0, 204);
    assert_eq!(studio.ask("DELETE", &work_at, &Value::Null).0, 404);
    studio.value("calendar.next", &Value::is_null);
}
