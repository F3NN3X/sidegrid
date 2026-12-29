//! A package that is put together here: from something of the user's own that they give away, or around a file that isn't one. It is only in
//! memory until it is checked, and is written, checked and packed as any folder of a package.
use super::Not;
use super::list::read;
use super::offer::setup;
use super::sent::Names;
use super::swap::PACKAGES;
use crate::store::{Refused, Store, disk};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use sidegrid_formats::names::{device, is_id, is_package};
use sidegrid_formats::{Known, Level, Report, check_with, packed};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Who has made what somebody was simply given: nobody can be found by it.
pub const SHARED: &str = "shared";
/// A stop in the middle leaves it here, and the next start takes it away.
const MADE: &str = "cache";
/// So much of a title is in the package's name, which can have 48 letters.
const LONGEST: usize = 36;
/// So many letters are in what a package says about itself.
const LONGEST_ABOUT: usize = 300;

/// By their places in the package. What is the user's own is still called `mine/` in them.
#[derive(Default)]
pub struct Wrapped {
    pub docs: BTreeMap<String, Value>,
    pub files: BTreeMap<String, Vec<u8>>,
    /// What the shared files are called that parts of it came from: those aren't by who gives this away.
    pub from: BTreeSet<String>,
    /// The fonts in it, each with whose it is and its licence.
    pub credits: BTreeSet<String>,
}

/// What a package says of itself.
#[derive(Clone)]
pub struct Cover {
    /// Its id. None: it gets one of its own, by what is in it.
    pub id: Option<String>,
    pub title: String,
    pub author: String,
    pub version: String,
    pub license: String,
    pub about: String,
    /// Besides those of the fonts in it.
    pub credits: Vec<String>,
    /// What everything in it was called the last time.
    pub names: Names,
}

impl Cover {
    /// Of something that is simply given to somebody.
    pub fn shared(title: &str, author: &str) -> Self {
        Self {
            id: None,
            title: title.into(),
            author: author.into(),
            version: "1.0.0".into(),
            license: "All rights reserved".into(),
            about: String::new(),
            credits: Vec::new(),
            names: Names::default(),
        }
    }
}

/// It is checked, and nothing in it is wrong.
pub struct Packed {
    pub id: String,
    pub bytes: Vec<u8>,
    pub manifest: Value,
    /// What else there is to say of it, and what it may do.
    pub report: Report,
}

/// A name for a folder or a package, from a title.
pub fn short(title: &str, otherwise: &str) -> String {
    let mut short = String::new();
    for c in title.to_lowercase().chars() {
        match c {
            'a'..='z' | '0'..='9' => short.push(c),
            _ if short.is_empty() || short.ends_with('-') => {}
            _ => short.push('-'),
        }
    }
    short.truncate(LONGEST);
    let short = short.trim_end_matches('-');
    match is_id(short) && !device(short) {
        true => short.into(),
        false => otherwise.into(),
    }
}

/// Calls this with every text in it, and the key it stands at.
pub fn texts(value: &mut Value, key: &str, each: &mut dyn FnMut(&str, &mut String)) {
    match value {
        Value::String(text) => each(key, text),
        Value::Array(all) => all.iter_mut().for_each(|v| texts(v, key, each)),
        Value::Object(map) => map.iter_mut().for_each(|(key, v)| texts(v, key, each)),
        _ => {}
    }
}

/// The other packages this names.
pub fn named(value: &Value, found: &mut BTreeSet<String>) {
    match value {
        Value::String(text) => named_in(text, found),
        Value::Array(all) => all.iter().for_each(|v| named(v, found)),
        Value::Object(map) => {
            for (key, value) in map {
                named_in(key, found);
                named(value, found);
            }
        }
        _ => {}
    }
}

fn named_in(text: &str, found: &mut BTreeSet<String>) {
    let part = text.split_once('/').map(|(package, _)| package);
    found.extend(part.filter(|p| is_package(p)).map(str::to_string));
    for rest in text.split("pkg.").skip(1) {
        let mut parts = rest.split(|c: char| !c.is_ascii_alphanumeric() && c != '-');
        if let (Some(publisher), Some(name)) = (parts.next(), parts.next()) {
            found.extend(Some(format!("{publisher}.{name}")).filter(|id| is_package(id)));
        }
    }
}

/// Only its three numbers, as a package says what it needs.
fn numbers(version: &str) -> String {
    let front = version.split(['-', '+']).next().unwrap_or_default();
    let is_one =
        front.split('.').count() == 3 && front.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    if is_one { front } else { "0.0.0" }.to_string()
}

/// Said in the package, for whoever opens it.
fn came_from(files: &BTreeSet<String>) -> String {
    let named: Vec<String> = files.iter().map(|file| format!("“{file}”")).collect();
    let what = if files.len() == 1 { "file" } else { "files" };
    let said = format!(
        "Parts of it came from the shared {what} {}.",
        named.join(", ")
    );
    match said.chars().count() > LONGEST_ABOUT {
        true => format!("Parts of it came from {} shared files.", files.len()),
        false => said,
    }
}

impl Wrapped {
    /// The packages it needs, with the versions that are here.
    pub fn needs(&self, store: &Store) -> Result<BTreeMap<String, String>, Refused> {
        let list = store.within(read)?;
        let mut found = BTreeSet::new();
        self.docs.values().for_each(|doc| named(doc, &mut found));
        let version = |id: &String| {
            list.packages
                .get(id)
                .map_or("0.0.0".into(), |own| numbers(&own.version))
        };
        Ok(found
            .into_iter()
            .map(|id| (id.clone(), version(&id)))
            .collect())
    }

    /// Checked and packed. Gives its name and its bytes, or what is wrong in it: nothing that has an error in it goes out or comes in. The
    /// same things have the same name each time, and others another one: so it never takes the place of another package.
    pub fn pack(&self, store: &Store, cover: &Cover) -> Result<Result<Packed, Report>, Not> {
        let (title, author) = (&cover.title, &cover.author);
        let needs = self.needs(store)?;
        let mut hash = Sha256::new();
        for (name, doc) in &self.docs {
            hash.update(json!([name, doc, title, author]).to_string());
        }
        for (name, bytes) in &self.files {
            hash.update(json!([name, bytes.len()]).to_string());
            hash.update(bytes);
        }
        hash.update(json!(self.from).to_string());
        let mark = disk::hex(&hash.finalize());
        let own = || format!("{SHARED}.{}-{}", short(title, "shared"), &mark[..8]);
        let id = cover.id.clone().unwrap_or_else(own);
        let mut manifest = json!({
            "format": 1, "title": title, "version": cover.version, "author": author, "license": cover.license,
            "needs": { "sidegrid": numbers(env!("CARGO_PKG_VERSION")), "packages": needs },
        });
        if !cover.about.is_empty() {
            manifest["about"] = cover.about.as_str().into();
        } else if !self.from.is_empty() {
            manifest["about"] = came_from(&self.from).into();
        }
        let credits: BTreeSet<_> = self.credits.iter().chain(&cover.credits).collect();
        if !credits.is_empty() {
            manifest["credits"] = json!(credits);
        }
        let root = store.root();
        let made = disk::new_name(&root.join(MADE).join("package"));
        let folder = made.join(&id);
        let done = self
            .write(store, &folder, &id, &manifest)
            .map_err(Not::from)
            .and_then(|()| {
                let known = |id: &String| Known::read(&root.join(PACKAGES).join(id), id);
                let here = store.within(read)?.packages;
                let given: Vec<_> = needs
                    .keys()
                    .filter(|id| here.contains_key(*id))
                    .map(known)
                    .collect();
                let report = check_with(&folder, &[], &given, &setup());
                if report.errors() > 0 {
                    return Ok(Err(report));
                }
                match packed(&folder, &setup()) {
                    Ok(bytes) => Ok(Ok(Packed {
                        id,
                        bytes,
                        manifest,
                        report,
                    })),
                    Err(sidegrid_formats::Refused::Mistakes(report)) => Ok(Err(report)),
                    Err(sidegrid_formats::Refused::Cannot(why)) => Err(Not::Say(why)),
                }
            });
        let _ = disk::remove(root, &made);
        done
    }

    fn write(
        &self,
        store: &Store,
        folder: &Path,
        id: &str,
        manifest: &Value,
    ) -> Result<(), Refused> {
        let mut all: Vec<(&str, Vec<u8>)> =
            vec![("sidegrid.json", manifest.to_string().into_bytes())];
        for (name, doc) in &self.docs {
            let mut doc = doc.clone();
            texts(&mut doc, "", &mut |_, text| {
                if let Some(own) = text.strip_prefix("mine/") {
                    *text = format!("{id}/{own}");
                }
            });
            all.push((name, doc.to_string().into_bytes()));
        }
        let files = all.iter().map(|(name, bytes)| (*name, bytes));
        let files = files.chain(
            self.files
                .iter()
                .map(|(name, bytes)| (name.as_str(), bytes)),
        );
        for (name, bytes) in files {
            let path = folder.join(name);
            let done = disk::make_folder(store.root(), path.parent().unwrap_or(folder))
                .and_then(|()| std::fs::write(&path, bytes));
            done.map_err(|e| store.why(&e))?;
        }
        Ok(())
    }
}

/// The errors in it, each in one line, and which file of the package each is in.
pub fn errors(report: &Report) -> impl Iterator<Item = (&str, &str)> {
    let all = report.findings.iter().filter(|f| f.level == Level::Error);
    all.map(|f| (f.file.as_str(), f.problem.as_str()))
}

/// The user's own things as one can look something up in them.
pub fn object(value: &Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}
