//! Every button of the made-up Themely, and what the checking code says after it. It listens on this PC only, and keeps nothing.
use serde_json::Value;
use sidegrid_formats::installed::{self, INSTALLED, List, Record, Use};
use sidegrid_formats::signed::{
    About, Catalog, Keys, MARKET, Market, State, Statement, Wrong, off, stand_in,
};
use sidegrid_formats::unpack_in;
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

const ID: &str = "f3nn3x.anime";

struct Themely {
    child: Child,
    address: String,
}

impl Drop for Themely {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Themely {
    fn start() -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        // Cargo builds the examples with the tests, somewhere above them.
        let own = std::env::current_exe().expect("this program");
        let mut all = own
            .ancestors()
            .map(|folder| folder.join("examples/looked_at.exe"));
        let program = all.find(|path| path.is_file());
        let mut command = Command::new("node");
        command.arg(root.join("../../tools/themely/themely.mjs"));
        if let Some(program) = program {
            command.arg("--program").arg(program);
        }
        let mut child = command
            .arg(root.join("tests/fixtures/packages").join(ID))
            .current_dir(root.join("../.."))
            .stdout(Stdio::piped())
            .spawn()
            .expect("node");
        let mut line = String::new();
        let out = child.stdout.take().expect("its output");
        BufReader::new(out).read_line(&mut line).expect("a line");
        let ready: Value = serde_json::from_str(&line).expect("it is ready");
        stand_in(ready["root"].as_str().expect("the root"));
        let address = format!("127.0.0.1:{}", ready["port"]);
        Self { child, address }
    }

    /// The status and the body. None: it is away.
    fn ask(&self, method: &str, path: &str) -> Option<(u16, Vec<u8>)> {
        let mut stream = TcpStream::connect(&self.address).expect("it listens");
        let head = format!("{method} {path} HTTP/1.0\r\nhost: {}\r\n\r\n", self.address);
        stream.write_all(head.as_bytes()).expect("asked");
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).ok()?;
        let end = answer.windows(4).position(|four| four == b"\r\n\r\n")?;
        let status = std::str::from_utf8(answer.get(9..12)?).ok()?.parse().ok()?;
        Some((status, answer.split_off(end + 4)))
    }

    fn get(&self, path: &str) -> Vec<u8> {
        let (status, body) = self.ask("GET", path).expect("it is there");
        assert_eq!(status, 200, "{path}");
        body
    }

    fn press(&self, button: &str) {
        let (status, _) = self
            .ask("POST", &format!("/made-up/{button}?of={ID}"))
            .expect("its buttons work");
        assert_eq!(status, 200, "{button}");
    }

    fn signature(&self, path: &str) -> String {
        String::from_utf8(self.get(&format!("{path}.minisig"))).expect("text")
    }

    fn keys(&self) -> Keys {
        let path = "/api/v1/keys.json";
        Keys::read(&self.get(path), &self.signature(path), 0).expect("its keys")
    }

    /// `seen`: the number of the one before, by whichever key.
    fn catalog(&self, keys: &Keys, seen: u64) -> Result<Catalog, Wrong> {
        let path = "/api/v2/catalog.json";
        Catalog::read(&self.get(path), &self.signature(path), keys, &numbers(seen))
    }
}

fn numbers(seen: u64) -> BTreeMap<String, u64> {
    BTreeMap::from([("a key".into(), seen)])
}

/// What the newest version may do.
fn may(catalog: &Catalog) -> Vec<&str> {
    let own = catalog.package(ID).expect("listed");
    let latest = own.latest().expect("the latest");
    latest.may.iter().map(|may| may.id.as_str()).collect()
}

#[test]
fn each_button_has_the_right_answer() {
    let themely = Themely::start();
    let keys = themely.keys();
    let first = themely.catalog(&keys, 0).expect("a catalog");
    assert!(first.is_current(first.issued_at));

    // From the catalog to a folder that is what was signed for.
    let listed = first.package(ID).expect("listed");
    let version = listed.latest().expect("the latest");
    let file = themely.get(&version.download);
    assert_eq!(version.check(&file), Ok(()));
    let word = themely.get(&version.statement);
    let about = About {
        id: ID,
        version: &version.version,
        file: &version.sha256,
    };
    let statement = Statement::read(&word, &keys, &about).expect("a statement");
    let root = std::env::temp_dir().join(format!("sidegrid-themely-test-{}", std::process::id()));
    let scratch = Scratch(root);
    let root = &scratch.0;
    fs::create_dir_all(root.join("packages/.sidegrid")).expect("made");
    let package = unpack_in(&file, &root.join("packages")).expect("a package");
    assert_eq!(statement.check(package.digest()), Ok(()));
    assert_eq!(off(&about, &word, &keys, Some(&first)), None);

    // It is installed, and used until it is off.
    package
        .move_to(&root.join("packages").join(ID))
        .expect("moved");
    let mut list = List::default();
    let record = Record {
        title: listed.title.clone(),
        version: version.version.clone(),
        author: String::new(),
        file: version.sha256.clone(),
        folder: package.digest().into(),
        installed: String::new(),
        agreed: Vec::new(),
        with: Default::default(),
    };
    list.packages.insert(ID.into(), record);
    let written = serde_json::to_vec(&list).expect("JSON");
    fs::write(root.join(INSTALLED), written).expect("written");
    assert_eq!(installed::state(root, ID), Use::Yes);
    let used_with = |state: Option<sidegrid_formats::signed::Off>| {
        let mut market = Market::default();
        market.off.extend(state.map(|off| (ID.to_string(), off)));
        fs::write(
            root.join(MARKET),
            serde_json::to_vec(&market).expect("JSON"),
        )
        .expect("written");
        // As after a restart.
        installed::look_again(root, None);
        installed::state(root, ID)
    };

    // A newer one, and one that wants more.
    themely.press("newer");
    let newer = themely.catalog(&keys, first.sequence).expect("a newer one");
    assert_eq!(may(&newer), may(&first));
    assert_eq!(newer.package(ID).expect("listed").versions.len(), 2);
    themely.press("more");
    let more = themely.catalog(&keys, newer.sequence).expect("a newer one");
    assert!(may(&more).len() > may(&newer).len());
    let path = "/api/v2/catalog/1.json";
    let old = Catalog::read(
        &themely.get(path),
        &themely.signature(path),
        &keys,
        &numbers(2),
    );
    assert!(matches!(
        old,
        Err(Wrong::Older {
            sequence: 1,
            seen: 2,
            ..
        })
    ));

    // The key is another one: what the one before signed goes on.
    themely.press("rotate");
    assert!(matches!(
        themely.catalog(&keys, 0),
        Err(Wrong::UnknownKey { .. })
    ));
    let keys = themely.keys();
    let catalog = themely.catalog(&keys, 0).expect("by the new key");
    assert_eq!(off(&about, &word, &keys, Some(&catalog)), None);

    // The one before is taken back: its packages are off until they are signed again.
    themely.press("revoke");
    let keys = themely.keys();
    let catalog = themely.catalog(&keys, 0).expect("by the new key");
    let wrong = Statement::read(&word, &keys, &about);
    assert!(matches!(wrong, Err(Wrong::TakenBack { .. })));
    let state = off(&about, &word, &keys, Some(&catalog)).expect("off");
    assert_eq!(state.state, State::Unvouched);
    assert_eq!(used_with(Some(state)), Use::Unvouched);
    themely.press("again");
    let word = themely.get(&version.statement);
    let state = off(&about, &word, &keys, Some(&catalog));
    assert_eq!(state, None);
    assert_eq!(used_with(state), Use::Yes);

    // Pulled, the newest first until this one is.
    for _ in 0..3 {
        themely.press("pull");
    }
    let catalog = themely.catalog(&keys, 0).expect("a catalog");
    assert_eq!(catalog.package(ID).expect("still listed").versions.len(), 0);
    let (status, _) = themely.ask("GET", &version.download).expect("there");
    assert_eq!(status, 410);
    let state = off(&about, &word, &keys, Some(&catalog)).expect("off");
    assert_eq!(state.state, State::Pulled);
    let other = state.file.replace(|c: char| c.is_ascii_digit(), "a");
    let of_other = sidegrid_formats::signed::Off {
        file: other,
        ..state.clone()
    };
    assert_eq!(
        used_with(Some(of_other)),
        Use::Yes,
        "another file isn't meant"
    );
    assert_eq!(used_with(Some(state)), Use::Pulled);
    // Damaged while it runs, that is told once and the last good one goes on. It is forgotten with a start.
    fs::write(root.join(MARKET), "{").expect("written");
    assert_eq!(installed::state(root, ID), Use::Pulled);
    assert!(installed::is_market_damaged(root));
    assert_eq!(installed::state(root, ID), Use::Pulled);
    assert!(!installed::is_market_damaged(root));
    assert!(installed::plugin(root, ID).is_err());

    // It gets old, and goes on pulling.
    themely.press("old");
    let old = themely.catalog(&keys, catalog.sequence).expect("believed");
    assert!(!old.is_current(catalog.issued_at));
    assert!(off(&about, &word, &keys, Some(&old)).is_some());

    // It costs something, and is bought with a sign-in.
    themely.press("newer");
    themely.press("price");
    let own = themely.catalog(&keys, 0).expect("a catalog");
    let own = own.package(ID).expect("listed");
    let path = &own.versions[0].download;
    assert_eq!(themely.ask("GET", path).expect("there").0, 401);

    themely.press("away");
    assert_eq!(themely.ask("GET", "/api/v2/catalog.json"), None);
    themely.press("away");
    themely.get("/api/v2/shelf.json");
}
