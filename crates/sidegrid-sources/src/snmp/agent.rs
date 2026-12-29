//! A device on this PC, for tests: what it has is in memory, and it answers as RFC 3414 has a device do it. It is written with the same code as
//! what asks it, so it shows only that both agree. That the code is right the examples of the standards show, and a real device.
use super::ber::{self, Bind, Data, Header, IS_SEALED, IS_SIGNED, Kind, Oid, Pdu, Signed, Value};
use super::{Who, parsed};
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::ops::Bound::{Excluded, Unbounded};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;
use tokio::net::UdpSocket;

/// What somebody says to a question in the name of a device.
pub type Before = fn(&Has, &[u8]) -> Vec<u8>;

/// What it is, which a test can change while it runs.
pub struct Has {
    pub values: BTreeMap<Oid, Value>,
    pub who: Who,
    pub engine: Vec<u8>,
    pub boots: i64,
    /// How much its clock is ahead.
    pub ahead: i64,
    /// An answer that is longer is none.
    pub largest: usize,
    pub is_off: bool,
    /// What it says goes round in a circle.
    pub is_round: bool,
    /// Changes what goes out.
    pub spoils: Option<fn(Vec<u8>) -> Vec<u8>>,
    /// What comes before the answer to a question, from whoever says to be the device.
    pub before: Option<Before>,
    /// Said instead of an answer.
    pub again: Option<Vec<u8>>,
    /// The last that it said.
    pub said: Vec<u8>,
    /// It signs nothing.
    pub is_unsigned: bool,
    /// It answers without encrypting.
    pub is_open: bool,
    /// What was asked, in order.
    pub asked: Vec<Pdu>,
    began: Instant,
}

pub struct Agent {
    pub at: SocketAddr,
    has: Arc<Mutex<Has>>,
}

impl Agent {
    /// Begins to answer, at a free port of this PC. `values`: by their names, as `1.3.6.1.2.1.1.5.0`.
    pub async fn start(who: Who, values: &[(&str, Value)]) -> Self {
        let socket = UdpSocket::bind("127.0.0.1:0").await.expect("a port");
        let at = socket.local_addr().expect("its address");
        let one = |(name, value): &(&str, Value)| (parsed(name).expect("a name"), value.clone());
        let has = Arc::new(Mutex::new(Has {
            values: values.iter().map(one).collect(),
            who,
            engine: vec![0x80, 0, 0x1f, 0x88, 0x80, 1, 2, 3, 4],
            boots: 5,
            ahead: 1000,
            largest: 1400,
            is_off: false,
            is_round: false,
            spoils: None,
            before: None,
            again: None,
            said: Vec::new(),
            is_unsigned: false,
            is_open: false,
            asked: Vec::new(),
            began: Instant::now(),
        }));
        let own = Arc::clone(&has);
        tokio::spawn(async move {
            let mut buffer = vec![0; 65_536];
            // What was sent to somebody who is gone comes back as an error.
            loop {
                let Ok((length, from)) = socket.recv_from(&mut buffer).await else {
                    continue;
                };
                let all = {
                    let mut own = lock(&own);
                    let before = own.before.map(|before| before(&own, &buffer[..length]));
                    let answer = own.answer(&buffer[..length]);
                    own.said = answer.clone().unwrap_or_default();
                    let answer = answer.map(|answer| own.again.clone().unwrap_or(answer));
                    [before, answer]
                };
                for one in all.into_iter().flatten() {
                    let _ = socket.send_to(&one, from).await;
                }
            }
        });
        Self { at, has }
    }

    pub fn has(&self) -> MutexGuard<'_, Has> {
        lock(&self.has)
    }
}

fn lock(has: &Mutex<Has>) -> MutexGuard<'_, Has> {
    has.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Has {
    fn time(&self) -> i64 {
        self.began.elapsed().as_secs() as i64 + self.ahead
    }

    fn after(&self, name: &Oid) -> Bind {
        let mut next = self.values.range::<Oid, _>((Excluded(name), Unbounded));
        let next = next
            .next()
            .map(|(name, value)| (name.clone(), value.clone()));
        match next {
            None if self.is_round => {
                let first = self.values.first_key_value().expect("it has something");
                (first.0.clone(), first.1.clone())
            }
            next => next.unwrap_or((name.clone(), Value::End)),
        }
    }

    fn say(&mut self, asked: Pdu) -> Pdu {
        let names = asked.binds.iter().map(|(name, _)| name);
        let binds: Vec<Bind> = match asked.kind {
            Kind::GetBulk => {
                let (first, others) = asked.binds.split_at(asked.status as usize);
                let mut binds: Vec<_> = first.iter().map(|(name, _)| self.after(name)).collect();
                let mut others: Vec<_> = others.iter().map(|(name, _)| name.clone()).collect();
                for _ in 0..asked.at {
                    for name in &mut others {
                        let next = self.after(name);
                        *name = next.0.clone();
                        binds.push(next);
                    }
                }
                binds
            }
            _ => {
                let value = |name: &Oid| self.values.get(name).cloned();
                let one = |name: &Oid| (name.clone(), value(name).unwrap_or(Value::None));
                names.map(one).collect()
            }
        };
        let answer = Pdu {
            kind: Kind::Response,
            id: asked.id,
            status: 0,
            at: 0,
            binds,
        };
        self.asked.push(asked);
        match ber::pdu(&answer).len() > self.largest {
            true => Pdu {
                status: 1,
                binds: Vec::new(),
                ..answer
            },
            false => answer,
        }
    }

    fn answer(&mut self, bytes: &[u8]) -> Option<Vec<u8>> {
        if self.is_off {
            return None;
        }
        let answer = match &self.who {
            Who::Community(own) => {
                let own = own.expose().as_bytes().to_vec();
                let (community, asked) = ber::read_v2c(bytes)?;
                (community == own).then(|| ber::v2c(&own, &self.say(asked)))
            }
            Who::User(_) => self.answer_v3(bytes),
        };
        answer.map(|answer| self.spoils.map_or(answer.clone(), |spoils| spoils(answer)))
    }

    fn answer_v3(&mut self, bytes: &[u8]) -> Option<Vec<u8>> {
        let message = ber::read_v3(bytes)?;
        let (id, own) = (message.header.id, &message.signed);
        let Who::User(user) = &self.who else {
            return None;
        };
        let (sign, password) = &user.sign;
        let key = sign.key(password.expose().as_bytes(), &self.engine);
        let mut without = bytes.to_vec();
        without[message.signature.clone()].fill(0);
        let is_signed = sign.signature(&key, &without) == own.signature;
        let clock = (own.boots as u32, own.time as u32);
        let reason = if own.engine != self.engine {
            4
        } else if own.user != user.name.as_bytes() {
            3
        } else if (message.header.flags & IS_SEALED != 0) != user.seal.is_some() {
            1
        } else if !is_signed {
            5
        } else if own.boots != self.boots || (own.time - self.time()).abs() > 150 {
            2
        } else {
            0
        };
        if reason != 0 {
            let name = parsed(&format!("1.3.6.1.6.3.15.1.1.{reason}.0"));
            let report = Pdu {
                kind: Kind::Report,
                id: 0,
                status: 0,
                at: 0,
                binds: vec![(name?, Value::Counter(1))],
            };
            return Some(self.written(id, &report, reason == 2, false));
        }
        let plain = match (message.data, &user.seal) {
            (Data::Open(plain), None) => plain,
            (Data::Sealed(sealed), Some((seal, password))) => {
                let key = seal.key(*sign, password.expose().as_bytes(), &self.engine);
                seal.open(&key, clock, &own.salt, &sealed)?
            }
            _ => return None,
        };
        let Some(asked) = ber::read_scoped(&plain) else {
            let name = parsed("1.3.6.1.6.3.15.1.1.6.0")?;
            let report = Pdu {
                kind: Kind::Report,
                id: 0,
                status: 0,
                at: 0,
                binds: vec![(name, Value::Counter(1))],
            };
            return Some(self.written(id, &report, false, false));
        };
        let answer = self.say(asked);
        Some(self.written(id, &answer, !self.is_unsigned, !self.is_open))
    }

    /// That it can't take a question, for this reason of RFC 3414. Nobody signed it.
    pub fn refuses(&self, asked: &[u8], reason: u32) -> Vec<u8> {
        let id = ber::read_v3(asked).map_or(0, |message| message.header.id);
        let name = parsed(&format!("1.3.6.1.6.3.15.1.1.{reason}.0"));
        let report = Pdu {
            kind: Kind::Report,
            id: 0,
            status: 0,
            at: 0,
            binds: name
                .map(|name| (name, Value::Counter(1)))
                .into_iter()
                .collect(),
        };
        self.written(id, &report, false, false)
    }

    fn written(&self, id: i32, own: &Pdu, signs: bool, seals: bool) -> Vec<u8> {
        let Who::User(user) = &self.who else {
            return Vec::new();
        };
        let (sign, password) = &user.sign;
        let (boots, time) = (self.boots, self.time());
        let mut data = ber::scoped(&self.engine, own);
        let mut signed = Signed {
            engine: self.engine.clone(),
            boots,
            time,
            user: user.name.as_bytes().to_vec(),
            ..Signed::default()
        };
        let mut flags = 0;
        if let Some((seal, password)) = user.seal.as_ref().filter(|_| seals) {
            let key = seal.key(*sign, password.expose().as_bytes(), &self.engine);
            // Some printers fill the last block though their cipher needs none.
            data.resize(data.len().next_multiple_of(8), 0x5a);
            let clock = (boots as u32, time as u32);
            let (sealed, salt) = seal.seal(&key, clock, id as u64, &data);
            data = ber::tlv(ber::OCTETS, &sealed);
            signed.salt = salt;
            flags |= IS_SEALED;
        }
        if signs {
            signed.signature = vec![0; sign.length()];
            flags |= IS_SIGNED;
        }
        let header = Header {
            id,
            largest: 65_507,
            flags,
        };
        let (mut bytes, place) = ber::v3(header, &signed, &data);
        if signs {
            let key = sign.key(password.expose().as_bytes(), &self.engine);
            let signature = sign.signature(&key, &bytes);
            bytes[place].copy_from_slice(&signature);
        }
        bytes
    }
}
