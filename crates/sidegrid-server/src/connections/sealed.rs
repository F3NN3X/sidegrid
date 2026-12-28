//! `state/secrets.json`: every secret, sealed. The seal holds what it is for: which connection, which field, and how, to which host and
//! which port it may go. One that was moved to another place in the file, or whose connection leads elsewhere by now, doesn't open.
use crate::store::{Refused, SECRETS, Store, disk};
use serde::{Deserialize, Serialize};
use sidegrid_agent::win;
use sidegrid_sources::Secret;

const FILE: &str = "secrets.json";
/// Far more than anybody has. A larger file is none of ours.
const LARGEST: usize = 8 * 1024 * 1024;

/// What a secret is for. All of it has to be the same for the seal to open.
#[derive(Clone, Copy)]
pub struct For<'a> {
    /// What the connection belongs to: a source, or a package and its kind.
    pub belongs: &'a str,
    pub connection: &'a str,
    /// How, to which host and which port.
    pub origin: &'a str,
}

impl For<'_> {
    fn text(&self, field: &str) -> String {
        // None of them has a line break in it, so no two are written the same.
        let (belongs, connection, origin) = (self.belongs, self.connection, self.origin);
        format!("sidegrid secret 1\n{belongs}\n{connection}\n{field}\n{origin}")
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Entry {
    connection: String,
    field: String,
    sealed: String,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Sealed {
    format: u32,
    secrets: Vec<Entry>,
}

fn bytes(hex: &str) -> Option<Vec<u8>> {
    let digits = hex.chars().map(|c| Some(c.to_digit(16)? as u8));
    let digits = digits.collect::<Option<Vec<u8>>>();
    let digits = digits.filter(|d| d.len().is_multiple_of(2))?;
    let (pairs, _) = digits.as_chunks::<2>();
    Some(pairs.iter().map(|[high, low]| high << 4 | low).collect())
}

impl Sealed {
    fn none() -> Self {
        Self {
            format: 1,
            secrets: Vec::new(),
        }
    }

    /// What is in the file. One that can't be used is put aside, and then every key has to be entered again.
    pub fn read(store: &Store) -> Result<Self, Refused> {
        let file = store.root().join(SECRETS);
        let is_large = std::fs::symlink_metadata(&file).is_ok_and(|m| m.len() > LARGEST as u64);
        let usable = if is_large {
            Some(None)
        } else {
            store.own_file(FILE)?.map(|found| {
                let found = serde_json::from_slice::<Self>(&found).ok();
                found.filter(|found| found.format == 1)
            })
        };
        if matches!(usable, Some(None)) {
            let aside = store.put_aside(&file, "It can't be read.", 3);
            aside.map_err(|e| Refused::Failed(e.to_string()))?;
        }
        Ok(usable.flatten().unwrap_or_else(Self::none))
    }

    pub fn write(&self, store: &Store) -> Result<(), Refused> {
        let json = serde_json::to_vec(self).map_err(|e| Refused::Failed(e.to_string()))?;
        if json.len() > LARGEST {
            // It would be put aside the next time, with all that is in it.
            return Err(Refused::Failed(
                "Key storage full. Remove unused connections.".into(),
            ));
        }
        store.write_own_file(FILE, &json)
    }

    /// None when there is none, or when it was sealed for something else, by another user or on another PC.
    pub fn open(&self, is_for: For, field: &str) -> Option<Secret> {
        let mut all = self.secrets.iter();
        let entry = all.find(|e| e.connection == is_for.connection && e.field == field)?;
        let open = win::open(&bytes(&entry.sealed)?, is_for.text(field).as_bytes()).ok()?;
        String::from_utf8(open).ok().map(Secret::new)
    }

    /// What a connection has, still sealed: each field with what is in it.
    pub fn of(&self, connection: &str) -> impl Iterator<Item = (&str, &str)> {
        let own = self
            .secrets
            .iter()
            .filter(move |e| e.connection == connection);
        own.map(|e| (e.field.as_str(), e.sealed.as_str()))
    }

    /// Takes away these fields of a connection.
    pub fn drop(&mut self, connection: &str, fields: &[&str]) {
        self.secrets
            .retain(|e| e.connection != connection || !fields.contains(&e.field.as_str()));
    }

    /// Takes away what a connection has, but for these fields.
    pub fn keep_only(&mut self, connection: &str, fields: &[&String]) {
        self.secrets
            .retain(|e| e.connection != connection || fields.contains(&&e.field));
    }

    /// Takes over what a connection had in another file.
    pub fn take_from(&mut self, other: &Self, connection: &str) {
        self.keep_only(connection, &[]);
        let own = other.secrets.iter().filter(|e| e.connection == connection);
        self.secrets.extend(own.cloned());
    }

    /// Puts one in the place of what the connection had for this field.
    pub fn put(&mut self, is_for: For, field: &str, secret: &Secret) -> Result<(), Refused> {
        let sealed = win::seal(secret.expose().as_bytes(), is_for.text(field).as_bytes());
        let sealed = sealed.map_err(|e| {
            let number = e.raw_os_error().unwrap_or_default();
            Refused::Failed(format!(
                "Windows couldn't encrypt the key ({number}). Try again in your Windows account."
            ))
        })?;
        self.secrets
            .retain(|e| e.connection != is_for.connection || e.field != field);
        self.secrets.push(Entry {
            connection: is_for.connection.to_string(),
            field: field.to_string(),
            sealed: disk::hex(&sealed),
        });
        Ok(())
    }
}

#[test]
fn it_opens_only_for_what_it_was_sealed_for() {
    let home = For {
        belongs: "obs",
        connection: "obs",
        origin: "http://10.0.0.1:4455",
    };
    let mut sealed = Sealed::none();
    let secret = Secret::new("hunter2 é");
    sealed.put(home, "password", &secret).expect("sealed");
    assert!(sealed.open(home, "password") == Some(secret));
    let elsewhere = For {
        origin: "http://10.0.0.2:4455",
        ..home
    };
    let package = For {
        belongs: "acme.obs/obs",
        ..home
    };
    assert!(sealed.open(elsewhere, "password").is_none());
    assert!(sealed.open(package, "password").is_none());
    // Moved to another place in the file.
    for (connection, field) in [("nas", "password"), ("obs", "token")] {
        sealed.secrets[0].connection = connection.into();
        sealed.secrets[0].field = field.into();
        let moved = For { connection, ..home };
        assert!(sealed.open(moved, field).is_none(), "{connection} {field}");
    }
}
