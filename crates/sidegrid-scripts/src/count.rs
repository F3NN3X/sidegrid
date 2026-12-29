//! How much a piece of JSON takes to hold, and that none goes past what one message may.
//!
//! Eight megabytes of text can be half a gigabyte once it is read: `{"a":{"a":…}}` takes a hundred times its own length. So it
//! is counted as it is read, and reading stops at the limit, before it is all built.
use crate::{Trouble, clean};
use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Number, Value as Json};
use std::cell::Cell;
use std::fmt;

/// A result, or the params of an ask, has no more parts than this, and goes no deeper than DEEPEST. What it is wrapped in to be
/// sent does not count.
pub const MOST_PARTS: usize = 200_000;
pub const DEEPEST: usize = 64;
/// Bytes that one message may take once it is read, by the estimates below, which are never too low by much.
const MOST_HELD: usize = 64 * 1024 * 1024;

/// A value in a list or on its own, with the room a list keeps free as it grows.
const PART: usize = 2 * size_of::<Json>();
/// What a list takes as soon as there is one thing in it.
const LIST: usize = 4 * size_of::<Json>();
/// What an object takes as soon as there is one member in it: room for eleven.
const OBJECT: usize = 12 * (size_of::<String>() + size_of::<Json>());
/// A member after that, in an object half full.
const MEMBER: usize = 2 * (size_of::<String>() + size_of::<Json>());
/// What the allocator adds to a text.
const TEXT: usize = 16;

/// What was read so far. All that is read with one of these takes no more together than one message may.
#[derive(Default, Clone)]
pub struct Load {
    parts: Cell<usize>,
    held: Cell<usize>,
}

impl Load {
    fn part(&self) {
        self.parts.set(self.parts.get() + 1);
        self.hold(PART);
    }

    fn hold(&self, bytes: usize) {
        self.held.set(self.held.get().saturating_add(bytes));
    }

    fn text(&self, length: usize) {
        self.hold(length.saturating_add(TEXT));
    }

    fn member(&self, before: usize, name: usize) {
        self.hold(if before == 0 { OBJECT } else { MEMBER });
        self.text(name);
    }

    fn too_much(&self) -> bool {
        self.parts.get() > MOST_PARTS || self.held.get() > MOST_HELD
    }
}

/// Counts all of it, unless it is too much or too deep.
fn count(value: &Json, depth: usize, deepest: usize, load: &Load) -> bool {
    load.part();
    if depth > deepest || load.too_much() {
        return false;
    }
    match value {
        Json::String(text) => load.text(text.len()),
        Json::Array(items) => {
            if !items.is_empty() {
                load.hold(LIST);
            }
            return items.iter().all(|i| count(i, depth + 1, deepest, load));
        }
        Json::Object(members) => {
            return members.iter().enumerate().all(|(before, (name, item))| {
                load.member(before, name.len());
                count(item, depth + 1, deepest, load)
            });
        }
        _ => {}
    }
    !load.too_much()
}

/// Whether the other side will read this: what it is told to hold counts the same way there.
pub fn fits(value: &Json, around: usize) -> bool {
    count(value, 0, DEEPEST + around, &Load::default())
}

/// How many bytes a value that a script made takes to hold.
pub fn held(value: &Json) -> usize {
    let load = Load::default();
    if count(value, 0, DEEPEST, &load) {
        load.held.get()
    } else {
        usize::MAX
    }
}

/// What a value takes of a call, which is limited in all three: as text, in parts, and in bytes of memory.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Size {
    pub text: usize,
    pub parts: usize,
    pub held: usize,
}

/// The most that all a call gets may be, less some for the words around it.
pub const MOST_OF_CALL: Size = Size {
    text: crate::LARGEST_JSON - 64 * 1024,
    parts: MOST_PARTS - 1000,
    held: MOST_HELD - 1024 * 1024,
};

/// Counts the letters that are written, and keeps none.
struct Letters(usize);

impl std::io::Write for Letters {
    fn write(&mut self, bits: &[u8]) -> std::io::Result<usize> {
        self.0 += bits.len();
        Ok(bits.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Size {
    pub fn of(value: &Json) -> Self {
        let load = Load::default();
        let mut letters = Letters(0);
        let is_written = serde_json::to_writer(&mut letters, value).is_ok();
        if !count(value, 0, DEEPEST, &load) || !is_written {
            return Self {
                text: usize::MAX,
                parts: usize::MAX,
                held: usize::MAX,
            };
        }
        Self {
            // With the comma after it.
            text: letters.0 + 1,
            parts: load.parts.get(),
            held: load.held.get(),
        }
    }

    pub fn and(self, other: Self) -> Self {
        Self {
            text: self.text.saturating_add(other.text),
            parts: self.parts.saturating_add(other.parts),
            held: self.held.saturating_add(other.held),
        }
    }

    pub fn fits_in(self, room: Self) -> bool {
        self.text <= room.text && self.parts <= room.parts && self.held <= room.held
    }
}

/// Parses text made by the script, counting its parts, its depth and what it takes to hold as it goes, so a result with too much
/// fails before it is all built. `around` is how many levels of the text are not the script's own.
pub fn counted(text: &str, around: usize) -> Result<Json, Trouble> {
    parsed(text, around, &Load::default())
}

impl Load {
    /// Parses text that somebody else made, such as a server's answer, together with what was read before it.
    pub fn json(&self, text: &str) -> Result<Json, Trouble> {
        parsed(text, 0, self)
    }

    /// Takes text as it is.
    pub fn plain(&self, text: String) -> Result<Json, Trouble> {
        self.part();
        self.text(text.len());
        if self.too_much() {
            return Err(Trouble::Big);
        }
        Ok(text.into())
    }
}

fn parsed(text: &str, around: usize, load: &Load) -> Result<Json, Trouble> {
    let mut reader = serde_json::Deserializer::from_str(text);
    let value = Counted {
        load,
        depth: 0,
        deepest: DEEPEST + around,
    }
    .deserialize(&mut reader)
    .map_err(|e| {
        if load.too_much() {
            Trouble::Big
        } else {
            Trouble::Value(clean(&e.to_string()))
        }
    })?;
    reader
        .end()
        .map_err(|e| Trouble::Value(clean(&e.to_string())))?;
    Ok(value)
}

struct Counted<'a> {
    load: &'a Load,
    depth: usize,
    deepest: usize,
}

impl Counted<'_> {
    fn one<E: de::Error>(&self) -> Result<(), E> {
        self.load.part();
        self.checked()
    }

    fn checked<E: de::Error>(&self) -> Result<(), E> {
        if self.load.too_much() || self.depth > self.deepest {
            return Err(E::custom("too many parts, too large, or too deep"));
        }
        Ok(())
    }

    fn inside(&self) -> Self {
        Self {
            load: self.load,
            depth: self.depth + 1,
            deepest: self.deepest,
        }
    }
}

impl<'de> DeserializeSeed<'de> for Counted<'_> {
    type Value = Json;

    fn deserialize<D: de::Deserializer<'de>>(self, deserializer: D) -> Result<Json, D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Counted<'_> {
    type Value = Json;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JSON")
    }

    fn visit_bool<E: de::Error>(self, v: bool) -> Result<Json, E> {
        self.one::<E>()?;
        Ok(Json::Bool(v))
    }

    fn visit_i64<E: de::Error>(self, v: i64) -> Result<Json, E> {
        self.one::<E>()?;
        Ok(Json::Number(v.into()))
    }

    fn visit_u64<E: de::Error>(self, v: u64) -> Result<Json, E> {
        self.one::<E>()?;
        Ok(Json::Number(v.into()))
    }

    fn visit_f64<E: de::Error>(self, v: f64) -> Result<Json, E> {
        self.one::<E>()?;
        Ok(Number::from_f64(v).map_or(Json::Null, Json::Number))
    }

    fn visit_str<E: de::Error>(self, v: &str) -> Result<Json, E> {
        self.load.text(v.len());
        self.one::<E>()?;
        Ok(Json::String(v.to_string()))
    }

    fn visit_unit<E: de::Error>(self) -> Result<Json, E> {
        self.one::<E>()?;
        Ok(Json::Null)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Json, A::Error> {
        self.one()?;
        let mut items = Vec::new();
        while let Some(item) = seq.next_element_seed(self.inside())? {
            if items.is_empty() {
                self.load.hold(LIST);
                self.checked()?;
            }
            items.push(item);
        }
        Ok(Json::Array(items))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Json, A::Error> {
        self.one()?;
        let mut members = Map::new();
        while let Some(key) = map.next_key::<String>()? {
            self.load.member(members.len(), key.len());
            self.checked()?;
            let item = map.next_value_seed(self.inside())?;
            members.insert(key, item);
        }
        Ok(Json::Object(members))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is held is counted, and not only how long the text is or how many parts it has.
    #[test]
    fn a_text_that_takes_too_much_to_hold_is_not_read() {
        let parts = |n: usize| format!("[{}]", vec!["1"; n].join(","));
        assert!(counted(&parts(MOST_PARTS - 1), 0).is_ok());
        assert_eq!(counted(&parts(MOST_PARTS), 0), Err(Trouble::Big));
        // Under a megabyte of text, and fewer parts than may be, but every one an object with room for eleven.
        let nested = format!("{}1{}", "{\"a\":".repeat(60), "}".repeat(60));
        let objects = |n: usize| format!("[{}]", vec![nested.as_str(); n].join(","));
        let (some, many) = (objects(1000), objects(3000));
        assert!(many.len() < 2_000_000);
        assert_eq!(counted(&many, 0), Err(Trouble::Big));
        // What one side counts, the other does too.
        let value = counted(&some, 0).expect("it is read");
        assert!(fits(&value, 0));
        let many: Json = serde_json::from_str(&many).expect("JSON");
        assert!(!fits(&many, 0));
        assert!(held(&value) > some.len() && held(&many) == usize::MAX);
        // Several answers have one limit together.
        let load = Load::default();
        assert!(load.json(&some).is_ok());
        assert_eq!(load.json(&some), Err(Trouble::Big));
        assert_eq!(load.plain(String::new()), Err(Trouble::Big));
    }
}
