//! What can be connected: the sources of Sidegrid's own that say in their source.json what they need, and the plugins that are installed.
use super::device;
use super::tokens::TOKENS;
use super::typed::origin;
use serde_json::{Map, Value, json};
use sidegrid_formats::installed::Brought;
use sidegrid_formats::{embedded_sources, is_device};
use sidegrid_sources::accounts::goes_to;
use sidegrid_sources::deck::KEY;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The field a private link is sealed under.
pub const LINK: &str = "address";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Address {
    /// It has none.
    None,
    /// The user types where it is: how, the host and the port. Never a secret: it is written in the file and shown. So there is nothing
    /// behind it, because a path can hold a key. One that does is a secret field, or a [`Address::Link`].
    Yours,
    /// A private link, which is a secret itself.
    Link,
    /// The plugin says where it is, and the user can't say otherwise.
    Fixed(String),
}

/// How the user signs in: on the service's own page, or in its program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignIn {
    /// With a code that is typed in there. It gives tokens.
    Code,
    /// The page sends the browser back. It gives tokens.
    Browser,
    /// The same, and it says only who the user is.
    Account,
    /// A program on this PC asks the user, and there is no page. It gives tokens.
    Program,
}

pub struct Kind {
    /// A source of Sidegrid's own, or a package and which of its plugin's kinds.
    pub belongs: String,
    pub title: String,
    pub address: Address,
    /// It is one of several places that a source is read for.
    pub place: bool,
    /// There is never more than one.
    pub one: bool,
    /// It has virtual decks, and a key that nobody types: it is made here.
    pub decks: bool,
    /// None: there is nothing to sign in to.
    pub sign_in: Option<SignIn>,
    pub fields: Vec<Value>,
    /// It is what a plugin connects to.
    pub plugin: bool,
    /// A device that speaks SNMP, so the app asks for what signs in itself.
    pub device: bool,
    /// Where the source says it, and the source.
    from: Value,
    source: Option<&'static Value>,
}

fn text(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().to_string()
}

fn read(id: &str, source: &'static Value) -> Option<Kind> {
    let connection = source.get("connection");
    let from = connection.or_else(|| source.get("places"))?;
    Some(Kind {
        belongs: id.to_string(),
        title: text(from, "title"),
        address: match text(from, "address").as_str() {
            "yours" => Address::Yours,
            "link" => Address::Link,
            _ => Address::None,
        },
        place: connection.is_none(),
        one: from["one"] == true,
        decks: from["decks"] == true,
        sign_in: match text(from, "signIn").as_str() {
            "code" => Some(SignIn::Code),
            "browser" => Some(SignIn::Browser),
            "account" => Some(SignIn::Account),
            "program" => Some(SignIn::Program),
            _ => None,
        },
        fields: from["fields"].as_array().cloned().unwrap_or_default(),
        plugin: false,
        device: false,
        from: from.clone(),
        source: Some(source),
    })
}

/// The same of a plugin, as its plugin.json has it.
fn read_plugin(package: &str, from: &Value) -> Kind {
    let address = text(from, "address");
    let device = is_device(from);
    let mut fields = if device { device::fields() } else { Vec::new() };
    fields.extend(from["fields"].as_array().cloned().unwrap_or_default());
    Kind {
        belongs: format!("{package}/{}", text(from, "id")),
        title: text(from, "title"),
        address: match address.as_str() {
            "yours" => Address::Yours,
            _ => Address::Fixed(address),
        },
        place: false,
        one: false,
        decks: false,
        sign_in: None,
        fields,
        plugin: true,
        device,
        from: from.clone(),
        source: None,
    }
}

/// The kind of one of Sidegrid's own sources.
pub fn own(belongs: &str) -> Option<Kind> {
    let mut all = embedded_sources().iter();
    all.find_map(|(id, source)| read(id, source).filter(|_| id == belongs))
}

/// The plugins that can be used now, by the id of their package.
pub type Plugins = BTreeMap<String, Arc<Brought>>;

/// Everything that can be connected, as it is at one moment.
#[derive(Clone, Default)]
pub struct Kinds(pub Arc<Plugins>);

impl Kinds {
    pub fn all(&self) -> impl Iterator<Item = Kind> {
        let own = embedded_sources().iter();
        let own = own.filter_map(|(id, source)| read(id, source));
        let plugins = self.0.iter().flat_map(|(package, brought)| {
            let all = brought.plugin["connections"].as_array();
            all.into_iter()
                .flatten()
                .map(|from| read_plugin(package, from))
        });
        own.chain(plugins)
    }

    pub fn of(&self, belongs: &str) -> Option<Kind> {
        let Some((package, kind)) = belongs.split_once('/') else {
            return own(belongs);
        };
        let all = self.0.get(package)?.plugin["connections"].as_array()?;
        let from = all.iter().find(|from| from["id"] == kind)?;
        Some(read_plugin(package, from))
    }
}

impl Kind {
    /// How, to which host and to which port a secret goes: a service's own, wherever that one is, or where the connection leads.
    pub fn place(&self, secret: &str, address: Option<&str>) -> Option<String> {
        match &self.address {
            Address::Fixed(to) => origin(to),
            _ if self.plugin => address.and_then(origin),
            _ => goes_to(&self.belongs, secret).or(address).and_then(origin),
        }
    }

    /// The same for all the secrets of a plugin's connection: they go to one place. None for a source of Sidegrid's own.
    pub fn origin(&self, address: Option<&str>) -> Option<String> {
        self.plugin.then(|| self.place("", address)).flatten()
    }

    /// The part of its name that a connection can go by when it has none.
    pub fn short(&self) -> &str {
        self.belongs
            .rsplit_once('/')
            .map_or(&self.belongs, |(_, kind)| kind)
    }

    /// Whether signing in gives tokens. They are kept like a secret, but nobody types them.
    pub fn has_tokens(&self) -> bool {
        matches!(
            self.sign_in,
            Some(SignIn::Code | SignIn::Browser | SignIn::Program)
        )
    }

    fn is_token(&self, name: &str) -> bool {
        self.has_tokens() && TOKENS.contains(&name)
    }

    /// Whether a connection of this kind can have this secret, typed, made here or from a sign-in.
    pub fn keeps(&self, name: &str) -> bool {
        self.is_secret(name) || self.is_token(name) || (self.decks && name == KEY)
    }

    pub fn is_secret(&self, field: &str) -> bool {
        let mut all = self.fields.iter();
        (self.address == Address::Link && field == LINK)
            || all.any(|f| f["id"] == field && f["type"] == "secret")
    }

    /// The secrets it can't do without, with these fields filled in.
    pub fn needs(&self, fields: &Map<String, Value>) -> impl Iterator<Item = &str> {
        let device = if self.device {
            device::needs(fields)
        } else {
            Vec::new()
        };
        let link = (self.address == Address::Link).then_some(LINK);
        let all = self.fields.iter();
        let needed = all.filter(|f| f["type"] == "secret" && f["required"] == true);
        let made = self.decks.then_some(KEY);
        link.into_iter()
            .chain(made)
            .chain(device)
            .chain(needed.filter_map(|f| f["id"].as_str()))
    }

    /// Whether it is a place on the map, found by its name: it has the field that the name goes in.
    pub fn is_searched(&self) -> bool {
        self.place && self.fields.iter().any(|f| f["id"] == "place")
    }

    /// Whether a value of the source has this word where a place has its id.
    pub fn is_value(&self, id: &str) -> bool {
        let name = format!("{}.{id}", self.belongs);
        let values = self.source.map(|source| &source["values"]);
        self.place && values.is_some_and(|values| values.get(&name).is_some())
    }

    /// As `WireConnectionKind` has it.
    pub fn told(&self) -> Value {
        let mut told: Map<String, Value> = self.from.as_object().cloned().unwrap_or_default();
        told.insert("for".into(), self.belongs.as_str().into());
        told.entry("fields").or_insert_with(|| json!([]));
        if self.is_searched() {
            told.insert("place".into(), true.into());
        }
        if self.plugin {
            // How it signs in is the server's to know.
            for key in ["id", "auth", "rate", "speaks"] {
                told.remove(key);
            }
        }
        if self.device {
            told.insert("fields".into(), self.fields.clone().into());
            told.insert("onlyWith".into(), device::only_with());
        }
        if let Address::Fixed(to) = &self.address {
            told.remove("address");
            told.insert("to".into(), to.as_str().into());
        }
        Value::Object(told)
    }
}
