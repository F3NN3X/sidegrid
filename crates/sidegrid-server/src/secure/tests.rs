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
    let root = CertificateDer::from(bytes(root).expect("bytes"));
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
        for own in [
            "gaming-pc",
            "gaming-pc.local",
            "panel.example.org",
            "192.168.50.7",
        ] {
            assert!(taken(own), "{own}");
        }
        for other in [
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
    let same = |a: Option<Arc<ServerConfig>>, b: Option<Arc<ServerConfig>>| {
        Arc::ptr_eq(&a.expect("one"), &b.expect("one"))
    };
    let first = secure.config();
    look(&secure, &[HOME], from + DAY);
    // Windows didn't say where this PC is.
    secure.look_at(&given, None, from + DAY);
    assert!(same(first.clone(), secure.config()));
    look(&secure, &[HOME], from + OWN_AGAIN);
    assert!(!same(first, secure.config()));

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
    assert!(is_taken(&secure, "gaming-pc") && secure.root().is_some());
    assert!(secure.turn_off().is_ok());
    look(&secure, &[HOME], from);
    let is_off = |secure: &Secure| secure.config().is_none() && secure.root().is_none();
    assert!(is_off(&secure) && is_off(&folder.secure()));
    assert!(secure.turn_on(&given).is_ok());
    look(&secure, &[HOME], from);
    assert!(is_taken(&secure, "gaming-pc"));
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
