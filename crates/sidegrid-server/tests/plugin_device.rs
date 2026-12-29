//! A plugin that reads a device over SNMP, against one on this PC: what somebody types, what the plugin gets, and what it never does.
#[path = "support/plugin_stand_ins.rs"]
mod plugin_stand_ins;
#[path = "support/studio.rs"]
mod studio;
mod support;

use plugin_stand_ins::{Made, StandIn, install, no};
use serde_json::{Value, json};
use sidegrid_sources::Secret;
use sidegrid_sources::snmp::agent::Agent;
use sidegrid_sources::snmp::ber::Value as Said;
use sidegrid_sources::snmp::usm::{Seal, Sign};
use sidegrid_sources::snmp::{User, Who};
use studio::{STAND_IN, Studio, with};

const PASSWORD: &str = "sign-that-stays-4471";
const SEALS: &str = "seal-that-stays-9902";
const STORAGE: &str = "1.3.6.1.2.1.25.2.3.1";
const PORTS: &str = "1.3.6.1.2.1.31.1.1.1";

/// Not a test: the server itself, in a process that asks the stand-in instead of the internet. The tests start it.
#[test]
fn the_server_with_a_stand_in() {
    let Ok(at) = std::env::var(STAND_IN) else {
        return;
    };
    sidegrid_sources::stand_in(at.parse().expect("an address"));
    let _ = sidegrid_server::serve::run(None);
}

fn text(text: &str) -> Said {
    Said::Octets(text.as_bytes().to_vec())
}

fn brings() -> Value {
    json!({
        "format": 1,
        "connections": [{ "id": "nas", "title": "NAS", "address": "yours", "speaks": "snmp", "example": "nas.home.example",
            "fields": [{ "type": "text", "id": "front", "title": "Begins with", "default": "/Vol" }] }],
        "asks": {
            "system": { "every": 5, "get": { "about": { "oids": { "name": "1.3.6.1.2.1.1.5.0", "none": "1.3.6.1.2.1.1.6.0" } } } },
            "where": { "every": 5, "get": { "says": { "oids": { "place": "1.3.6.1.2.1.1.4.0" } } } },
            "storage": { "every": 5, "get": { "volumes": { "table": STORAGE, "columns": { "name": 3, "size": 5 }, "most": 3 } } },
            "ports": { "every": 5, "get": { "ports": { "table": PORTS, "columns": { "in": { "column": 6, "as": "rate" } } } } }
        },
        "values": {
            "name": { "label": "Name", "type": "text" }, "seen": { "label": "Seen", "type": "text" },
            "place": { "label": "Place", "type": "text" }, "size": { "label": "Size" }, "in": { "label": "In" }
        }
    })
}

const SCRIPT: &str = "
export const system = ({ about }, more) => ({ name: about.name + '/' + about.none, seen: JSON.stringify([about, more]) });
export const where = ({ says }) => ({ place: says.place });
export const storage = ({ volumes }, { fields }) => ({ size: volumes.find((one) => one.name.startsWith(fields.front)).size });
export const ports = ({ ports }) => ({ in: ports[0].in });";

#[tokio::test(flavor = "multi_thread")]
async fn a_device_is_read_and_its_passwords_stay_here() {
    let who = Who::User(User {
        name: "reader".into(),
        sign: (Sign::Sha256, Secret::new(PASSWORD)),
        seal: Some((Seal::Aes128, Secret::new(SEALS))),
    });
    let column = |table: &str, end: &str| format!("{table}.{end}");
    let named = [
        ("1.3.6.1.2.1.1.3.0".to_string(), Said::Ticks(500)),
        ("1.3.6.1.2.1.1.5.0".into(), text("nas")),
        // A device can have been given anything as its place.
        ("1.3.6.1.2.1.1.4.0".into(), text(&format!("beside {SEALS}"))),
        (column(STORAGE, "3.1"), text("/")),
        (column(STORAGE, "3.4"), text("/Volume1")),
        (column(STORAGE, "5.4"), Said::Integer(77)),
        (column(PORTS, "6.2"), Said::LargeCounter(1000)),
    ];
    let named: Vec<_> = named
        .iter()
        .map(|(name, value)| (name.as_str(), value.clone()))
        .collect();
    let agent = Agent::start(who, &named).await;
    let done = tokio::task::spawn_blocking(move || {
        let made = Made::new("device");
        let internet = StandIn::start(|_| no("404 Not Found"));
        let studio = Studio::start("plugin-device", internet.at, "clock");
        let file = made.package("acme.nas", "acme", "1.0.0", (&brings(), SCRIPT));
        let offer = install(&studio, &made, &file);
        assert!(
            offer
                .to_string()
                .contains("Reads from the NAS: storage and memory.")
        );

        let kinds = studio.get("/api/connection-kinds");
        let kinds = kinds["kinds"].as_array().expect("kinds");
        let kind = kinds
            .iter()
            .find(|kind| kind["for"] == "acme.nas/nas")
            .expect("one");
        assert_eq!(kind["fields"][0]["id"], "version");
        assert_eq!(kind["fields"].as_array().map(Vec::len), Some(8));

        let typed = |change: &dyn Fn(&mut Value)| {
            let mut typed = json!({ "for": "acme.nas/nas", "title": "Home", "address": format!("127.0.0.1:{}", agent.at.port()),
                "fields": { "version": "3", "user": "reader" }, "secrets": { "password": PASSWORD, "seal-password": SEALS } });
            change(&mut typed);
            typed
        };
        for (change, says) in [
            (
                &(|typed: &mut Value| typed["secrets"]["password"] = json!("another password"))
                    as &dyn Fn(&mut Value),
                "the sign-in method or the encryption isn't right",
            ),
            (
                &|typed| typed["fields"] = json!({ "version": "2c" }),
                "a wrong community either",
            ),
        ] {
            let mut wrong = typed(change);
            if wrong["fields"]["version"] == "2c" {
                wrong["secrets"] = json!({ "community": "public" });
            }
            let (works, say) = studio.attempt(&wrong);
            assert!(!works && say.contains(says), "{say}");
        }
        for (change, says) in [
            (
                &(|typed: &mut Value| typed["secrets"]["password"] = json!("short"))
                    as &dyn Fn(&mut Value),
                "at least 8",
            ),
            (&|typed| typed["fields"] = json!({}), "Enter the user."),
            (
                &|typed| typed["secrets"] = json!({ "password": PASSWORD }),
                "Enter the passwords",
            ),
            (
                &|typed| typed["address"] = json!("http://nas/x"),
                "name or the address of the device",
            ),
        ] {
            let (status, said) = studio.ask("POST", "/api/connections", &typed(change));
            assert!(
                status == 422 && said.to_string().contains(says),
                "{status} {said}"
            );
        }
        assert_eq!(
            studio.attempt(&typed(&|_| {})),
            (true, "Connected to nas.".into())
        );

        let id = studio.add(&typed(&|_| {}));
        let name = |value: &str| format!("pkg.acme.nas.{id}.{value}");
        studio.value(&name("name"), &|value| *value == "nas/null");
        studio.value(&name("size"), &|value| *value == 77);
        // The first reading is no rate, and no zero.
        studio.value(&name("in"), &Value::is_null);
        {
            let mut has = agent.has();
            let more = |has: &mut sidegrid_sources::snmp::agent::Has, name: &str, value| {
                has.values
                    .insert(sidegrid_sources::snmp::parsed(name).expect("a name"), value);
            };
            more(&mut has, "1.3.6.1.2.1.1.3.0", Said::Ticks(1500));
            more(&mut has, &column(PORTS, "6.2"), Said::LargeCounter(3000));
        }
        studio.value(&name("in"), &|value| *value == 200);

        // What has a password in it isn't given to the script, and nothing else has one either.
        studio.wait("it says so", || {
            let say = studio.until(&id, "ok");
            say.contains("access key").then_some(())
        });
        studio.value(&name("place"), &Value::is_null);
        studio.value(&name("seen"), &|seen| {
            let seen = seen.as_str().unwrap_or_default();
            seen.contains("front") && !seen.contains("reader") && !seen.contains("SHA")
        });
        let saved = studio.get("/api/connections");
        let address = format!("snmp://{}", agent.at);
        assert!(saved.to_string().contains(&address), "{saved}");
        agent.has().is_off = true;
        studio.wait("it doesn't answer", || {
            studio
                .until(&id, "wrong")
                .contains("No answer")
                .then_some(())
        });
        let mut found = Vec::new();
        assert!(with(&studio.server.root, &[PASSWORD, SEALS], &mut found) > 0);
        assert_eq!(found, [""; 0]);
        studio.stops();
    });
    done.await.expect("done");
}
