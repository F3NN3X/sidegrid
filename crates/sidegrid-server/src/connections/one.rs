//! A saved connection, as its file has it and with its secrets opened: what the studio is told of it, and what its source is given.
use super::flow::Doing;
use super::kinds::{self, Address, Kinds, LINK, SignIn};
use super::sealed::{For, Sealed};
use super::tokens::TOKENS;
use crate::store::disk;
use serde_json::{Map, Value, json};
use sidegrid_sources::accounts::steam::ACCOUNT;
use sidegrid_sources::deck::{DECKS, FORGOTTEN};
use sidegrid_sources::{Connection, NOT_RUNNING, Secret, State, other_pcs};
use std::collections::BTreeMap;

/// What keeps a connection from being used.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lacks {
    /// A secret that is not there, or that doesn't open here.
    Key,
    Address,
    /// Nobody signed in yet.
    SignIn,
    /// Somebody did, and it is over.
    SignInAgain,
    /// Who the user is, which a sign-in can say too.
    Account,
    /// Nothing here knows what it belongs to.
    Kind,
}

#[derive(Clone, PartialEq)]
pub struct One {
    pub id: String,
    pub belongs: String,
    title: String,
    pub address: Option<String>,
    certificate: Option<String>,
    fields: Map<String, Value>,
    secrets: Vec<String>,
    off: bool,
    version: String,
    lacks: Option<Lacks>,
    /// What it is with what was typed for it, also when nobody is signed in. For signing in.
    pub own: Option<Connection>,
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

/// Another one each time what was typed for it is, also when that is only a key. Turned off or on, or with other tokens or decks, it stays
/// the same.
pub fn version(connection: &Value, sealed: &Sealed) -> String {
    let mut own = connection.clone();
    let is_typed = |name: &str| !TOKENS.contains(&name);
    if let Some(own) = own.as_object_mut() {
        own.remove("off");
        if let Some(secrets) = own.get_mut("secrets").and_then(Value::as_array_mut) {
            secrets.retain(|name| name.as_str().is_none_or(is_typed));
        }
        if let Some(fields) = own.get_mut("fields").and_then(Value::as_object_mut) {
            fields.remove(DECKS);
            fields.remove(FORGOTTEN);
        }
    }
    let id = connection["id"].as_str().unwrap_or_default();
    let typed = sealed.of(id).filter(|(name, _)| is_typed(name));
    let all = json!([own, typed.map(|(_, sealed)| sealed).collect::<Vec<_>>()]);
    disk::version(all.to_string().as_bytes())
}

/// As a source gets it: of a private link, the whole of it is the address.
pub fn opened(
    id: &str,
    title: &str,
    address: Option<&str>,
    certificate: Option<String>,
    fields: Map<String, Value>,
    mut secrets: BTreeMap<String, Secret>,
) -> Connection {
    let link = secrets.remove(LINK);
    let mut ready = Connection::new(id, title);
    ready.address = link.or_else(|| address.map(Secret::new));
    ready.certificate = certificate;
    ready.fields = fields;
    ready.secrets = secrets;
    ready
}

impl One {
    /// `saved` is the connection as the store gives it: with what may be a secret taken out. That is never used, whoever wrote it.
    /// `is_in`: it has tokens.
    pub fn open(saved: &Value, sealed: &Sealed, is_in: bool, kinds: &Kinds) -> Self {
        let mut one = Self {
            id: text(saved, "id"),
            belongs: text(saved, "for"),
            title: text(saved, "title"),
            address: saved["address"].as_str().map(str::to_string),
            certificate: saved["certificate"].as_str().map(str::to_string),
            fields: saved["fields"].as_object().cloned().unwrap_or_default(),
            secrets: listed(saved),
            off: saved["off"] == true,
            version: version(saved, sealed),
            lacks: None,
            own: None,
            ready: None,
        };
        one.fields.retain(|_, value| !value.is_object());
        match one.secrets(sealed, kinds) {
            Err(lacks) => one.lacks = Some(lacks),
            Ok(secrets) => {
                let (address, fields) = (one.address.as_deref(), one.fields.clone());
                let certificate = one.certificate.clone();
                let mut own = opened(&one.id, &one.title, address, certificate, fields, secrets);
                own.origin = kinds.of(&one.belongs).and_then(|kind| kind.origin(address));
                one.own = Some(own);
                one.lacks = one.lacks_sign_in(is_in);
            }
        }
        if one.lacks.is_none() && !one.off {
            one.ready = one.own.clone();
        }
        one
    }

    /// It stays as it is, and nobody is given it until it was opened again.
    pub fn closed(self) -> Self {
        Self {
            own: None,
            ready: None,
            ..self
        }
    }

    /// What was typed in a field that is a text.
    pub fn field(&self, name: &str) -> String {
        let text = self.fields.get(name).and_then(Value::as_str);
        text.unwrap_or_default().to_string()
    }

    fn lacks_sign_in(&self, is_in: bool) -> Option<Lacks> {
        let kind = kinds::own(&self.belongs)?;
        let was_in = || self.secrets.iter().any(|s| TOKENS.contains(&s.as_str()));
        match kind.sign_in? {
            SignIn::Account => (!self.fields.contains_key(ACCOUNT)).then_some(Lacks::Account),
            _ if is_in => None,
            _ if was_in() => Some(Lacks::SignInAgain),
            _ => Some(Lacks::SignIn),
        }
    }

    /// What was typed, opened.
    fn secrets(&self, sealed: &Sealed, kinds: &Kinds) -> Result<BTreeMap<String, Secret>, Lacks> {
        let kind = kinds.of(&self.belongs).ok_or(Lacks::Kind)?;
        if kind.address == Address::Yours && self.address.is_none() {
            return Err(Lacks::Address);
        }
        if kind
            .needs(&self.fields)
            .any(|name| !self.secrets.iter().any(|s| s == name))
        {
            return Err(Lacks::Key);
        }
        let open = |name: &String| {
            let origin = kind.place(name, self.address.as_deref());
            let is_for = For {
                belongs: &self.belongs,
                connection: &self.id,
                origin: &origin.ok_or(Lacks::Address)?,
            };
            let secret = sealed.open(is_for, name).ok_or(Lacks::Key)?;
            Ok((name.clone(), secret))
        };
        let typed = self.secrets.iter();
        let typed = typed.filter(|name| !(kind.has_tokens() && TOKENS.contains(&name.as_str())));
        // What a plugin doesn't call a secret any more is still none of its business.
        let typed = typed.filter(|name| !kind.plugin || kind.is_secret(name));
        typed.map(open).collect()
    }

    /// As `WireConnection` has it. `state` is what its source said of it last, and `doing` how signing in goes. `shows`: the
    /// fingerprint of a certificate that nobody accepted yet.
    pub fn told(
        &self,
        state: Option<State>,
        doing: Option<Doing>,
        shows: Option<&String>,
    ) -> Value {
        let kind = kinds::own(&self.belongs);
        let is_link = kind.as_ref().is_some_and(|k| k.address == Address::Link);
        let is_made = kind.is_some_and(|k| k.decks);
        let is_away = self.lacks.is_none()
            && !self.off
            && matches!(&state, Some(State::Stopped { code, .. }) if code == NOT_RUNNING);
        let (state, say) = match (self.lacks, state) {
            _ if self.off => ("off", None),
            (Some(Lacks::Key), _) if is_link => ("key", Some("Paste the link again.".to_string())),
            (Some(Lacks::Key), _) if is_made => {
                let say = "Pairing unavailable on this PC. Select Pair to reconnect.";
                ("key", Some(say.to_string()))
            }
            (Some(Lacks::Key), _) if self.belongs == other_pcs::ID => {
                let say = "Get a new code in Rust Panel on that PC, and enter it here.";
                ("key", Some(say.to_string()))
            }
            (Some(Lacks::Key), _) => ("key", Some("Enter the key again.".to_string())),
            (Some(Lacks::Address), _) => ("key", Some("Enter the address again.".to_string())),
            (Some(Lacks::SignIn), _) => ("out", Some("Sign in.".to_string())),
            (Some(Lacks::SignInAgain), _) => ("out", Some("Sign in again.".to_string())),
            (Some(Lacks::Account), _) => {
                let say = "Sign in or enter your profile address.";
                ("out", Some(say.to_string()))
            }
            (Some(Lacks::Kind), _) => ("wrong", Some("What it belongs to isn't here.".to_string())),
            (None, None | Some(State::Waiting)) => ("waiting", None),
            (None, Some(State::Ok { note })) => ("ok", note),
            (None, Some(State::Stopped { say, .. })) => ("wrong", Some(say)),
        };
        let is_out = matches!(
            self.lacks,
            Some(Lacks::SignIn | Lacks::SignInAgain | Lacks::Account)
        );
        let say = match &doing {
            Some(Doing::Waits) => Some("Waiting for you to sign in.".to_string()),
            Some(Doing::Failed { why, .. }) if is_out => Some(why.clone()),
            // A new sign-in in place of one that is still good.
            Some(Doing::Failed { why, is_new: true }) if self.lacks.is_none() => {
                let still = format!("{why} You are still signed in as before.");
                Some(say.map_or(still.clone(), |say| format!("{say} {still}")))
            }
            _ => say,
        };
        let mut told = json!({
            "id": self.id, "title": self.title, "for": self.belongs, "version": self.version,
            "fields": self.fields, "secrets": self.secrets, "state": state,
        });
        if let Some(fields) = told["fields"].as_object_mut() {
            fields.remove(FORGOTTEN);
        }
        if let Some(address) = &self.address {
            told["address"] = address.as_str().into();
        }
        if let Some(certificate) = &self.certificate {
            told["certificate"] = certificate.as_str().into();
        }
        if let Some(shows) = shows {
            told["shows"] = shows.as_str().into();
        }
        if is_away {
            told["away"] = true.into();
        }
        if doing == Some(Doing::Waits) {
            told["signIn"] = true.into();
        }
        if let Some(say) = say {
            told["say"] = say.into();
        }
        told
    }
}
