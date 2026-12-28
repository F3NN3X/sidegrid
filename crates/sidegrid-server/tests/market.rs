//! Themely from its keys to a package that is installed, against the made-up one on this PC: what is signed goes in, and with anything wrong on
//! the way nothing does.
#[path = "support/plugin_stand_ins.rs"]
mod plugin_stand_ins;
#[path = "support/studio.rs"]
mod studio;
mod support;
#[path = "support/themely.rs"]
mod themely;

use plugin_stand_ins::{Made, Reply, StandIn, file_of, no, plugin, yes};
use serde_json::{Value, json};
use sidegrid_formats::signed::SIGNED;
use sidegrid_formats::{Kind, create, types};
use sidegrid_server::client;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use studio::{STAND_IN, Studio, which, with};
use themely::{ROOT, Themely, whole};

/// Not a test: the server itself, in a process that asks the stand-in instead of the internet and believes the made-up root key. The tests
/// start it.
#[test]
fn the_server_with_a_stand_in() {
    let Ok(at) = std::env::var(STAND_IN) else {
        return;
    };
    sidegrid_sources::stand_in(at.parse().expect("an address"));
    sidegrid_formats::signed::stand_in(&std::env::var(ROOT).expect("a key"));
    let _ = sidegrid_server::serve::run(None);
}

const UPDATES: &str = "/api/market-updates";
const NOTE: &str = "acme.note";
const WALL: &str = "acme.wall";
const BOX: &str = "acme.box";

fn change(file: &Path, change: impl FnOnce(&mut Value)) {
    let mut doc = serde_json::from_slice(&fs::read(file).expect("read")).expect("JSON");
    change(&mut doc);
    fs::write(file, doc.to_string()).expect("written");
}

/// A widget, a screen that needs it, and a plugin.
fn packages(made: &Made) -> [std::path::PathBuf; 3] {
    let note = create(Kind::Widget, NOTE, &made.folder).expect("a package");
    let wall = create(Kind::Screen, WALL, &made.folder).expect("a package");
    change(&wall.join("sidegrid.json"), |doc| {
        doc["needs"] = json!({ "packages": { NOTE: "0.1.0" } });
    });
    change(&wall.join("screens/wall/screen.json"), |doc| {
        let card = json!({ "id": "a", "widget": "acme.note/note", "at": [0, 0, 2, 2] });
        doc["pages"][0]["cards"] = json!([card]);
    });
    let plugin = create(Kind::Plugin, BOX, &made.folder).expect("a package");
    [note, wall, plugin]
}

struct Shop {
    themely: Arc<Themely>,
    between: Arc<StandIn>,
    studio: Studio,
    made: Made,
}

impl Shop {
    fn open(name: &str) -> Self {
        Self::with_env(name, &[])
    }

    fn with_env(name: &str, more: &[(&str, &str)]) -> Self {
        let made = Made::new(name);
        let (themely, between) = Themely::start(&packages(&made));
        let env = [&[(ROOT, themely.root.as_str())], more].concat();
        let studio = Studio::with(name, between.at, "clock,themely", &env);
        made.clears(&studio.server.root, BOX);
        Self {
            themely,
            between,
            studio,
            made,
        }
    }

    fn restart(&mut self) {
        let root = [(ROOT, self.themely.root.as_str())];
        self.studio.restart(self.between.at, "clock,themely", &root);
    }

    /// The same after it was ended in another way.
    fn start_again(&mut self) {
        let root = [(ROOT, self.themely.root.as_str())];
        self.studio.starts(self.between.at, "clock,themely", &root);
    }

    fn market(&self) -> Value {
        let told = self.studio.get("/api/market?now=true");
        let _: types::WireMarket = serde_json::from_value(told.clone()).expect("as the schema");
        told
    }

    fn offer(&self, id: &str) -> (u16, Value) {
        let path = format!("/api/market/{id}/offer");
        let (status, told) = self.studio.ask("POST", &path, &Value::Null);
        if status == 201 {
            let _: types::WireOffer = serde_json::from_value(told.clone()).expect("as the schema");
        }
        (status, told)
    }

    fn refused(&self, id: &str) -> String {
        let (status, told) = self.offer(id);
        assert!(status >= 400, "{told}");
        self.has_nothing_left();
        told["error"]["code"].as_str().expect("a code").into()
    }

    /// Asks for the account or changes it, and gives what is told of it.
    fn account(&self, method: &str, more: &str) -> Value {
        let path = format!("/api/market-account{more}");
        let (status, told) = self.studio.ask(method, &path, &Value::Null);
        assert_eq!(status, 200, "{told}");
        let _: types::WireMarketAccount =
            serde_json::from_value(told.clone()).expect("as the schema");
        told
    }

    /// What it bought, by what Themely says now: how the sign-in is, what is bought, and what was paid back.
    fn bought(&self) -> Value {
        let told = self.account("GET", "?now=true");
        json!([told["state"], told["packages"], told["back"]])
    }

    /// The code is typed in at Themely, and the user says yes.
    fn signs_in(&self) {
        let told = self.account("POST", "/sign-in");
        let code = told["signIn"]["code"].as_str().expect("a code");
        self.themely.press("approve", code);
        self.studio.wait("it is signed in", || {
            let told = self.account("GET", "");
            // One that is signed in already can sign in anew.
            let is_done = told["state"] == "in" && told["signIn"].is_null();
            (is_done && told["asked"].is_u64()).then_some(())
        });
    }

    fn say_yes(&self, offer: &Value) -> u16 {
        let name = offer["offer"].as_str().expect("a name");
        let path = format!("/api/package-offers/{name}");
        self.studio.ask("POST", &path, &json!({ "yes": true })).0
    }

    /// Of each package that is here: its version.
    fn installed(&self) -> Value {
        let told = self.studio.get("/api/packages");
        let all = told["packages"].as_array().expect("a list").iter();
        all.map(|own| {
            (
                own["id"].as_str().expect("an id").to_string(),
                own["version"].clone(),
            )
        })
        .collect::<serde_json::Map<_, _>>()
        .into()
    }

    /// Has all of them looked at now, and gives how they stand then.
    fn update(&self) -> Value {
        assert_eq!(
            self.studio.ask("POST", UPDATES, &Value::Null).0,
            200,
            "it begins"
        );
        let told = self.studio.wait("the look is over", || {
            Some(self.studio.get(UPDATES)).filter(|told| told["looking"] == false)
        });
        let _: types::WireMarketUpdates =
            serde_json::from_value(told.clone()).expect("as the schema");
        told
    }

    fn install(&self, id: &str) {
        let (status, offer) = self.offer(id);
        assert_eq!(status, 201, "{offer}");
        assert_eq!(self.say_yes(&offer), 204);
    }

    /// What is said of one that is installed.
    fn own(&self, id: &str) -> Value {
        let told = self.studio.get("/api/packages");
        let mut all = told["packages"].as_array().expect("a list").iter();
        all.find(|own| own["id"] == id).expect("installed").clone()
    }

    fn state(&self, id: &str) -> Value {
        self.own(id)["state"].clone()
    }

    /// Waits until the display says this of a package. Null: it uses it.
    fn display_says(&self, id: &str, why: &Value) {
        self.studio.wait(&format!("the display says {why}"), || {
            let shown = self.studio.get("/api/screen?display=desk");
            (shown["lacks"][id] == *why).then_some(())
        });
    }

    /// Beside the packages there is nothing that was got and not installed.
    fn has_nothing_left(&self) {
        let folder = self.studio.server.root.join("packages");
        self.studio.wait("nothing is left", || {
            let names = fs::read_dir(&folder).into_iter().flatten().flatten();
            let mut names = names.map(|own| own.file_name().to_string_lossy().to_string());
            (!names.any(|name| name.starts_with("sidegrid-"))).then_some(())
        });
    }
}

/// One answer with a byte of it changed.
fn spoiled(said: &client::Reply) -> Reply {
    let mut said = client::Reply {
        status: said.status,
        headers: said.headers.clone(),
        body: said.body.clone(),
    };
    let middle = said.body.len() / 2;
    said.body[middle] ^= 1;
    whole(&said)
}

/// Has one answer spoiled this way, and the rest as they are.
fn spoil(
    shop: &Shop,
    end: &'static str,
    how: impl Fn(&Themely, &client::Reply) -> Reply + Send + Sync + 'static,
) {
    shop.themely.spoil(move |path, themely, said| {
        if path.ends_with(end) {
            how(themely, &said)
        } else {
            whole(&said)
        }
    });
}

#[test]
fn what_is_signed_goes_in_with_what_it_needs() {
    let shop = Shop::open("market");
    let market = shop.market();
    assert_eq!(
        (&market["old"], market.get("say")),
        (&json!(false), None),
        "{market}"
    );
    let all = market["packages"].as_array().expect("a list");
    let of = |id: &str| all.iter().find(|own| own["id"] == id).expect("listed");
    assert_eq!(all.len(), 3);
    assert_eq!(of(WALL)["needs"][0]["title"], "Note");
    assert_eq!(of(NOTE)["shown"]["price"]["amount"].as_f64(), Some(0.0));

    // A picture comes by the server, made anew, and only one that is shown.
    let picture = |address: &str| {
        let query = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("address", address)
            .finish();
        let path = format!("/api/market-picture?{query}");
        shop.studio.server.as_app("GET", &path, &[], b"")
    };
    let icon = of(NOTE)["shown"]["icon"].as_str().expect("an icon");
    let shown = picture(icon);
    assert_eq!(
        (shown.status, shown.header("content-type")),
        (200, Some("image/webp"))
    );
    assert_eq!(picture(&format!("{icon}?other")).status, 404);

    // One question for both. No name of what is here goes out before that.
    let (status, offer) = shop.offer(WALL);
    assert_eq!(status, 201, "{offer}");
    assert_eq!(
        (&offer["ask"], &offer["signed"]),
        (&json!("yes"), &json!(true))
    );
    assert_eq!(offer["needed"][0]["id"], NOTE);
    // Whose they are is what the catalog says, and not the packages.
    assert_eq!(offer["publisher"], of(WALL)["publisher"]);
    assert_eq!(offer["needed"][0]["publisher"], of(NOTE)["publisher"]);
    assert_eq!(shop.installed(), json!({}));
    assert_eq!(shop.say_yes(&offer), 204);
    assert_eq!(shop.installed(), json!({ NOTE: "0.1.0", WALL: "0.1.0" }));
    let root = &shop.studio.server.root;
    for id in [NOTE, WALL] {
        assert!(
            root.join(format!("packages/.sidegrid/signed/{id}.json"))
                .is_file()
        );
    }

    // A newer one that wants nothing more isn't asked about. One that does is, and only about that.
    shop.themely.press("newer", NOTE);
    shop.market();
    let (_, newer) = shop.offer(NOTE);
    assert_eq!((&newer["ask"], &newer["asks"]), (&json!("no"), &json!([])));
    assert_eq!(shop.say_yes(&newer), 204);
    shop.themely.press("more", NOTE);
    shop.market();
    let (_, more) = shop.offer(NOTE);
    assert_eq!(
        (&more["ask"], more["asks"].as_array().map(Vec::len)),
        (&json!("yes"), Some(1))
    );

    let no_thanks = |offer: &Value| {
        let name = offer["offer"].as_str().expect("a name");
        let path = format!("/api/package-offers/{name}");
        assert_eq!(shop.studio.ask("DELETE", &path, &Value::Null).0, 204);
    };
    no_thanks(&more);

    // A plugin takes a hold only when nobody signed it, and its file is known by what it is.
    let (_, plugin) = shop.offer(BOX);
    assert_eq!(
        (&plugin["ask"], &plugin["code"]),
        (&json!("yes"), &json!(false))
    );
    no_thanks(&plugin);
    let by_hand = |file: &[u8]| {
        let reply = shop
            .studio
            .server
            .as_app("POST", "/api/packages", &[], file);
        (reply.status, support::told(&reply))
    };
    let file = shop.themely.get("/api/v1/packages/acme.box/0.1.0.zip").body;
    let (status, known) = by_hand(&file);
    assert_eq!((status, &known["signed"]), (201, &json!(true)), "{known}");
    change(&shop.made.folder.join(BOX).join("sidegrid.json"), |doc| {
        doc["version"] = "9.0.0".into();
    });
    let (status, other) = by_hand(&file_of(&shop.made.folder.join(BOX)));
    assert_eq!((status, &other["error"]["code"]), (422, &json!("unsigned")));
    assert_eq!(shop.say_yes(&known), 204);

    // What was taken back can't be put in again, from there or by hand. All of them are gone, so none is offered.
    let note = shop
        .themely
        .get("/api/v1/packages/acme.note/0.1.0.zip")
        .body;
    let (_, late) = shop.offer(NOTE);
    for _ in 0..3 {
        shop.themely.press("pull", NOTE);
    }
    shop.themely.press("pull", BOX);
    assert_eq!(shop.market()["packages"].as_array().map(Vec::len), Some(1));
    // Also when the question was there before.
    assert_eq!(shop.say_yes(&late), 422);
    assert_eq!(shop.installed()[NOTE], "0.1.1");
    for id in [NOTE, BOX] {
        assert_eq!(shop.refused(id), "pulled");
    }
    for file in [&note, &file] {
        assert_eq!(by_hand(file).1["error"]["code"], "pulled");
    }
    shop.has_nothing_left();
    // It never says what is here: whatever was asked for was wanted by somebody.
    let asked = shop.between.asked();
    assert!(
        asked
            .iter()
            .all(|own| !own.all.contains("Authorization") && !own.path.contains('?'))
    );
}

#[test]
fn with_anything_wrong_on_the_way_nothing_goes_in() {
    let mut shop = Shop::open("market-wrong");
    // The keys and the catalog, before there was a good one.
    for end in ["keys.json", "keys.json.minisig", "catalog.json"] {
        // By its number it is there as it should be, so that is spoiled too.
        shop.themely.spoil(move |path, _, said| {
            let what = end.split('.').next().unwrap_or_default();
            let is_it = path.ends_with(end) || path.contains(&format!("/{what}/"));
            if is_it { spoiled(&said) } else { whole(&said) }
        });
        let market = shop.market();
        assert_eq!(market["packages"], json!([]), "{end}");
        assert!(market["say"].is_string(), "{end}");
        assert_eq!(shop.refused(NOTE), "not-believed", "{end}");
    }
    // From two moments: the signature is of another one, and the one with its number is right.
    spoil(&shop, "/catalog.json", |_, said| spoiled(said));
    assert_eq!(shop.market().get("say"), None);
    shop.themely.is_right_again();

    // The file, and Themely's word for it.
    spoil(&shop, ".zip", |_, said| spoiled(said));
    assert_eq!(shop.refused(NOTE), "not-believed");
    spoil(&shop, ".zip", |themely, said| {
        let mut other = themely.get("/api/v1/packages/acme.wall/0.1.0.zip");
        other.headers.clone_from(&said.headers);
        whole(&other)
    });
    assert_eq!(shop.refused(NOTE), "not-believed");
    spoil(&shop, "themely.json", |_, said| spoiled(said));
    assert_eq!(shop.refused(NOTE), "not-believed");
    spoil(&shop, "themely.json", |themely, _| {
        whole(&themely.get("/api/v1/packages/acme.wall/0.1.0/themely.json"))
    });
    assert_eq!(shop.refused(NOTE), "not-believed");
    // It breaks off in the middle of what it needs, and nothing of either goes in.
    spoil(&shop, "acme.wall/0.1.0.zip", |_, _| no("500 Oops"));
    assert_eq!(shop.refused(WALL), "away");
    // No redirect is followed, also not to itself.
    spoil(&shop, ".zip", |_, _| {
        Some((
            "302 So\r\nLocation: https://themely.dev/elsewhere".into(),
            Vec::new(),
        ))
    });
    assert_eq!(shop.refused(NOTE), "away");
    assert_eq!(shop.between.count("elsewhere"), 0);
    shop.themely.is_right_again();
    shop.themely.press("price", NOTE);
    assert_eq!(shop.refused(NOTE), "sign-in");
    shop.themely.press("price", NOTE);
    assert_eq!(shop.installed(), json!({}));

    // An older list than one that was seen isn't believed, also after a restart, and what was heard last goes on.
    let (_, offer) = shop.offer(NOTE);
    assert_eq!(shop.say_yes(&offer), 204);
    shop.themely.press("newer", NOTE);
    assert_eq!(shop.market().get("say"), None);
    let old = |path: &str, themely: &Themely, said: client::Reply| {
        let number = path.replace("v2/catalog.json", "v2/catalog/1.json");
        if number == path {
            whole(&said)
        } else {
            whole(&themely.get(&number))
        }
    };
    shop.themely.spoil(old);
    let version = |market: &Value| {
        let all = market["packages"].as_array().expect("a list");
        let own = all.iter().find(|own| own["id"] == NOTE);
        own.expect("listed")["version"].clone()
    };
    let market = shop.market();
    assert!(
        market["say"]
            .as_str()
            .is_some_and(|say| say.contains("outdated")),
        "{market}"
    );
    assert_eq!(version(&market), "0.1.1");
    shop.restart();
    let market = shop.market();
    assert!(market["say"].is_string());
    assert_eq!(version(&market), "0.1.1");
    fs::remove_dir_all(shop.studio.server.root.join("cache/market")).expect("it goes");
    shop.restart();
    assert_eq!(
        shop.market()["packages"],
        json!([]),
        "the number is still known"
    );
    shop.themely.is_right_again();

    // Past its date it can be looked at, and nothing is installed from it. Away, what is here goes on.
    shop.themely.press("old", NOTE);
    assert_eq!(shop.market()["old"], true);
    assert_eq!(shop.refused(NOTE), "old");
    shop.themely.press("away", NOTE);
    let market = shop.market();
    assert!(market["say"].is_string());
    assert_eq!(version(&market), "0.1.1");
    assert_eq!(shop.installed(), json!({ NOTE: "0.1.0" }));

    // The key that signed all of it is taken back: what it signed isn't believed, and new ones are.
    shop.themely.press("away", NOTE);
    shop.themely.press("old", NOTE);
    shop.themely.press("revoke", NOTE);
    assert_eq!(shop.market().get("say"), None);
    assert_eq!(shop.refused(BOX), "not-believed");
    shop.themely.press("again", NOTE);
    assert_eq!(shop.offer(BOX).0, 201);
}

#[test]
fn an_account_gets_what_it_bought_and_its_token_goes_nowhere_else() {
    let mut shop = Shop::open("market-account");
    let given = Arc::new(Mutex::new(Vec::<String>::new()));
    let kept = Arc::clone(&given);
    // What only the server may know.
    let listens = move |_: &str, _: &Themely, said: client::Reply| {
        let told: Value = serde_json::from_slice(&said.body).unwrap_or_default();
        for name in ["access_token", "device_code"] {
            let own = told[name].as_str().map(str::to_string);
            kept.lock().expect("kept").extend(own);
        }
        whole(&said)
    };
    shop.themely.press("price", NOTE);
    shop.market();
    assert_eq!(shop.bought(), json!(["out", [], []]));
    assert_eq!(shop.refused(NOTE), "sign-in");

    // The page to open has to be Themely's own.
    spoil(&shop, "/device/code", |_, said| {
        let mut told: Value = serde_json::from_slice(&said.body).expect("JSON");
        told["verification_uri"] = "https://themely.dev.example.com/device".into();
        Some(("200 OK".into(), told.to_string().into_bytes()))
    });
    let path = "/api/market-account/sign-in";
    let (status, told) = shop.studio.ask("POST", path, &Value::Null);
    assert_eq!(status, 422, "{told}");
    assert_eq!(shop.account("GET", "").get("signIn"), None);

    shop.themely.spoil(listens.clone());
    shop.signs_in();
    assert_eq!(shop.bought(), json!(["in", [], []]));
    assert_eq!(shop.refused(NOTE), "buy");
    shop.themely.press("buy", NOTE);
    assert_eq!(shop.bought(), json!(["in", [NOTE], []]));
    // Sent elsewhere the token doesn't go along: no redirect is followed.
    spoil(&shop, ".zip", |_, said| match said.status {
        200 => {
            let elsewhere = "302 So\r\nLocation: https://themely.dev/elsewhere";
            Some((elsewhere.into(), Vec::new()))
        }
        _ => whole(said),
    });
    assert_eq!(shop.refused(NOTE), "away");
    assert_eq!(shop.between.count("elsewhere"), 0);
    shop.themely.spoil(listens.clone());
    let (status, offer) = shop.offer(WALL);
    assert_eq!((status, shop.say_yes(&offer)), (201, 204), "{offer}");

    // Paid back: what is here stays, and nothing newer comes.
    let both = json!({ NOTE: "0.1.0", WALL: "0.1.0" });
    shop.themely.press("refund", NOTE);
    shop.themely.press("newer", NOTE);
    shop.market();
    assert_eq!(shop.refused(NOTE), "paid-back");
    assert_eq!(shop.bought(), json!(["in", [], [NOTE]]));
    // Away, and after a restart, what was known still is.
    shop.themely.press("away", NOTE);
    assert!(shop.account("GET", "?now=true")["say"].is_string());
    shop.restart();
    assert_eq!(shop.bought(), json!(["in", [], [NOTE]]));
    assert_eq!(shop.installed(), both);
    shop.themely.press("away", NOTE);

    // The sign-in is taken back at Themely. That is known after a restart too, and nobody is asked with it again.
    shop.themely.press("forget", NOTE);
    assert_eq!(shop.refused(NOTE), "sign-in");
    shop.restart();
    let asked = shop.between.count("purchases");
    assert_eq!(shop.bought()[0], "again");
    assert_eq!(shop.between.count("purchases"), asked);
    shop.themely.press("buy", NOTE);
    shop.signs_in();
    assert_eq!(shop.bought(), json!(["in", [NOTE], []]));

    // An author gets their own without buying it.
    shop.themely.press("refund", NOTE);
    shop.themely.press("mine", NOTE);
    assert_eq!(shop.bought(), json!(["in", [NOTE], []]));
    let (status, offer) = shop.offer(NOTE);
    assert_eq!(status, 201, "{offer}");
    let path = format!(
        "/api/package-offers/{}",
        offer["offer"].as_str().expect("a name")
    );
    assert_eq!(shop.studio.ask("DELETE", &path, &Value::Null).0, 204);

    // It was downloaded as often as one purchase allows, which isn't as if it was never bought.
    shop.themely.press("limit", NOTE);
    assert_eq!(shop.refused(NOTE), "limit");
    assert_eq!(shop.bought(), json!(["in", [NOTE], []]));
    // Somebody between says no: that isn't as if it was never bought either.
    let other = json!({ "error": { "code": "blocked" } }).to_string();
    for body in ["<html>No</html>", &other] {
        let body = body.as_bytes().to_vec();
        spoil(&shop, ".zip", move |_, _| {
            Some(("403 No".into(), body.clone()))
        });
        assert_eq!(shop.refused(NOTE), "away");
    }
    shop.themely.spoil(listens.clone());
    // Asked too often is something else, also for what was bought. From here on it is left alone for a while.
    shop.themely.press("limit", NOTE);
    spoil(&shop, ".zip", |_, said| match said.status {
        200 => no("429 Limit"),
        _ => whole(said),
    });
    assert_eq!(shop.refused(NOTE), "away");

    // Neither a file, the log, a backup, the report, nor anything a page was ever told has a token in it.
    assert_eq!(shop.studio.ask("POST", "/api/backups", &Value::Null).0, 201);
    shop.studio.get("/api/report");
    let given = given.lock().expect("kept").clone();
    // Of the first code there is nothing, because that one was another's.
    assert_eq!(given.len(), 4, "a code and a token, twice");
    let secret: Vec<_> = given.iter().map(String::as_str).collect();
    let root = shop.studio.server.root.clone();
    let mut found = Vec::new();
    assert!(with(&root, &secret, &mut found) > 5);
    with(
        &root.join("backups"),
        &["secrets.json", "bought.json"],
        &mut found,
    );
    assert_eq!(found, [""; 0]);
    let heard = shop.studio.heard.lock().expect("kept").clone();
    assert_eq!(which(&heard, &secret).collect::<Vec<_>>(), [""; 0]);

    // Signed out at once, also with Themely away. What is installed goes on.
    let sealed = || fs::read_to_string(root.join("state/secrets.json")).expect("there");
    assert!(sealed().contains("@themely"));
    shop.themely.press("away", NOTE);
    // While another program holds the file it is forgotten here all the same, and it says that it may be back.
    let held = {
        use std::os::windows::fs::OpenOptionsExt;
        let mut alone = fs::OpenOptions::new();
        alone.read(true).share_mode(0);
        alone.open(root.join("state/secrets.json")).expect("held")
    };
    let path = "/api/market-account";
    let (status, told) = shop.studio.ask("DELETE", path, &Value::Null);
    let say = told["error"]["say"].as_str().unwrap_or_default();
    assert!(
        status == 422 && say.contains("couldn't save this change"),
        "{told}"
    );
    drop(held);
    assert_eq!(shop.account("GET", "")["state"], "out");
    let out = shop.account("DELETE", "");
    assert_eq!(
        json!([out["state"], out["packages"], out["back"]]),
        json!(["out", [], []])
    );
    assert!(!sealed().contains("@themely"));
    assert!(!root.join("cache/market/bought.json").exists());
    assert_eq!(shop.installed(), both);

    // It went only with what needs it, and only to Themely.
    let asked = shop.between.asked();
    let with_it = asked
        .iter()
        .filter(|own| given.iter().any(|one| own.all.contains(one)));
    for own in with_it {
        assert_eq!(own.header("x-meant"), Some("themely.dev"));
        let is_its = matches!(
            own.path.as_str(),
            "/api/v1/device/token" | "/api/v2/purchases" | "/api/v2/library"
        ) || own.path.starts_with("/api/v1/packages/") && own.path.ends_with(".zip");
        assert!(is_its, "{}", own.path);
    }
}

#[test]
fn favourites_and_downloads_come_along_and_are_in_the_way_of_nothing() {
    let mut shop = Shop::open("market-library");
    let of = |told: Value| {
        let own = &told["library"];
        json!([own["favorites"], own["downloads"], told["noLibrary"]])
    };
    let sent = |shop: &Shop, file: &str| {
        let asked = shop.between.asked();
        let own = asked.iter().rfind(|own| own.path.ends_with(file));
        let own = own.expect("it was asked for");
        own.header("authorization").is_some()
    };
    let nothing = json!([null, null, null]);
    // Without a sign-in nobody is asked, and nobody hears who installs something.
    shop.market();
    assert_eq!(of(shop.account("GET", "?now=true")), nothing);
    assert_eq!(shop.between.count("library"), 0);
    shop.install(BOX);
    shop.themely.press("like", WALL);
    shop.themely.press("price", BOX);
    shop.themely.press("buy", BOX);

    // A Themely from before there was a library: the sign-in and what was bought are as they were then.
    let is_first = Mutex::new(true);
    shop.themely.spoil(move |path, _, said| match path {
        "/api/v1/device/code" if std::mem::take(&mut *is_first.lock().expect("kept")) => {
            let no = json!({ "error": "invalid_scope" }).to_string();
            Some(("400 No".into(), no.into_bytes()))
        }
        "/api/v2/library" => no("404 Missing"),
        _ => whole(&said),
    });
    shop.signs_in();
    assert_eq!(of(shop.account("GET", "")), nothing);
    assert_eq!(shop.bought(), json!(["in", [BOX], []]));
    // The same sign-in may not see it there later either, and nothing is sent that the user wasn't told of.
    shop.themely.is_right_again();
    assert_eq!(
        of(shop.account("GET", "?now=true")),
        json!([null, null, true])
    );
    assert_eq!(shop.bought(), json!(["in", [BOX], []]));
    assert_eq!(shop.offer(NOTE).0, 201);
    assert!(!sent(&shop, "acme.note/0.1.0.zip"));

    // With a new one it comes, and what is installed is in it at once. An update tells nobody who has it.
    shop.signs_in();
    assert_eq!(
        of(shop.account("GET", "?now=true")),
        json!([[WALL], [], null])
    );
    shop.install(NOTE);
    assert!(sent(&shop, "acme.note/0.1.0.zip"));
    let known = json!([[WALL], [NOTE], null]);
    assert_eq!(of(shop.account("GET", "")), known);
    assert_eq!(of(shop.account("GET", "?now=true")), known);
    shop.themely.press("newer", NOTE);
    shop.market();
    shop.install(NOTE);
    assert!(!sent(&shop, "acme.note/0.1.1.zip"));
    // One whose folder is gone isn't updated but installed.
    fs::remove_dir_all(shop.studio.server.root.join("packages").join(NOTE)).expect("gone");
    assert_eq!(shop.offer(NOTE).0, 201);
    assert!(sent(&shop, "acme.note/0.1.1.zip"));
    // It is there without a network, and after a restart.
    shop.themely.press("away", NOTE);
    shop.restart();
    assert_eq!(of(shop.account("GET", "?now=true")), known);
    shop.themely.press("away", NOTE);

    // What was known goes when the sign-in may not see it any more, and so does the reason to send it.
    shop.themely.press("narrow", NOTE);
    assert_eq!(
        of(shop.account("GET", "?now=true")),
        json!([null, null, true])
    );
    assert_eq!(shop.offer(WALL).0, 201);
    assert!(!sent(&shop, "acme.wall/0.1.0.zip"));
    shop.signs_in();
    assert_eq!(of(shop.account("GET", "?now=true")), known);

    // The sign-in was taken back: what is free is installed all the same.
    shop.themely.press("forget", NOTE);
    let (status, offer) = shop.offer(WALL);
    assert_eq!((status, shop.say_yes(&offer)), (201, 204), "{offer}");
    assert_eq!(shop.account("GET", "")["state"], "again");
    // Signed out, nothing of it is left.
    assert_eq!(of(shop.account("DELETE", "")), nothing);
    let kept = "cache/market/bought.json";
    assert!(!shop.studio.server.root.join(kept).exists());
}

/// How one of them stands to what is on Themely.
fn stands(told: &Value, id: &str) -> Value {
    let mut all = told["packages"].as_array().expect("a list").iter();
    let own = all.find(|own| own["id"] == id);
    own.map_or(Value::Null, |own| own["state"].clone())
}

#[test]
fn it_is_asked_by_itself_only_while_something_of_its_is_installed() {
    let shop = Shop::with_env("market-alone", &[("SIDEGRID_MARKET_EVERY_MS", "100")]);
    let asked = || shop.between.count("/api/v2/catalog");
    // Nothing says that nothing happens, so it is given twenty of its times.
    let quiet = || std::thread::sleep(std::time::Duration::from_secs(2));
    quiet();
    assert_eq!(asked(), 0, "with nothing installed");

    shop.install(NOTE);
    let installed = asked();
    shop.studio.wait("it is asked by itself", || {
        (asked() > installed + 1).then_some(())
    });

    let path = format!("/api/packages/{NOTE}");
    let gone = shop.studio.server.as_app("DELETE", &path, &[], b"");
    assert!(gone.status < 300, "{}", gone.status);
    // One that was on its way may still come.
    quiet();
    let removed = asked();
    quiet();
    assert_eq!(asked(), removed, "with the last one removed");
}

#[test]
fn what_wants_nothing_more_goes_in_by_itself() {
    let mut shop = Shop::open("market-updates");
    shop.market();
    shop.install(WALL);
    shop.install(BOX);
    let told = shop.update();
    assert_eq!(
        (&told["current"], &told["waits"], &told["done"]),
        (&json!(true), &json!(0), &json!([])),
        "{told}"
    );

    // Cut off while it is got: the old one is whole, and nothing of the new one stays.
    for (end, before, after) in [
        ("0.1.1.zip", "0.1.0", "0.1.1"),
        ("0.1.2/themely.json", "0.1.1", "0.1.2"),
    ] {
        shop.themely.press("newer", NOTE);
        shop.themely.spoil(move |path, _, said| {
            if path.ends_with(end) {
                return None;
            }
            whole(&said)
        });
        shop.studio.ask("POST", UPDATES, &Value::Null);
        shop.studio.wait("it is being got", || {
            (shop.between.count(end) > 0).then_some(())
        });
        // Not as the app does it: as when the PC loses its power.
        shop.studio.server.child.kill().expect("it ends");
        let _ = fs::remove_file(shop.studio.server.root.join("state/run.json"));
        shop.start_again();
        assert_eq!(shop.installed()[NOTE], before);
        assert_eq!(shop.state(NOTE), "ok");
        shop.has_nothing_left();
        shop.themely.is_right_again();
        let told = shop.update();
        assert_eq!(shop.installed()[NOTE], after, "{told}");
        assert_eq!(told["current"], true, "{told}");
        assert_eq!(
            (&told["done"][0]["before"], &told["done"][0]["version"]),
            (&json!(before), &json!(after))
        );
    }

    // One that wants more waits, also for a question that somebody looks at, and isn't got again each time.
    shop.themely.press("more", BOX);
    let (_, open) = shop.offer(NOTE);
    let told = shop.update();
    assert_eq!(
        (&stands(&told, BOX), &told["waits"], &told["current"]),
        (&json!("asks"), &json!(1), &json!(false)),
        "{told}"
    );
    assert_eq!(shop.installed()[BOX], "0.1.0");
    let got = shop.between.count("acme.box/0.1.1.zip");
    assert_eq!(stands(&shop.update(), BOX), "asks");
    assert_eq!(shop.between.count("acme.box/0.1.1.zip"), got);
    assert_eq!(shop.say_yes(&open), 204, "the question is still there");
    shop.install(BOX);
    assert_eq!(shop.update()["current"], true);

    // What can't be had says why, and the others go in.
    shop.themely.press("newer", NOTE);
    shop.themely.press("price", NOTE);
    shop.themely.press("newer", BOX);
    let told = shop.update();
    assert_eq!(
        (&stands(&told, NOTE), &stands(&told, BOX)),
        (&json!("account"), &json!("newest")),
        "{told}"
    );
    shop.themely.press("price", NOTE);

    // Switched off, it is only said.
    let settings = json!({ "format": 1, "updates": { "packages": false } });
    let headers = [("If-None-Match", "*")];
    let body = settings.to_string();
    let server = &shop.studio.server;
    let saved = server.as_app("PUT", "/api/files/settings", &headers, body.as_bytes());
    assert!(saved.status < 300, "{}", saved.status);
    shop.themely.press("newer", BOX);
    let told = shop.update();
    assert_eq!(
        (&stands(&told, BOX), &told["waits"]),
        (&json!("newer"), &json!(2)),
        "{told}"
    );
    server.as_app("DELETE", "/api/files/settings", &[], b"");
    fs::remove_file(server.root.join("state/settings.json")).expect("it goes");

    // What the user changed is left alone, whatever was known of it since the start, and so is what is from their own folder.
    let own = shop.studio.server.root.join("packages/acme.note/README.md");
    fs::write(&own, "mine").expect("written");
    let folder = json!({ "folder": shop.made.folder.join(BOX) });
    let (status, offer) = shop.studio.ask("POST", "/api/package-folder", &folder);
    assert_eq!(status, 201, "{offer}");
    assert_eq!(shop.say_yes(&offer), 204);
    let told = shop.update();
    assert_eq!(
        (&stands(&told, NOTE), &stands(&told, BOX)),
        (&json!("changed"), &json!("own")),
        "{told}"
    );
    assert_eq!(fs::read(&own).expect("read"), b"mine");
    assert_eq!(shop.installed()[BOX], "0.1.0");

    // Without a network nobody can say, and nothing stops.
    shop.themely.press("away", NOTE);
    let told = shop.update();
    assert_eq!(told["current"], false);
    assert!(told["say"].is_string(), "{told}");
    assert_eq!(shop.state(WALL), "ok");
}

#[test]
fn what_is_taken_back_stops_and_stays_so_without_a_network() {
    let mut shop = Shop::open("market-back");
    let asked = StandIn::start(|_| yes(&json!({ "count": 1 })));
    let brings = plugin(
        json!({ "now": { "every": 1, "get": { "now": "api/now" } } }),
        json!({ "count": { "type": "number" } }),
    );
    let script = "export const now = ({ now }) => ({ count: now.count });";
    drop(shop.made.package(BOX, "acme", "0.1.0", (&brings, script)));
    shop.themely.press("newer", BOX);
    shop.market();
    shop.install(WALL);
    shop.install(BOX);
    let displays = json!({ "format": 1, "displays": [{ "id": "desk", "title": "Desk", "kind": "window", "monitor": "Example 27", "screen": "acme.wall/wall" }] });
    let headers = [("If-None-Match", "*")];
    let body = displays.to_string();
    let saved = shop
        .studio
        .server
        .as_app("PUT", "/api/files/displays", &headers, body.as_bytes());
    assert!(saved.status < 300, "{}", saved.status);
    let home = json!({ "for": "acme.box/box", "title": "Home", "address": asked.url(), "secrets": { "key": "k" } });
    let home = shop.studio.add(&home);
    shop.studio.until(&home, "ok");
    shop.display_says(NOTE, &Value::Null);
    let brings_box = |shop: &Shop| {
        let kinds = shop.studio.get("/api/connection-kinds").to_string();
        kinds.contains("acme.box/box")
    };

    // The key is taken back, and Themely signed all of it again: nothing changes, and nobody is told.
    shop.themely.press("revoke", NOTE);
    shop.themely.press("again", NOTE);
    assert_eq!(shop.update()["current"], true);
    for id in [NOTE, WALL, BOX] {
        assert_eq!(shop.state(id), "ok");
    }

    // The next one is, and it didn't. A question that was open then counts no more.
    shop.themely.press("newer", BOX);
    let (_, open) = shop.offer(BOX);
    shop.themely.press("revoke", NOTE);
    shop.market();
    assert_eq!(shop.say_yes(&open), 422);
    let is_all = |shop: &Shop, state: &str| {
        for id in [NOTE, WALL, BOX] {
            assert_eq!(shop.state(id), state, "{id}");
        }
    };
    is_all(&shop, "unvouched");
    // The screen it shows is of one of them.
    shop.display_says(WALL, &json!("unvouched"));
    shop.studio
        .wait("the plugin is gone", || (!brings_box(&shop)).then_some(()));
    shop.themely.press("away", NOTE);
    shop.restart();
    is_all(&shop, "unvouched");
    shop.display_says(WALL, &json!("unvouched"));
    assert!(!brings_box(&shop));

    // Signed again, all of it is back, with what was kept.
    shop.themely.press("away", NOTE);
    shop.themely.press("again", NOTE);
    shop.update();
    is_all(&shop, "ok");
    shop.display_says(WALL, &Value::Null);
    shop.studio.until(&home, "ok");

    // A version is pulled, and there is no other. Another package that needs it goes on without.
    shop.themely.press("pull", NOTE);
    shop.themely.press("pull", BOX);
    shop.themely.press("pull", BOX);
    shop.themely.press("pull", BOX);
    let told = shop.update();
    assert_eq!(told["current"], false);
    let is_pulled = |shop: &Shop| {
        for id in [NOTE, BOX] {
            let own = shop.own(id);
            assert_eq!(own["state"], "pulled");
            let say = own["say"].as_str().expect("why");
            assert!(say.contains("Lost its connection"), "{say}");
        }
        assert_eq!(shop.state(WALL), "ok");
        shop.display_says(NOTE, &json!("pulled"));
        assert!(!brings_box(shop));
    };
    shop.studio
        .wait("the plugin is gone", || (!brings_box(&shop)).then_some(()));
    is_pulled(&shop);
    shop.themely.press("away", NOTE);
    shop.restart();
    is_pulled(&shop);
    // As when a stop came between hearing it and writing it down.
    let market = shop
        .studio
        .server
        .root
        .join("packages/.sidegrid/market.json");
    shop.studio.stops();
    let _ = shop.studio.server.child.wait();
    fs::remove_file(market).expect("it goes");
    shop.start_again();
    shop.studio.wait("it is known again", || {
        (shop.state(BOX) == "pulled").then_some(())
    });

    // Themely has no say in what somebody makes on this PC, and a newer one goes in by itself.
    let folder = json!({ "folder": shop.made.folder.join(BOX) });
    let (status, offer) = shop.studio.ask("POST", "/api/package-folder", &folder);
    assert_eq!(status, 201, "{offer}");
    assert_eq!(shop.say_yes(&offer), 204);
    assert_eq!(shop.state(BOX), "ok");
    shop.themely.press("away", NOTE);
    shop.themely.press("newer", NOTE);
    shop.update();
    assert_eq!(
        (shop.state(NOTE), shop.state(BOX)),
        (json!("ok"), json!("ok"))
    );
    shop.display_says(NOTE, &Value::Null);
}

#[test]
fn one_that_cant_be_signed_again_holds_up_nobody() {
    const WORD: &str = "acme.box/0.1.0/themely.json";
    let shop = Shop::open("market-again");
    shop.market();
    shop.install(WALL);
    shop.install(BOX);
    shop.themely.press("newer", NOTE);
    shop.themely.press("revoke", NOTE);
    shop.themely.press("again", NOTE);
    // It is the first that is asked for.
    let fails = |shop: &Shop| spoil(shop, WORD, |_, _| no("500 Broken"));
    fails(&shop);
    let told = shop.update();
    assert_eq!(told.get("say"), None, "{told}");
    assert_eq!(
        (&told["stopped"], &told["current"]),
        (&json!(1), &json!(false)),
        "{told}"
    );
    assert_eq!(
        json!([shop.state(BOX), shop.state(NOTE), shop.state(WALL)]),
        json!(["unvouched", "ok", "ok"])
    );
    assert_eq!(shop.installed()[NOTE], "0.1.1", "{told}");
    assert_eq!(shop.offer(WALL).0, 201);
    shop.themely.is_right_again();
    let told = shop.update();
    assert_eq!(
        (&told["stopped"], &told["current"]),
        (&json!(0), &json!(true)),
        "{told}"
    );
    assert_eq!(shop.state(BOX), "ok");

    // What Themely said of it is damaged here: it is got again, and without that a version that is pulled stops all the same.
    let root = &shop.studio.server.root;
    let word = root.join(SIGNED).join("acme.box.json");
    let was = fs::read(&word).expect("there");
    fs::write(&word, "{").expect("written");
    shop.update();
    assert!(fs::read(&word).expect("there") == was, "it is there again");
    fs::write(&word, "{").expect("written");
    fails(&shop);
    shop.update();
    assert_eq!(shop.state(BOX), "ok");
    shop.themely.press("pull", BOX);
    shop.update();
    assert_eq!(shop.state(BOX), "pulled");
}

#[test]
fn what_costs_something_is_updated_when_it_is_bought() {
    let shop = Shop::open("market-paid");
    shop.market();
    shop.install(NOTE);
    shop.install(BOX);
    shop.themely.press("price", NOTE);
    shop.themely.press("newer", NOTE);
    shop.signs_in();
    let stands_so = |state: &str, waits: u64, version: &str| {
        let told = shop.update();
        assert_eq!(
            json!([stands(&told, NOTE), told["waits"], shop.installed()[NOTE]]),
            json!([state, waits, version]),
            "{told}"
        );
    };
    let sent = |file: &str| {
        let asked = shop.between.asked();
        let mut files = asked.iter().filter(|own| own.path.ends_with(file));
        files.any(|own| own.header("authorization").is_some())
    };
    // Not bought: it waits quietly, and Themely isn't told who has it.
    stands_so("unbought", 0, "0.1.0");
    assert!(!sent(".zip"));
    shop.themely.press("buy", NOTE);
    stands_so("newest", 0, "0.1.1");
    assert!(sent("acme.note/0.1.1.zip"));

    // With an update by itself the token never goes along for what is free, also when Themely wants one.
    shop.themely.press("newer", BOX);
    spoil(&shop, "acme.box/0.1.1.zip", |_, _| {
        Some((
            "401 No".into(),
            json!({ "error": { "code": "no" } })
                .to_string()
                .into_bytes(),
        ))
    });
    assert_eq!(stands(&shop.update(), BOX), "failed");
    assert!(shop.between.count("acme.box/0.1.1.zip") > 0 && !sent("acme.box/0.1.1.zip"));
    shop.themely.is_right_again();

    // The sign-in was taken back there. After a new one it goes on.
    shop.themely.press("newer", NOTE);
    shop.themely.press("forget", NOTE);
    stands_so("account", 1, "0.1.1");
    shop.signs_in();
    assert_eq!(stands(&shop.studio.get(UPDATES), NOTE), "newer");
    stands_so("newest", 0, "0.1.2");
    shop.themely.press("refund", NOTE);
    shop.themely.press("newer", NOTE);
    stands_so("unbought", 0, "0.1.2");

    // Somebody between says no, which says nothing of what was bought.
    shop.themely.press("buy", NOTE);
    shop.themely.press("newer", NOTE);
    spoil(&shop, ".zip", |_, _| {
        Some(("403 No".into(), b"<html>No</html>".to_vec()))
    });
    assert_eq!(stands(&shop.update(), NOTE), "failed");
}
