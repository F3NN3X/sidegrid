//! Whatever is in the two files, a key goes only where it was entered for.
use super::*;
use serde_json::json;
use std::path::PathBuf;

const HERE: &str = "http://10.0.0.1:4455";
const THERE: &str = "http://10.0.0.2:4455";

pub(super) struct Scratch(pub PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(super) fn scratch(name: &str) -> (Scratch, Saved) {
    let root = std::env::temp_dir().join(format!("sidegrid-saved-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let saved = Saved::new(Arc::new(Store::open(&root, "1")));
    (Scratch(root), saved)
}

fn typed(json: Value) -> Typed {
    serde_json::from_value(json).expect("as it is typed")
}

fn obs(address: &str, secrets: Value) -> Typed {
    typed(json!({ "for": "obs", "address": address, "secrets": secrets }))
}

/// Where OBS is and with which password, as its source gets it.
fn given(saved: &Saved) -> Option<(String, String)> {
    let own = saved.of("obs").pop()?;
    let password = own.secrets.get("password").map(|s| s.expose().to_string());
    let address = own.address.expect("an address").expose().to_string();
    Some((address, password.unwrap_or_default()))
}

fn state(saved: &Saved) -> Value {
    saved.told(|_| None)["connections"][0]["state"].clone()
}

#[test]
fn a_key_never_goes_to_another_address_than_it_was_entered_for() {
    let (root, saved) = scratch("address");
    let files = FILES.map(|file| root.0.join(file));
    let read = || {
        files
            .each_ref()
            .map(|f| std::fs::read(f).unwrap_or_default())
    };
    let put = |[connections, secrets]: [&Vec<u8>; 2]| {
        std::fs::write(&files[0], connections).expect("written");
        std::fs::write(&files[1], secrets).expect("written");
        *lock(&saved.files) = None;
        saved.look();
    };
    let of = |address: &str, key: &str| Some((address.to_string(), key.to_string()));

    let id = saved.add(obs(HERE, json!({ "password": "one" })));
    let id = id.expect("added");
    assert_eq!(given(&saved), of(HERE, "one"));
    let before = read();
    let mut hears = saved.changes.subscribe();

    // Another title or path is the same place. Another port is not.
    let same = format!("{HERE}/");
    saved
        .change(&id, obs(&same, json!({})))
        .expect("the same place");
    assert_eq!(given(&saved), of(HERE, "one"));
    saved.change(&id, obs(THERE, json!({}))).expect("changed");
    assert_eq!((given(&saved), state(&saved)), (None, json!("key")));
    assert!(
        hears.has_changed().expect("there"),
        "its source hears of it"
    );
    hears.mark_unchanged();
    let tried = json!({ "for": "obs", "id": id, "address": HERE });
    assert!(
        matches!(saved.typed(typed(tried)), Err(Not::Typed(_))),
        "it is gone, not only out of sight"
    );
    saved
        .change(&id, obs(THERE, json!({ "password": "two" })))
        .expect("changed");
    assert_eq!(given(&saved), of(THERE, "two"));
    let after = read();

    // A stop between the two files, or an old backup beside newer secrets, and the other way around.
    put([&before[0], &after[1]]);
    assert_eq!((given(&saved), state(&saved)), (None, json!("key")));
    put([&after[0], &before[1]]);
    assert_eq!((given(&saved), state(&saved)), (None, json!("key")));
    put([&after[0], &after[1]]);
    assert_eq!(given(&saved), of(THERE, "two"));

    // Trying another address doesn't take it there either.
    let tried = json!({ "for": "obs", "id": id, "address": HERE });
    assert!(matches!(saved.typed(typed(tried)), Err(Not::Typed(_))));

    // Gone with its key, so one with the same name gets none.
    saved.remove(&id).expect("removed");
    assert_eq!(saved.add(obs(THERE, json!({}))).expect("added"), id);
    assert_eq!(given(&saved), of(THERE, ""));
}

#[test]
fn a_secret_written_by_hand_is_not_used_and_what_was_one_never_becomes_a_field() {
    let (root, saved) = scratch("by-hand");
    saved
        .add(obs(HERE, json!({ "password": "one" })))
        .expect("added");
    let file = root.0.join(FILES[0]);
    let text = std::fs::read_to_string(&file).expect("read");
    // As if what the source calls a secret had another name in an older version.
    let mut doc: Value = serde_json::from_str(&text).expect("JSON");
    doc["connections"][0]["fields"] = json!({ "password": "hunter2", "mic": "Mic" });
    doc["connections"][0]["secrets"] = json!(["password", "pin"]);
    std::fs::write(&file, doc.to_string()).expect("written");
    *lock(&saved.files) = None;
    saved.look();
    let told = saved.told(|_| None);
    assert_eq!(told["connections"][0]["fields"], json!({ "mic": "Mic" }));
    assert_eq!(state(&saved), "key");
    // The user enters it again, and only what is a secret now stays one.
    let again = typed(
        json!({ "for": "obs", "address": HERE, "fields": { "password": "x" }, "secrets": {} }),
    );
    assert!(matches!(
        saved.change("obs-studio", again),
        Err(Not::Typed(_))
    ));
    saved
        .change("obs-studio", obs(HERE, json!({ "password": "two" })))
        .expect("changed");
    assert_eq!(given(&saved), Some((HERE.into(), "two".into())));
    let text = std::fs::read_to_string(&file).expect("read");
    assert!(!text.contains("hunter2") && !text.contains("pin"), "{text}");
}

#[test]
fn two_at_once_are_both_there() {
    let (_root, saved) = scratch("at-once");
    std::thread::scope(|s| {
        for n in 0..4 {
            let saved = &saved;
            let link = format!("https://cal{n}.example/private-{n}/basic.ics");
            let calendar = typed(json!({ "for": "calendar", "address": link }));
            s.spawn(move || saved.add(calendar).expect("added"));
        }
    });
    let mut links: Vec<_> = saved.of("calendar").into_iter().collect();
    links.sort_by_key(|c| c.address.clone().map(|a| a.expose().to_string()));
    assert_eq!(links.len(), 4);
    for (n, calendar) in links.iter().enumerate() {
        let link = calendar.address.as_ref().expect("a link").expose();
        assert_eq!(
            link,
            format!("https://cal{n}.example/private-{n}/basic.ics")
        );
    }
}

#[test]
fn an_old_backup_brings_a_place_back_whole_and_no_key_to_an_old_address() {
    let (_root, saved) = scratch("backup");
    let oslo = json!({ "place": "Oslo", "service": "met", "latitude": 59.9, "longitude": 10.7, "timezone": "Europe/Oslo" });
    let place = typed(json!({ "for": "weather", "fields": oslo }));
    saved.add(place).expect("added");
    let id = saved.add(obs(HERE, json!({ "password": "one" })));
    let id = id.expect("added");
    let made = saved.store.back_up().expect("a backup");
    assert_eq!(made.left, ["state/secrets.json"]);
    let there = || obs(THERE, json!({ "password": "two" }));
    saved.change(&id, there()).expect("changed");
    // That the keys aren't in it is no reason to ask.
    saved.store.restore(&made.name, false).expect("restored");
    saved.look();
    assert_eq!(json!(saved.of("weather")[0].fields), oslo);
    assert!(given(&saved).is_none(), "the key is for the other address");
}

#[test]
fn a_host_to_ping_is_a_place_that_is_not_on_the_map() {
    let (_root, saved) = scratch("ping");
    let ping = |fields: Value| typed(json!({ "for": "ping", "fields": fields }));
    let id = saved.add(ping(json!({ "host": "nas.example", "port": 445 })));
    assert_eq!(id.expect("added"), "nas-example");
    assert!(saved.add(ping(json!({ "port": 445 }))).is_err());
    let far = json!({ "host": "nas.example", "latitude": 59.9, "longitude": 10.7 });
    assert!(saved.add(ping(far)).is_err());
}

#[test]
fn saved_again_it_is_tried_again() {
    let (_root, saved) = scratch("again");
    let same = || obs(HERE, json!({ "password": "one" }));
    let id = saved.add(same()).expect("added");
    let before = saved.of("obs");
    saved.change(&id, same()).expect("changed");
    assert!(saved.of("obs") != before);
}

/// As if somebody wrote a file by hand.
fn by_hand(root: &Scratch, saved: &Saved, file: &str, text: &[u8]) {
    std::fs::write(root.0.join(file), text).expect("written");
    *lock(&saved.files) = None;
    saved.look();
}

fn why(done: Result<impl Sized, Not>) -> String {
    match done {
        Err(Not::Files(Refused::Unusable(why)) | Not::Typed(why)) => why,
        _ => panic!("it is refused with a sentence"),
    }
}

#[test]
fn a_file_that_cant_be_read_is_said_and_all_goes_on() {
    let (root, saved) = scratch("unreadable");
    let one = || obs(HERE, json!({ "password": "one" }));
    let id = saved.add(one()).expect("added");
    let good = std::fs::read(root.0.join(FILES[0])).expect("read");
    let keys = std::fs::read(root.0.join(FILES[1])).expect("read");
    let broken = b"{ \"format\": 1, hunter2";
    by_hand(&root, &saved, FILES[0], broken);
    assert_eq!(saved.told(|_| None)["note"], UNREADABLE);
    assert_eq!(saved.store.notes(), [UNREADABLE]);
    assert_eq!(why(saved.add(one())), UNREADABLE);
    assert_eq!(why(saved.remove(&id)), UNREADABLE);
    assert_eq!(given(&saved), Some((HERE.into(), "one".into())));
    let now = FILES.map(|file| std::fs::read(root.0.join(file)).expect("read"));
    assert_eq!(
        now,
        [broken.to_vec(), keys.clone()],
        "both are as they were"
    );

    // After a restart it is put aside, and its keys wait for it.
    let saved = Saved::new(Arc::new(Store::open(&root.0, "1")));
    assert!(given(&saved).is_none());
    by_hand(&root, &saved, FILES[0], &good);
    assert_eq!(given(&saved), Some((HERE.into(), "one".into())));
    assert!(saved.told(|_| None)["note"].is_null() && saved.store.notes().is_empty());
}

/// It isn't broken, and what can be done about it is something else.
#[test]
fn a_file_of_a_later_version_is_said_with_the_way_back() {
    let (root, saved) = scratch("later");
    let later = br#"{"format":2,"savedBy":"9999.1.0","connections":[]}"#;
    by_hand(&root, &saved, FILES[0], later);
    let say = "Sidegrid 9999.1 saved your connections (state/connections.json), and this version can't read that file. Update Sidegrid, or put back a backup from before the update.";
    assert_eq!(why(saved.add(obs(HERE, json!({ "password": "one" })))), say);
    assert_eq!(saved.told(|_| None)["note"], say);
    assert_eq!(saved.store.notes(), [say]);
    let now = std::fs::read(root.0.join(FILES[0])).expect("read");
    assert_eq!(now, later);
}

#[test]
fn a_key_goes_only_when_its_connection_is_removed() {
    let (root, saved) = scratch("lost-keys");
    let one = || obs(HERE, json!({ "password": "one" }));
    let keys = || Sealed::read(&saved.store).expect("read");
    let id = saved.add(one()).expect("added");
    assert_eq!(keys().of(&id).count(), 1);

    // Its connection is gone from the file, then the file is gone, and meanwhile another one is added.
    let was = std::fs::read(root.0.join(FILES[0])).expect("read");
    let none = br#"{ "format": 1, "connections": [] }"#;
    by_hand(&root, &saved, FILES[0], none);
    std::fs::remove_file(root.0.join(FILES[0])).expect("removed");
    *lock(&saved.files) = None;
    saved.look();
    let other = saved.add(obs(THERE, json!({ "password": "two" })));
    assert!(other.expect("added") != id);
    assert_eq!(keys().of(&id).count(), 1);
    by_hand(&root, &saved, FILES[0], &was);
    assert_eq!(given(&saved), Some((HERE.into(), "one".into())));
    saved.remove(&id).expect("removed");
    assert_eq!(keys().of(&id).count(), 0);

    // Too large to be ours, and with the key in it all the same.
    let id = saved.add(one()).expect("added");
    let mut large = std::fs::read(root.0.join(FILES[1])).expect("read");
    large.resize(8 * 1024 * 1024 + 1, b' ');
    by_hand(&root, &saved, FILES[1], &large);
    let aside = || {
        saved
            .store
            .aside()
            .iter()
            .filter(|a| a.file == FILES[1])
            .count()
    };
    assert_eq!((state(&saved), aside()), (json!("key"), 1));
    saved.remove(&id).expect("removed");
    assert_eq!(aside(), 0);
}

#[test]
fn a_change_made_from_an_older_one_is_refused() {
    let (_root, saved) = scratch("older");
    let id = saved.add(obs(HERE, json!({ "password": "one" })));
    let id = id.expect("added");
    let version = || saved.told(|_| None)["connections"][0]["version"].clone();
    let first = version();
    saved.turn_off(&id, true).expect("off");
    saved.turn_off(&id, false).expect("on");
    assert_eq!(version(), first, "nothing that was typed is another");
    let from = |version: &Value| {
        let secrets = json!({ "password": "two" });
        typed(json!({ "for": "obs", "address": HERE, "secrets": secrets, "version": version }))
    };
    saved.change(&id, from(&first)).expect("changed");
    // Only the key is another one, and that counts too.
    let late = saved.change(&id, from(&first));
    assert!(matches!(late, Err(Not::Files(Refused::Stale(_)))));
    saved.change(&id, from(&version())).expect("changed");
}

#[test]
fn what_belongs_to_nothing_here_can_be_removed_and_stops_nothing() {
    let (root, saved) = scratch("unknown");
    let id = saved.add(obs(HERE, json!({}))).expect("added");
    let text = std::fs::read(root.0.join(FILES[0])).expect("read");
    let mut doc: Value = serde_json::from_slice(&text).expect("JSON");
    for (id, belongs) in [("old", "gone"), ("other", "acme.nas/nas")] {
        let one = json!({ "id": id, "title": id, "for": belongs, "fields": {}, "secrets": [] });
        doc["connections"].as_array_mut().expect("a list").push(one);
    }
    by_hand(&root, &saved, FILES[0], doc.to_string().as_bytes());
    for id in [id.as_str(), "other", "old"] {
        saved.remove(id).expect("removed");
    }
    assert_eq!(saved.told(|_| None)["connections"], json!([]));
}

#[test]
fn an_address_has_nothing_behind_it() {
    let (_root, saved) = scratch("path");
    let say = why(saved.add(obs(&format!("{HERE}/hunter2"), json!({}))));
    assert_eq!(say, "Only the address, such as http://192.168.1.20:4455");
}
