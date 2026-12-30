//! Adding, changing and removing a connection, and what of it is kept when it is changed.
use super::decks::{keep_decks, new_key};
use super::kinds::{Address, Kind, SignIn};
use super::one::{listed, opened, version};
use super::sealed::{For, Sealed};
use super::tokens::{Leaving, TOKENS};
use super::typed::{Good, origin};
use super::{Not, Saved, Stamp, Typed, doc, lock, plainly};
use crate::displays::new_id;
use crate::store::{Refused, SECRETS};
use serde_json::{Value, json};
use sidegrid_sources::accounts::google::CLIENT;
use sidegrid_sources::deck::KEY;
use sidegrid_sources::{Connection, Secret, other_pcs};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;
use url::Url;

const MOST: usize = 300;
const FOUR_PCS: &str = "Up to four other PCs can be added. Remove one first.";
const LONGEST_TITLE: usize = 60;

/// The secrets before and after a change.
pub(super) struct Keys {
    /// As the file has them.
    old: Sealed,
    pub new: Sealed,
}

/// What was connected to a package that goes. No `Debug`: a field can be private.
pub struct Taken {
    ids: Vec<String>,
    connections: RefCell<Vec<Value>>,
    /// Every key there was, sealed.
    keys: Sealed,
}

impl Saved {
    pub(super) fn keys(&self) -> Result<Keys, Refused> {
        let old = Sealed::read(&self.store)?;
        let mut new = old.clone();
        // Whatever is written next has them in it, so an old token never comes back.
        self.signed.put_late(&mut new)?;
        Ok(Keys { old, new })
    }

    /// Writes the secrets, then the connections, and has the sources go on with them: this one is asked again. For who holds `files`.
    pub(super) fn write(
        &self,
        read: &mut Option<Stamp>,
        id: &str,
        keys: &Keys,
        change: &dyn Fn(&mut Vec<Value>),
    ) -> Result<(), Refused> {
        *lock(&self.saves).entry(id.to_string()).or_default() += 1;
        self.write_quietly(read, id, keys, change)
    }

    /// The same, and nothing is asked again because of it.
    pub(super) fn write_quietly(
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
        self.signed.written();
        // It is written, so what was before counts no more, also when it can't be read again right now.
        if self.read(read).is_err() {
            let known = Arc::clone(&lock(&self.known));
            self.put(known.iter().filter(|c| c.id != id).cloned().collect());
        }
        Ok(())
    }

    /// What is typed for a new one, when it can be added to these.
    fn new_one(&self, typed: Typed, all: &[Value]) -> Result<(Kind, Good), Not> {
        let kind = self.kinds().of(&typed.belongs).ok_or(Not::Missing)?;
        let mut good = typed.check(&kind).map_err(Not::Typed)?;
        if kind.decks {
            good.secrets.insert(KEY.into(), new_key()?);
        }
        let is_typed = |name: &str| {
            good.secrets
                .get(name)
                .is_some_and(|s| !s.expose().is_empty())
        };
        if !kind.needs(&good.fields).all(is_typed) {
            let say = match kind.address {
                Address::Link => "Paste the link.",
                _ if kind.device => "Enter the passwords, or the community.",
                _ => "Enter the key.",
            };
            return Err(Not::Typed(say.into()));
        }
        if kind.one && all.iter().any(|c| c["for"] == kind.belongs.as_str()) {
            return Err(Not::One);
        }
        let is_same = |c: &&Value| c["for"] == kind.belongs.as_str();
        if kind.belongs == other_pcs::ID && all.iter().filter(is_same).count() >= other_pcs::MOST {
            return Err(Not::Typed(FOUR_PCS.into()));
        }
        if all.len() >= MOST {
            return Err(Not::Most);
        }
        Ok((kind, good))
    }

    /// What is typed for one that is there, when it is still the one that was changed.
    fn other_one(&self, own: &Value, typed: Typed, keys: &Sealed) -> Result<(Kind, Good), Not> {
        let kind = self.kinds().of(&typed.belongs);
        let kind = kind.filter(|kind| own["for"] == kind.belongs.as_str());
        let kind = kind.ok_or(Not::Missing)?;
        if typed
            .version
            .as_ref()
            .is_some_and(|v| *v != version(own, keys))
        {
            return Err(Not::Files(Refused::Stale(None)));
        }
        let good = typed.check(&kind).map_err(Not::Typed)?;
        Ok((kind, good))
    }

    /// Whether this can be added, or changed when it has an id, as far as can be known before. For who makes a key first, which nobody
    /// should have made for nothing.
    pub fn could_save(&self, id: Option<&str>, typed: Typed) -> Result<(), Not> {
        let _files = lock(&self.files);
        let Some(id) = id else {
            return self.new_one(typed, &self.stored()?).map(|_| ());
        };
        let own = self.is_there(id)?;
        self.other_one(&own, typed, &self.keys()?.old).map(|_| ())
    }

    /// Adds one, and gives its id.
    pub fn add(&self, typed: Typed) -> Result<String, Not> {
        let mut read = lock(&self.files);
        let all = self.stored()?;
        let (kind, good) = self.new_one(typed, &all)?;
        // A place goes by what it was found by, and a host by its own name.
        let mut named = ["place", "host"].iter();
        let named = named.find_map(|name| good.fields.get(*name)?.as_str());
        // One of several feeds is known by the site it is of, until it says its own name. An address of numbers tells nothing.
        let site = good.address.as_deref().filter(|_| kind.belongs == "news");
        let site = site.and_then(|address| Url::parse(address).ok());
        let site = site.as_ref().and_then(Url::domain);
        let named = named.or(site.map(|site| site.trim_start_matches("www.")));
        let title = good.title.as_deref().or(named).unwrap_or(&kind.title);
        let title: String = title.chars().take(LONGEST_TITLE).collect();
        let mut keys = self.keys()?;
        // Also by one that isn't in the file right now, but still has its key: it can come back.
        let is_taken = |id: &str| {
            let is_there = all.iter().any(|c| c["id"] == id);
            is_there || kind.is_value(id) || keys.old.of(id).next().is_some()
        };
        let id = new_id(&title, kind.short(), is_taken);
        let to = good.address.as_deref();
        let names = seal(&mut keys.new, &kind, &id, to, &good.secrets)?;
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
        let mut keys = self.keys()?;
        let (kind, mut good) = self.other_one(own, typed, &keys.old)?;
        if kind.decks {
            keep_decks(own, &keys.old, &mut good)?;
        }
        let was = own["address"].as_str();
        let to = good.address.as_deref().or(was);
        let same = was.and_then(origin) == to.and_then(origin);
        // Those that were typed are put in again, and an empty one is gone. So is one the kind doesn't call a secret any more: it never
        // becomes a plain field.
        let mut names = listed(own);
        names.retain(|name| kind.keeps(name) && !good.secrets.contains_key(name));
        // Tokens are of the client they were given to. Another one can't use them.
        let is_other = matches!(kind.sign_in, Some(SignIn::Browser | SignIn::Program))
            && (own["fields"].get(CLIENT) != good.fields.get(CLIENT) || !good.secrets.is_empty());
        if is_other {
            names.retain(|name| !TOKENS.contains(&name.as_str()));
        }
        let gone = self.signed.of(id).filter(|_| is_other);
        let stay: Vec<&String> = names.iter().filter(|_| same).collect();
        keys.new.keep_only(id, &stay);
        names.extend(seal(&mut keys.new, &kind, id, to, &good.secrets)?);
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
        self.write(&mut read, id, &keys, &change)?;
        lock(&self.flow).forget(id);
        if let Some(gone) = gone {
            self.revoke(&kind.belongs, client_of(own), gone);
        }
        Ok(())
    }

    /// Takes one away, with its secrets, and with the files that were put aside that can have them too. Then its service is told that
    /// the sign-in is over: it is gone here whether or not that can be reached, and what comes back says so.
    pub fn remove(&self, id: &str) -> Result<Option<Leaving>, Not> {
        let mut read = lock(&self.files);
        let own = self.is_there(id)?;
        let mut keys = self.keys()?;
        keys.new.keep_only(id, &[]);
        let change = |all: &mut Vec<Value>| all.retain(|c| c["id"] != id);
        let gone = self.signed.of(id);
        self.write(&mut read, id, &keys, &change)?;
        lock(&self.flow).forget(id);
        let belongs = own["for"].as_str().unwrap_or_default();
        let leaving = gone.and_then(|gone| self.revoke(belongs, client_of(&own), gone));
        self.store.drop_aside(SECRETS)?;
        Ok(leaving)
    }

    /// Whether any could be taken away now, as far as can be known before.
    pub fn can_take(&self) -> Result<(), Not> {
        let _files = lock(&self.files);
        self.stored()?;
        self.keys()?;
        Ok(())
    }

    /// Takes away all that is connected to a package, with its keys. It can be put back, when the package couldn't go after all.
    pub fn take_of(&self, package: &str) -> Result<Taken, Not> {
        let mut read = lock(&self.files);
        let is_its = |c: &Value| {
            let belongs = c["for"].as_str().and_then(|b| b.split_once('/'));
            belongs.is_some_and(|(own, _)| own == package)
        };
        let all = self.stored()?;
        let ids = all.iter().filter(|c| is_its(c));
        let ids = ids.filter_map(|c| c["id"].as_str().map(str::to_string));
        let ids: Vec<String> = ids.collect();
        let mut keys = self.keys()?;
        let taken = Taken {
            ids: ids.clone(),
            connections: RefCell::default(),
            keys: keys.old.clone(),
        };
        if ids.is_empty() {
            return Ok(taken);
        }
        ids.iter().for_each(|id| keys.new.keep_only(id, &[]));
        let change = |all: &mut Vec<Value>| {
            let (own, others) = std::mem::take(all).into_iter().partition(is_its);
            (*all, *taken.connections.borrow_mut()) = (others, own);
        };
        self.write(&mut read, &ids[0], &keys, &change)?;
        if read.is_none() {
            // They can't be read again right now, and none of these is there any more.
            let known = Arc::clone(&lock(&self.known));
            let stay = known.iter().filter(|c| !ids.contains(&c.id));
            self.put(stay.cloned().collect());
        }
        Ok(taken)
    }

    /// Puts it back.
    pub fn put_back(&self, taken: &Taken) -> Result<(), Not> {
        let Some(first) = taken.ids.first() else {
            return Ok(());
        };
        let mut read = lock(&self.files);
        let mut keys = self.keys()?;
        taken
            .ids
            .iter()
            .for_each(|id| keys.new.take_from(&taken.keys, id));
        let change = |all: &mut Vec<Value>| all.extend(taken.connections.borrow().iter().cloned());
        Ok(self.write(&mut read, first, &keys, &change)?)
    }

    /// It is gone for good: also what was put aside and can have its keys.
    pub fn let_go_of(&self, taken: &Taken) {
        if !taken.ids.is_empty() {
            let _ = self.store.drop_aside(SECRETS);
        }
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

    fn is_there(&self, id: &str) -> Result<Value, Not> {
        let mut all = self.stored()?.into_iter();
        all.find(|c| c["id"] == id).ok_or(Not::Missing)
    }

    /// What was typed as a connection to try, with the source it is for. What wasn't typed again is what is kept for the one it says it
    /// is, when that may go to this address.
    pub fn typed(&self, typed: Typed) -> Result<(String, Connection), Not> {
        let kind = self.kinds().of(&typed.belongs).ok_or(Not::Missing)?;
        let id = typed.id.clone();
        let good = typed.check(&kind).map_err(Not::Typed)?;
        let (mut address, mut secrets) = (good.address, good.secrets);
        let mut certificate = good.certificate;
        if let Some(id) = &id {
            let _files = lock(&self.files);
            let all = self.stored()?;
            let mut all = all.iter();
            let own = all.find(|c| c["id"] == id.as_str() && c["for"] == kind.belongs.as_str());
            let own = own.ok_or(Not::Missing)?;
            let was = own["address"].as_str();
            address = address.or_else(|| was.map(str::to_string));
            if was.and_then(origin) == address.as_deref().and_then(origin) {
                let accepted = own["certificate"].as_str().map(str::to_string);
                certificate = certificate.or(accepted);
            }
            let sealed = Sealed::read(&self.store)?;
            let mut names = listed(own);
            names.retain(|name| kind.is_secret(name) && !secrets.contains_key(name));
            for name in names {
                let to = kind.place(&name, address.as_deref());
                let is_for = For {
                    belongs: &kind.belongs,
                    connection: id,
                    origin: &to.unwrap_or_default(),
                };
                let kept = sealed.open(is_for, &name);
                let kept = kept.ok_or_else(|| Not::Typed("Enter the key again.".into()))?;
                secrets.insert(name, kept);
            }
        }
        secrets.retain(|_, secret| !secret.expose().is_empty());
        if !kind
            .needs(&good.fields)
            .all(|name| secrets.contains_key(name))
        {
            return Err(Not::Typed("Enter the key or the link.".into()));
        }
        let to = address.as_deref();
        let mut ready = opened("try", &kind.title, to, certificate, good.fields, secrets);
        ready.origin = kind.origin(to);
        Ok((kind.belongs, ready))
    }
}

/// The user's own app that a saved connection is signed in with.
fn client_of(own: &Value) -> &str {
    own["fields"][CLIENT].as_str().unwrap_or_default()
}

/// Puts what was typed in a connection. A link that wasn't stays.
fn fill(connection: &mut Value, good: &Good, secrets: &[String]) {
    if let Some(address) = &good.address {
        connection["address"] = address.as_str().into();
    }
    if let Some(certificate) = &good.certificate {
        connection["certificate"] = certificate.as_str().into();
    }
    connection["fields"] = good.fields.clone().into();
    connection["secrets"] = secrets.into();
}

/// Seals those that were typed, each for where it goes: this address, or the service's own. Gives their names, without the empty ones.
fn seal(
    sealed: &mut Sealed,
    kind: &Kind,
    connection: &str,
    to: Option<&str>,
    typed: &BTreeMap<String, Secret>,
) -> Result<Vec<String>, Not> {
    let mut names = Vec::new();
    for (name, secret) in typed.iter().filter(|(_, s)| !s.expose().is_empty()) {
        let no_address = || Not::Typed("A key needs the address it is for.".into());
        let origin = kind.place(name, to).ok_or_else(no_address)?;
        let is_for = For {
            belongs: &kind.belongs,
            connection,
            origin: &origin,
        };
        sealed.put(is_for, name, secret)?;
        names.push(name.clone());
    }
    Ok(names)
}
