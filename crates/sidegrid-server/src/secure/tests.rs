use super::*;
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, ServerConnection};
use std::path::PathBuf;

const HOME: Home = Home {
    address: Ipv4Addr::new(192, 168, 50, 7),
    bits: 24,
};
const LATER: Ipv4Addr = Ipv4Addr::new(192, 168, 50, 90);

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("sidegrid-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        Self(root)
    }

    fn secure(&self) -> Secure {
        Secure::open(Arc::new(Store::open(&self.0, "1")), "GAMING-PC".into())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn kept() -> Kept {
    let given = ["panel.example.org".to_string()];
    Kept::new("GAMING-PC", &given, &[HOME], clock::now()).unwrap_or_else(|why| panic!("{why}"))
}

/// Whether a browser that trusts this root alone goes on when it asked for this name.
fn is_taken(root: &str, own: &Own, name: &str) -> bool {
    let mut roots = RootCertStore::empty();
    let root = CertificateDer::from(disk::from_hex(root).expect("bytes"));
    roots.add(root).expect("a root");
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("versions")
        .with_root_certificates(roots)
        .with_no_client_auth();
    let name = ServerName::try_from(name.to_string()).expect("a name");
    let mut browser = ClientConnection::new(Arc::new(config), name).expect("a browser");
    let mut server = ServerConnection::new(Arc::clone(&own.config)).expect("a server");
    while browser.is_handshaking() {
        let mut said = Vec::new();
        browser.write_tls(&mut said).expect("said");
        server.read_tls(&mut said.as_slice()).expect("heard");
        server.process_new_packets().expect("understood");
        let mut said = Vec::new();
        server.write_tls(&mut said).expect("said");
        browser.read_tls(&mut said.as_slice()).expect("heard");
        if browser.process_new_packets().is_err() {
            return false;
        }
    }
    true
}

/// The point of it all: who steals the key that is kept can't be a bank with it, or a server in somebody else's network. Also not on a
/// device that doesn't hold an installed root to its own limits, for which the root here has none.
#[test]
fn a_certificate_for_a_bank_or_another_network_is_refused() {
    let kept = kept();
    let mut free = kept.clone();
    let (root_key, key) = (KeyPair::generate().unwrap(), KeyPair::generate().unwrap());
    let mut root = signing("a root", kept.made, 1, &[]);
    root.name_constraints = None;
    free.root = disk::hex(root.self_signed(&root_key).unwrap().der());
    let limits = limits(&kept.names, &kept.networks);
    let signer = signing(&kept.signer_name, kept.made, 0, &limits);
    let signer = signer.signed_by(&key, &Issuer::new(root, root_key));
    free.signer = disk::hex(signer.unwrap().der());
    let sealed = win::seal(&key.serialize_der(), &purpose(&free.root));
    free.key = disk::hex(&sealed.unwrap());

    for kept in [&kept, &free] {
        let taken = |name: &str| {
            let (mut names, mut addresses) = (Vec::new(), Vec::new());
            match name.parse() {
                Ok(address) => addresses.push(address),
                Err(_) => names.push(name.to_string()),
            }
            let own = kept.own(
                kept.key().expect("its key"),
                &names,
                &addresses,
                clock::now(),
            );
            is_taken(&kept.root, &own.expect("one"), name)
        };
        for own in ["gaming-pc.local", "panel.example.org", "192.168.50.7"] {
            assert!(taken(own), "{own}");
        }
        for other in [
            "gaming-pc",
            "bank.gaming-pc",
            "bank.example",
            "example.org",
            "other.local",
            "192.168.51.7",
            "10.0.0.1",
        ] {
            assert!(!taken(other), "{other}");
        }
    }
    // Its key opens with this root alone: a file with another one in it is good for nothing.
    free.root.clone_from(&kept.root);
    assert!(free.key().is_none());
}

#[test]
fn it_goes_along_with_the_addresses_and_stops_when_told() {
    let folder = Folder::new("secure-look");
    let secure = folder.secure();
    let given = ["panel.example.org".to_string()];
    let kept = kept();
    let (root, from) = (kept.root.clone(), kept.made);
    assert!(secure.put(kept, &given).is_ok());
    let look = |secure: &Secure, homes: &[Home], at| {
        secure.look_at(&given, Some(homes.to_vec()), at);
    };
    let is_taken = |secure: &Secure, name: &str| {
        let now = secure.now();
        now.own
            .as_ref()
            .is_some_and(|own| is_taken(&root, own, name))
    };
    look(&secure, &[HOME], from);
    assert!(is_taken(&secure, "192.168.50.7") && !is_taken(&secure, "192.168.50.90"));
    let same = |a: Option<Answers>, b: Option<Answers>| {
        Arc::ptr_eq(&a.expect("one").config, &b.expect("one").config)
    };
    let first = secure.answers();
    // No connection waits for whoever changes it.
    let turn = secure.turn();
    assert!(secure.answers().is_some());
    drop(turn);
    look(&secure, &[HOME], from + DAY);
    // Windows didn't say where this PC is.
    secure.look_at(&given, None, from + DAY);
    assert!(same(first.clone(), secure.answers()));
    look(&secure, &[HOME], from + OWN_AGAIN);
    assert!(!same(first, secure.answers()));

    // The clock was a year ahead when it was made, and is right again.
    look(&secure, &[HOME], from + 365 * DAY);
    let ahead = secure.answers();
    look(&secure, &[HOME], from);
    assert!(!same(ahead, secure.answers()) && is_taken(&secure, "gaming-pc.local"));
    look(&secure, &[HOME], from - 365 * DAY);
    assert!(secure.answers().is_none() && secure.told()["why"] == TOO_EARLY);

    // Another address, and one in a network that the certificate isn't good for.
    let (moved, away) = (
        Home {
            address: LATER,
            ..HOME
        },
        Home {
            address: [10, 0, 0, 5].into(),
            bits: 24,
        },
    );
    look(&secure, &[moved, away], from);
    assert!(is_taken(&secure, "192.168.50.90") && !is_taken(&secure, "192.168.50.7"));
    assert_eq!(secure.told()["leftOut"], json!(["10.0.0.5"]));

    // It is the same one after a start, and when it was off in between.
    let secure = folder.secure();
    look(&secure, &[HOME], from);
    assert!(is_taken(&secure, "gaming-pc.local") && secure.root().is_some());
    assert!(secure.turn_off().is_ok());
    look(&secure, &[HOME], from);
    let is_off = |secure: &Secure| secure.answers().is_none() && secure.root().is_none();
    assert!(is_off(&secure) && is_off(&folder.secure()));
    assert!(secure.turn_on(&given).is_ok());
    look(&secure, &[HOME], from);
    assert!(is_taken(&secure, "gaming-pc.local"));
    look(&secure, &[HOME], from + LASTS);
    assert!(is_off(&secure) && secure.told()["why"].is_string());

    // Sealed by somebody else, as after the folder came from another PC.
    let mut other = secure.now().kept.clone().expect("kept");
    other.key = disk::hex(b"no seal of ours");
    assert!(secure.put(other, &given).is_ok());
    look(&secure, &[HOME], from);
    assert!(is_off(&secure) && secure.told()["why"] == NOT_OPEN);
    // Also when there is none.
    assert!(secure.remove().is_ok() && secure.remove().is_ok());
    assert_eq!(secure.told(), json!({ "on": false, "works": false }));
    assert!(!folder.0.join("state").join(FILE).exists());
}

#[test]
fn no_name_is_in_it_that_others_have_names_under() {
    let given = [
        "live",
        "co.uk",
        "duckdns.org",
        "studio",
        "desk.lan",
        "me.duckdns.org",
    ];
    let names = names_of("STUDIO", &given.map(String::from));
    assert_eq!(names, ["studio.local", "desk.lan", "me.duckdns.org"]);
}

#[test]
fn a_name_that_no_certificate_gets_is_told_with_why() {
    let folder = Folder::new("secure-never");
    let secure = folder.secure();
    let given = [
        "studio",
        "Studio.",
        "co.uk",
        "192.168.50.7",
        "-x.lan",
        "desk.lan",
    ];
    let given = given.map(String::from);
    let kept = kept();
    let from = kept.made;
    assert!(secure.put(kept, &given).is_ok());
    secure.look_at(&given, Some(vec![HOME]), from);
    let told = secure.told();
    // A new one would have this, and none of those.
    assert_eq!(told["leftOut"], json!(["desk.lan"]));
    let why = |name: &str, why: &str| json!({ "name": name, "why": why });
    assert_eq!(
        told["never"],
        json!([
            why("-x.lan", "form"),
            why("192.168.50.7", "address"),
            why("co.uk", "shared"),
            why("studio", "word"),
        ])
    );
    let many: Vec<_> = (0..MOST).map(|n| format!("{n:02}.lan")).collect();
    let (names, never) = sorted("STUDIO", &many);
    assert_eq!(
        (names.len(), never),
        (MOST, vec![("19.lan".into(), "many")])
    );
    assert!(secure.turn_off().is_ok() && secure.told()["never"].is_null());
}

#[test]
fn it_goes_with_everything_else_also_when_that_is_cut_off() {
    use std::os::windows::fs::OpenOptionsExt;
    let folder = Folder::new("secure-gone");
    let file = folder.0.join("state").join(FILE);
    let secure = folder.secure();
    assert!(secure.put(kept(), &[]).is_ok());
    // Nothing was done, so it stays.
    assert!(secure.go_with(|| Err::<(), _>(Refused::Busy)).is_err());
    assert!(folder.secure().now().kept.is_some());
    // Somebody holds the file.
    let mut held = std::fs::OpenOptions::new();
    let held = held.read(true).share_mode(1).open(&file).expect("held");
    assert!(secure.go_with(|| Ok(())).is_ok());
    assert!(file.exists() && secure.now().kept.is_none());
    // Nor is it used at a start where it still can't be deleted.
    assert!(folder.secure().now().kept.is_none() && file.exists());
    drop(held);
    assert!(folder.secure().now().kept.is_none() && !file.exists());
    // A new one stays.
    let secure = folder.secure();
    let halfway = secure.go_with(|| Err::<(), _>(Refused::Halfway));
    assert!(halfway.is_err() && secure.put(kept(), &[]).is_ok());
    assert!(folder.secure().now().kept.is_some());
}

#[test]
fn changes_at_the_same_moment_leave_the_file_and_what_is_used_the_same() {
    let folder = Folder::new("secure-turns");
    let secure = folder.secure();
    for _ in 0..20 {
        assert!(secure.put(kept(), &[]).is_ok());
        std::thread::scope(|all| {
            all.spawn(|| secure.turn_off());
            all.spawn(|| secure.turn_on(&[]));
            all.spawn(|| secure.remove());
            all.spawn(|| secure.look(&[]));
        });
        let is_there = folder.0.join("state").join(FILE).exists();
        assert_eq!(secure.now().kept.is_some(), is_there);
    }
}
