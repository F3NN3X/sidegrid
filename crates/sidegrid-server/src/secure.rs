//! https for the devices at home: a certificate of Sidegrid's own, which a device trusts once somebody has installed it there.
//!
//! There are three. The root is what a device installs. It signs one below it, the signer, and then its key is gone: it is never written
//! down. The signer makes the server's own, again and again. So what can be stolen here is the signer's key, and that is only good for the
//! names and the networks written in the signer's certificate: every browser holds one below a root to them. A root that somebody installed
//! is not held to its own by all: Chrome on Android isn't.
use crate::pc::networks::{Home, homes};
use crate::stop::Stop;
use crate::store::{Refused, Store, disk};
use crate::{clock, log};
use rcgen::{
    BasicConstraints, Certificate, CertificateParams, CidrSubnet, DistinguishedName, DnType,
    ExtendedKeyUsagePurpose, GeneralSubtree, IsCa, Issuer, KeyPair, KeyUsagePurpose,
    NameConstraints, SanType,
};
use rustls::ServerConfig;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sidegrid_agent::win;
use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, UNIX_EPOCH};

/// Not in a backup, and no older version reads it.
const FILE: &str = "https.json";
/// There while the certificate is to go: when the file can't be deleted now, that is done at the next start, before anything uses it.
const GONE: &str = "https-gone";
const FORMAT: u32 = 1;
const DAY: u64 = 86_400;
/// The root and the signer. Afterwards every device needs a new one.
const LASTS: u64 = 3650 * DAY;
/// The server's own. Apple takes none that lasts longer than 825 days.
const OWN_LASTS: u64 = 90 * DAY;
const OWN_AGAIN: u64 = 30 * DAY;
/// So long before its end the settings say so.
const SOON: u64 = 60 * DAY;
/// A device's clock can be behind.
const BEFORE: u64 = DAY;
const MOST: usize = 20;
const NO_NETWORK: &str =
    "This PC isn't in a home network now. Connect it, then turn this on again.";
const NOT_OPEN: &str = "This certificate was made by another Windows user or on another PC, so it can't be used. Make a new one.";
const TOO_EARLY: &str = "This certificate was made while the clock of this PC was ahead, so it isn't valid yet. Check the date, then make a new one.";
const FAILED: &str = "Couldn't make the certificate. Check Sidegrid's log.";

type Made<T> = Result<T, rcgen::Error>;

/// What a connection is answered with, and what tells it that this is over.
#[derive(Clone)]
pub struct Answers {
    pub config: Arc<ServerConfig>,
    pub over: Stop,
}

/// What is in the file.
#[derive(Clone, Serialize, Deserialize)]
struct Kept {
    format: u32,
    on: bool,
    /// The signer's name, which has to be the same in what it signs.
    signer_name: String,
    /// The two certificates, and the signer's key, sealed.
    root: String,
    signer: String,
    key: String,
    made: u64,
    until: u64,
    /// What they are good for.
    names: Vec<String>,
    networks: Vec<(Ipv4Addr, u8)>,
}

/// The server's own certificate, ready to be used.
struct Own {
    config: Arc<ServerConfig>,
    addresses: Vec<Ipv4Addr>,
    made: u64,
}

#[derive(Default)]
struct Now {
    kept: Option<Kept>,
    own: Option<Own>,
    /// Told when the certificate isn't to be used any more. Another own one under the same root is no reason.
    over: Stop,
    /// Why it isn't there though it is on.
    why: Option<&'static str>,
    /// Addresses and names of this PC that the certificate isn't good for.
    left_out: Vec<String>,
    /// Names the user gave this PC that no certificate gets, and why.
    never: Vec<(String, &'static str)>,
}

pub struct Secure {
    store: Arc<Store>,
    pc: String,
    /// Held by whoever changes it, from the file to what is in use, so one change is never lost in another.
    turn: Mutex<()>,
    /// Only for a moment: every connection asks for it.
    now: Mutex<Now>,
}

/// Why it couldn't be done.
pub enum Not {
    Said(&'static str),
    Written(Refused),
}

impl From<Refused> for Not {
    fn from(why: Refused) -> Self {
        Self::Written(why)
    }
}

/// For a test, which may not let other devices in: https is answered on this PC too, as if this were its network at home.
pub fn is_tried_here() -> bool {
    cfg!(debug_assertions) && std::env::var_os("SIDEGRID_HTTPS_HERE").is_some()
}

fn at_home() -> Option<Vec<Home>> {
    if !is_tried_here() {
        return homes();
    }
    let address = Ipv4Addr::LOCALHOST;
    Some(vec![Home { address, bits: 8 }])
}

/// A name as a certificate has it. None when it can't have it.
fn name_of(name: &str) -> Option<String> {
    let name = name.trim_end_matches('.').to_ascii_lowercase();
    let fits = |part: &str| {
        let is_plain = |c: char| c.is_ascii_alphanumeric() || c == '-';
        (1..=63).contains(&part.len())
            && part.chars().all(is_plain)
            && !part.starts_with('-')
            && !part.ends_with('-')
    };
    let is_name = name.split('.').all(fits) && name.parse::<Ipv4Addr>().is_err();
    (is_name && name.len() <= 253).then_some(name)
}

/// The names of this PC: what devices find it by without a router's help, and those that the user gave it.
///
/// A name is good for all that ends in it, so none is taken that others can have names under: a word alone, such as studio or live, is
/// the end of addresses on the internet or can be one some day, and so what Windows calls this PC isn't in it. Nobody can have an address
/// there that ends in .local.
fn names_of(pc: &str, given: &[String]) -> Vec<String> {
    sorted(pc, given).0
}

/// Those names, and the ones of the user's that no certificate gets, each with why, as `WireSecure` has it.
fn sorted(pc: &str, given: &[String]) -> (Vec<String>, Vec<(String, &'static str)>) {
    let mut names: Vec<_> = name_of(pc)
        .map(|pc| format!("{pc}.local"))
        .into_iter()
        .collect();
    let mut never = Vec::new();
    for own in given {
        match name_of(own) {
            Some(name) if names.contains(&name) => {}
            Some(name) if !name.contains('.') => never.push((name, "word")),
            Some(name) if psl::suffix_str(&name).is_none_or(|end| end == name) => {
                never.push((name, "shared"));
            }
            Some(name) if names.len() == MOST => never.push((name, "many")),
            Some(name) => names.push(name),
            None if own.parse::<Ipv4Addr>().is_ok() => never.push((own.clone(), "address")),
            None => never.push((own.clone(), "form")),
        }
    }
    never.sort();
    never.dedup();
    (names, never)
}

fn bytes(hex: &str) -> Option<Vec<u8>> {
    let digits = hex.chars().map(|c| Some(c.to_digit(16)? as u8));
    let digits = digits.collect::<Option<Vec<u8>>>();
    let digits = digits.filter(|d| d.len().is_multiple_of(2))?;
    let (pairs, _) = digits.as_chunks::<2>();
    Some(pairs.iter().map(|[high, low]| high << 4 | low).collect())
}

fn fingerprint(root: &[u8]) -> String {
    disk::hex(&Sha256::digest(root))
}

/// What the seal of the signer's key is for: it opens with this root alone.
fn purpose(root: &str) -> Vec<u8> {
    format!("sidegrid https 1\n{root}").into_bytes()
}

fn about(name: &str, from: u64, lasts: u64) -> CertificateParams {
    let mut about = CertificateParams::default();
    about.distinguished_name = DistinguishedName::new();
    about.distinguished_name.push(DnType::CommonName, name);
    about.not_before = (UNIX_EPOCH + Duration::from_secs(from.saturating_sub(BEFORE))).into();
    about.not_after = (UNIX_EPOCH + Duration::from_secs(from + lasts)).into();
    about.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    about.use_authority_key_identifier_extension = true;
    about
}

/// One that signs, `below` it so many more that do, and only for these names and networks.
fn signing(name: &str, from: u64, below: u8, limits: &[GeneralSubtree]) -> CertificateParams {
    let mut about = about(name, from, LASTS);
    about.is_ca = IsCa::Ca(BasicConstraints::Constrained(below));
    about.key_usages = vec![KeyUsagePurpose::KeyCertSign];
    about.name_constraints = Some(NameConstraints {
        permitted_subtrees: limits.to_vec(),
        excluded_subtrees: Vec::new(),
    });
    about
}

/// All a certificate may be for. There is always one of each kind in it: a kind that isn't named at all is free.
fn limits(names: &[String], networks: &[(Ipv4Addr, u8)]) -> Vec<GeneralSubtree> {
    let names = names
        .iter()
        .map(|name| GeneralSubtree::DnsName(name.clone()));
    let networks = networks.iter().map(|(address, bits)| {
        let home = Home {
            address: *address,
            bits: *bits,
        };
        let (network, mask) = (home.network().octets(), home.mask().octets());
        GeneralSubtree::IpAddress(CidrSubnet::V4(network, mask))
    });
    names.chain(networks).collect()
}

impl Kept {
    /// A root, the signer below it, and the signer's key. The root's own is gone when this comes back.
    fn new(pc: &str, given: &[String], homes: &[Home], from: u64) -> Result<Self, &'static str> {
        let names = names_of(pc, given);
        let mut networks: Vec<_> = homes.iter().map(|h| (h.network(), h.bits)).collect();
        networks.sort();
        networks.dedup();
        networks.truncate(MOST);
        if networks.is_empty() || names.is_empty() {
            return Err(NO_NETWORK);
        }
        let failed = |why: &dyn std::fmt::Display| {
            log::say(&format!("the certificate for https can't be made: {why}"));
            FAILED
        };
        let mut mark = [0; 2];
        getrandom::fill(&mut mark).map_err(|why| failed(&why))?;
        // Two of them on one device can be told apart.
        let title = format!("Sidegrid on {pc} ({})", disk::hex(&mark).to_uppercase());
        let signer_name = format!("{title} signer");
        let limits = limits(&names, &networks);
        let made = || -> Made<(Certificate, Certificate, KeyPair)> {
            let (root_key, key) = (KeyPair::generate()?, KeyPair::generate()?);
            let about_root = signing(&title, from, 1, &limits);
            let root = about_root.self_signed(&root_key)?;
            let above = Issuer::new(about_root, root_key);
            let signer = signing(&signer_name, from, 0, &limits).signed_by(&key, &above)?;
            Ok((root, signer, key))
        };
        let (root, signer, key) = made().map_err(|why| failed(&why))?;
        let root = disk::hex(root.der());
        let key = win::seal(&key.serialize_der(), &purpose(&root)).map_err(|why| failed(&why))?;
        Ok(Self {
            format: FORMAT,
            on: true,
            signer_name,
            signer: disk::hex(signer.der()),
            key: disk::hex(&key),
            root,
            made: from,
            until: from + LASTS,
            names,
            networks,
        })
    }

    fn has(&self, address: Ipv4Addr) -> bool {
        let mut all = self.networks.iter();
        all.any(|&(network, bits)| {
            Home {
                address: network,
                bits,
            }
            .has(address)
        })
    }

    /// None when the seal doesn't open here.
    fn key(&self) -> Option<KeyPair> {
        let open = win::open(&bytes(&self.key)?, &purpose(&self.root)).ok()?;
        KeyPair::try_from(open).ok()
    }

    /// The server's own, for these names and addresses, with the signer beside it as a browser wants to see it.
    fn own(
        &self,
        key: KeyPair,
        names: &[String],
        addresses: &[Ipv4Addr],
        from: u64,
    ) -> Option<Own> {
        let signer = CertificateDer::from(bytes(&self.signer)?);
        let made = || -> Made<(Certificate, KeyPair)> {
            let above = Issuer::new(signing(&self.signer_name, self.made, 0, &[]), key);
            let mut about = about(
                "Sidegrid",
                from,
                OWN_LASTS.min(self.until.saturating_sub(from)),
            );
            about.key_usages = vec![KeyUsagePurpose::DigitalSignature];
            let names = names
                .iter()
                .map(|name| Ok(SanType::DnsName(name.clone().try_into()?)));
            about.subject_alt_names = names.collect::<Made<_>>()?;
            let addresses = addresses.iter().map(|a| SanType::IpAddress((*a).into()));
            about.subject_alt_names.extend(addresses);
            let key = KeyPair::generate()?;
            Ok((about.signed_by(&key, &above)?, key))
        };
        let (own, key) = made().ok()?;
        let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(key.serialize_der()));
        // Deprecated for having no post-quantum key exchange, and what the app has anyway.
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .ok()?
            .with_no_client_auth()
            .with_single_cert(vec![own.der().clone(), signer], key)
            .ok()?;
        Some(Own {
            config: Arc::new(config),
            addresses: addresses.to_vec(),
            made: from,
        })
    }
}

impl Secure {
    pub fn open(store: Arc<Store>, pc: String) -> Self {
        let secure = Self {
            store,
            pc,
            turn: Mutex::default(),
            now: Mutex::default(),
        };
        match secure.store.own_file(GONE) {
            Ok(None) => {}
            Ok(Some(_)) => {
                if secure.remove().is_err() {
                    log::say("the certificate for https couldn't be deleted yet");
                }
                return secure;
            }
            // Nobody can say whether it is to go, so it isn't used until the next start.
            Err(_) => return secure,
        }
        let found = secure.store.own_file(FILE).ok().flatten();
        let kept = found.and_then(|found| serde_json::from_slice::<Kept>(&found).ok());
        secure.now().kept = kept.filter(|kept| kept.format == FORMAT);
        secure
    }

    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn turn(&self) -> MutexGuard<'_, ()> {
        self.turn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn write(&self, kept: &Kept) -> Result<(), Refused> {
        let json = serde_json::to_vec(kept).map_err(|e| Refused::Failed(e.to_string()))?;
        self.store.write_own_file(FILE, &json)
    }

    fn delete(&self, file: &str) -> Result<(), Refused> {
        match self.store.own_file(file)? {
            Some(_) => self.store.remove_own_file(file),
            None => Ok(()),
        }
    }

    /// What a connection is answered with. None: https isn't.
    pub fn answers(&self) -> Option<Answers> {
        let now = self.now();
        let config = Arc::clone(&now.own.as_ref()?.config);
        let over = now.over.clone();
        Some(Answers { config, over })
    }

    pub fn is_on(&self) -> bool {
        self.now().own.is_some()
    }

    /// How long the certificate that is in use is good for.
    pub fn until(&self) -> Option<String> {
        let now = self.now();
        now.own.as_ref()?;
        Some(clock::iso(now.kept.as_ref()?.until))
    }

    /// The certificate for a device. None while it is off.
    pub fn root(&self) -> Option<Vec<u8>> {
        let now = self.now();
        now.own.as_ref()?;
        bytes(&now.kept.as_ref()?.root)
    }

    /// Has the server's own be there, and be another one when the PC has another address or it is old. To be called now and then.
    /// `given`: the names the user gave this PC.
    pub fn look(&self, given: &[String]) {
        let _turn = self.turn();
        self.look_at(given, at_home(), clock::now());
    }

    /// For whoever has the turn. What takes a while is done while nobody waits for it.
    fn look_at(&self, given: &[String], homes: Option<Vec<Home>>, at: u64) {
        let (kept, before) = {
            let now = self.now();
            let own = now.own.as_ref();
            let before = own.map(|own| (own.addresses.clone(), own.made));
            (now.kept.clone().filter(|kept| kept.on), before)
        };
        let Some(kept) = kept else {
            return self.stop(None);
        };
        if at >= kept.until {
            return self.stop(Some("This certificate has run out. Make a new one."));
        }
        if at + BEFORE < kept.made {
            return self.stop(Some(TOO_EARLY));
        }
        // Without an answer it goes on with what there is.
        let Some(homes) = homes else { return };
        let (addresses, others): (Vec<_>, Vec<_>) =
            homes.iter().map(|h| h.address).partition(|a| kept.has(*a));
        let is_new = |name: &String| !kept.names.contains(name);
        let (names, never) = sorted(&self.pc, given);
        let new_names = names.into_iter().filter(is_new);
        let left_out = others
            .iter()
            .map(Ipv4Addr::to_string)
            .chain(new_names)
            .collect();
        {
            let mut now = self.now();
            (now.left_out, now.never) = (left_out, never);
        }
        // One that was made while the clock was ahead isn't valid yet.
        let is_good = before
            .is_some_and(|(its, made)| its == addresses && (made..made + OWN_AGAIN).contains(&at));
        if is_good {
            return;
        }
        let Some(key) = kept.key() else {
            return self.stop(Some(NOT_OPEN));
        };
        match kept.own(key, &kept.names, &addresses, at) {
            Some(own) => {
                let mut now = self.now();
                (now.own, now.why) = (Some(own), None);
            }
            None => self.stop(Some(FAILED)),
        }
    }

    /// Answers no https from now on, and ends what is open.
    fn stop(&self, why: Option<&'static str>) {
        let mut now = self.now();
        (now.own, now.why) = (None, why);
        (now.left_out, now.never) = (Vec::new(), Vec::new());
        std::mem::take(&mut now.over).begin();
    }

    /// Turns it on, with the certificate there is, or the first one.
    pub fn turn_on(&self, given: &[String]) -> Result<(), Not> {
        let _turn = self.turn();
        let kept = self.now().kept.clone();
        let kept = match kept {
            Some(kept) => Kept { on: true, ..kept },
            None => self.new_one(given)?,
        };
        self.put(kept, given)
    }

    /// Makes a new certificate. The one before is good for nothing then, on every device.
    pub fn make(&self, given: &[String]) -> Result<(), Not> {
        let _turn = self.turn();
        self.put(self.new_one(given)?, given)
    }

    fn new_one(&self, given: &[String]) -> Result<Kept, Not> {
        let homes = at_home().unwrap_or_default();
        Kept::new(&self.pc, given, &homes, clock::now()).map_err(Not::Said)
    }

    /// For whoever has the turn.
    fn put(&self, kept: Kept, given: &[String]) -> Result<(), Not> {
        self.write(&kept)?;
        self.delete(GONE)?;
        self.stop(None);
        self.now().kept = Some(kept);
        self.look_at(given, at_home(), clock::now());
        Ok(())
    }

    /// Answers no https from now on. The certificate stays, so the devices need no other one when it is on again.
    pub fn turn_off(&self) -> Result<(), Refused> {
        let _turn = self.turn();
        // At once, also when it can't be written.
        self.stop(None);
        let kept = self.now().kept.as_mut().map(|kept| {
            kept.on = false;
            kept.clone()
        });
        kept.map_or(Ok(()), |kept| self.write(&kept))
    }

    /// Takes the certificate away, with its key. When it can't be deleted now, it is at the next start.
    pub fn remove(&self) -> Result<(), Refused> {
        let _turn = self.turn();
        self.stop(None);
        self.now().kept = None;
        let is_noted = self.note();
        self.delete(FILE)
            .map_err(|why| is_noted.err().unwrap_or(why))?;
        self.delete(GONE)
    }

    fn note(&self) -> Result<(), Refused> {
        self.store.write_own_file(GONE, b"")
    }

    /// Does what makes everything begin anew. The certificate goes with it, also when that is cut off and only done at the next start.
    pub fn go_with<T>(&self, work: impl FnOnce() -> Result<T, Refused>) -> Result<T, Refused> {
        self.note()?;
        let done = work();
        if !matches!(done, Ok(_) | Err(Refused::Halfway)) {
            self.delete(GONE)?;
        } else if self.remove().is_err() {
            log::say("the certificate for https is deleted at the next start");
        }
        done
    }

    /// As `WireSecure`.
    pub fn told(&self) -> Value {
        let now = self.now();
        let mut told = json!({ "on": now.kept.as_ref().is_some_and(|kept| kept.on), "works": now.own.is_some() });
        if let Some(kept) = &now.kept {
            let networks = kept
                .networks
                .iter()
                .map(|(at, bits)| format!("{at}/{bits}"));
            let root = bytes(&kept.root).unwrap_or_default();
            told["certificate"] = json!({
                "fingerprint": fingerprint(&root), "until": clock::iso(kept.until), "ends": clock::now() + SOON >= kept.until,
                "names": kept.names, "networks": networks.collect::<Vec<_>>(),
            });
        }
        if let Some(why) = now.why {
            told["why"] = why.into();
        }
        if !now.left_out.is_empty() {
            told["leftOut"] = json!(now.left_out);
        }
        if !now.never.is_empty() {
            let never = now.never.iter();
            let never = never.map(|(name, why)| json!({ "name": name, "why": why }));
            told["never"] = never.collect();
        }
        told
    }
}

#[cfg(test)]
mod tests;
