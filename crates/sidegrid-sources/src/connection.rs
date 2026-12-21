//! What somebody saved for a source: a place for the weather, a calendar's address, the way into OBS. Nothing here can show a secret
//! by accident: a [`Secret`] prints as `…` in `Debug`, so no log line and no state made from one carries it.
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fmt;

/// A text that must not be shown: a password, a key, an address that holds one.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct Secret(String);

impl Secret {
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// The text itself, for the one place that sends it where it belongs.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("…")
    }
}

/// A saved connection of one source, with its secrets opened.
#[derive(Clone, PartialEq)]
pub struct Connection {
    pub id: String,
    pub title: String,
    /// A secret, because an address can hold a key (a calendar's private link does).
    pub address: Option<Secret>,
    /// How, to which host and which port its secrets may go. They were opened or typed for that, and whoever asks looks at it. None:
    /// nobody said, which is so for all but the plugins'.
    pub origin: Option<String>,
    /// The fingerprint of the server's own certificate that was accepted.
    pub certificate: Option<String>,
    /// What was filled in, without secrets.
    pub fields: Map<String, Value>,
    pub secrets: BTreeMap<String, Secret>,
    /// How often it was saved while the server runs. Saved again it is another one, also with the same in it: whoever saves wants it tried.
    pub saves: u64,
}

impl Connection {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            address: None,
            origin: None,
            certificate: None,
            fields: Map::new(),
            secrets: BTreeMap::new(),
            saves: 0,
        }
    }

    pub fn with_address(mut self, address: &str) -> Self {
        self.address = Some(Secret::new(address));
        self
    }

    pub fn with_field(mut self, name: &str, value: impl Into<Value>) -> Self {
        self.fields.insert(name.to_string(), value.into());
        self
    }

    pub fn with_secret(mut self, name: &str, value: &str) -> Self {
        self.secrets.insert(name.to_string(), Secret::new(value));
        self
    }

    pub(crate) fn text(&self, field: &str) -> Option<&str> {
        self.fields.get(field).and_then(Value::as_str)
    }

    pub(crate) fn number(&self, field: &str) -> Option<f64> {
        self.fields.get(field).and_then(Value::as_f64)
    }
}

impl fmt::Debug for Connection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Connection")
            .field("id", &self.id)
            .field("title", &self.title)
            .field("address", &self.address)
            .field("fields", &self.fields)
            // Which secrets there are, never what they say.
            .field("secrets", &self.secrets.keys().collect::<Vec<_>>())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_never_shows_a_secret_or_an_address() {
        let connection = Connection::new("a", "A")
            .with_address("https://example.test/private/key123")
            .with_secret("password", "hunter2");
        let shown = format!("{connection:?}");
        assert!(
            !shown.contains("hunter2") && !shown.contains("key123"),
            "{shown}"
        );
        assert!(shown.contains("password"));
    }
}
