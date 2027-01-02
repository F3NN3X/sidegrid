use super::stand_in::{Room, StandIn, device, mode};
use super::wire::{Device, EACH, OWN};
use super::*;
use crate::host::Host;
use crate::recorder::Recorder;
use crate::run::{Running, start};
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::time::sleep;
use tokio::time::timeout;

const DIM: u32 = 1 << 4;
const EACH_FLAG: u32 = 1 << 5;
const OWN_FLAG: u32 = 1 << 6;
const SAVING: u32 = 1 << 9;
const RED: u32 = 0x0000_00ff;

/// It shows an effect, and can be told a color for each light. It can't be dimmed.
fn keyboard() -> Device {
    let modes = vec![
        mode("Rainbow", 1, 0, &[]),
        mode("Direct", EACH_FLAG, 0, &[]),
    ];
    device("Keyboard", 3, modes)
}

/// It only has a mode that writes each change to its own memory.
fn strip() -> Device {
    let modes = vec![mode("Static", OWN_FLAG | DIM | SAVING, OWN, &[RED])];
    device("Strip", 2, modes)
}

struct Desk {
    running: Running,
    recorder: Arc<Recorder>,
    server: StandIn,
}

impl Desk {
    async fn open(version: u32, devices: Vec<Device>) -> Self {
        let room = Room {
            version,
            devices,
            ..Room::default()
        };
        let server = StandIn::open(room).await;
        let recorder = Arc::new(Recorder::new());
        let connection = Connection::new("one", "OpenRGB").with_field("port", server.port);
        recorder.set_connections("openrgb", vec![connection]);
        let running = start(Arc::new(OpenRgb), recorder.clone());
        let desk = Self {
            running,
            recorder,
            server,
        };
        desk.until(|desk| {
            desk.recorder
                .values()
                .get("openrgb.devices")
                .is_some_and(Value::is_array)
        })
        .await;
        desk
    }

    async fn until(&self, is_so: impl Fn(&Self) -> bool) {
        let wait = async {
            while !is_so(self) {
                sleep(Duration::from_millis(5)).await;
            }
        };
        timeout(Duration::from_secs(8), wait)
            .await
            .expect("in time");
    }

    /// Until it is connected for so many times.
    async fn line(&self, count: usize) {
        self.until(|desk| {
            let room = desk.server.room();
            room.ids.iter().filter(|id| **id == 40).count() == count
        })
        .await;
        self.until(|desk| desk.recorder.values()["openrgb.connected"] == true)
            .await;
    }

    /// What stands at the connection.
    fn note(&self) -> Option<String> {
        match self.recorder.connection_states().pop() {
            Some((_, State::Ok { note })) => note,
            _ => None,
        }
    }

    /// Why some lights didn't go back, and the scenes that have something left.
    async fn give_back(&self, scene: &str) -> (Value, Value) {
        let found = self.find("return", json!({ "scene": scene })).await;
        (found["left"].clone(), found["scenes"].clone())
    }

    /// What it says with its answer.
    async fn find(&self, name: &str, with: Value) -> Value {
        let (went, found) = self.tells(name, with).await;
        assert_eq!(went, Ok(()));
        found
    }

    /// The same, however it went.
    async fn tells(&self, name: &str, with: Value) -> (Went, Value) {
        let name = format!("openrgb.{name}");
        let found = crate::reading::Found::default();
        let asks = self.running.asks();
        let hears = asks.ask_for(Command { name, with }, found.clone());
        let hears = hears.expect("it runs").expect("it answers");
        let went = timeout(Duration::from_secs(8), hears).await;
        let went = went.expect("in time").expect("an answer");
        (went, found.get().cloned().unwrap_or_default())
    }

    async fn ask(&self, name: &str, with: Value) -> Went {
        let name = format!("openrgb.{name}");
        let hears = self.running.asks().ask(Command { name, with });
        let hears = hears.expect("it runs").expect("it answers");
        timeout(Duration::from_secs(8), hears)
            .await
            .expect("in time")
            .expect("an answer")
    }

    /// The device with this name in the list that is published.
    fn row(&self, name: &str) -> Value {
        let values = self.recorder.values();
        let rows = values["openrgb.devices"]
            .as_array()
            .expect("a list")
            .clone();
        rows.into_iter()
            .find(|row| row["name"] == name)
            .expect("it is there")
    }

    /// What was sent since this was asked last, and never something that writes to a device's own memory or to a profile.
    fn sent(&self) -> Vec<(u32, u32)> {
        let mut room = self.server.room();
        assert!(
            room.ids
                .iter()
                .all(|id| [0, 1, 40, 50, 150, 152, 1050, 1101].contains(id))
        );
        std::mem::take(&mut room.puts)
    }
}

#[tokio::test]
async fn a_light_takes_a_color_and_is_given_back_as_it_was() {
    for version in [3, 4, 5, 6] {
        let desk = Desk::open(version, vec![keyboard()]).await;
        let id = desk.row("Keyboard")["id"].clone();
        let before = desk.server.room().devices.clone();
        let row = desk.row("Keyboard");
        assert_eq!(
            (&row["color"], &row["brightness"]),
            (&Value::Null, &Value::Null),
            "an effect"
        );
        let with = json!({ "device": id, "color": "#0080ff" });
        assert_eq!(desk.ask("color", with.clone()).await, Ok(()));
        let now = desk.server.room().devices[0].clone();
        assert_eq!((now.active, now.modes[1].color_mode), (Some(1), EACH));
        assert_eq!(now.colors, vec![0x00ff_8000; 3]);
        assert_eq!(desk.sent(), [(1101, 0), (1050, 0)]);
        assert_eq!(desk.ask("color", with).await, Ok(()));
        assert_eq!(desk.sent(), [], "it is so already");
        assert_eq!(desk.row("Keyboard")["color"], "#0080ff");
        assert_eq!(desk.row("Keyboard")["brightness"], 100, "as the color is");

        assert_eq!(desk.row("Keyboard")["changed"], true);
        assert_eq!(desk.ask("back", json!({})).await, Ok(()));
        let now = desk.server.room().devices.clone();
        assert_eq!(now[0].active, before[0].active);
        assert_eq!(now[0].modes[0], before[0].modes[0]);
        assert_eq!(desk.row("Keyboard")["changed"], false);
        desk.running.stop().await;
    }
}

#[tokio::test]
async fn a_light_that_writes_each_change_to_its_own_memory_is_changed_only_now_and_then() {
    let desk = Desk::open(5, vec![strip()]).await;
    assert_eq!(desk.row("Strip")["saves"], true);
    for value in [10, 20, 30, 40, 50] {
        assert_eq!(
            desk.ask("brightness", json!({ "value": value })).await,
            Ok(())
        );
    }
    assert_eq!(
        desk.ask("color", json!({ "color": "00ff00" })).await,
        Ok(())
    );
    assert_eq!(desk.sent().len(), 1);
    // What was asked last is what it ends with, all of it in one.
    desk.until(|desk| desk.server.room().devices[0].modes[0].colors == [0x0000_ff00])
        .await;
    assert_eq!(desk.server.room().devices[0].modes[0].brightness, 100);
    assert_eq!(desk.sent().len(), 1);
    desk.running.stop().await;
}

#[tokio::test]
async fn a_scene_gives_back_the_light_there_was_before_it_and_not_one_that_is_another_since() {
    let desk = Desk::open(5, vec![keyboard(), strip()]).await;
    let lights = |desk: &Desk| desk.server.room().devices.clone();
    let ids = ["Keyboard", "Strip"].map(|name| desk.row(name)["id"].clone());
    // The user's own color is what was there before the scene, though Sidegrid knows an older one.
    let blue = json!({ "device": ids[0], "color": "#0000ff" });
    assert_eq!(desk.ask("color", blue).await, Ok(()));
    let before = lights(&desk);
    let of = |more: Value| {
        let mut with = json!({ "scene": "film" });
        let more = more.as_object().expect("an object").clone();
        with.as_object_mut().expect("an object").extend(more);
        with
    };
    // The strip writes each change to its own memory, so the second waits.
    for (name, with) in [
        ("color", json!({ "color": "#ff8800" })),
        ("brightness", json!({ "value": 20 })),
    ] {
        assert_eq!(desk.ask(name, of(with)).await, Ok(()));
    }
    assert_ne!(lights(&desk), before);
    assert_eq!(desk.give_back("film").await, (Value::Null, json!([])));
    assert_eq!(lights(&desk), before);
    let is_changed = |name: &str| desk.row(name)["changed"] == true;
    assert!(is_changed("Keyboard") && !is_changed("Strip"));
    assert_eq!(desk.give_back("film").await.0, "changed since", "only once");

    assert_eq!(desk.ask("off", of(json!({}))).await, Ok(()));
    let green = json!({ "device": ids[0], "color": "#00ff00" });
    assert_eq!(desk.ask("color", green).await, Ok(()));
    assert_eq!(desk.give_back("film").await.0, "1 of 2 changed since");
    let now = lights(&desk);
    assert_eq!(now[0].colors, [0x0000_ff00; 3], "that one is the user's");
    assert_eq!(now[1], before[1]);
    desk.running.stop().await;
}

#[tokio::test]
async fn a_light_is_of_the_last_scene_that_wants_it() {
    let desk = Desk::open(5, vec![keyboard(), strip()]).await;
    let light = |desk: &Desk, at: usize| desk.server.room().devices[at].clone();
    let before = desk.server.room().devices.clone();
    let id = |name: &str| desk.row(name)["id"].clone();
    let off = |scene: &str| json!({ "scene": scene, "device": id("Keyboard") });
    // It is off already, and is the second one's all the same.
    assert_eq!(
        desk.find("off", off("break")).await["scenes"],
        json!(["break"])
    );
    assert_eq!(
        desk.find("off", off("night")).await["scenes"],
        json!(["night"])
    );
    assert_eq!(desk.give_back("break").await.0, "changed since");
    assert_eq!(light(&desk, 0).colors, [0; 3], "night holds it");
    assert_eq!(desk.give_back("night").await, (Value::Null, json!([])));
    assert!(light(&desk, 0).is_lit_as(&before[0]));
    // What is nothing new is nothing to go back to.
    let same = json!({ "scene": "break", "device": id("Strip"), "color": "#ff0000" });
    assert_eq!(desk.find("color", same).await["scenes"], json!([]));

    // The step waits, as the strip was changed just now. What the user picks meanwhile is theirs.
    let strip = |more: Value| {
        let mut with = json!({ "device": id("Strip") });
        let more = more.as_object().expect("an object").clone();
        with.as_object_mut().expect("an object").extend(more);
        with
    };
    let green = json!({ "color": "#00ff00" });
    let blue = json!({ "color": "#0000ff", "scene": "film" });
    assert_eq!(desk.ask("color", strip(green.clone())).await, Ok(()));
    assert_eq!(
        desk.find("color", strip(blue)).await["scenes"],
        json!(["film"])
    );
    assert_eq!(
        desk.ask("color", strip(json!({ "color": "#ffffff" })))
            .await,
        Ok(())
    );
    desk.give_back("film").await;
    assert_eq!(light(&desk, 1).modes[0].colors, [0x00ff_ffff]);

    // The line is cut before it can go back: it still can afterwards.
    assert_eq!(
        desk.find("off", off("night")).await["scenes"],
        json!(["night"])
    );
    desk.server.room().cut = Some(1);
    let night = json!({ "scene": "night" });
    assert!(desk.ask("return", night).await.is_err());
    desk.line(2).await;
    assert_eq!(desk.give_back("night").await.0, Value::Null);
    assert!(light(&desk, 0).is_lit_as(&before[0]));
    desk.running.stop().await;
}

#[tokio::test]
async fn a_step_that_was_cut_in_the_middle_can_go_back_as_far_as_it_came() {
    let mut other = strip();
    other.name = "Other".into();
    other.serial = "Other-1".into();
    let desk = Desk::open(5, vec![strip(), keyboard(), other]).await;
    let before = desk.server.room().devices.clone();
    // The strip is off, and the keyboard gets its mode and no colors any more. Nothing comes to the last one.
    link::CUT.set(Some(1050));
    let (went, found) = desk.tells("off", json!({ "scene": "night" })).await;
    assert_eq!(went, Err(Fail::Lost.say().into()));
    assert_eq!(found["scenes"], json!(["night"]));
    // Nobody is there, and it still says so.
    let (went, found) = desk.tells("off", json!({ "scene": "film" })).await;
    assert!(went.is_err());
    assert_eq!(found["scenes"], json!(["night"]));
    desk.line(2).await;
    assert_eq!(desk.server.room().devices[0].modes[0].colors, [0]);
    assert_eq!(desk.give_back("night").await.1, json!([]));
    let now = desk.server.room().devices.clone();
    assert!(now[0].is_lit_as(&before[0]) && now[2].is_lit_as(&before[2]));
    desk.running.stop().await;
}

#[tokio::test]
async fn a_scene_by_itself_gives_back_what_somebodys_own_scene_made() {
    let desk = Desk::open(5, vec![keyboard()]).await;
    let before = desk.server.room().devices.clone();
    let of = |scene: &str, color: &str, itself: bool| json!({ "scene": scene, "color": color, "itself": itself });
    desk.find("color", of("night", "#ff0000", false)).await;
    let night = desk.server.room().devices.clone();
    let found = desk.find("color", of("live", "#0000ff", true)).await;
    assert_eq!(found["scenes"], json!(["live", "night"]));
    assert_eq!(
        desk.give_back("live").await,
        (Value::Null, json!(["night"]))
    );
    assert!(desk.server.room().devices[0].is_lit_as(&night[0]));
    assert_eq!(desk.give_back("night").await, (Value::Null, json!([])));
    assert!(desk.server.room().devices[0].is_lit_as(&before[0]));

    // Who runs one after it has all of it go back.
    desk.find("color", of("night", "#ff0000", false)).await;
    desk.find("color", of("live", "#0000ff", true)).await;
    desk.find("color", of("film", "#00ff00", false)).await;
    assert_eq!(desk.give_back("film").await, (Value::Null, json!([])));
    assert!(desk.server.room().devices[0].is_lit_as(&before[0]));

    // Whoever has their own go back meanwhile finds it so once the other one ends.
    desk.find("color", of("night", "#ff0000", false)).await;
    desk.find("color", of("live", "#0000ff", true)).await;
    let live = desk.server.room().devices.clone();
    let found = desk.find("return", json!({ "scene": "night" })).await;
    assert_eq!(
        (&found["left"], &found["under"]),
        (&Value::Null, &json!(true))
    );
    assert_eq!(found["scenes"], json!(["live"]));
    assert!(desk.server.room().devices[0].is_lit_as(&live[0]));
    let itself = json!({ "scene": "live", "itself": true });
    assert_eq!(desk.find("return", itself).await["left"], Value::Null);
    assert!(desk.server.room().devices[0].is_lit_as(&before[0]));

    // The other one was deleted, and left its color.
    desk.find("color", of("night", "#ff0000", false)).await;
    desk.find("color", of("live", "#0000ff", true)).await;
    let there = json!({ "scene": "night", "there": ["night", "film"] });
    let found = desk.find("return", there).await;
    assert_eq!(
        (&found["left"], &found["scenes"]),
        (&Value::Null, &json!([]))
    );
    assert!(desk.server.room().devices[0].is_lit_as(&before[0]));
    desk.running.stop().await;
}

#[tokio::test]
async fn a_light_that_two_scenes_wait_for_is_of_the_last_one() {
    let desk = Desk::open(5, vec![strip()]).await;
    let before = desk.server.room().devices.clone();
    let of = |scene: &str, color: &str| json!({ "scene": scene, "color": color });
    // The first is done at once, and the others wait.
    for (scene, color) in [
        ("film", "#00ff00"),
        ("night", "#0000ff"),
        ("break", "#ffffff"),
    ] {
        desk.find("color", of(scene, color)).await;
    }
    desk.until(|desk| desk.server.room().devices[0].modes[0].colors == [0x00ff_ffff])
        .await;
    assert_eq!(desk.give_back("night").await.0, "changed since");
    let (left, scenes) = desk.give_back("break").await;
    assert_eq!((left, scenes), (Value::Null, json!([])));
    assert_eq!(desk.server.room().devices, before);
    desk.running.stop().await;
}

#[tokio::test]
async fn give_back_and_turn_off_are_not_undone_by_a_brightness_that_waited() {
    let desk = Desk::open(5, vec![strip()]).await;
    let before = desk.server.room().devices.clone();
    let level = |value: u32| json!({ "value": value });
    let light = |desk: &Desk| desk.server.room().devices[0].modes[0].clone();
    for value in [40, 20] {
        assert_eq!(desk.ask("brightness", level(value)).await, Ok(()));
    }
    assert_eq!(desk.ask("back", json!({})).await, Ok(()));
    desk.until(|desk| desk.row("Strip")["changed"] == false)
        .await;
    assert_eq!(desk.server.room().devices, before);
    sleep(SAVES).await;

    assert_eq!(
        desk.ask("color", json!({ "color": "#00ff00" })).await,
        Ok(())
    );
    assert_eq!(desk.ask("brightness", level(20)).await, Ok(()));
    assert_eq!(desk.ask("off", json!({})).await, Ok(()));
    desk.until(|desk| light(desk).colors == [0]).await;
    sleep(SAVES * 2).await;
    assert_eq!(light(&desk).colors, [0], "it stays off");

    // The other way round it is dimmed, and can still be given back.
    assert_eq!(
        desk.ask("color", json!({ "color": "#00ff00" })).await,
        Ok(())
    );
    assert_eq!(desk.ask("back", json!({})).await, Ok(()));
    assert_eq!(desk.ask("brightness", level(50)).await, Ok(()));
    desk.until(|desk| light(desk).brightness == 100).await;
    assert_eq!(light(&desk).colors, [RED]);
    sleep(SAVES).await;
    assert_eq!(desk.ask("back", json!({})).await, Ok(()));
    assert_eq!(desk.server.room().devices, before);
    desk.running.stop().await;
}

/// Every order of three of these, on lights with these flags: all at once while the light has to wait, and one by one on another desk.
async fn same_together_and_one_by_one(flags: u32, orders: Vec<[usize; 3]>) {
    let steps = [
        ("off", json!({})),
        ("back", json!({})),
        ("color", json!({ "color": "#00ff00" })),
        ("brightness", json!({ "value": 0 })),
        ("brightness", json!({ "value": 40 })),
    ];
    let modes = || vec![mode("Static", flags, OWN, &[RED])];
    let devices = (0..orders.len()).map(|at| device(&format!("Strip {at}"), 2, modes()));
    let devices: Vec<_> = devices.collect();
    let ids: Vec<_> = devices.iter().map(Device::id).collect();
    let slow = Desk::open(5, devices.clone()).await;
    let fast = Desk::open(5, devices).await;
    let ask = async |desk: &Desk, at: usize, (name, with): &(&str, Value)| {
        let mut with = with.clone();
        with["device"] = ids[at].clone().into();
        assert_eq!(desk.ask(name, with).await, Ok(()));
    };
    let first = ("brightness", json!({ "value": 60 }));
    for (at, order) in orders.iter().enumerate() {
        ask(&slow, at, &first).await;
        ask(&fast, at, &first).await;
        for step in order {
            ask(&fast, at, &steps[*step]).await;
        }
    }
    for turn in 0..3 {
        sleep(SAVES).await;
        for (at, order) in orders.iter().enumerate() {
            ask(&slow, at, &steps[order[turn]]).await;
        }
    }
    sleep(SAVES * 2).await;
    let ends = |desk: &Desk| desk.server.room().devices.clone();
    let (slow_ends, fast_ends) = (ends(&slow), ends(&fast));
    for (at, order) in orders.iter().enumerate() {
        let order = order.map(|step| &steps[step]);
        assert_eq!(fast_ends[at], slow_ends[at], "{order:?}");
    }
    slow.running.stop().await;
    fast.running.stop().await;
}

#[tokio::test]
async fn what_waits_ends_as_when_each_is_sent_by_itself() {
    let orders: Vec<_> = (0..125).map(|at| [at / 25, at / 5 % 5, at % 5]).collect();
    let mut all = tokio::task::JoinSet::new();
    // One that can be dimmed, and one that gets darker colors.
    for flags in [OWN_FLAG | DIM | SAVING, OWN_FLAG | SAVING] {
        for some in orders.chunks(13) {
            all.spawn(same_together_and_one_by_one(flags, some.to_vec()));
        }
    }
    while let Some(went) = all.join_next().await {
        went.expect("they end the same");
    }
}

#[tokio::test]
async fn the_line_is_let_go_for_a_sleep_and_the_light_can_still_be_given_back() {
    let desk = Desk::open(5, vec![keyboard()]).await;
    let color = json!({ "color": "#0000ff" });
    assert_eq!(desk.ask("color", color.clone()).await, Ok(()));
    desk.sent();
    crate::asleep::falls().await;
    assert_eq!(desk.ask("color", color).await, Err(ASLEEP.into()));
    assert_eq!(desk.recorder.values()["openrgb.connected"], false);
    crate::asleep::ends();
    desk.line(2).await;
    assert_eq!(desk.sent(), [], "the light is left as it is");
    assert_eq!(desk.ask("back", json!({})).await, Ok(()));
    assert_eq!(desk.server.room().devices[0].active, Some(0));
    desk.running.stop().await;
}

/// Nothing is known to be off any more.
fn is_forgotten(desk: &Desk) -> bool {
    Host::kept(&*desk.recorder, "openrgb") == Ok(Some(json!({ "off": [] })))
}

/// The same connection, with the lights off while the PC sleeps.
async fn sleeps_dark(desk: &Desk) {
    let connection = Connection::new("one", "OpenRGB").with_field("port", desk.server.port);
    let connection = connection.with_field(SLEEPS_DARK, true);
    desk.recorder.set_connections("openrgb", vec![connection]);
    desk.line(2).await;
}

#[tokio::test]
async fn a_light_is_off_while_the_pc_sleeps_and_then_as_it_was() {
    // Nobody has changed the mouse, and the strip writes each change to its own memory.
    let mouse = device("Mouse", 1, vec![mode("Direct", EACH_FLAG, EACH, &[])]);
    let desk = Desk::open(5, vec![keyboard(), strip(), mouse]).await;
    sleeps_dark(&desk).await;
    for name in ["Keyboard", "Strip"] {
        let with = json!({ "device": desk.row(name)["id"], "color": "#0000ff" });
        assert_eq!(desk.ask("color", with).await, Ok(()));
    }
    let lit = desk.server.room().devices.clone();
    crate::asleep::falls().await;
    let dark = desk.server.room().devices.clone();
    assert_eq!(dark[0].colors, [0; 3]);
    assert_eq!(dark[1..], lit[1..]);
    crate::asleep::ends();
    desk.until(|desk| desk.server.room().devices == lit).await;
    desk.line(3).await;
    // What can be given back is what was there before the color, and not the darkness.
    assert_eq!(desk.ask("back", json!({})).await, Ok(()));
    assert_eq!(desk.server.room().devices[0].active, Some(0));
    desk.running.stop().await;
}

#[tokio::test]
async fn a_light_that_is_off_for_a_sleep_comes_on_after_a_restart_unless_somebody_changed_it() {
    let other = device("Other", 3, keyboard().modes);
    let desk = Desk::open(5, vec![keyboard(), other]).await;
    sleeps_dark(&desk).await;
    let color = json!({ "color": "#0000ff" });
    assert_eq!(desk.ask("color", color).await, Ok(()));
    let lit = desk.server.room().devices.clone();
    crate::asleep::falls().await;
    desk.running.stop().await;
    crate::asleep::ends();
    {
        let mut room = desk.server.room();
        assert!(room.devices.iter().all(|device| device.colors == [0; 3]));
        // Somebody has changed one meanwhile, and OpenRGB has them in another order.
        room.devices[1].colors = vec![RED; 3];
        room.devices.reverse();
    }
    let running = start(Arc::new(OpenRgb), desk.recorder.clone());
    let desk = Desk { running, ..desk };
    desk.until(|desk| desk.server.room().devices[1] == lit[0])
        .await;
    assert_eq!(desk.server.room().devices[0].colors, [RED; 3]);
    desk.until(is_forgotten).await;
    desk.running.stop().await;
}

/// OpenRGB has started again and doesn't know how bright it was, and then looks for its devices once more.
#[tokio::test]
async fn a_light_that_openrgb_has_off_once_more_after_the_wake_comes_on_again() {
    let lamp = device("Lamp", 3, vec![mode("Direct", EACH_FLAG | DIM, EACH, &[])]);
    let desk = Desk::open(5, vec![lamp]).await;
    sleeps_dark(&desk).await;
    let color = json!({ "color": "#0000ff" });
    assert_eq!(desk.ask("color", color).await, Ok(()));
    let lit = desk.server.room().devices.clone();
    crate::asleep::falls().await;
    desk.server.room().devices[0].modes[0].brightness = 50;
    crate::asleep::ends();
    desk.until(|desk| desk.server.room().devices == lit).await;
    assert!(!is_forgotten(&desk));
    {
        let mut room = desk.server.room();
        room.devices[0].modes[0].brightness = 50;
        room.devices[0].colors = vec![0; 3];
    }
    desk.until(|desk| desk.server.room().devices == lit).await;
    desk.until(is_forgotten).await;
    desk.running.stop().await;
}

#[tokio::test]
async fn how_the_lights_were_is_read_before_anything_is_done_and_what_is_strange_in_it_stays() {
    let desk = Desk::open(5, vec![keyboard()]).await;
    sleeps_dark(&desk).await;
    let color = |color: &str| json!({ "color": color });
    assert_eq!(desk.ask("color", color("#0000ff")).await, Ok(()));
    let lit = desk.server.room().devices.clone();
    crate::asleep::falls().await;
    desk.running.stop().await;
    crate::asleep::ends();
    let strange = json!({ "id": "strange" });
    let mut kept = Host::kept(&*desk.recorder, "openrgb").unwrap().unwrap();
    kept["off"]
        .as_array_mut()
        .unwrap()
        .insert(0, strange.clone());
    desk.recorder.keep("openrgb", &kept);
    desk.recorder.set_unread(true);
    let running = start(Arc::new(OpenRgb), desk.recorder.clone());
    let desk = Desk { running, ..desk };
    desk.line(3).await;
    assert_eq!(
        desk.ask("color", color("#00ff00")).await,
        Err(UNREAD.into())
    );
    desk.recorder.set_unread(false);
    assert_eq!(desk.ask("color", color("#00ff00")).await, Ok(()));
    assert_eq!(desk.ask("back", json!({})).await, Ok(()));
    assert_eq!(desk.server.room().devices[0].colors, lit[0].colors);
    let left = json!({ "off": [strange] });
    desk.until(|desk| Host::kept(&*desk.recorder, "openrgb") == Ok(Some(left.clone())))
        .await;
    desk.running.stop().await;
}

#[tokio::test]
async fn a_line_that_is_cut_between_two_writes_leaves_what_was_there_before() {
    let desk = Desk::open(5, vec![keyboard()]).await;
    // The mode has come, and the colors never do.
    link::CUT.set(Some(1050));
    let went = desk.ask("color", json!({ "color": "#0000ff" })).await;
    assert_eq!(went, Err(Fail::Lost.say().into()));
    desk.line(2).await;
    assert_eq!(desk.server.room().devices[0].active, Some(1));
    assert_eq!(desk.ask("back", json!({})).await, Ok(()));
    assert_eq!(desk.server.room().devices[0].active, Some(0));
    desk.running.stop().await;
}

#[tokio::test]
async fn a_give_back_that_waited_and_is_refused_is_told_at_the_connection() {
    let desk = Desk::open(5, vec![strip()]).await;
    let color = json!({ "color": "#0000ff" });
    assert_eq!(desk.ask("color", color.clone()).await, Ok(()));
    assert_eq!(desk.ask("back", json!({})).await, Ok(()));
    desk.server.room().devices[0].colors.push(RED);
    let why = format!("Strip: {}", lights::CHANGED);
    desk.until(|desk| desk.note().as_ref() == Some(&why)).await;
    assert_eq!(desk.ask("color", color).await, Ok(()));
    assert_eq!(desk.note(), None);
    desk.running.stop().await;
}

#[tokio::test]
async fn a_light_that_is_another_one_by_now_is_not_given_back() {
    let desk = Desk::open(5, vec![keyboard()]).await;
    let blue = json!({ "color": "#0000ff" });
    assert_eq!(desk.ask("color", blue.clone()).await, Ok(()));
    let changed = Err(lights::CHANGED.to_string());
    // OpenRGB starts again, and has more lights for it, or another mode in the place of the one it was in.
    let mut longer = keyboard();
    longer.colors = vec![RED; 5];
    let mut other = keyboard();
    other.modes[0] = mode("Wave", 1, 0, &[]);
    for (lines, now) in [(2, longer), (3, other)] {
        desk.server.room().devices = vec![now.clone()];
        desk.server.room().cut = Some(1);
        assert!(
            desk.ask("brightness", json!({ "value": 100 }))
                .await
                .is_err()
        );
        desk.line(lines).await;
        desk.sent();
        assert_eq!(desk.ask("back", json!({})).await, changed);
        assert_eq!(desk.sent(), []);
        assert_eq!(desk.server.room().devices, [now]);
    }
    // With one of two that are the same unplugged, nobody knows which of them is left.
    desk.running.stop().await;
    let desk = Desk::open(5, vec![keyboard(), keyboard()]).await;
    assert_eq!(desk.ask("color", blue).await, Ok(()));
    desk.server.room().turns = Some((1, vec![keyboard()]));
    let why = desk.ask("back", json!({})).await.expect_err("not sure");
    assert!(why.ends_with(lights::CHANGED), "{why}");
    assert_eq!(desk.sent().len(), 4, "only the color");
    desk.running.stop().await;
}

#[tokio::test]
async fn two_profiles_in_a_row_wait_for_a_light_that_saves_each_change() {
    let desk = Desk::open(5, vec![strip()]).await;
    let since = Instant::now();
    for color in [0x0000_ff00, 0x00ff_0000] {
        let mut lit = strip();
        lit.modes[0].colors = vec![color];
        desk.server.room().profile = vec![lit];
        let with = json!({ "profile": "Evening" });
        assert_eq!(desk.ask("profile", with).await, Ok(()));
    }
    assert!(since.elapsed() >= SAVES);
    assert_eq!(desk.sent(), [(152, 0), (1101, 0), (152, 0), (1101, 0)]);
    // Whoever asks for something while it waits, and gives up, was told that it wasn't done.
    let ask = |name: &str, with: Value| {
        let name = format!("openrgb.{name}");
        let hears = desk.running.asks().ask(Command { name, with });
        hears.expect("it runs").expect("it answers")
    };
    let hears = ask("profile", json!({ "profile": "Evening" }));
    drop(ask("off", json!({})));
    assert_eq!(hears.await.expect("an answer"), Ok(()));
    sleep(SAVES * 2).await;
    let now = desk.server.room().devices[0].modes[0].colors.clone();
    assert_eq!(now, [0x00ff_0000]);
    desk.running.stop().await;
}

#[tokio::test]
async fn all_lights_says_how_many_were_not_changed_and_gives_hidden_ones_back() {
    let effect = device("Effect", 2, vec![mode("Rainbow", 1, 0, &[])]);
    let mut hidden = keyboard();
    (hidden.name, hidden.is_hidden) = ("Hidden".into(), true);
    let before = vec![keyboard(), effect, hidden];
    let desk = Desk::open(5, before.clone()).await;
    let went = desk.ask("color", json!({ "color": "#0000ff" })).await;
    let why = "1 of 2 lights not changed. This light can't be set to one color.";
    assert_eq!(went, Ok(()), "a scene goes on");
    assert_eq!(desk.note().as_deref(), Some(why));
    let id = desk.row("Effect")["id"].clone();
    let with = json!({ "device": id, "color": "#0000ff" });
    let why = "This light can't be set to one color.";
    assert_eq!(desk.ask("color", with).await, Err(why.into()));
    // With one that isn't as bright, all of them can still be dimmed.
    assert_eq!(desk.row("All lights")["brightness"], 100);

    let mut lit = before.clone();
    lit[2].active = Some(1);
    desk.server.room().profile = lit;
    let with = json!({ "profile": "Evening" });
    assert_eq!(desk.ask("profile", with).await, Ok(()));
    assert_eq!(desk.ask("back", json!({})).await, Ok(()));
    let now = desk.server.room().devices.clone();
    assert!(
        now.iter()
            .zip(&before)
            .all(|(now, was)| now.active == was.active)
    );

    // Black by its brightness, and then a color: that is as bright as can be.
    let id = desk.row("Keyboard")["id"].clone();
    for (name, with) in [
        ("color", json!({ "device": id, "color": "#0000ff" })),
        ("brightness", json!({ "device": id, "value": 0 })),
        ("color", json!({ "device": id, "color": "#0000ff" })),
    ] {
        assert_eq!(desk.ask(name, with).await, Ok(()));
    }
    assert_eq!(desk.row("Keyboard")["brightness"], 100);

    // What names the very thing somebody owns is told to nobody.
    let said = format!("{:?}", desk.recorder.values());
    assert!(said.contains("Keyboard") && !said.contains("Keyboard-1") && !said.contains("place-7"));
    desk.running.stop().await;
}

#[tokio::test]
async fn what_is_sent_reaches_its_light_also_when_the_list_is_another_one_by_then() {
    let desk = Desk::open(3, vec![keyboard(), strip()]).await;
    let id = desk.row("Strip")["id"].clone();
    // Something is plugged in while the light is read, right before it would be told.
    let mouse = device("Mouse", 1, keyboard().modes);
    desk.server.room().turns = Some((1, vec![mouse, keyboard(), strip()]));
    let with = json!({ "device": id, "color": "#0000ff" });
    assert_eq!(desk.ask("color", with.clone()).await, Ok(()));
    assert_eq!(desk.sent(), [(1101, 2)]);
    // And gone, which it says.
    desk.server.room().turns = Some((1, vec![keyboard()]));
    sleep(SAVES).await;
    let why = Err("OpenRGB doesn't have this light now.".to_string());
    assert_eq!(desk.ask("color", with).await, why);
    assert_eq!(desk.sent(), []);
    desk.running.stop().await;
}

#[tokio::test]
async fn a_profile_is_told_to_each_light_and_a_hidden_one_is_left_alone_by_the_rest() {
    let mut hidden = keyboard();
    (hidden.name, hidden.is_hidden) = ("Hidden".into(), true);
    let desk = Desk::open(5, vec![keyboard(), strip(), hidden.clone()]).await;
    let mut lit = keyboard();
    (lit.active, lit.modes[1].color_mode, lit.colors) = (Some(1), EACH, vec![1, 2, 3]);
    desk.server.room().profile = vec![lit, strip(), hidden];
    let no = Err("OpenRGB has no profile with this name.".to_string());
    assert_eq!(
        desk.ask("profile", json!({ "profile": "Morning" })).await,
        no
    );
    assert_eq!(desk.sent(), []);
    assert_eq!(
        desk.ask("profile", json!({ "profile": "Evening" })).await,
        Ok(())
    );
    // The strip saves each change, and has none.
    assert_eq!(desk.sent(), [(152, 0), (1101, 0), (1050, 0), (1101, 2)]);
    assert_eq!(desk.ask("off", json!({})).await, Ok(()));
    assert!(desk.sent().iter().all(|(_, at)| *at != 2));
    desk.running.stop().await;
}

#[tokio::test]
async fn without_openrgb_it_says_why_and_nothing_is_done_later() {
    // One that is too old, one that is cut off, and somebody else.
    for (version, broken, why) in [
        (2, None, Fail::TooOld),
        (5, Some(vec![9, 0, 0, 0, 1]), Fail::Strange),
    ] {
        let room = Room {
            version,
            broken,
            devices: vec![keyboard()],
            ..Room::default()
        };
        let server = StandIn::open(room).await;
        let recorder = Arc::new(Recorder::new());
        let connection = Connection::new("one", "OpenRGB").with_field("port", server.port);
        recorder.set_connections("openrgb", vec![connection]);
        let running = start(Arc::new(OpenRgb), recorder.clone());
        let ask = || {
            let (name, with) = ("openrgb.off".to_string(), json!({}));
            running.asks().ask(Command { name, with }).unwrap().unwrap()
        };
        let wait = async {
            while ask().await.unwrap() != Err(why.say().into()) {
                sleep(Duration::from_millis(5)).await;
            }
        };
        timeout(Duration::from_secs(8), wait)
            .await
            .expect("in time");
        assert_eq!(recorder.values()["openrgb.devices"], Value::Null);
        assert_eq!(recorder.values()["openrgb.connected"], false);
        running.stop().await;
    }
    let mut huge = b"ORGB".to_vec();
    huge.extend([0, 0, 0, 0, 1, 0, 0, 0, 0xff, 0xff, 0xff, 0x7f]);
    assert_eq!(wire::first(&mut huge, wire::LARGEST), Err(wire::Strange));
    let mut large = wire::packet(1, 0, &[0; 5]);
    assert_eq!(wire::first(&mut large, 4), Err(wire::Strange));
    assert_eq!(
        wire::first(&mut b"HTTP/1.1".to_vec(), wire::LARGEST),
        Err(wire::Strange)
    );
    // Nobody is there.
    let gone = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = gone.local_addr().unwrap().port();
    drop(gone);
    let connection = Connection::new("one", "OpenRGB").with_field("port", port);
    assert_eq!(
        attempt(&connection).await,
        Err(Fail::NotRunning.say().into())
    );
}
