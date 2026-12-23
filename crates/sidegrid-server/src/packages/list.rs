//! The list of the packages that are installed, from which file, and what the user said yes to. It is the last thing that is written
//! when something is installed or removed, so what it says is what is so.
use super::vouched;
use crate::store::{Refused, Store, disk};
use serde_json::{Value, json};
use sidegrid_formats::installed::{INSTALLED, List, Record};
use sidegrid_formats::names::is_package;
use sidegrid_formats::{Access, Known};
use std::collections::BTreeMap;
use std::path::Path;

pub const BROKEN: &str =
    "The list of your packages can't be read, so none of them is used. Start with an empty list.";
const PUT_ASIDE: &str = "The list of your packages couldn't be read, so none of them is used. Install them again from their files.";
const LONGEST_TITLE: usize = 60;
/// A backup's list is somebody else's file.
const MOST_OF_A_BACKUP: usize = 2000;

/// What a package may do as `WireMay`, the most important first and each once: two connections to one address read the same.
pub fn sentences(all: &[Access]) -> Vec<Value> {
    let mut all: Vec<_> = all.iter().collect();
    all.sort_by_key(|access| access.rank());
    let mut said = Vec::new();
    for access in all {
        let told = access.told();
        if !said.contains(&told) {
            said.push(told);
        }
    }
    let one = |(say, more): (&str, Option<&str>)| match more {
        Some(more) => json!({ "say": say, "more": more }),
        None => json!({ "say": say }),
    };
    said.into_iter().map(one).collect()
}

/// What is in a package, as `WireInside`.
pub fn inside(known: &Known, has_plugin: bool) -> Value {
    let all = |of: &BTreeMap<String, Value>| -> Vec<Value> {
        let one = |(id, doc): (&String, &Value)| json!({ "id": id, "title": doc["title"].as_str().unwrap_or(id) });
        of.iter().map(one).collect()
    };
    json!({
        "plugin": has_plugin, "widgets": all(&known.widgets), "themes": all(&known.themes),
        "screens": all(&known.screens),
    })
}

/// The list as it is now. None when there is none yet. One that is there and can't be read now is an error, and never an empty one.
pub fn found(root: &Path) -> Result<Option<List>, Refused> {
    let found = disk::read(root, &root.join(INSTALLED)).map_err(|e| disk::refused(&e))?;
    let read = |bytes: Vec<u8>| {
        let list = List::parse(&bytes);
        list.ok_or_else(|| Refused::Unusable(BROKEN.into()))
    };
    found.map(read).transpose()
}

pub fn read(root: &Path) -> Result<List, Refused> {
    found(root).map(Option::unwrap_or_default)
}

/// Starts with an empty list when the one that is there can't be used: that is put aside, and the user is told. For who has the folder
/// alone.
pub fn start_over(store: &Store) -> Result<(), Refused> {
    match read(store.root()) {
        Err(Refused::Unusable(_)) => {
            let aside = store.put_aside(&store.root().join(INSTALLED), "It can't be read.", 3);
            aside.map_err(|e| disk::refused(&e))?;
            store.note("packages", Some(PUT_ASIDE));
            Ok(())
        }
        read => read.map(drop),
    }
}

pub fn write(root: &Path, list: &List) -> Result<(), Refused> {
    let json = serde_json::to_vec_pretty(list).map_err(|e| Refused::Failed(e.to_string()))?;
    disk::write(root, &root.join(INSTALLED), &json).map_err(|e| disk::refused(&e))
}

/// What a backup says of the packages: which there were, so a PC without them can say what is missing. What the user said yes to is not
/// in it, because another package can have the name there. What Themely said of one is: it is about that very file.
pub fn for_backup(root: &Path) -> Vec<Value> {
    let list = read(root).unwrap_or_default().packages.into_iter();
    let one = |(id, own): (String, Record)| {
        let mut told = json!({ "id": id, "title": own.title, "version": own.version });
        if let Some(word) = vouched::word(root, &id, &own) {
            told["word"] = word;
        }
        told
    };
    list.map(one).collect()
}

/// The packages a backup had, as they are kept on the list until they are installed.
pub fn from_backup(packages: &[Value]) -> impl Iterator<Item = (String, Record, Option<&Value>)> {
    packages.iter().take(MOST_OF_A_BACKUP).filter_map(|own| {
        let text = |key: &str| own[key].as_str().unwrap_or_default().to_string();
        let short = |key: &str| text(key).chars().take(LONGEST_TITLE).collect();
        let record = Record {
            title: short("title"),
            version: short("version"),
            author: String::new(),
            file: String::new(),
            folder: String::new(),
            installed: String::new(),
            agreed: Vec::new(),
            with: BTreeMap::new(),
        };
        let id = text("id");
        let word = vouched::from_backup(own);
        is_package(&id).then_some((id, record, word))
    })
}

#[test]
fn sign_ins_come_before_commands_and_a_command_goes_by_its_title() {
    let one = |id: &str, title: &str, detail: &str| Access {
        id: id.into(),
        title: title.into(),
        detail: detail.into(),
    };
    let all = [
        one("command:a#1", "Restart VM", "Sends POST api/restart."),
        one("host:b", "b", "Connects to b."),
        one("private:c", "C", "Can show: C."),
        one("server:d#1", "D", "Connects to the D you add."),
        one("code", "Its own code", "Runs its own code."),
    ];
    let want = json!([
        { "say": "Runs its own code." }, { "say": "Connects to the D you add." },
        { "say": "Restart VM", "more": "Sends POST api/restart." }, { "say": "Can show: C." },
        { "say": "Connects to b." }
    ]);
    assert_eq!(Value::Array(sentences(&all)), want);
}
