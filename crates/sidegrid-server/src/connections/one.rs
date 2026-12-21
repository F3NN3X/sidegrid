//! A saved connection, as its file has it and with its secrets opened: what the studio is told of it, and what its source is given.
use super::kinds::{self, Address, LINK};
use super::sealed::{For, Sealed};
use super::typed::origin;
use crate::store::disk;
use serde_json::{Map, Value, json};
use sidegrid_sources::{Connection, Secret, State};
use std::collections::BTreeMap;

/// What keeps a connection from being used.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lacks {
    /// A secret that is not there, or that doesn't open here.
    Key,
    Address,
    /// Nothing here knows what it belongs to.
    Kind,
}

#[derive(Clone, PartialEq)]
pub struct One {
    pub id: String,
    pub belongs: String,
    title: String,
    address: Option<String>,
    fields: Map<String, Value>,
    secrets: Vec<String>,
    off: bool,
    version: String,
    lacks: Option<Lacks>,
    /// What its source is given. None while it is off or lacks something.
    pub ready: Option<Connection>,
}

fn text(connection: &Value, key: &str) -> String {
    let text = connection[key].as_str();
    text.unwrap_or_default().to_string()
}

/// The secrets a connection has, by its list.
pub fn listed(connection: &Value) -> Vec<String> {
    let all = connection["secrets"].as_array().into_iter().flatten();
    all.filter_map(|s| s.as_str().map(str::to_string)).collect()
}

/// Another one each time what was typed for it is, also when that is only a key. Turned off or on it stays the same.
pub fn version(connection: &Value, sealed: &Sealed) -> String {
    let mut own = connection.clone();
    if let Some(own) = own.as_object_mut() {
        own.remove("off");
    }
    let id = connection["id"].as_str().unwrap_or_default();
    let all = json!([own, sealed.of(id).collect::<Vec<_>>()]);
    disk::version(all.to_string().as_bytes())
}

/// As a source gets it: of a private link, the whole of it is the address.
pub fn opened(
    id: &str,
    title: &str,
    address: Option<&str>,
    fields: Map<String, Value>,
    mut secrets: BTreeMap<String, Secret>,
) -> Connection {
    let link = secrets.remove(LINK);
    let mut ready = Connection::new(id, title);
    ready.address = link.or_else(|| address.map(Secret::new));
    ready.fields = fields;
    ready.secrets = secrets;
    ready
}

impl One {
    /// `saved` is the connection as the store gives it: with what may be a secret taken out. That is never used, whoever wrote it.
    pub fn open(saved: &Value, sealed: &Sealed) -> Self {
        let mut one = Self {
            id: text(saved, "id"),
            belongs: text(saved, "for"),
            title: text(saved, "title"),
            address: saved["address"].as_str().map(str::to_string),
            fields: saved["fields"].as_object().cloned().unwrap_or_default(),
            secrets: listed(saved),
            off: saved["off"] == true,
            version: version(saved, sealed),
            lacks: None,
            ready: None,
        };
        one.fields.retain(|_, value| !value.is_object());
        match one.secrets(sealed) {
            Err(lacks) => one.lacks = Some(lacks),
            Ok(_) if one.off => {}
            Ok(secrets) => {
                let (address, fields) = (one.address.as_deref(), one.fields.clone());
                one.ready = Some(opened(&one.id, &one.title, address, fields, secrets));
            }
        }
        one
    }

    fn secrets(&self, sealed: &Sealed) -> Result<BTreeMap<String, Secret>, Lacks> {
        let kind = kinds::of(&self.belongs).ok_or(Lacks::Kind)?;
        if kind.address == Address::Yours && self.address.is_none() {
            return Err(Lacks::Address);
        }
        if kind
            .needs()
            .any(|name| !self.secrets.iter().any(|s| s == name))
        {
            return Err(Lacks::Key);
        }
        if self.secrets.is_empty() {
            return Ok(BTreeMap::new());
        }
        let origin = self.address.as_deref().and_then(origin);
        let origin = origin.ok_or(Lacks::Address)?;
        let is_for = For {
            belongs: &self.belongs,
            connection: &self.id,
            origin: &origin,
        };
        let open = |name: &String| Some((name.clone(), sealed.open(is_for, name)?));
        let all: Option<_> = self.secrets.iter().map(open).collect();
        all.ok_or(Lacks::Key)
    }

    /// As `WireConnection` has it. `state` is what its source said of it last.
    pub fn told(&self, state: Option<State>) -> Value {
        let is_link = kinds::of(&self.belongs).is_some_and(|k| k.address == Address::Link);
        let (state, say) = match (self.lacks, state) {
            _ if self.off => ("off", None),
            (Some(Lacks::Key), _) if is_link => ("key", Some("Paste the link again.".to_string())),
            (Some(Lacks::Key), _) => ("key", Some("Enter the key again.".to_string())),
            (Some(Lacks::Address), _) => ("key", Some("Enter the address again.".to_string())),
            (Some(Lacks::Kind), _) => ("wrong", Some("What it belongs to isn't here.".to_string())),
            (None, None | Some(State::Waiting)) => ("waiting", None),
            (None, Some(State::Ok { note })) => ("ok", note),
            (None, Some(State::Stopped { say, .. })) => ("wrong", Some(say)),
        };
        let mut told = json!({
            "id": self.id, "title": self.title, "for": self.belongs, "version": self.version,
            "fields": self.fields, "secrets": self.secrets, "state": state,
        });
        if let Some(address) = &self.address {
            told["address"] = address.as_str().into();
        }
        if let Some(say) = say {
            told["say"] = say.into();
        }
        told
    }
}
