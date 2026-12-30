use super::stand_in::{CLIENT, ME, SERVER, StandIn, World, person};
use super::*;
use crate::reading::Command;
use crate::recorder::Recorder;
use crate::run::{Running, start};
use std::sync::Arc;
use tokio::time::timeout;

struct Desk {
    running: Running,
    recorder: Arc<Recorder>,
    discord: StandIn,
    is_on: watch::Sender<bool>,
    holds: &'static AtomicBool,
}

fn connection(hide: bool) -> Connection {
    Connection::new("one", "Discord")
        .with_field(CLIENT_FIELD, CLIENT)
        .with_field("hide", hide)
}
const CLIENT_FIELD: &str = crate::accounts::discord::CLIENT;

impl Desk {
    fn open(world: World) -> Self {
        let discord = StandIn::open(world);
        let recorder = Arc::new(Recorder::new());
        recorder.set_connections("discord", vec![connection(true)]);
        recorder.set_token("the-token");
        let is_on = watch::Sender::new(false);
        let holds: &'static AtomicBool = Box::leak(Box::default());
        let source = Discord {
            place: Some(discord.place.clone()),
            is_on: is_on.subscribe(),
            holds,
        };
        Self {
            running: start(Arc::new(source), recorder.clone()),
            recorder,
            discord,
            is_on,
            holds,
        }
    }

    async fn until(&self, what: &str, is_so: impl Fn(&Self) -> bool) {
        let wait = async {
            while !is_so(self) {
                sleep(Duration::from_millis(5)).await;
            }
        };
        let done = timeout(Duration::from_secs(8), wait).await;
        assert!(done.is_ok(), "{what}: {:?}", self.recorder.values());
    }

    async fn says(&self, name: &str, value: Value) {
        let name = format!("discord.{name}");
        let is_so = |desk: &Self| desk.recorder.values().get(&name) == Some(&value);
        self.until(&format!("{name} is {value}"), is_so).await;
    }

    fn names(&self) -> Vec<String> {
        let values = self.recorder.values();
        let rows = values.get("discord.people").and_then(Value::as_array);
        let rows = rows.into_iter().flatten();
        rows.filter_map(|row| row["name"].as_str().map(str::to_string))
            .collect()
    }

    async fn ask(&self, name: &str, with: Value) -> Went {
        let name = format!("discord.{name}");
        let hears = self.running.asks().ask(Command { name, with });
        let hears = hears.expect("it runs").expect("it answers");
        let went = timeout(Duration::from_secs(8), hears).await;
        went.expect("in time").expect("an answer")
    }
}

fn world() -> World {
    let people = |all: &[&str]| all.iter().map(|id| id.to_string()).collect::<Vec<_>>();
    World {
        tokens: vec!["the-token".into()],
        channels: [
            ("10".to_string(), people(&[ME, "2"])),
            ("20".to_string(), people(&["3"])),
        ]
        .into(),
        now: Some("10".into()),
        ..World::default()
    }
}

#[tokio::test]
async fn going_to_another_channel_loses_nobody() {
    let desk = Desk::open(world());
    desk.says("count", 2.into()).await;
    desk.says("server", SERVER.into()).await;
    assert_eq!(desk.names(), ["Person 1", "Person 2"]);
    {
        let mut world = desk.discord.world();
        world.say("SPEAKING_START", Some("10"), json!({ "user_id": "2" }));
        // Somebody comes there while it is read.
        world.comes = Some(("20".into(), "4".into()));
        world.go(Some("20"));
        // Of the old channel, and too late.
        world.say("VOICE_STATE_CREATE", Some("10"), person("5"));
    }
    desk.says("channel", "Channel 20".into()).await;
    desk.says("count", 3.into()).await;
    assert_eq!(desk.names(), ["Person 1", "Person 3", "Person 4"]);
    desk.discord
        .world()
        .say("VOICE_STATE_DELETE", Some("20"), person("3"));
    desk.says("count", 2.into()).await;
    assert_eq!(desk.ask("leave", json!({})).await, Ok(()));
    desk.says("in-call", false.into()).await;
    desk.says("count", Value::Null).await;
    assert!(desk.ask("leave", json!({})).await.is_err());
    assert!(desk.discord.world().asked.contains(&"PONG".to_string()));
}

#[tokio::test]
async fn no_name_goes_out_while_something_is_recorded() {
    let desk = Desk::open(world());
    desk.says("count", 2.into()).await;
    desk.is_on.send_replace(true);
    desk.says("hidden", true.into()).await;
    let bare = |desk: &Desk| {
        let values = desk.recorder.values();
        let is_none = |name: &str| values[&format!("discord.{name}")].is_null();
        is_none("people") && is_none("channel") && is_none("server")
    };
    assert!(bare(&desk));
    desk.discord
        .world()
        .say("VOICE_STATE_CREATE", Some("10"), person("6"));
    desk.says("count", 3.into()).await;
    assert!(bare(&desk));
    assert_eq!(desk.ask("mute", json!({ "on": true })).await, Ok(()));
    // The user doesn't want it, and the line stays: another one would undo the mute.
    let one = vec![connection(false)];
    desk.recorder.set_connections("discord", one);
    desk.says("channel", "Channel 10".into()).await;
    assert_eq!(desk.discord.world().greeted, 1);
    for line in desk.recorder.log() {
        assert!(
            !line.contains("Person") && !line.contains("Channel"),
            "{line}"
        );
    }
}

#[tokio::test]
async fn a_mute_is_what_discord_says_and_is_held() {
    let desk = Desk::open(world());
    desk.says("muted", false.into()).await;
    desk.discord.world().is_deaf_to_us = true;
    let went = desk.ask("mute", json!({ "on": true })).await;
    assert_eq!(went, Err(NOT_CONFIRMED.into()));
    desk.says("muted", false.into()).await;
    assert!(!desk.holds.load(Ordering::SeqCst));
    desk.discord.world().is_deaf_to_us = false;
    assert_eq!(desk.ask("mute", json!({})).await, Ok(()));
    desk.says("muted", true.into()).await;
    desk.until("it is ours", |desk| desk.holds.load(Ordering::SeqCst))
        .await;
    // Unmuted in Discord itself.
    desk.discord
        .world()
        .say("VOICE_SETTINGS_UPDATE", None, json!({ "mute": false }));
    desk.says("muted", false.into()).await;
    assert!(!desk.holds.load(Ordering::SeqCst));
}

/// What was said before the answer is older than it, and is read after it.
#[tokio::test]
async fn what_discord_said_before_a_mute_doesnt_undo_it() {
    let desk = Desk::open(world());
    desk.says("muted", false.into()).await;
    desk.discord.world().is_behind = true;
    assert_eq!(desk.ask("mute", json!({ "on": true })).await, Ok(()));
    // Long enough for all that waits to be read and told.
    sleep(TOLD * 3).await;
    desk.discord
        .world()
        .say("VOICE_SETTINGS_UPDATE", None, json!({ "mute": true }));
    sleep(TOLD * 2).await;
    desk.says("muted", true.into()).await;
    assert!(desk.holds.load(Ordering::SeqCst));
}

#[tokio::test]
async fn a_sign_in_goes_first_and_a_wrong_client_stops_it() {
    let desk = Desk::open(world());
    desk.says("count", 2.into()).await;
    let line = Line::of(&desk.discord.place);
    let first = line.first();
    let turn = timeout(Duration::from_secs(8), line.turn()).await;
    desk.until("it has let go", |desk| desk.discord.world().here == 0)
        .await;
    let own = find(&desk.discord.place, "1", None).await;
    assert_eq!(own.err(), Some(Fail::Client));
    let Ok(mut own) = find(&desk.discord.place, CLIENT, None).await else {
        panic!("a line")
    };
    let said = own.ask("AUTHORIZE", json!({}), None, ANSWER).await;
    assert_eq!(said.expect("a code")["code"], "the-code");
    drop((own, turn, first));
    desk.says("count", 2.into()).await;

    let other = connection(true).with_field(CLIENT_FIELD, "1");
    desk.recorder.set_connections("discord", vec![other]);
    let is_told = |desk: &Desk| {
        let last = desk.recorder.connection_states().pop();
        let say = Fail::Client.say();
        matches!(last, Some((_, State::Stopped { say: said, .. })) if said == say)
    };
    desk.until("it says why", is_told).await;
}

#[tokio::test]
async fn only_the_chosen_channels_are_read_and_joining_leaves_no_call_by_itself() {
    let desk = Desk::open(world());
    desk.recorder
        .want_only(&["discord.count", "discord.room.20.people"]);
    desk.says("room.20.count", 1.into()).await;
    desk.says("room.20.name", "Channel 20".into()).await;
    desk.says("room.20.here", false.into()).await;
    let asked = |what: &str| {
        let world = desk.discord.world();
        world.asked.iter().any(|one| one.trim() == what)
    };
    assert!(!asked("GET_GUILDS"), "nobody chooses a channel");

    let to = json!({ "channel": "20" });
    let went = desk.ask("join", to.clone()).await;
    assert_eq!(went, Err(IN_A_CALL.into()));
    desk.says("room.20.here", false.into()).await;
    assert_eq!(desk.ask("move", to.clone()).await, Ok(()));
    desk.says("room.20.here", true.into()).await;
    desk.says("room.20.count", 2.into()).await;
    assert_eq!(desk.ask("leave", json!({})).await, Ok(()));
    desk.says("room.20.count", 1.into()).await;
    assert_eq!(desk.ask("join", to).await, Ok(()));
    desk.says("count", 2.into()).await;

    // Nothing of it goes out while something is recorded, and all of it goes with the last who wants it.
    desk.recorder
        .want_only(&["discord.channels", "discord.room.10.people"]);
    let all = json!([{ "id": "10", "name": format!("{SERVER}: Channel 10") },
        { "id": "20", "name": format!("{SERVER}: Channel 20") }]);
    desk.says("channels", all).await;
    desk.says("room.10.name", "Channel 10".into()).await;
    desk.says("room.20.name", Value::Null).await;
    desk.is_on.send_replace(true);
    desk.says("channels", Value::Null).await;
    desk.says("room.10.name", Value::Null).await;
    desk.says("room.10.people", Value::Null).await;
    desk.says("room.10.count", 1.into()).await;
}

#[tokio::test]
async fn the_list_of_channels_says_what_is_missing_and_goes_with_the_line() {
    let desk = Desk::open(world());
    desk.discord.world().refuses = Some("GET_CHANNELS");
    desk.recorder.want_only(&["discord.channels"]);
    desk.says("channels", json!([])).await;
    let says = |desk: &Desk| desk.recorder.values()["discord.unlisted"].to_string();
    assert!(says(&desk).contains("didn't answer"), "{}", says(&desk));
    // Who opens it again asks again.
    desk.recorder.want_only(&["discord.count"]);
    desk.says("channels", Value::Null).await;
    desk.discord.world().refuses = None;
    desk.recorder.want_only(&["discord.channels"]);
    let is_there = |desk: &Desk| desk.recorder.values()["discord.channels"][1]["id"] == "20";
    desk.until("they are there", is_there).await;
    desk.says("unlisted", Value::Null).await;
    desk.recorder.set_connections("discord", Vec::new());
    desk.says("channels", Value::Null).await;
}

#[tokio::test]
async fn the_name_of_a_server_that_did_not_answer_is_asked_for_again() {
    let mut start = world();
    start.refuses = Some("GET_GUILD");
    let desk = Desk::open(start);
    desk.recorder.want_only(&["discord.room.20.server"]);
    desk.says("room.20.count", 1.into()).await;
    desk.says("room.20.server", Value::Null).await;
    desk.discord.world().refuses = None;
    desk.says("room.20.server", SERVER.into()).await;
}

#[test]
fn a_list_without_end_is_cut_and_has_each_channel_once() {
    let mut found = Found::default();
    for id in (0..3000).chain(0..10) {
        found.put(&id.to_string(), "x");
    }
    assert_eq!(found.rows.len(), found::MOST_LISTED);
    assert!(found.lacks().is_some_and(|say| say.contains("first 2000")));
}

#[tokio::test]
async fn names_are_hidden_at_once_also_while_discord_is_asked_something() {
    let desk = Desk::open(world());
    desk.says("count", 2.into()).await;
    {
        let mut world = desk.discord.world();
        world.is_silent = Some("GET_CHANNEL");
        world.go(Some("20"));
    }
    let is_asking = |desk: &Desk| {
        let world = desk.discord.world();
        let asked = world.asked.iter();
        asked.filter(|one| one.trim() == "GET_CHANNEL").count() == 2
    };
    desk.until("it asks", is_asking).await;
    assert!(!desk.names().is_empty(), "as it was");
    desk.is_on.send_replace(true);
    let hidden = desk.says("people", Value::Null);
    assert!(timeout(Duration::from_secs(1), hidden).await.is_ok());
    desk.says("channel", Value::Null).await;
    desk.says("server", Value::Null).await;
    desk.says("hidden", true.into()).await;
}

#[tokio::test]
async fn a_mute_that_comes_late_is_asked_about_too() {
    let desk = Desk::open(world());
    desk.says("muted", false.into()).await;
    desk.discord.world().is_silent = Some("SET_VOICE_SETTINGS");
    let went = desk.ask("mute", json!({ "on": true })).await;
    assert_eq!(went, Err(NOT_CONFIRMED.into()));
    desk.says("muted", true.into()).await;
    desk.until("it is ours", |desk| desk.holds.load(Ordering::SeqCst))
        .await;
}

#[tokio::test]
async fn a_mute_is_waited_for_also_when_something_else_changes_first() {
    let desk = Desk::open(world());
    desk.says("muted", false.into()).await;
    desk.discord.world().is_deaf_to_us = true;
    let went = desk.ask("mute", json!({ "on": true })).await;
    assert_eq!(went, Err(NOT_CONFIRMED.into()));
    let say = |data: Value| {
        let world = desk.discord.world();
        world.say("VOICE_SETTINGS_UPDATE", None, data);
    };
    say(json!({ "mute": false, "deaf": true }));
    desk.says("deafened", true.into()).await;
    assert!(!desk.holds.load(Ordering::SeqCst));
    say(json!({ "mute": true, "deaf": false }));
    desk.says("muted", true.into()).await;
    desk.until("it is ours", |desk| desk.holds.load(Ordering::SeqCst))
        .await;
}

#[tokio::test]
async fn too_much_that_waits_ends_the_line() {
    let desk = Desk::open(world());
    desk.says("count", 2.into()).await;
    desk.discord.world().is_silent = Some("SET_VOICE_SETTINGS");
    let floods = async {
        let is_asking = |desk: &Desk| {
            let world = desk.discord.world();
            let mut asked = world.asked.iter();
            asked.any(|one| one.trim() == "SET_VOICE_SETTINGS")
        };
        desk.until("it asks", is_asking).await;
        let long = json!({ "x": "x".repeat(900 << 10) });
        for _ in 0..6 {
            let world = desk.discord.world();
            world.say("VOICE_SETTINGS_UPDATE", None, long.clone());
        }
    };
    let (went, ()) = tokio::join!(desk.ask("mute", json!({ "on": true })), floods);
    assert_eq!(went, Err(Fail::Strange.say()));
}
