use super::stand_in::{Room, StandIn, device, mode};
use super::wire::{Device, EACH, OWN};
use super::*;
use crate::recorder::Recorder;
use crate::run::{Running, start};
use serde_json::{Value, json};
use std::sync::Arc;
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
async fn a_light_takes_a_color_is_dimmed_and_switched_off_and_is_given_back_as_it_was() {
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

        // It can't be dimmed, so its color is a darker one, and comes back from that.
        assert_eq!(desk.ask("brightness", json!({ "value": 50 })).await, Ok(()));
        assert_eq!(desk.server.room().devices[0].colors[0], 0x0080_4000);
        assert_eq!(desk.row("Keyboard")["brightness"], 50);
        assert_eq!(desk.ask("off", json!({})).await, Ok(()));
        assert_eq!(desk.server.room().devices[0].colors, [0; 3]);
        assert_eq!(desk.row("All lights")["state"], "off");
        assert_eq!(
            desk.ask("brightness", json!({ "value": 100 })).await,
            Ok(())
        );
        assert_eq!(desk.server.room().devices[0].colors[0], 0x00ff_8000);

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
    assert_eq!(wire::first(&mut huge), Err(wire::Strange));
    assert_eq!(wire::first(&mut b"HTTP/1.1".to_vec()), Err(wire::Strange));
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
