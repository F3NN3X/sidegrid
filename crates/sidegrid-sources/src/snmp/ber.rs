//! What an SNMP message is written in: the part of BER that one uses, and the messages of v2c and v3 built of it (RFC 3412, 3414 and 3416).
//!
//! Only what a reader needs is here. What can go out is Get, GetNext and GetBulk: there is no Set, so nothing can send one. What comes in is
//! read strictly, and whatever isn't as it has to be is nothing at all.
use std::ops::Range;

const INTEGER: u8 = 0x02;
pub const OCTETS: u8 = 0x04;
const NULL: u8 = 0x05;
const OBJECT: u8 = 0x06;
const SEQUENCE: u8 = 0x30;
const ADDRESS: u8 = 0x40;
const COUNTER: u8 = 0x41;
const GAUGE: u8 = 0x42;
const TICKS: u8 = 0x43;
const OPAQUE: u8 = 0x44;
const LARGE_COUNTER: u8 = 0x46;
const NO_OBJECT: u8 = 0x80;
const NO_INSTANCE: u8 = 0x81;
const END: u8 = 0x82;

/// RFC 3416 allows no longer one.
const MOST_PARTS: usize = 128;
/// So many values an answer has at most.
const MOST_BINDS: usize = 10_000;

pub type Oid = Vec<u32>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Integer(i64),
    Octets(Vec<u8>),
    Oid(Oid),
    Address([u8; 4]),
    Counter(u32),
    Gauge(u32),
    /// Hundredths of a second.
    Ticks(u32),
    Opaque(Vec<u8>),
    LargeCounter(u64),
    /// What stands in a question.
    Null,
    /// The device doesn't have it.
    None,
    /// There is nothing after it.
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Get,
    GetNext,
    GetBulk,
    Response,
    Report,
}

const KINDS: [(u8, Kind); 5] = [
    (0xa0, Kind::Get),
    (0xa1, Kind::GetNext),
    (0xa2, Kind::Response),
    (0xa5, Kind::GetBulk),
    (0xa8, Kind::Report),
];

pub type Bind = (Oid, Value);

/// A question or an answer. In a GetBulk the first number is how many are asked for once, and the second how often the others are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pdu {
    pub kind: Kind,
    pub id: i32,
    pub status: i64,
    pub at: i64,
    pub binds: Vec<Bind>,
}

fn length(n: usize, out: &mut Vec<u8>) {
    if n < 0x80 {
        out.push(n as u8);
        return;
    }
    let bytes = (n as u32).to_be_bytes();
    let skip = bytes.iter().take_while(|b| **b == 0).count();
    out.push(0x80 | (4 - skip) as u8);
    out.extend_from_slice(&bytes[skip..]);
}

/// How long the tag and the length of so much content are.
fn front(n: usize) -> usize {
    let mut out = Vec::new();
    length(n, &mut out);
    1 + out.len()
}

pub fn tlv(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    length(content.len(), &mut out);
    out.extend_from_slice(content);
    out
}

fn integer(n: i64) -> Vec<u8> {
    let bytes = n.to_be_bytes();
    let is_spare = |at: usize| match bytes[at] {
        0 => bytes[at + 1] < 0x80,
        0xff => bytes[at + 1] >= 0x80,
        _ => false,
    };
    let from = (0..7).find(|at| !is_spare(*at)).unwrap_or(7);
    tlv(INTEGER, &bytes[from..])
}

fn unsigned(tag: u8, n: u64) -> Vec<u8> {
    let mut content = vec![0];
    content.extend_from_slice(&n.to_be_bytes());
    let from = (0..8).find(|at| content[*at] != 0 || content[at + 1] >= 0x80);
    tlv(tag, &content[from.unwrap_or(8)..])
}

fn oid(parts: &[u32]) -> Vec<u8> {
    let mut content = Vec::new();
    let mut push = |n: u64| {
        let more = (1..10).rev().filter(|i| n >> (7 * i) != 0);
        content.extend(more.map(|i| (n >> (7 * i)) as u8 | 0x80));
        content.push(n as u8 & 0x7f);
    };
    if let [first, second, rest @ ..] = parts {
        push(u64::from(*first) * 40 + u64::from(*second));
        rest.iter().for_each(|part| push(u64::from(*part)));
    }
    tlv(OBJECT, &content)
}

fn value(value: &Value) -> Vec<u8> {
    match value {
        Value::Integer(n) => integer(*n),
        Value::Octets(bytes) => tlv(OCTETS, bytes),
        Value::Oid(parts) => oid(parts),
        Value::Address(bytes) => tlv(ADDRESS, bytes),
        Value::Counter(n) => unsigned(COUNTER, u64::from(*n)),
        Value::Gauge(n) => unsigned(GAUGE, u64::from(*n)),
        Value::Ticks(n) => unsigned(TICKS, u64::from(*n)),
        Value::Opaque(bytes) => tlv(OPAQUE, bytes),
        Value::LargeCounter(n) => unsigned(LARGE_COUNTER, *n),
        Value::Null => tlv(NULL, &[]),
        Value::None => tlv(NO_INSTANCE, &[]),
        Value::End => tlv(END, &[]),
    }
}

pub fn pdu(pdu: &Pdu) -> Vec<u8> {
    let bind = |(name, own): &Bind| tlv(SEQUENCE, &[oid(name), value(own)].concat());
    let binds: Vec<u8> = pdu.binds.iter().flat_map(bind).collect();
    let content = [
        integer(i64::from(pdu.id)),
        integer(pdu.status),
        integer(pdu.at),
        tlv(SEQUENCE, &binds),
    ];
    let tag = KINDS.iter().find(|(_, kind)| *kind == pdu.kind);
    tlv(tag.map_or(0, |(tag, _)| *tag), &content.concat())
}

pub fn v2c(community: &[u8], own: &Pdu) -> Vec<u8> {
    let content = [integer(1), tlv(OCTETS, community), pdu(own)];
    tlv(SEQUENCE, &content.concat())
}

/// What v3 signs and encrypts: the question, with the engine it is for.
pub fn scoped(engine: &[u8], own: &Pdu) -> Vec<u8> {
    let content = [tlv(OCTETS, engine), tlv(OCTETS, &[]), pdu(own)];
    tlv(SEQUENCE, &content.concat())
}

/// Who says it, and what is needed to check and read it (RFC 3414, 2.4).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Signed {
    pub engine: Vec<u8>,
    pub boots: i64,
    pub time: i64,
    pub user: Vec<u8>,
    pub signature: Vec<u8>,
    pub salt: Vec<u8>,
}

pub const IS_SIGNED: u8 = 1;
pub const IS_SEALED: u8 = 2;
pub const MAY_REPORT: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    pub id: i32,
    pub largest: i32,
    pub flags: u8,
}

/// A message of v3, and where its signature goes. `data` is [`scoped`], or that encrypted, as octets.
pub fn v3(header: Header, signed: &Signed, data: &[u8]) -> (Vec<u8>, Range<usize>) {
    let version = integer(3);
    let header = [
        integer(i64::from(header.id)),
        integer(i64::from(header.largest)),
        tlv(OCTETS, &[header.flags]),
        integer(3),
    ];
    let header = tlv(SEQUENCE, &header.concat());
    let before = [
        tlv(OCTETS, &signed.engine),
        integer(signed.boots),
        integer(signed.time),
        tlv(OCTETS, &signed.user),
    ];
    let before = before.concat();
    let own = [
        before.clone(),
        tlv(OCTETS, &signed.signature),
        tlv(OCTETS, &signed.salt),
    ];
    let own = own.concat();
    let own_length = own.len();
    let own = tlv(SEQUENCE, &own);
    let within = version.len() + header.len();
    let length = within + front(own.len()) + own.len() + data.len();
    let start = front(length)
        + within
        + front(own.len())
        + front(own_length)
        + before.len()
        + front(signed.signature.len());
    let content = [version, header, tlv(OCTETS, &own), data.to_vec()];
    let message = tlv(SEQUENCE, &content.concat());
    (message, start..start + signed.signature.len())
}

/// Goes through what is written one after the other. `base` is where it begins in the whole message.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    base: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            at: 0,
            base: 0,
        }
    }

    /// The next one: its tag, what is in it, and where that is in the whole message.
    fn next(&mut self) -> Option<(u8, &'a [u8], Range<usize>)> {
        let mut rest = self.bytes.get(self.at..)?.iter();
        let tag = *rest.next().filter(|tag| **tag & 0x1f != 0x1f)?;
        let first = *rest.next()?;
        let length = match first {
            0..=0x7f => usize::from(first),
            0x81..=0x84 => {
                let bytes = rest.by_ref().take(usize::from(first & 0x7f));
                let bytes: Vec<_> = bytes.collect();
                (bytes.len() == usize::from(first & 0x7f)).then_some(())?;
                bytes.iter().fold(0, |n, b| n << 8 | usize::from(**b))
            }
            _ => return None,
        };
        let start = self.bytes.len() - rest.as_slice().len();
        let end = start.checked_add(length)?;
        let content = self.bytes.get(start..end)?;
        self.at = end;
        Some((tag, content, self.base + start..self.base + end))
    }

    fn of(&mut self, tag: u8) -> Option<(&'a [u8], Range<usize>)> {
        let (own, content, range) = self.next()?;
        (own == tag).then_some((content, range))
    }

    fn enter(&mut self, tag: u8) -> Option<Self> {
        let (bytes, range) = self.of(tag)?;
        Some(Self {
            bytes,
            at: 0,
            base: range.start,
        })
    }

    fn octets(&mut self) -> Option<Vec<u8>> {
        Some(self.of(OCTETS)?.0.to_vec())
    }

    fn integer(&mut self) -> Option<i64> {
        read_integer(self.of(INTEGER)?.0)
    }
}

fn read_integer(bytes: &[u8]) -> Option<i64> {
    let first = *bytes.first().filter(|_| bytes.len() <= 8)?;
    let start = if first < 0x80 { 0 } else { -1 };
    Some(bytes.iter().fold(start, |n, b| n << 8 | i64::from(*b)))
}

fn read_unsigned(bytes: &[u8]) -> Option<u64> {
    let first = *bytes.first()?;
    let fits = match bytes.len() {
        // Some devices leave out the zero in front, though it is negative then.
        1..=8 => true,
        9 => first == 0,
        _ => false,
    };
    fits.then(|| bytes.iter().fold(0, |n, b| n << 8 | u64::from(*b)))
}

fn read_short(bytes: &[u8]) -> Option<u32> {
    u32::try_from(read_unsigned(bytes)?).ok()
}

fn read_oid(bytes: &[u8]) -> Option<Oid> {
    let mut all: Vec<u64> = Vec::new();
    let mut part = None;
    for byte in bytes {
        let own = part.unwrap_or(0) << 7 | u64::from(byte & 0x7f);
        if (part.is_none() && *byte == 0x80) || own > u64::from(u32::MAX) + 80 {
            return None;
        }
        part = (*byte >= 0x80).then_some(own);
        if part.is_none() {
            all.push(own);
        }
    }
    let first = *all.first().filter(|_| part.is_none())?;
    let one = (first / 40).min(2);
    let front = [one, first - one * 40];
    let all = front.into_iter().chain(all.into_iter().skip(1));
    let all = all.map(|part| u32::try_from(part).ok());
    let all: Oid = all.collect::<Option<_>>()?;
    (all.len() <= MOST_PARTS).then_some(all)
}

fn read_value(tag: u8, bytes: &[u8]) -> Option<Value> {
    let none = |value| bytes.is_empty().then_some(value);
    match tag {
        INTEGER => read_integer(bytes).map(Value::Integer),
        OCTETS => Some(Value::Octets(bytes.to_vec())),
        OBJECT => read_oid(bytes).map(Value::Oid),
        ADDRESS => bytes.try_into().ok().map(Value::Address),
        COUNTER => read_short(bytes).map(Value::Counter),
        GAUGE => read_short(bytes).map(Value::Gauge),
        TICKS => read_short(bytes).map(Value::Ticks),
        OPAQUE => Some(Value::Opaque(bytes.to_vec())),
        LARGE_COUNTER => read_unsigned(bytes).map(Value::LargeCounter),
        NULL => none(Value::Null),
        NO_OBJECT | NO_INSTANCE => none(Value::None),
        END => none(Value::End),
        _ => None,
    }
}

fn read_pdu(from: &mut Reader) -> Option<Pdu> {
    let (tag, bytes, _) = from.next()?;
    let (_, kind) = KINDS.iter().find(|(own, _)| *own == tag)?;
    let mut own = Reader::new(bytes);
    let id = i32::try_from(own.integer()?).ok()?;
    let (status, at) = (own.integer()?, own.integer()?);
    let mut all = own.enter(SEQUENCE)?;
    let mut binds = Vec::new();
    while all.at < all.bytes.len() {
        let mut one = all.enter(SEQUENCE)?;
        let name = read_oid(one.of(OBJECT)?.0)?;
        let (tag, bytes, _) = one.next()?;
        binds.push((name, read_value(tag, bytes)?));
        (binds.len() <= MOST_BINDS).then_some(())?;
    }
    Some(Pdu {
        kind: *kind,
        id,
        status,
        at,
        binds,
    })
}

/// The community, and what is said.
pub fn read_v2c(bytes: &[u8]) -> Option<(Vec<u8>, Pdu)> {
    let mut own = Reader::new(bytes).enter(SEQUENCE)?;
    own.integer().filter(|version| *version == 1)?;
    Some((own.octets()?, read_pdu(&mut own)?))
}

#[derive(Debug)]
pub enum Data {
    /// As [`scoped`] writes it.
    Open(Vec<u8>),
    Sealed(Vec<u8>),
}

/// A message of v3 as it came. Nothing of it is checked yet.
#[derive(Debug)]
pub struct V3 {
    pub header: Header,
    pub signed: Signed,
    /// Where its signature is.
    pub signature: Range<usize>,
    pub data: Data,
}

pub fn read_v3(bytes: &[u8]) -> Option<V3> {
    let mut own = Reader::new(bytes).enter(SEQUENCE)?;
    own.integer().filter(|version| *version == 3)?;
    let mut header = own.enter(SEQUENCE)?;
    let id = i32::try_from(header.integer()?).ok()?;
    let largest = i32::try_from(header.integer()?).ok()?;
    let [flags] = *header.of(OCTETS)?.0 else {
        return None;
    };
    header.integer().filter(|model| *model == 3)?;
    let mut signed = own.enter(OCTETS)?.enter(SEQUENCE)?;
    let engine = signed.octets()?;
    let (boots, time) = (signed.integer()?, signed.integer()?);
    let user = signed.octets()?;
    let (own_signature, signature) = signed.of(OCTETS)?;
    let signed = Signed {
        engine,
        boots,
        time,
        user,
        signature: own_signature.to_vec(),
        salt: signed.octets()?,
    };
    let data = match own.next()? {
        (SEQUENCE, content, _) => Data::Open(tlv(SEQUENCE, content)),
        (OCTETS, content, _) => Data::Sealed(content.to_vec()),
        _ => return None,
    };
    Some(V3 {
        header: Header { id, largest, flags },
        signed,
        signature,
        data,
    })
}

/// What is in [`scoped`]. What comes after it is only there to fill a block: some printers do so with a cipher that needs none.
pub fn read_scoped(bytes: &[u8]) -> Option<Pdu> {
    let mut own = Reader::new(bytes).enter(SEQUENCE)?;
    own.octets()?;
    own.octets()?;
    read_pdu(&mut own)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_names_are_as_short_as_can_be_and_come_back() {
        for (n, bytes) in [
            (0, &[0][..]),
            (127, &[0x7f]),
            (128, &[0, 0x80]),
            (-1, &[0xff]),
            (-129, &[0xff, 0x7f]),
        ] {
            assert_eq!(&integer(n)[2..], bytes, "{n}");
            assert_eq!(read_integer(bytes), Some(n));
        }
        assert_eq!(unsigned(COUNTER, 0), [COUNTER, 1, 0]);
        assert_eq!(unsigned(COUNTER, 128), [COUNTER, 2, 0, 0x80]);
        for n in [0, 1, 0x80, u64::from(u32::MAX), u64::MAX] {
            let written = unsigned(LARGE_COUNTER, n);
            let read = read_value(LARGE_COUNTER, &written[2..]);
            assert_eq!(read, Some(Value::LargeCounter(n)));
        }
        assert_eq!(read_value(COUNTER, &[1, 0, 0, 0, 0]), None, "over 32 bits");
        assert_eq!(oid(&[1, 3, 6, 1]), [OBJECT, 3, 0x2b, 6, 1]);
        for one in [
            vec![1, 3, 6, 1, 2, 1, 1, 5, 0],
            vec![1, 3, 6, 1, 4, 1, u32::MAX],
            vec![2, 999, 128, 16_384],
            vec![0, 0],
        ] {
            assert_eq!(read_oid(&oid(&one)[2..]), Some(one));
        }
        for wrong in [
            &[][..],
            &[0x2b, 0x86],
            &[0x2b, 0x80, 1],
            &[0x2b, 0x90, 0x80, 0x80, 0x80, 0],
        ] {
            assert_eq!(read_oid(wrong), None, "{wrong:?}");
        }
    }

    #[test]
    fn a_message_comes_back_and_no_broken_one_does_or_panics() {
        let own = Pdu {
            kind: Kind::Response,
            id: -7,
            status: 0,
            at: 0,
            binds: vec![
                (vec![1, 3, 1], Value::Octets(vec![b'x'; 300])),
                (vec![1, 3, 2], Value::Ticks(4_000_000_000)),
                (vec![1, 3, 3], Value::Address([10, 0, 0, 1])),
                (vec![1, 3, 4], Value::None),
                (vec![1, 3, 5], Value::End),
            ],
        };
        let bytes = v2c(b"public", &own);
        assert_eq!(read_v2c(&bytes), Some((b"public".to_vec(), own.clone())));
        let signed = Signed {
            engine: vec![0x80, 0, 0x1f, 0x88, 4],
            boots: 3,
            time: 1234,
            user: b"nas".to_vec(),
            signature: vec![0; 48],
            salt: vec![1; 8],
        };
        let header = Header {
            id: 77,
            largest: 65_507,
            flags: IS_SIGNED,
        };
        let (mut signed_bytes, range) = v3(header, &signed, &scoped(b"e", &own));
        signed_bytes[range.clone()].fill(0xab);
        let read = read_v3(&signed_bytes).expect("a message");
        assert_eq!((read.header, &read.signature), (header, &range));
        assert_eq!(read.signed.signature, [0xab; 48]);
        assert_eq!((read.signed.boots, read.signed.time), (3, 1234));
        let Data::Open(data) = read.data else {
            panic!("it isn't encrypted")
        };
        assert_eq!(read_scoped(&data), Some(own));

        for bytes in [bytes, signed_bytes] {
            for end in 0..bytes.len() {
                assert!(read_v2c(&bytes[..end]).is_none() && read_v3(&bytes[..end]).is_none());
            }
            for at in 0..bytes.len() {
                for other in [0, 0x7f, 0x80, 0x84, 0xff] {
                    let mut wrong = bytes.clone();
                    wrong[at] = other;
                    let _ = (read_v2c(&wrong), read_v3(&wrong));
                }
            }
        }
        let get = Pdu {
            kind: Kind::Get,
            id: 1,
            status: 0,
            at: 0,
            binds: Vec::new(),
        };
        // A Set is nothing that is read here either.
        let mut set = v2c(b"public", &get);
        let at = set.iter().position(|byte| *byte == 0xa0).expect("a Get");
        set[at] = 0xa3;
        assert!(read_v2c(&set).is_none());
    }
}
