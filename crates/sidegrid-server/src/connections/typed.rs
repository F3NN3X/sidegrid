//! What somebody typed for a connection, held against what its kind asks for. What is said about it never has any of it in it.
use super::device;
use super::kinds::{Address, Kind, LINK};
use serde::Deserialize;
use serde_json::{Map, Value};
use sidegrid_sources::Secret;
use sidegrid_sources::asking::is_fingerprint;
use std::collections::BTreeMap;
use url::Url;

pub(super) const LONGEST: usize = 300;
const LONGEST_SECRET: usize = 4000;
const LONGEST_WORD: usize = 60;

/// As `WireTypedConnection` has it. No `Debug`: anything in it can be a key that was typed in the wrong place.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Typed {
    #[serde(rename = "for")]
    pub belongs: String,
    pub id: Option<String>,
    /// What it was changed from.
    pub version: Option<String>,
    title: Option<String>,
    address: Option<Secret>,
    /// The fingerprint of the server's own certificate that is accepted.
    certificate: Option<String>,
    #[serde(default)]
    fields: Map<String, Value>,
    #[serde(default)]
    secrets: BTreeMap<String, Secret>,
}

/// The same once it can be used.
pub struct Good {
    pub title: Option<String>,
    /// What is written of the address. None: it has none, or a link wasn't typed again.
    pub address: Option<String>,
    pub certificate: Option<String>,
    pub fields: Map<String, Value>,
    /// Those that were typed. An empty one is none any more.
    pub secrets: BTreeMap<String, Secret>,
}

/// How, to which host and to which port: what a secret is held to.
pub fn origin(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    let (host, port) = (url.host_str()?, url.port_or_known_default()?);
    Some(format!("{}://{host}:{port}", url.scheme()))
}

/// An address as it was typed or pasted, as what it means: a link to a calendar often starts with `webcal`, and OBS's with `ws`.
fn parsed(typed: &str) -> Result<Url, String> {
    let typed = typed.trim();
    let mut same = [("webcal://", "https://"), ("ws://", "http://")].iter();
    let other = same.find_map(|(from, to)| Some(format!("{to}{}", typed.strip_prefix(from)?)));
    let url = Url::parse(other.as_deref().unwrap_or(typed)).ok();
    let url = url.filter(|u| matches!(u.scheme(), "http" | "https") && u.host().is_some());
    url.ok_or_else(|| "The address has to start with http:// or https://.".into())
}

/// An address that is written in the file, so there can be no key in it.
fn plain(typed: &str) -> Result<String, String> {
    let url = parsed(typed)?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err("Remove the credentials before @ from the address.".into());
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err("Remove the query or fragment starting with ? or #.".into());
    }
    if !matches!(url.path(), "" | "/") {
        return Err("Only the address, such as http://192.168.1.20:4455".into());
    }
    let text = url.as_str();
    let text = text.strip_suffix('/').unwrap_or(text);
    if text.len() > LONGEST {
        return Err("The address is too long.".into());
    }
    Ok(text.to_string())
}

fn is_text(value: &str, longest: usize) -> bool {
    value.chars().count() <= longest && !value.chars().any(char::is_control)
}

fn fits(field: &Value, value: &Value) -> bool {
    match field["type"].as_str().unwrap_or_default() {
        "text" => value.as_str().is_some_and(|v| is_text(v, LONGEST)),
        "number" => value.as_f64().is_some_and(|v| {
            field["min"].as_f64().is_none_or(|min| v >= min)
                && field["max"].as_f64().is_none_or(|max| v <= max)
        }),
        "switch" => value.is_boolean(),
        "choice" => {
            let options = field["options"].as_array();
            options.is_some_and(|all| all.iter().any(|o| o["value"] == *value))
        }
        "words" => value.as_array().is_some_and(|all| {
            let most = field["max"].as_u64().unwrap_or(100);
            let is_word = |w: &Value| w.as_str().is_some_and(|w| is_text(w, LONGEST_WORD));
            all.len() as u64 <= most && all.iter().all(is_word)
        }),
        _ => false,
    }
}

/// Where a place is, as a search gives it.
fn is_where(name: &str, value: &Value) -> bool {
    let within = |most: f64| value.as_f64().is_some_and(|v| v.abs() <= most);
    match name {
        "latitude" => within(90.0),
        "longitude" => within(180.0),
        "timezone" => value.as_str().is_some_and(|v| is_text(v, LONGEST_WORD)),
        _ => false,
    }
}

impl Typed {
    /// What is at this address, with nothing typed but these fields.
    pub fn at(belongs: &str, address: &str, fields: Map<String, Value>) -> Self {
        Self {
            belongs: belongs.into(),
            id: None,
            version: None,
            title: None,
            address: Some(Secret::new(address)),
            certificate: None,
            fields,
            secrets: BTreeMap::new(),
        }
    }

    /// A secret that was typed, for who makes another one of it before it is kept.
    pub fn secret(&self, name: &str) -> Option<&Secret> {
        self.secrets.get(name).filter(|s| !s.expose().is_empty())
    }

    /// Whether the form says that there is none any more: what was kept can't be opened.
    pub fn has_emptied(&self, name: &str) -> bool {
        let secret = self.secrets.get(name);
        secret.is_some_and(|s| s.expose().trim().is_empty())
    }

    /// Takes one out, so that it is neither kept nor sent as what it isn't.
    pub fn take_secret(&mut self, name: &str) -> Option<Secret> {
        let secret = self.secrets.remove(name);
        secret.filter(|s| !s.expose().trim().is_empty())
    }

    /// The address as it was typed.
    pub fn address(&self) -> &str {
        self.address.as_ref().map_or("", Secret::expose)
    }

    /// People leave out how, and Rust Panel answers by http.
    pub fn by_http(&mut self) {
        let typed = self.address().trim();
        if !typed.is_empty() && !typed.contains("://") {
            self.address = Some(Secret::new(format!("http://{typed}")));
        }
    }

    pub fn put_secret(&mut self, name: &str, secret: Secret) {
        self.secrets.insert(name.into(), secret);
    }

    pub fn check(self, kind: &Kind) -> Result<Good, String> {
        let title = self.title.map(|t| t.trim().to_string());
        let title = title.filter(|t| !t.is_empty());
        if title.as_ref().is_some_and(|t| !is_text(t, LONGEST_WORD)) {
            return Err("The name is too long.".into());
        }
        let mut secrets = self.secrets;
        let is_known = |name: &String| name != LINK && kind.is_secret(name);
        if !secrets.keys().all(is_known) {
            return Err("This connection doesn't use a key. Remove the key.".into());
        }
        let typed = self.address.filter(|a| !a.expose().trim().is_empty());
        let address = match (&kind.address, typed) {
            (Address::None | Address::Link | Address::Fixed(_), None) => None,
            (Address::None | Address::Fixed(_), Some(_)) => {
                return Err("This has no address.".into());
            }
            (Address::Yours, None) => return Err("Enter an address.".into()),
            (Address::Yours, Some(typed)) if kind.device => Some(device::address(typed.expose())?),
            (Address::Yours, Some(typed)) => Some(plain(typed.expose())?),
            (Address::Link, Some(typed)) => {
                let url = parsed(typed.expose())?;
                secrets.insert(LINK.into(), Secret::new(url.as_str()));
                Some(url.origin().ascii_serialization())
            }
        };
        if !secrets
            .values()
            .all(|s| is_text(s.expose(), LONGEST_SECRET))
        {
            return Err("Use a shorter key without line breaks.".into());
        }
        // Only by https is there one, and only to a server of the user's own.
        let is_secure = kind.plugin && address.as_ref().is_some_and(|a| a.starts_with("https:"));
        let certificate = self.certificate;
        if certificate
            .as_ref()
            .is_some_and(|c| !(is_secure && is_fingerprint(c)))
        {
            return Err("Can't trust this certificate. Verify it on the server.".into());
        }
        let fields = fields(kind, self.fields)?;
        if kind.device {
            device::check(&fields, |name| secrets.get(name))?;
        }
        Ok(Good {
            title,
            address,
            certificate,
            fields,
            secrets,
        })
    }
}

fn fields(kind: &Kind, mut typed: Map<String, Value>) -> Result<Map<String, Value>, String> {
    let title = |field: &Value| field["title"].as_str().unwrap_or_default().to_string();
    let plain = || kind.fields.iter().filter(|f| f["type"] != "secret");
    typed.retain(|_, v| !v.is_null() && v.as_str().is_none_or(|t| !t.trim().is_empty()));
    for (name, value) in &typed {
        if kind.is_searched() && is_where(name, value) {
            continue;
        }
        let Some(field) = plain().find(|f| f["id"] == name.as_str()) else {
            return Err("Unknown connection field. Check the settings.".into());
        };
        if !fits(field, value) {
            return Err(format!("\"{}\" can't be this.", title(field)));
        }
    }
    let has = |name: &str| typed.contains_key(name);
    if kind.is_searched() && !(has("latitude") && has("longitude")) {
        return Err("Search for the place, and choose it from the list.".into());
    }
    let mut needed = plain().filter(|f| f["required"] == true);
    match needed.find(|f| !f["id"].as_str().is_some_and(has)) {
        Some(field) => Err(format!("Fill in \"{}\".", title(field))),
        None => Ok(typed),
    }
}
