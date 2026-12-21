//! What can be connected: the sources of Sidegrid's own that say in their source.json what they need.
use super::tokens::TOKENS;
use super::typed::origin;
use serde_json::{Map, Value, json};
use sidegrid_formats::embedded_sources;
use sidegrid_sources::accounts::goes_to;
use sidegrid_sources::deck::KEY;

/// The field a private link is sealed under.
pub const LINK: &str = "address";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Address {
    /// It has none.
    None,
    /// The user types where it is: how, the host and the port. Never a secret: it is written in the file and shown. So there is nothing
    /// behind it, because a path can hold a key. One that does is a secret field, or a [`Address::Link`].
    Yours,
    /// A private link, which is a secret itself.
    Link,
}

/// How the user signs in, on the service's own page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignIn {
    /// With a code that is typed in there. It gives tokens.
    Code,
    /// The page sends the browser back. It gives tokens.
    Browser,
    /// The same, and it says only who the user is.
    Account,
}

pub struct Kind {
    pub belongs: &'static str,
    pub title: &'static str,
    pub address: Address,
    /// It is a place, found by its name.
    pub place: bool,
    /// There is never more than one.
    pub one: bool,
    /// It has virtual decks, and a key that nobody types: it is made here.
    pub decks: bool,
    /// None: there is nothing to sign in to.
    pub sign_in: Option<SignIn>,
    pub fields: &'static [Value],
    /// Where the source says it, and the source.
    from: &'static Value,
    source: &'static Value,
}

fn text(value: &'static Value, key: &str) -> &'static str {
    value[key].as_str().unwrap_or_default()
}

fn read(id: &'static str, source: &'static Value) -> Option<Kind> {
    let connection = source.get("connection");
    let from = connection.or_else(|| source.get("places"))?;
    Some(Kind {
        belongs: id,
        title: text(from, "title"),
        address: match text(from, "address") {
            "yours" => Address::Yours,
            "link" => Address::Link,
            _ => Address::None,
        },
        place: connection.is_none(),
        one: from["one"] == true,
        decks: from["decks"] == true,
        sign_in: match text(from, "signIn") {
            "code" => Some(SignIn::Code),
            "browser" => Some(SignIn::Browser),
            "account" => Some(SignIn::Account),
            _ => None,
        },
        fields: from["fields"].as_array().map_or(&[], Vec::as_slice),
        from,
        source,
    })
}

pub fn all() -> impl Iterator<Item = Kind> {
    let all = embedded_sources().iter();
    all.filter_map(|(id, source)| read(id, source))
}

pub fn of(belongs: &str) -> Option<Kind> {
    all().find(|kind| kind.belongs == belongs)
}

/// How, to which host and to which port a secret goes: a service's own, wherever that one is, or where the connection leads.
pub fn place(belongs: &str, secret: &str, address: Option<&str>) -> Option<String> {
    goes_to(belongs, secret).or(address).and_then(origin)
}

impl Kind {
    /// Whether signing in gives tokens. They are kept like a secret, but nobody types them.
    pub fn has_tokens(&self) -> bool {
        matches!(self.sign_in, Some(SignIn::Code | SignIn::Browser))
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

    /// The secrets it can't do without.
    pub fn needs(&self) -> impl Iterator<Item = &'static str> + use<> {
        let link = (self.address == Address::Link).then_some(LINK);
        let all = self.fields.iter();
        let needed = all.filter(|f| f["type"] == "secret" && f["required"] == true);
        let made = self.decks.then_some(KEY);
        link.into_iter()
            .chain(made)
            .chain(needed.map(|f| text(f, "id")))
    }

    /// Whether a value of the source has this word where a place has its id.
    pub fn is_value(&self, id: &str) -> bool {
        let name = format!("{}.{id}", self.belongs);
        self.place && self.source["values"].get(&name).is_some()
    }

    /// As `WireConnectionKind` has it.
    pub fn told(&self) -> Value {
        let mut told: Map<String, Value> = self.from.as_object().cloned().unwrap_or_default();
        told.insert("for".into(), self.belongs.into());
        told.entry("fields").or_insert_with(|| json!([]));
        if self.place {
            told.insert("place".into(), true.into());
        }
        Value::Object(told)
    }
}
