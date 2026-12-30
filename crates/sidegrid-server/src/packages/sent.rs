//! What was sent to Themely from this PC: which thing of the user's became which package, and what everything in it is called there. Whoever has
//! the package has cards that say `acme.desk/load`, so a name never means something else later, whatever was added, moved or deleted here.
use crate::market::page;
use crate::store::{Refused, Store, disk};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sidegrid_formats::names::is_package;
use sidegrid_formats::types::Sent as Checked;
use std::collections::BTreeMap;
use std::path::Path;

/// From the data folder down.
pub const FILE: &str = "state/sent.json";
const FORMAT: u32 = 1;

/// By what each is called here: its name in the package. One that is gone here stays, so its name isn't given again.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Names {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub widgets: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub themes: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub screens: BTreeMap<String, String>,
}

/// The name that this has among these, or a new one that is like `wish`.
pub fn name(all: &mut BTreeMap<String, String>, own: &str, wish: &str) -> String {
    if let Some(name) = all.get(own) {
        return name.clone();
    }
    let is_taken = |name: &String| all.values().any(|other| other == name);
    let mut more = (2..).map(|n| format!("{wish}-{n}"));
    let mut name = wish.to_string();
    while is_taken(&name) {
        name = more.next().unwrap_or_default();
    }
    all.insert(own.to_string(), name.clone());
    name
}

/// The last version that was sent, and how it went as far as anybody knows here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Last {
    pub version: String,
    /// What Themely calls it.
    pub submission: String,
    /// In milliseconds since 1970.
    pub at: u64,
    /// As `WireSent` has it. What comes from a file can be any word.
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edit_url: Option<String>,
}

/// One package.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Own {
    /// `widgets mine/load`, `themes mine/blue` or `packages acme.box`.
    pub of: String,
    pub title: String,
    pub about: String,
    pub license: String,
    pub credits: Vec<String>,
    pub names: Names,
    /// None: it wasn't sent, or Themely took none yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last: Option<Last>,
    /// One that was sent, and nobody knows whether it arrived. It is written before it is sent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trying: Option<Last>,
    /// What it is of was deleted here, in this version. What is called the same now is another thing.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gone: Option<String>,
}

impl Own {
    /// The one that was sent last, whether it arrived or not.
    pub fn newest(&self) -> Option<&Last> {
        self.trying.as_ref().or(self.last.as_ref())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct List {
    format: u32,
    pub packages: BTreeMap<String, Own>,
}

impl Default for List {
    fn default() -> Self {
        Self {
            format: FORMAT,
            packages: BTreeMap::new(),
        }
    }
}

impl List {
    /// None when this is no such list. Addresses in it that aren't Themely's are left out: they are opened by a press.
    fn parse(json: &[u8]) -> Option<Self> {
        // Held to its format, and then read as what it is here.
        let _: Checked = serde_json::from_slice(json).ok()?;
        let mut list: Self = serde_json::from_slice(json).ok()?;
        let all = list.packages.values_mut();
        for last in all.flat_map(|own| own.last.iter_mut().chain(&mut own.trying)) {
            for address in [&mut last.product_url, &mut last.edit_url] {
                *address = address.take().and_then(|own| page(&own));
            }
        }
        let fits = list.format == FORMAT && list.packages.keys().all(|id| is_package(id));
        fits.then_some(list)
    }

    /// What this thing was sent as, and the newest when it was sent as several.
    pub fn of(&self, thing: &str) -> Option<(&String, &Own)> {
        let all = self.packages.iter().filter(|(_, own)| own.of == thing);
        all.max_by_key(|(_, own)| own.newest().map_or(0, |last| last.at))
    }
}

/// One that can't be read is an error and never an empty one: with other names in it a new version would do harm.
pub fn read(root: &Path) -> Result<List, Refused> {
    let found = disk::read(root, &root.join(FILE)).map_err(|e| disk::refused(&e))?;
    let Some(json) = found else {
        return Ok(List::default());
    };
    List::parse(&json).ok_or_else(|| {
        let say = "What was sent to Themely before can't be read (state/sent.json), so nothing can be sent: the widgets people have could turn into others. Put back a backup, or move that file away. Sidegrid then reads the names from Themely.";
        Refused::Unusable(say.into())
    })
}

/// Changes the list, one after the other.
pub fn change(store: &Store, change: impl FnOnce(&mut List)) -> Result<(), Refused> {
    store.alone(|root| rewrite(root, change))
}

fn rewrite(root: &Path, change: impl FnOnce(&mut List)) -> Result<(), Refused> {
    let old = read(root)?;
    let mut list = old.clone();
    change(&mut list);
    if list == old {
        return Ok(());
    }
    let json = serde_json::to_vec_pretty(&list).map_err(|e| Refused::Failed(e.to_string()))?;
    disk::write(root, &root.join(FILE), &json).map_err(|e| disk::refused(&e))
}

/// In the place of a version, for what went with everything else.
const REPLACED: &str = "replaced";

impl Own {
    /// Nobody can tell any more whether what is called the same here is the same thing. Of a package that lies in a folder its own file says it.
    fn is_replaced(&mut self) {
        if !self.of.starts_with("packages ") {
            self.gone.get_or_insert_with(|| REPLACED.into());
        }
    }
}

/// All that is the user's own is replaced now, by nothing or by what is in a backup: before the next version of anything that was sent, the
/// user is asked once whether it is that. Only for who holds the store to themselves.
pub fn all_replaced(root: &Path) -> Result<(), Refused> {
    let changed = rewrite(root, |list| {
        list.packages.values_mut().for_each(Own::is_replaced);
    });
    match changed {
        // With a list that can't be read nothing is sent.
        Err(Refused::Unusable(_)) => Ok(()),
        changed => changed,
    }
}

/// Something of the user's own was deleted, in this version. A new one can get its name, and is no next version of it.
pub fn deleted(store: &Store, thing: &str, version: &str) -> Result<(), Refused> {
    change(store, |list| {
        let all = list.packages.values_mut().filter(|own| own.of == thing);
        for own in all.filter(|own| own.gone.is_none()) {
            own.gone = Some(version.into());
        }
    })
}

/// It is there again, as it was in this version.
pub fn put_back(store: &Store, thing: &str, version: &str) -> Result<(), Refused> {
    change(store, |list| {
        let all = list.packages.values_mut().filter(|own| own.of == thing);
        for own in all.filter(|own| own.gone.as_deref() == Some(version)) {
            own.gone = None;
        }
    })
}

/// For a backup, which says it of itself: an earlier Sidegrid would refuse a file that it doesn't know. Null: there is nothing.
pub fn for_backup(root: &Path) -> Result<Value, Refused> {
    let list = read(root)?;
    Ok(match list.packages.is_empty() {
        true => Value::Null,
        false => json!(list),
    })
}

/// A backup was put back that had these. What is known here stays, and names that are only in the backup are added. A
/// list here that can't be used is put aside for the one of the backup.
pub fn from_backup(store: &Store, sent: &Value) -> Result<(), Refused> {
    let Some(backup) = List::parse(sent.to_string().as_bytes()) else {
        return Ok(());
    };
    let add = |list: &mut List| {
        for (id, mut own) in backup.packages {
            own.is_replaced();
            let Some(here) = list.packages.get_mut(&id) else {
                list.packages.insert(id, own);
                continue;
            };
            let both = [
                (&mut here.names.widgets, own.names.widgets),
                (&mut here.names.themes, own.names.themes),
                (&mut here.names.screens, own.names.screens),
            ];
            for (here, there) in both {
                for (own, name) in there {
                    if !here.values().any(|other| *other == name) {
                        here.entry(own).or_insert(name);
                    }
                }
            }
        }
    };
    store.alone(|root| {
        if let Err(Refused::Unusable(_)) = read(root) {
            let aside = store.put_aside(&root.join(FILE), "It can't be read.", 3);
            aside.map_err(|e| disk::refused(&e))?;
        }
        rewrite(root, add)
    })
}

#[test]
fn a_name_stays_and_is_never_given_again() {
    let mut all = BTreeMap::new();
    assert_eq!(name(&mut all, "mine/b", "load"), "load");
    assert_eq!(name(&mut all, "mine/a", "load"), "load-2");
    // Deleted or not, the next one is another.
    assert_eq!(name(&mut all, "mine/c", "load"), "load-3");
    assert_eq!(name(&mut all, "mine/b", "called something else"), "load");
}
