//! One question at a time over UDP, and its answer. An answer counts only when it is from the device's own address, which the socket is
//! connected to, and has the question's own number; and with v3 only when it is signed with the user's key and, when the question was
//! encrypted, encrypted too. Anything else that comes is as if nothing did. Only that a device can't take a question it mostly says without a
//! signature, which anybody can write: that counts once nothing better came in the time of a try.
use super::ber::{
    self, Bind, Data, Header, IS_SEALED, IS_SIGNED, Kind, MAY_REPORT, Oid, Pdu, Signed, V3, Value,
};
use super::usm::{Seal, Sign};
use super::{Fail, User, Who};
use socket2::{Domain, Socket, Type};
use std::cell::RefCell;
use std::net::SocketAddr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use subtle::ConstantTimeEq;
use tokio::net::UdpSocket;
use tokio::time::{Instant as Until, timeout_at};

/// As much as fits in one message of UDP.
const LARGEST: usize = 65_507;
/// How long one try waits, and how many there are.
const TRY: Duration = Duration::from_secs(2);
const TRIES: usize = 2;
/// What a device counts when it can't take a question (RFC 3414, 5).
const REASONS: &[u32] = &[1, 3, 6, 1, 6, 3, 15, 1, 1];

pub enum Ask {
    Get(Vec<Oid>),
    /// What comes after the first, once, and what comes after the others so many times.
    After {
        first: Option<Oid>,
        others: Vec<Oid>,
        times: usize,
    },
}

impl Ask {
    fn pdu(self) -> Pdu {
        let (kind, status, at, all) = match self {
            Self::Get(all) => (Kind::Get, 0, 0, all),
            Self::After {
                first,
                others,
                times,
            } => {
                let once = i64::from(first.is_some());
                let all = first.into_iter().chain(others).collect();
                (Kind::GetBulk, once, times as i64, all)
            }
        };
        Pdu {
            kind,
            id: number(),
            status,
            at,
            binds: all.into_iter().map(|name| (name, Value::Null)).collect(),
        }
    }
}

fn random() -> u64 {
    let mut bytes = [0; 8];
    // Without it nobody could tell an answer from one that is made up, so nothing is asked then.
    getrandom::fill(&mut bytes).expect("Windows gives random numbers");
    u64::from_ne_bytes(bytes)
}

/// Above nothing, as devices expect it.
fn number() -> i32 {
    ((random() >> 34) as i32).max(1)
}

/// Never the same twice while this runs: with the same key and the same number two messages would tell of each other.
fn count() -> u64 {
    static COUNT: OnceLock<AtomicU64> = OnceLock::new();
    let count = COUNT.get_or_init(|| AtomicU64::new(random()));
    count.fetch_add(1, Ordering::Relaxed)
}

/// What is known of a device that speaks v3: who it is, its clock, and the user's keys for it.
pub struct Engine {
    id: Vec<u8>,
    boots: u32,
    time: u32,
    heard: Instant,
    signs: Vec<u8>,
    seals: Vec<u8>,
}

impl Engine {
    fn new(signed: &Signed, user: &User) -> Option<Self> {
        let (sign, password) = &user.sign;
        let seals = user.seal.as_ref();
        let seals =
            seals.map(|(seal, own)| seal.key(*sign, own.expose().as_bytes(), &signed.engine));
        let mut own = Self {
            id: signed.engine.clone(),
            boots: 0,
            time: 0,
            heard: Instant::now(),
            signs: sign.key(password.expose().as_bytes(), &signed.engine),
            seals: seals.unwrap_or_default(),
        };
        own.hear(signed)?;
        Some(own)
    }

    fn hear(&mut self, signed: &Signed) -> Option<()> {
        (self.boots, self.time) = clock(signed)?;
        self.heard = Instant::now();
        Some(())
    }

    fn now(&self) -> (u32, u32) {
        let since = self.heard.elapsed().as_secs() as u32;
        (
            self.boots,
            self.time.saturating_add(since).min(i32::MAX as u32),
        )
    }
}

fn clock(signed: &Signed) -> Option<(u32, u32)> {
    let read = |n: i64| i32::try_from(n).ok().and_then(|n| u32::try_from(n).ok());
    Some((read(signed.boots)?, read(signed.time)?))
}

/// Something that came and is of use.
enum Came<T> {
    Sure(T),
    /// Anybody can have written it.
    Unsure(T),
}

/// What a device says to a question of v3.
enum Said {
    Answer(Pdu, Signed),
    /// It can't take it. `is_sure`: that is signed.
    Report(Oid, Signed, bool),
}

pub struct Talk<'a> {
    socket: UdpSocket,
    who: &'a Who,
    engine: &'a mut Option<Engine>,
}

impl<'a> Talk<'a> {
    pub async fn new(
        to: SocketAddr,
        who: &'a Who,
        engine: &'a mut Option<Engine>,
    ) -> Result<Self, Fail> {
        Ok(Self {
            socket: socket(to).map_err(|_| Fail::Silent)?,
            who,
            engine,
        })
    }

    pub async fn ask(&mut self, ask: Ask) -> Result<Vec<Bind>, Fail> {
        let pdu = ask.pdu();
        let answer = match self.who {
            Who::Community(community) => {
                let community = community.expose().as_bytes();
                let bytes = ber::v2c(community, &pdu);
                let take = |bytes: &[u8]| {
                    let (own, answer) = ber::read_v2c(bytes)?;
                    (own == community && is_answer(&answer, &pdu)).then_some(Came::Sure(answer))
                };
                send(&self.socket, || bytes.clone(), take).await?
            }
            Who::User(user) => {
                let answer = self.ask_as(user, &pdu).await;
                if matches!(answer, Err(Fail::Silent | Fail::User)) {
                    // It may be another one by now, or never was this one, so the next question begins with who it is.
                    *self.engine = None;
                }
                answer?
            }
        };
        match answer.status {
            0 => Ok(answer.binds),
            1 => Err(Fail::Large),
            // It names the one that it doesn't have. Newer ones say so in its place.
            2 => {
                let which = answer.at.checked_sub(1);
                let which = which.and_then(|which| usize::try_from(which).ok());
                Err(which.map_or(Fail::Broken, Fail::Lacks))
            }
            6 | 16 => Err(Fail::NotAllowed),
            _ => Err(Fail::Broken),
        }
    }

    async fn ask_as(&mut self, user: &User, pdu: &Pdu) -> Result<Pdu, Fail> {
        let (mut is_new, mut is_set) = (false, false);
        loop {
            let engine = match self.engine.take() {
                Some(engine) => engine,
                None => {
                    is_new = true;
                    self.find(user).await?
                }
            };
            let engine = self.engine.insert(engine);
            let numbers = RefCell::new(Vec::new());
            let make = || {
                let id = number();
                numbers.borrow_mut().push(id);
                written(user, engine, pdu, id)
            };
            let take = |bytes: &[u8]| {
                let message = ber::read_v3(bytes)?;
                let is_its = numbers.borrow().contains(&message.header.id);
                is_its.then(|| read(user, engine, pdu, bytes, message))?
            };
            let sent = send(&self.socket, make, take).await?;
            let (reason, signed, is_sure) = match sent {
                Said::Answer(answer, signed) => {
                    engine.hear(&signed);
                    return Ok(answer);
                }
                Said::Report(reason, signed, is_sure) => (reason, signed, is_sure),
            };
            let reason = reason.strip_prefix(REASONS);
            match reason.and_then(|reason| reason.first()) {
                // Its clock says something else. What it says of it counts only when that is signed.
                Some(2) if is_sure && !is_set => {
                    is_set = true;
                    engine.hear(&signed).ok_or(Fail::Broken)?;
                }
                // It is another one now.
                Some(2 | 4) if !is_new => *self.engine = None,
                Some(1 | 3 | 5 | 6) => return Err(Fail::User),
                _ => return Err(Fail::Broken),
            }
        }
    }

    /// Asks a device who it is: a question for nobody, which it answers with that (RFC 3414, 4).
    async fn find(&self, user: &User) -> Result<Engine, Fail> {
        let numbers = RefCell::new(Vec::new());
        let nothing = Ask::Get(Vec::new()).pdu();
        let make = || {
            let id = number();
            numbers.borrow_mut().push(id);
            let header = Header {
                id,
                largest: LARGEST as i32,
                flags: MAY_REPORT,
            };
            ber::v3(header, &Signed::default(), &ber::scoped(&[], &nothing)).0
        };
        let take = |bytes: &[u8]| {
            let message = ber::read_v3(bytes)?;
            let Data::Open(data) = &message.data else {
                return None;
            };
            let is_its = numbers.borrow().contains(&message.header.id)
                && ber::read_scoped(data)?.kind == Kind::Report
                && (1..=32).contains(&message.signed.engine.len());
            is_its.then_some(Came::Sure(message.signed))
        };
        let signed = send(&self.socket, make, take).await?;
        Engine::new(&signed, user).ok_or(Fail::Broken)
    }
}

/// A way to this address and to no other. We bind it to nothing ourselves: connecting it, Windows gives it the address that this PC has in
/// the device's network, and a free port. From then on it takes nothing from others.
fn socket(to: SocketAddr) -> std::io::Result<UdpSocket> {
    let socket = Socket::new(Domain::for_address(to), Type::DGRAM, None)?;
    socket.set_nonblocking(true)?;
    socket.connect(&to.into())?;
    UdpSocket::from_std(socket.into())
}

/// Sends what `make` makes until `take` takes something that came. What is unsure is kept until the time of the try is over, as a sure one
/// can still come.
async fn send<T>(
    socket: &UdpSocket,
    make: impl Fn() -> Vec<u8>,
    take: impl Fn(&[u8]) -> Option<Came<T>>,
) -> Result<T, Fail> {
    let mut buffer = vec![0; LARGEST + 1];
    for _ in 0..TRIES {
        let until = Until::now() + TRY;
        if socket.send(&make()).await.is_err() {
            continue;
        }
        let mut unsure = None;
        while let Ok(came) = timeout_at(until, socket.recv(&mut buffer)).await {
            let Ok(length) = came else {
                // What is left of a port that nothing listens at: the next try can still be heard. But somebody else can send that too, to
                // have an unsure answer taken early.
                if unsure.is_none() {
                    break;
                }
                continue;
            };
            if length > LARGEST {
                continue;
            }
            match take(&buffer[..length]) {
                Some(Came::Sure(taken)) => return Ok(taken),
                Some(Came::Unsure(taken)) => unsure = unsure.or(Some(taken)),
                None => {}
            }
        }
        if let Some(taken) = unsure {
            return Ok(taken);
        }
    }
    Err(Fail::Silent)
}

fn is_answer(answer: &Pdu, asked: &Pdu) -> bool {
    answer.kind == Kind::Response && answer.id == asked.id
}

/// The question as it goes out: encrypted, and then signed.
fn written(user: &User, engine: &Engine, pdu: &Pdu, id: i32) -> Vec<u8> {
    let (boots, time) = engine.now();
    let scoped = ber::scoped(&engine.id, pdu);
    let (data, salt, is_sealed) = match &user.seal {
        Some((seal, _)) => {
            let (data, salt) = seal.seal(&engine.seals, (boots, time), count(), &scoped);
            (ber::tlv(ber::OCTETS, &data), salt, IS_SEALED)
        }
        None => (scoped, Vec::new(), 0),
    };
    let (sign, _) = &user.sign;
    let signed = Signed {
        engine: engine.id.clone(),
        boots: boots.into(),
        time: time.into(),
        user: user.name.as_bytes().to_vec(),
        signature: vec![0; sign.length()],
        salt,
    };
    let header = Header {
        id,
        largest: LARGEST as i32,
        flags: MAY_REPORT | IS_SIGNED | is_sealed,
    };
    let (mut bytes, place) = ber::v3(header, &signed, &data);
    let signature = sign.signature(&engine.signs, &bytes);
    bytes[place].copy_from_slice(&signature);
    bytes
}

/// Whether the message is from this user's device, and nobody changed it on the way.
fn is_signed(sign: Sign, engine: &Engine, user: &User, bytes: &[u8], message: &V3) -> bool {
    let own = &message.signed;
    let mut without = bytes.to_vec();
    without[message.signature.clone()].fill(0);
    let signature = sign.signature(&engine.signs, &without);
    own.engine == engine.id
        && own.user == user.name.as_bytes()
        && bool::from(signature.ct_eq(&own.signature))
}

fn read(user: &User, engine: &Engine, pdu: &Pdu, bytes: &[u8], message: V3) -> Option<Came<Said>> {
    let says_signed = message.header.flags & IS_SIGNED != 0;
    if says_signed && !is_signed(user.sign.0, engine, user, bytes, &message) {
        return None;
    }
    let (plain, was_sealed) = match &message.data {
        Data::Open(plain) => (plain.clone(), false),
        Data::Sealed(sealed) => {
            // Only what is signed is read at all.
            let (seal, _): &(Seal, _) = user.seal.as_ref().filter(|_| says_signed)?;
            let clock = clock(&message.signed)?;
            let plain = seal.open(&engine.seals, clock, &message.signed.salt, sealed)?;
            (plain, true)
        }
    };
    let own = ber::read_scoped(&plain)?;
    match own.kind {
        Kind::Report => {
            let (reason, _) = own.binds.into_iter().next()?;
            let said = Said::Report(reason, message.signed, says_signed);
            Some(match says_signed {
                true => Came::Sure(said),
                false => Came::Unsure(said),
            })
        }
        _ if says_signed && was_sealed == user.seal.is_some() && is_answer(&own, pdu) => {
            Some(Came::Sure(Said::Answer(own, message.signed)))
        }
        _ => None,
    }
}

#[tokio::test]
async fn the_way_to_a_device_is_open_to_no_other_address() {
    for to in ["127.0.0.1:9", "[::1]:9"] {
        let to: SocketAddr = to.parse().expect("an address");
        let socket = socket(to).expect("a way");
        let own = socket.local_addr().expect("its address");
        assert_eq!((own.ip(), socket.peer_addr().ok()), (to.ip(), Some(to)));
        assert_ne!(own.port(), 0);
    }
}
