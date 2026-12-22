//! What a font is by its bytes, and what it says of itself: its name, its weight, its licence and which letters it has. A TTF or an OTF is
//! packed as a WOFF2 with the same tables in it, so there is one kind of font everywhere else.
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::ops::Range;

/// The most a page takes, in bytes (web/screen/source.ts).
pub const LARGEST: usize = 20 * 1024 * 1024;
/// So much a font can be once it is unpacked.
const LARGEST_OPEN: usize = 80 * 1024 * 1024;
/// So many bytes can be written about a font beside it.
const LARGEST_NOTE: usize = 64 * 1024;
const MOST_TABLES: usize = 100;
/// Each group of letters has one at least, and no font has more letters than this.
const MOST_GROUPS: usize = 65_536;
/// So much of what a font says is kept.
const LONGEST: usize = 300;
/// What a page needs to be read here. A font can lack some of it, and then it is said.
const NEEDED: &str =
    "0123456789%°:.,-/ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyzÆØÅæøåÄÖÜäöüßé";

type Tag = [u8; 4];

/// The tables that a WOFF2 names by a number, in the order of the format.
const KNOWN: [&Tag; 63] = [
    b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name", b"OS/2", b"post", b"cvt ", b"fpgm",
    b"glyf", b"loca", b"prep", b"CFF ", b"VORG", b"EBDT", b"EBLC", b"gasp", b"hdmx", b"kern",
    b"LTSH", b"PCLT", b"VDMX", b"vhea", b"vmtx", b"BASE", b"GDEF", b"GPOS", b"GSUB", b"EBSC",
    b"JSTF", b"MATH", b"CBDT", b"CBLC", b"COLR", b"CPAL", b"SVG ", b"sbix", b"acnt", b"avar",
    b"bdat", b"bloc", b"bsln", b"cvar", b"fdsc", b"feat", b"fmtx", b"fvar", b"gvar", b"hsty",
    b"just", b"lcar", b"mort", b"morx", b"opbd", b"prop", b"trak", b"Zapf", b"Silf", b"Glat",
    b"Gloc", b"Feat", b"Sill",
];

const HEAD: usize = 48;
const LICENCES: [Licence; 2] = [
    Licence {
        name: "SIL Open Font License 1.1",
        signs: &[
            "openfontlicense.org",
            "scripts.sil.org/ofl",
            "sil open font licen",
        ],
        text: include_str!("licences/OFL.txt"),
    },
    Licence {
        name: "Apache License 2.0",
        signs: &[
            "apache.org/licenses/license-2.0",
            "apache license, version 2",
        ],
        text: include_str!("licences/Apache-2.0.txt"),
    },
];

/// One that lets a font be given to others when it goes along.
struct Licence {
    name: &'static str,
    /// What of it stands in a font, in small letters.
    signs: &'static [&'static str],
    text: &'static str,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct About {
    /// What it is called with all its weights. Empty: it doesn't say.
    pub family: String,
    /// It is one that was fetched from Google.
    pub is_google: bool,
    /// From the lightest to the heaviest it can be.
    pub weight: (u16, u16),
    /// How wide its letters are, from 1 to 9: 5 is the usual.
    pub width: u16,
    pub slant: bool,
    /// Its licence by its name, or what it says itself.
    pub licence: Option<String>,
    /// Whose it is, as it says itself.
    pub by: Option<String>,
    /// The licence lets it be given to others.
    pub is_free: bool,
    /// The letters it doesn't have, of those that are needed.
    pub lacks: String,
}

impl About {
    /// What goes with it when it is given to somebody.
    pub fn notice(&self) -> Option<String> {
        let own = LICENCES
            .iter()
            .filter(|_| self.is_free)
            .find(|own| self.licence.as_deref() == Some(own.name))?;
        let by = self.by.as_deref().unwrap_or_default();
        Some(format!("{}\n{by}\n\n{}", self.family, own.text))
    }

    pub fn weights(&self) -> String {
        match self.weight {
            (from, to) if from == to => from.to_string(),
            (from, to) => format!("{from} {to}"),
        }
    }
}

/// A font by its tables.
struct Tables<'a> {
    flavor: u32,
    data: Cow<'a, [u8]>,
    at: BTreeMap<Tag, Range<usize>>,
}

fn two(bytes: &[u8], at: usize) -> Option<u16> {
    let two = bytes.get(at..at.checked_add(2)?)?;
    Some(u16::from_be_bytes(two.try_into().ok()?))
}

fn four(bytes: &[u8], at: usize) -> Option<u32> {
    let four = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes(four.try_into().ok()?))
}

/// Whether it is a TTF or an OTF by how it begins.
pub fn is_open(bytes: &[u8]) -> bool {
    [&b"\0\x01\0\0"[..], b"OTTO", b"true"]
        .iter()
        .any(|start| bytes.starts_with(start))
}

/// How a WOFF2 writes a length: seven bits a byte.
fn length(bytes: &[u8], at: &mut usize) -> Option<usize> {
    let mut all: usize = 0;
    for _ in 0..5 {
        let byte = *bytes.get(*at)?;
        *at += 1;
        all = all.checked_mul(128)? + usize::from(byte & 0x7f);
        if byte & 0x80 == 0 {
            return Some(all);
        }
    }
    None
}

fn unpacked(bytes: &[u8], length: usize) -> Option<Vec<u8>> {
    let mut all = Vec::new();
    let most = u64::try_from(length).ok()? + 1;
    let read = brotli::Decompressor::new(bytes, 4096)
        .take(most)
        .read_to_end(&mut all);
    (read.is_ok() && all.len() == length).then_some(all)
}

impl<'a> Tables<'a> {
    /// None: it is no font, or a part of it isn't there.
    fn of(bytes: &'a [u8]) -> Option<Self> {
        let all = if is_open(bytes) {
            Self::open(bytes)
        } else {
            Self::packed(bytes)
        }?;
        let has = |tag: &Tag| all.table(tag).is_some_and(|table| !table.is_empty());
        let has_base = [b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"OS/2"]
            .into_iter()
            .all(has);
        // The outlines of its letters, in one of the two ways.
        let has_shapes =
            has(b"glyf") && all.at.contains_key(b"loca") || has(b"CFF ") || has(b"CFF2");
        let is_one = four(all.table(b"head")?, 12) == Some(0x5f0f_3cf5);
        (has_base && has_shapes && is_one).then_some(all)
    }

    fn open(bytes: &'a [u8]) -> Option<Self> {
        let count = usize::from(two(bytes, 4)?);
        if count > MOST_TABLES {
            return None;
        }
        let (mut at, mut size) = (BTreeMap::new(), 0_usize);
        for n in 0..count {
            let row = bytes.get(12 + n * 16..28 + n * 16)?;
            let from = four(row, 8)? as usize;
            let range = from..from.checked_add(four(row, 12)? as usize)?;
            bytes.get(range.clone())?;
            // Many of them can lie at the same place, and each is written out when it is packed.
            size = size
                .checked_add(range.len())
                .filter(|size| *size <= LARGEST_OPEN)?;
            at.insert(row[..4].try_into().ok()?, range);
        }
        Some(Self {
            flavor: four(bytes, 0)?,
            data: bytes.into(),
            at,
        })
    }

    fn packed(bytes: &'a [u8]) -> Option<Self> {
        let is_whole = four(bytes, 8)? as usize == bytes.len();
        let count = usize::from(two(bytes, 12)?);
        if !bytes.starts_with(b"wOF2") || !is_whole || count > MOST_TABLES {
            return None;
        }
        let (mut from, mut end, mut at) = (HEAD, 0_usize, BTreeMap::new());
        for _ in 0..count {
            let flags = *bytes.get(from)?;
            from += 1;
            let tag = match KNOWN.get(usize::from(flags & 0x3f)) {
                Some(tag) => **tag,
                None => {
                    from += 4;
                    bytes.get(from - 4..from)?.try_into().ok()?
                }
            };
            let mut size = length(bytes, &mut from)?;
            let is_as_it_was = if [*b"glyf", *b"loca"].contains(&tag) {
                3
            } else {
                0
            };
            if flags >> 6 != is_as_it_was {
                size = length(bytes, &mut from)?;
            }
            let start = end;
            end = end.checked_add(size).filter(|end| *end <= LARGEST_OPEN)?;
            at.insert(tag, start..end);
        }
        let packed = bytes.get(from..from.checked_add(four(bytes, 20)? as usize)?)?;
        Some(Self {
            flavor: four(bytes, 4)?,
            data: unpacked(packed, end)?.into(),
            at,
        })
    }

    fn table(&self, tag: &Tag) -> Option<&[u8]> {
        self.data.get(self.at.get(tag)?.clone())
    }

    /// What it says of itself under this number, in English when it does.
    fn said(&self, id: u16) -> Option<String> {
        let table = self.table(b"name")?;
        let texts = usize::from(two(table, 4)?);
        let mut found: Option<(bool, &[u8])> = None;
        for n in 0..usize::from(two(table, 2)?) {
            let row = table.get(6 + n * 12..18 + n * 12)?;
            let field = |at: usize| two(row, at * 2);
            if field(3)? != id {
                continue;
            }
            let from = texts + usize::from(field(5)?);
            let Some(text) = table.get(from..from + usize::from(field(4)?)) else {
                continue;
            };
            let (is_windows, is_english) = (field(0)? != 1, field(2)? == 0x409);
            if is_windows && is_english {
                found = Some((true, text));
                break;
            }
            found = found.or(Some((is_windows, text)));
        }
        // Only the one that is taken is read: there can be many, and each can be long.
        let (is_windows, text) = found?;
        let text: String = if is_windows {
            let (units, _) = text.as_chunks::<2>();
            let units = units.iter().map(|two| u16::from_be_bytes(*two));
            char::decode_utf16(units)
                .map(|c| c.unwrap_or(' '))
                .collect()
        } else {
            text.iter()
                .map(|b| if b.is_ascii() { char::from(*b) } else { ' ' })
                .collect()
        };
        let words: Vec<_> = text
            .split(|c: char| c.is_whitespace() || c.is_control())
            .collect();
        let text: String = words.join(" ").trim().chars().take(LONGEST).collect();
        (!text.is_empty()).then_some(text)
    }

    /// What all its weights are called together. Many a font has its weight in its name.
    fn family(&self) -> String {
        if let Some(name) = self.said(16) {
            return name;
        }
        let name = self.said(1).unwrap_or_default();
        let whole = self.said(6).unwrap_or_default();
        let style = whole.rsplit_once('-').map_or("", |(_, style)| style);
        let words: Vec<&str> = name.split(' ').collect();
        let is_style = |n: &usize| words[*n..].concat().eq_ignore_ascii_case(style);
        match (1..words.len()).find(is_style) {
            Some(n) => words[..n].join(" "),
            None => name,
        }
    }

    fn weight(&self) -> (u16, u16) {
        let axes = || {
            let table = self.table(b"fvar")?;
            let (from, count, size) = (two(table, 4)?, two(table, 8)?, two(table, 10)?);
            (0..usize::from(count)).find_map(|n| {
                let axis = table.get(usize::from(from) + n * usize::from(size)..)?;
                let is_weight = axis.starts_with(b"wght");
                is_weight.then(|| Some((two(axis, 4)?, two(axis, 12)?)))?
            })
        };
        let one = self
            .table(b"OS/2")
            .and_then(|table| two(table, 4))
            .unwrap_or(400);
        let (from, to) = axes().unwrap_or((one, one));
        // Very old ones count from 1 to 9.
        let right = |n: u16| {
            if (1..=9).contains(&n) {
                n * 100
            } else {
                n.clamp(1, 999)
            }
        };
        (right(from), right(to).max(right(from)))
    }

    fn width(&self) -> u16 {
        let own = self.table(b"OS/2").and_then(|table| two(table, 6));
        own.filter(|own| (1..=9).contains(own)).unwrap_or(5)
    }

    /// Its letters lean, as either of the two places says that have a word for it.
    fn slant(&self) -> bool {
        let has = |tag: &Tag, at, bits| {
            let own = self.table(tag).and_then(|table| two(table, at));
            own.is_some_and(|own| own & bits != 0)
        };
        has(b"OS/2", 62, 0x201) || has(b"head", 44, 2)
    }

    fn lacks(&self) -> String {
        let letters = self.table(b"cmap").and_then(Letters::of);
        let has = |c: char| {
            letters
                .as_ref()
                .is_some_and(|own| own.has(c as u32).unwrap_or(false))
        };
        NEEDED.chars().filter(|c| !has(*c)).collect()
    }
}

/// Which letters a font has.
enum Letters<'a> {
    /// The first 65536, in pieces.
    Short(&'a [u8]),
    /// All there are, in groups.
    Long(&'a [u8]),
}

impl<'a> Letters<'a> {
    fn of(cmap: &'a [u8]) -> Option<Self> {
        let mut found = None;
        for n in 0..usize::from(two(cmap, 2)?) {
            let row = 4 + n * 8;
            let (platform, encoding) = (two(cmap, row)?, two(cmap, row + 2)?);
            if !matches!((platform, encoding), (0, _) | (3, 1 | 10)) {
                continue;
            }
            let Some(own) = cmap.get(four(cmap, row + 4)? as usize..) else {
                continue;
            };
            match two(own, 0)? {
                12 => return Some(Self::Long(own)),
                4 => found = Some(Self::Short(own)),
                _ => {}
            }
        }
        found
    }

    fn has(&self, letter: u32) -> Option<bool> {
        match self {
            Self::Long(own) => {
                let count = (four(own, 12)? as usize).min(MOST_GROUPS);
                let is_in = |n: usize| {
                    let (from, to) = (four(own, 16 + n * 12)?, four(own, 20 + n * 12)?);
                    Some((from..=to).contains(&letter))
                };
                Some((0..count).any(|n| is_in(n) == Some(true)))
            }
            Self::Short(own) => {
                let letter = u16::try_from(letter).ok()?;
                let size = usize::from(two(own, 6)?);
                let mut pieces = (0..size / 2).map(|n| 14 + n * 2);
                let end = pieces.find(|at| two(own, *at).is_some_and(|end| end >= letter))?;
                let start = end + size + 2;
                let (from, by, way) = (two(own, start)?, two(own, start + size)?, start + size * 2);
                if letter < from {
                    return Some(false);
                }
                let glyph = match usize::from(two(own, way)?) {
                    0 => letter.wrapping_add(by),
                    far => two(own, way + far + usize::from(letter - from) * 2)?,
                };
                Some(glyph != 0)
            }
        }
    }
}

/// What a font from Google is, written beside it in its file: in its own words a font of several weights often has another name.
const NOTE: (&str, &str) = ("<uniqueid id=\"google:", "\"/>");

fn note(family: &str, weight: u16) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><metadata version=\"1.0\">{}{family}:{weight}{}\
         <vendor name=\"Google Fonts\" url=\"https://fonts.google.com/\"/></metadata>",
        NOTE.0, NOTE.1
    )
}

fn noted(bytes: &[u8]) -> Option<(String, u16)> {
    let [from, size, length] = [28, 32, 36].map(|at| four(bytes, at).map(|n| n as usize));
    let (from, length) = (from?, length?);
    if from == 0 || length > LARGEST_NOTE {
        return None;
    }
    let text = unpacked(bytes.get(from..from.checked_add(size?)?)?, length)?;
    let text = String::from_utf8(text).ok()?;
    let own = text.split_once(NOTE.0)?.1.split_once(NOTE.1)?.0;
    let (family, weight) = own.split_once(':')?;
    Some((family.to_string(), weight.parse().ok()?))
}

const NO_FONT: &str = "This is no font that can be read, or not all of it is here.";

/// What it says of itself. Or why no display gets it.
pub fn about(bytes: &[u8]) -> Result<About, String> {
    let all = Tables::of(bytes).ok_or(NO_FONT)?;
    if bytes.len() > LARGEST {
        return Err(format!(
            "It is a font larger than {} MB, and no display takes that.",
            LARGEST / 1024 / 1024
        ));
    }
    let (family, weight, is_google) = match noted(bytes).filter(|_| !is_open(bytes)) {
        Some((family, weight)) => (family, (weight, weight), true),
        None => (all.family(), all.weight(), false),
    };
    let said = [all.said(13), all.said(14)];
    let written = said
        .iter()
        .flatten()
        .fold(String::new(), |all, one| all + one + " ")
        .to_lowercase();
    let known = LICENCES
        .iter()
        .find(|own| own.signs.iter().any(|sign| written.contains(sign)));
    Ok(About {
        family,
        is_google,
        weight,
        width: all.width(),
        slant: all.slant(),
        licence: known
            .map(|own| own.name.to_string())
            .or(said.into_iter().flatten().next()),
        by: all.said(0),
        is_free: known.is_some(),
        lacks: all.lacks(),
    })
}

fn put_length(out: &mut Vec<u8>, length: usize) {
    let parts = (1..5)
        .rev()
        .map(|n| length >> (7 * n))
        .filter(|more| *more > 0);
    out.extend(parts.map(|more| (more & 0x7f) as u8 | 0x80));
    out.push((length & 0x7f) as u8);
}

fn packed(bytes: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut to = brotli::CompressorWriter::new(Vec::new(), 4096, 9, 22);
    to.write_all(bytes)?;
    Ok(to.into_inner())
}

/// A TTF or an OTF as a WOFF2: the same tables, packed. `google`: what it is there, and how heavy.
pub fn pack(bytes: &[u8], google: Option<(&str, u16)>) -> Result<Vec<u8>, String> {
    let all = Tables::of(bytes)
        .filter(|_| is_open(bytes))
        .ok_or(NO_FONT)?;
    // What it was signed with is wrong from here on, and nobody asks for it. The places of the letters come right after the letters.
    let mut tags: Vec<_> = all
        .at
        .keys()
        .filter(|tag| !matches!(*tag, b"DSIG" | b"loca"))
        .collect();
    if let Some(at) = tags.iter().position(|tag| *tag == b"glyf") {
        tags.insert(at + 1, b"loca");
    }
    let (mut list, mut data, mut size) = (Vec::new(), Vec::new(), 12 + 16 * tags.len());
    for tag in &tags {
        let table = all.table(tag).ok_or(NO_FONT)?;
        let known = KNOWN.iter().position(|own| own == tag).unwrap_or(63) as u8;
        let as_it_was = if [b"glyf", b"loca"].contains(tag) {
            3
        } else {
            0
        };
        list.push(known | as_it_was << 6);
        if known == 63 {
            list.extend(*tag);
        }
        put_length(&mut list, table.len());
        let from = data.len();
        data.extend(table);
        // It says that it was packed without loss.
        if *tag == b"head" && table.len() > 16 {
            data[from + 16] |= 0x08;
        }
        size += table.len().next_multiple_of(4);
    }
    let failed = |e: std::io::Error| format!("It can't be packed: {e}");
    let data = packed(&data).map_err(failed)?;
    let note = google
        .map(|(family, weight)| note(family, weight))
        .unwrap_or_default();
    let packed_note = if note.is_empty() {
        Vec::new()
    } else {
        packed(note.as_bytes()).map_err(failed)?
    };
    let end = (HEAD + list.len() + data.len()).next_multiple_of(4);
    let whole = end + packed_note.len();
    let number = |n: usize| (n as u32).to_be_bytes();
    let mut out = b"wOF2".to_vec();
    out.extend(all.flavor.to_be_bytes());
    out.extend(number(whole));
    out.extend((tags.len() as u16).to_be_bytes());
    out.extend([0; 2]);
    out.extend([size, data.len()].map(number).concat());
    out.extend([0, 1, 0, 0]);
    let has_note = !note.is_empty();
    out.extend(
        [
            if has_note { end } else { 0 },
            packed_note.len(),
            note.len(),
            0,
            0,
        ]
        .map(number)
        .concat(),
    );
    out.extend(list);
    out.extend(data);
    out.resize(end, 0);
    out.extend(packed_note);
    Ok(out)
}

#[test]
fn tables_that_lie_at_the_same_place_are_too_much_together() {
    let own = include_bytes!("../../../../../tests/fixtures/fonts/rajdhani-400.ttf");
    let count = usize::from(two(own, 4).expect("a count"));
    // All of it once more under so many other names.
    let with = |more: usize| {
        let by = more * 16;
        let mut font = own[..12 + count * 16].to_vec();
        font[4..6].copy_from_slice(&((count + more) as u16).to_be_bytes());
        for n in 0..count {
            let at = 12 + n * 16 + 8;
            let from = four(own, at).expect("a place") + by as u32;
            font[at..at + 4].copy_from_slice(&from.to_be_bytes());
        }
        let size = 2 * 1024 * 1024_u32;
        for n in 0..more {
            font.extend(format!("x{n:03}").bytes().chain([0; 8]));
            font.extend(size.to_be_bytes());
        }
        font.extend(&own[12 + count * 16..]);
        font.resize(size as usize, 0);
        font
    };
    assert!(pack(&with(2), None).is_ok());
    assert_eq!(pack(&with(60), None), Err(NO_FONT.to_string()));
}
