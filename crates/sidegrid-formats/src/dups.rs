//! A key written twice in one JSON object. A reader takes the first, or the last, and another takes the other one, so what the file
//! says would depend on who reads it.
use serde::de::{DeserializeSeed, MapAccess, SeqAccess, Visitor};
use std::cell::RefCell;
use std::collections::HashSet;
use std::fmt;

/// Where a key is written twice: the object it is in (empty for the file's own) and the key.
pub(crate) fn first(text: &str) -> Option<(String, String)> {
    let found = RefCell::new(None);
    let path = RefCell::new(Vec::new());
    let mut de = serde_json::Deserializer::from_str(text);
    let walk = Walk {
        path: &path,
        found: &found,
    };
    walk.deserialize(&mut de).ok()?;
    found.into_inner()
}

/// The same as the checker says it: where, what is wrong and what to do.
pub(crate) fn said(text: &str) -> Option<(String, String, &'static str)> {
    let (place, key) = first(text)?;
    let within = match place.as_str() {
        "" => "the file's first level",
        place => place,
    };
    let problem = format!(
        "the key \"{key}\" is written twice in {within}: a reader may take the first and another the last"
    );
    Some((place, problem, "keep one of them"))
}

struct Walk<'a> {
    path: &'a RefCell<Vec<String>>,
    found: &'a RefCell<Option<(String, String)>>,
}

impl<'de> DeserializeSeed<'de> for Walk<'_> {
    type Value = ();

    fn deserialize<D: serde::Deserializer<'de>>(self, de: D) -> Result<(), D::Error> {
        de.deserialize_any(self)
    }
}

/// The path as the findings write it: `view.col[1]`.
fn written(path: &[String]) -> String {
    let mut out = String::new();
    for part in path {
        if !part.starts_with('[') && !out.is_empty() {
            out.push('.');
        }
        out.push_str(part);
    }
    out
}

impl<'de> Visitor<'de> for Walk<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JSON")
    }

    fn visit_bool<E>(self, _: bool) -> Result<(), E> {
        Ok(())
    }
    fn visit_i64<E>(self, _: i64) -> Result<(), E> {
        Ok(())
    }
    fn visit_u64<E>(self, _: u64) -> Result<(), E> {
        Ok(())
    }
    fn visit_f64<E>(self, _: f64) -> Result<(), E> {
        Ok(())
    }
    fn visit_str<E>(self, _: &str) -> Result<(), E> {
        Ok(())
    }
    fn visit_unit<E>(self) -> Result<(), E> {
        Ok(())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        let mut index = 0;
        loop {
            self.path.borrow_mut().push(format!("[{index}]"));
            let next = seq.next_element_seed(Walk {
                path: self.path,
                found: self.found,
            })?;
            self.path.borrow_mut().pop();
            if next.is_none() {
                return Ok(());
            }
            index += 1;
        }
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let mut seen = HashSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if !seen.insert(key.clone()) && self.found.borrow().is_none() {
                *self.found.borrow_mut() = Some((written(&self.path.borrow()), key.clone()));
            }
            self.path.borrow_mut().push(key);
            map.next_value_seed(Walk {
                path: self.path,
                found: self.found,
            })?;
            self.path.borrow_mut().pop();
        }
        Ok(())
    }
}
