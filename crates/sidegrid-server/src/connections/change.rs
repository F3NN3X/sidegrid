//! Adding, changing and removing a connection, and what of it is kept when it is changed.
use super::kinds::{self, Address};
use super::one::{listed, opened, version};
use super::sealed::{For, Sealed};
use super::typed::{Good, origin};
use super::{Not, Saved, Stamp, Typed, doc, lock, plainly};
use crate::displays::new_id;
use crate::store::{Refused, SECRETS};
use serde_json::{Value, json};
use sidegrid_sources::{Connection, Secret};
use std::collections::BTreeMap;
use std::sync::Arc;

const MOST: usize = 300;
const LONGEST_TITLE: usize = 60;

/// The secrets before and after a change.
struct Keys {
    old: Sealed,
    new: Sealed,
}

impl Saved {
    fn keys(&self) -> Result<Keys, Refused> {
        let old = Sealed::read(&self.store)?;
        let new = old.clone();
        Ok(Keys { old, new })
    }

    /// Writes the secrets, then the connections, and has the sources go on with them. For who holds `files`.
    fn write(
        &self,
        read: &mut Option<Stamp>,
        id: &str,
        keys: &Keys,
        change: &dyn Fn(&mut Vec<Value>),
    ) -> Result<(), Refused> {
        *read = None;
        let differs = keys.old != keys.new;
        if differs {
            keys.new.write(&self.store)?;
        }
        let written = self.store.amend(&doc(), &|doc| {
            if let Some(all) = doc.get_mut("connections").and_then(Value::as_array_mut) {
                change(all);
            }
        });
        if let Err(why) = written {
            // When this fails too, the key is asked for again.
            if differs {
                let _ = keys.old.write(&self.store);
            }
            return Err(plainly(why));
        }
        *lock(&self.saves).entry(id.to_string()).or_default() += 1;
        // It is written, so what was before counts no more, also when it can't be read again right now.
        if self.read(read).is_err() {
            let known = Arc::clone(&lock(&self.known));
            self.put(known.iter().filter(|c| c.id != id).cloned().collect());
        }
        Ok(())
    }

    /// Adds one, and gives its id.
    pub fn add(&self, typed: Typed) -> Result<String, Not> {
        let kind = kinds::of(&typed.belongs).ok_or(Not::Missing)?;
        let good = typed.check(&kind).map_err(Not::Typed)?;
        let is_typed = |name: &str| {
            good.secrets
                .get(name)
                .is_some_and(|s| !s.expose().is_empty())
        };
        if !kind.needs().all(is_typed) {
            let say = match kind.address {
                Address::Link => "Paste the link.",
                _ => "Enter the key.",
            };
            return Err(Not::Typed(say.into()));
        }
        let mut read = lock(&self.files);
        let all = self.stored()?;
        if kind.one && all.iter().any(|c| c["for"] == kind.belongs) {
            return Err(Not::One);
        }
        if all.len() >= MOST {
            return Err(Not::Most);
        }
        let place = good.fields.get("place").and_then(Value::as_str);
        let title = good.title.as_deref().or(place).unwrap_or(kind.title);
        let title: String = title.chars().take(LONGEST_TITLE).collect();
        let mut keys = self.keys()?;
        // Also by one that isn't in the file right now, but still has its key: it can come back.
        let is_taken = |id: &str| {
            let is_there = all.iter().any(|c| c["id"] == id);
            is_there || kind.is_value(id) || keys.old.of(id).next().is_some()
        };
        let id = new_id(&title, kind.belongs, is_taken);
        let to = good.address.as_deref();
        let names = seal(&mut keys.new, kind.belongs, &id, to, &good.secrets)?;
        let mut added = json!({ "id": id, "title": title, "for": kind.belongs });
        fill(&mut added, &good, &names);
        self.write(&mut read, &id, &keys, &|all| all.push(added.clone()))?;
        Ok(id)
    }

    /// Changes one: all of it is as it was typed. A secret that wasn't stays only when it goes to the same place as before.
    pub fn change(&self, id: &str, typed: Typed) -> Result<(), Not> {
        let mut read = lock(&self.files);
        let all = self.stored()?;
        let own = all.iter().find(|c| c["id"] == id).ok_or(Not::Missing)?;
        let kind = kinds::of(&typed.belongs).filter(|kind| own["for"] == kind.belongs);
        let kind = kind.ok_or(Not::Missing)?;
        let mut keys = self.keys()?;
        if typed
            .version
            .as_ref()
            .is_some_and(|v| *v != version(own, &keys.old))
        {
            return Err(Not::Files(Refused::Stale(None)));
        }
        let good = typed.check(&kind).map_err(Not::Typed)?;
        let was = own["address"].as_str();
        let to = good.address.as_deref().or(was);
        let same = was.and_then(origin) == to.and_then(origin);
        // Those that were typed are put in again, and an empty one is gone. So is one the kind doesn't call a secret any more: it never
        // becomes a plain field.
        let mut names = listed(own);
        names.retain(|name| kind.is_secret(name) && !good.secrets.contains_key(name));
        let stay: Vec<&String> = names.iter().filter(|_| same).collect();
        keys.new.keep_only(id, &stay);
        names.extend(seal(&mut keys.new, kind.belongs, id, to, &good.secrets)?);
        let change = |all: &mut Vec<Value>| {
            for own in all.iter_mut().filter(|c| c["id"] == id) {
                if let Some(title) = &good.title {
                    own["title"] = title.as_str().into();
                }
                // It was accepted for the other address.
                if !same && let Some(own) = own.as_object_mut() {
                    own.remove("certificate");
                }
                fill(own, &good, &names);
            }
        };
        Ok(self.write(&mut read, id, &keys, &change)?)
    }

    /// Takes one away, with its secrets, and with the files that were put aside that can have them too.
    pub fn remove(&self, id: &str) -> Result<(), Not> {
        let mut read = lock(&self.files);
        self.is_there(id)?;
        let mut keys = self.keys()?;
        keys.new.keep_only(id, &[]);
        let change = |all: &mut Vec<Value>| all.retain(|c| c["id"] != id);
        self.write(&mut read, id, &keys, &change)?;
        Ok(self.store.drop_aside(SECRETS)?)
    }

    /// Has one not be read for now, or again.
    pub fn turn_off(&self, id: &str, off: bool) -> Result<(), Not> {
        let mut read = lock(&self.files);
        self.is_there(id)?;
        let change = |all: &mut Vec<Value>| {
            for own in all.iter_mut().filter(|c| c["id"] == id) {
                own["off"] = off.into();
            }
        };
        Ok(self.write(&mut read, id, &self.keys()?, &change)?)
    }

    fn is_there(&self, id: &str) -> Result<(), Not> {
        let all = self.stored()?;
        all.iter().find(|c| c["id"] == id).ok_or(Not::Missing)?;
        Ok(())
    }

    /// What was typed as a connection to try, with the source it is for. What wasn't typed again is what is kept for the one it says it
    /// is, when that may go to this address.
    pub fn typed(&self, typed: Typed) -> Result<(String, Connection), Not> {
        let kind = kinds::of(&typed.belongs).ok_or(Not::Missing)?;
        let id = typed.id.clone();
        let good = typed.check(&kind).map_err(Not::Typed)?;
        let (mut address, mut secrets) = (good.address, good.secrets);
        if let Some(id) = &id {
            let _files = lock(&self.files);
            let all = self.stored()?;
            let mut all = all.iter();
            let own = all.find(|c| c["id"] == id.as_str() && c["for"] == kind.belongs);
            let own = own.ok_or(Not::Missing)?;
            address = address.or_else(|| own["address"].as_str().map(str::to_string));
            let to = address.as_deref().and_then(origin).unwrap_or_default();
            let is_for = For {
                belongs: kind.belongs,
                connection: id,
                origin: &to,
            };
            let sealed = Sealed::read(&self.store)?;
            let mut names = listed(own);
            names.retain(|name| kind.is_secret(name) && !secrets.contains_key(name));
            for name in names {
                let kept = sealed.open(is_for, &name);
                let kept = kept.ok_or_else(|| Not::Typed("Enter the key again.".into()))?;
                secrets.insert(name, kept);
            }
        }
        secrets.retain(|_, secret| !secret.expose().is_empty());
        if !kind.needs().all(|name| secrets.contains_key(name)) {
            return Err(Not::Typed("Enter the key or the link.".into()));
        }
        let to = address.as_deref();
        let ready = opened("try", kind.title, to, good.fields, secrets);
        Ok((kind.belongs.to_string(), ready))
    }
}

/// Puts what was typed in a connection. A link that wasn't stays.
fn fill(connection: &mut Value, good: &Good, secrets: &[String]) {
    if let Some(address) = &good.address {
        connection["address"] = address.as_str().into();
    }
    connection["fields"] = good.fields.clone().into();
    connection["secrets"] = secrets.into();
}

/// Seals those that were typed, for this address and no other. Gives their names, without the empty ones.
fn seal(
    sealed: &mut Sealed,
    belongs: &str,
    connection: &str,
    to: Option<&str>,
    typed: &BTreeMap<String, Secret>,
) -> Result<Vec<String>, Not> {
    let origin = to.and_then(origin);
    let mut names = Vec::new();
    for (name, secret) in typed.iter().filter(|(_, s)| !s.expose().is_empty()) {
        let no_address = || Not::Typed("A key needs the address it is for.".into());
        let is_for = For {
            belongs,
            connection,
            origin: origin.as_deref().ok_or_else(no_address)?,
        };
        sealed.put(is_for, name, secret)?;
        names.push(name.clone());
    }
    Ok(names)
}
