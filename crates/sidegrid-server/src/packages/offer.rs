//! A package that was chosen: looked at, unpacked and checked, and what the user is asked about it before anything of it is installed.
use super::here::Here;
use super::list::{self, sentences};
use super::needed::{self, New, Other};
use super::swap::{Change, PACKAGES, data, whose};
use super::vouched::{self, Signed};
use super::{Not, is_shared, version};
use crate::clock;
use crate::connections::is_connected;
use crate::displays::keys;
use crate::store::{Refused, Store, disk};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sidegrid_formats::installed::{Kept, List, Record, Use};
use sidegrid_formats::names::{is_ours, is_package};
use sidegrid_formats::signed::Wrong;
use sidegrid_formats::types::WireDataState;
use sidegrid_formats::{
    Access, Finding, Helper, Known, Level, Report, Setup, Unpacked, asks_again, packed, unpack_in,
};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The ids of what a package may do that say it brings a script or a plugin.
const CODE: [&str; 2] = ["code", "script"];

/// What is told of a package that goes in because the chosen one needs it, as `WireOfferNeeded`.
const OF_NEEDED: [&str; 10] = [
    "id",
    "title",
    "version",
    "author",
    "publisher",
    "moves",
    "asks",
    "before",
    "kept",
    "leaves",
];
/// So many things that are wrong in a package are told.
const MOST_WRONG: usize = 50;
/// So many packages it needs are named at once. It is told before the package is checked, so it can say anything.
const MOST_NEEDED: usize = 5;
/// Checking one may take this long.
const LONGEST_CHECK: Duration = Duration::from_secs(10);

/// How the user is asked before it is installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    /// It is a newer one of what is installed, and may do nothing more.
    No,
    Yes,
    /// It brings code that nobody has signed.
    Hold,
}

/// Where a package comes from.
#[derive(Clone, Copy)]
pub enum Came<'a> {
    /// A file that nobody signed, or nobody can say so now.
    File,
    /// A folder on this PC: whoever chooses it makes it.
    Folder,
    /// The installed package of this name as it is now, and that was changed.
    Changed(&'a str),
    /// Themely signed it.
    Themely(&'a Signed),
}

/// What was chosen, until the user says yes or no. The folders go with it.
pub struct Offer {
    pub name: String,
    pub ask: Ask,
    /// What goes in, one after the other: first what the chosen one needs, and that one last.
    pub parts: Vec<Part>,
}

/// One package of an offer.
pub struct Part {
    pub package: Unpacked,
    pub change: Change,
    /// What an earlier one of its name kept is here, and whether that goes when the user doesn't say. None: there is nothing to choose.
    pub data: Option<bool>,
    /// It is from a folder on this PC, so what Themely says of a version by this name isn't about it.
    pub is_own: bool,
}

impl Part {
    pub fn title(&self) -> String {
        let new = self.change.new.as_ref();
        new.map_or_else(|| self.change.id.clone(), |new| new.title.clone())
    }
}

/// Only what can be read from the files is checked: no script runs before the user says yes, so there is nothing to run one with.
pub fn setup() -> Setup {
    let setup = Setup::new(Helper::new("", PathBuf::new(), [""; 0]));
    setup.answers(false).within(LONGEST_CHECK)
}

pub fn wrong(report: Report) -> Not {
    let (errors, more) = errors(report);
    Not::Package(errors, more)
}

/// What is wrong in it, and how much more there is.
pub fn errors(report: Report) -> (Vec<Finding>, usize) {
    let errors = report.findings.into_iter();
    let mut errors: Vec<_> = errors.filter(|f| f.level == Level::Error).collect();
    let more = errors.len().saturating_sub(MOST_WRONG);
    errors.truncate(MOST_WRONG);
    (errors, more)
}

/// The folder of a package, as the bytes of its file.
pub fn folder(typed: &str) -> Result<Vec<u8>, Not> {
    let typed = typed.trim().trim_matches('"');
    let is_drive = |b: &u8| b.is_ascii_alphabetic();
    let on_a_drive = typed.as_bytes().first().is_some_and(is_drive)
        && matches!(typed.as_bytes().get(1..3), Some(b":\\" | b":/"));
    if !on_a_drive {
        let say = "Type the whole path of the folder, such as C:\\Packages\\f3nn3x.proxmox.";
        return Err(Not::Say(say.into()));
    }
    let folder = Path::new(typed);
    if leads_away(folder) {
        let say = "A link leads to this folder. Type where it really is.";
        return Err(Not::Say(say.into()));
    }
    let manifest = std::fs::symlink_metadata(folder.join("sidegrid.json"));
    if !manifest.is_ok_and(|about| about.is_file()) {
        let say = "Select a package folder containing sidegrid.json.";
        return Err(Not::Say(say.into()));
    }
    packed_folder(folder)
}

/// Whether a link is on the way to this folder. From the drive down, so nothing is asked of where one leads: that can be another PC.
fn leads_away(folder: &Path) -> bool {
    let mut way: Vec<_> = folder.ancestors().collect();
    way.reverse();
    way.into_iter().any(disk::is_link_itself)
}

/// The same for a folder that is known.
pub fn packed_folder(folder: &Path) -> Result<Vec<u8>, Not> {
    packed(folder, &setup()).map_err(|why| match why {
        sidegrid_formats::Refused::Mistakes(report) => wrong(report),
        sidegrid_formats::Refused::Cannot(why) => Not::Say(why),
    })
}

/// Why there is nothing to install. A full disk looks like something that is wrong in the package.
fn refused(store: &Store, report: Report) -> Not {
    match store.state() {
        WireDataState::Full => Refused::Full.into(),
        WireDataState::ReadOnly => Refused::ReadOnly.into(),
        WireDataState::Ok => wrong(report),
    }
}

/// What the package says of itself. What is wrong with that the check says.
pub fn manifest(folder: &Path) -> Value {
    let bytes = std::fs::read(folder.join("sidegrid.json")).unwrap_or_default();
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    serde_json::from_slice(bytes).unwrap_or_default()
}

/// Unpacks and checks a package. Gives it with how the user is asked and what, as `WireOffer` without its name.
pub fn look(
    store: &Store,
    here: &Here,
    bytes: &[u8],
    from: Came<'_>,
) -> Result<(Part, Ask, Value), Not> {
    let folder = store.root().join(PACKAGES);
    if disk::has_link(store.root(), &folder) {
        return Err(Refused::Link.into());
    }
    std::fs::create_dir_all(&folder).map_err(|e| store.why(&e))?;
    let package = unpack_in(bytes, &folder).map_err(|report| refused(store, report))?;
    let manifest = manifest(package.path());
    if let Came::Themely(signed) = from {
        is_what_was_signed(signed, &package, &manifest)?;
    }
    can_run(&manifest)?;
    // Before anything is said of what it names in them.
    let needs = needed(store.root(), &package, &manifest, here)?;
    let given = store.within(|root| {
        let given = needs.keys().map(|id| here.read(root, id)).collect();
        here.and_behind(root, given)
    });
    let report = package.check(&given, &setup());
    if report.errors() > 0 {
        return Err(refused(store, report));
    }
    let text = |key: &str| manifest[key].as_str().unwrap_or_default().to_string();
    let new = Record {
        title: text("title"),
        version: text("version"),
        author: text("author"),
        file: disk::hex(&Sha256::digest(bytes)),
        folder: package.digest().to_string(),
        installed: clock::iso(clock::now()),
        agreed: report.access,
        with: needs,
    };
    is_no_other(&new)?;
    let id = report.package;
    let has_plugin = package.path().join("plugin").is_dir();
    if has_plugin && matches!(from, Came::File) {
        return Err(Not::Unsigned {
            id,
            version: new.version,
        });
    }
    let list = &here.list;
    let before = list.packages.get(&id);
    let is_changed = matches!(from, Came::Changed(of) if of == id);
    let word = match from {
        Came::Themely(signed) => Some(signed.word.clone()),
        _ => None,
    };
    let was_signed = |own| vouched::word(store.root(), &id, own).is_some();
    let signed = Vouched {
        now: word.is_some(),
        before: before.is_some_and(was_signed),
    };
    let (mut ask, asks) = asked(before, (&id, &new), is_changed, signed);
    let one = New {
        id: &id,
        folder: package.path(),
        record: &new,
    };
    let (others, changes) = needed::check(store, here, one)?;
    // When it stops after this one, what is here of those does nothing with it.
    let leaves = changes.iter().filter(|(id, _)| here.is_to_come(id));
    let leaves = leaves.filter(|(_, (_, after))| after.is_none());
    let leaves: Vec<_> = leaves.map(|(_, (own, _))| own.title.clone()).collect();
    if ask == Ask::No && !(others.is_empty() && leaves.is_empty()) {
        ask = Ask::Yes;
    }
    let mut told = json!({
        "id": id, "title": new.title, "version": new.version, "author": new.author,
        "signed": signed.now, "code": has_code(&new) && !signed.now, "moves": report.moves,
        "asks": sentences(&asks),
        "others": others.iter().map(told_of).collect::<Vec<_>>(),
        "inside": list::inside(&Known::read(package.path(), &id), has_plugin),
    });
    if let Came::Themely(signed) = from {
        told["publisher"] = signed.publisher.as_str().into();
    }
    if !leaves.is_empty() {
        told["leaves"] = leaves.into();
    }
    if let Some(about) = manifest.get("about") {
        told["about"] = about.clone();
    }
    if is_changed {
        told["changed"] = true.into();
    } else if let Some(before) = before.filter(|b| b.was_here()) {
        told["before"] = json!({
            "version": before.version, "author": before.author, "older": is_older(&new, before),
        });
    }
    let is_trusted = signed.now || is_changed;
    let kept = store.within(|root| kept(root, list, &id, &new, is_trusted))?;
    let goes = kept.as_ref().map(|kept| is_others(kept, &new, is_trusted));
    if let Some(kept) = &kept {
        told["kept"] = json!({ "title": kept.title, "author": kept.author, "delete": goes });
    }
    let change = Change {
        before: before.cloned(),
        id,
        new: Some(new),
        data: false,
        kept,
        is_trusted,
        others: changes,
        word,
    };
    let part = Part {
        package,
        change,
        data: goes,
        is_own: matches!(from, Came::Folder | Came::Changed(_)),
    };
    Ok((part, ask, told))
}

/// Whether what came out of the file is what Themely signed for.
fn is_what_was_signed(signed: &Signed, package: &Unpacked, manifest: &Value) -> Result<(), Not> {
    let is_named = package.path().file_name() == Some(signed.id.as_ref());
    if !is_named || manifest["version"] != signed.version.as_str() {
        return Err(Not::Say(format!(
            "What is in the file isn't {} {}, which Themely signed for. Nothing was installed.",
            signed.id, signed.version
        )));
    }
    if package.digest() != signed.folder {
        return Err(Not::Say(format!(
            "{} Nothing was installed.",
            Wrong::Folder
        )));
    }
    Ok(())
}

/// Puts together what the user is asked about all of them, as `WireOffer`. The last one is what they chose.
pub fn all(looked: Vec<(Part, Ask, Value)>) -> Result<(Offer, Value), Not> {
    let name = keys::new().ok_or_else(|| Refused::Failed("no random numbers".into()))?;
    let ask = looked.iter().map(|(_, ask, _)| *ask).max();
    let ask = ask.unwrap_or(Ask::Yes);
    let mut parts = Vec::new();
    let mut all = Vec::new();
    for (part, _, told) in looked {
        parts.push(part);
        all.push(told);
    }
    let mut told = all.pop().ok_or(Not::Missing)?;
    for own in &mut all {
        // What another package can do with one of them is told with the rest of that.
        let theirs = own["others"].take();
        if let (Some(rest), Value::Array(theirs)) = (told["others"].as_array_mut(), theirs) {
            rest.extend(theirs);
        }
        if let Some(own) = own.as_object_mut() {
            own.retain(|key, _| OF_NEEDED.contains(&key.as_str()));
        }
    }
    if !all.is_empty() {
        told["needed"] = all.into();
    }
    told["offer"] = name.as_str().into();
    told["ask"] = match ask {
        Ask::No => "no",
        Ask::Yes => "yes",
        Ask::Hold => "hold",
    }
    .into();
    Ok((Offer { name, ask, parts }, told))
}

fn told_of(other: &Other) -> Value {
    json!({
        "id": other.id, "title": other.title, "asks": sentences(&other.more), "works": other.works,
    })
}

/// Whether it says that it is Sidegrid's or that it is Sidegrid.
fn is_no_other(new: &Record) -> Result<(), Not> {
    let say = if is_ours(&new.author) {
        format!(
            "This package says it was made by \"{}\", and it wasn't. It can't be installed.",
            new.author
        )
    } else if is_ours(&new.title) {
        format!(
            "This package is called \"{}\", and it isn't Sidegrid's. It can't be installed.",
            new.title
        )
    } else {
        return Ok(());
    };
    Err(Not::Say(say))
}

/// Whether anything is kept of a package beside its folder: what its plugin noted, or what is connected to it.
pub fn keeps(root: &Path, id: &str) -> Result<bool, Refused> {
    Ok(!disk::is_missing(&data(root, id)) || is_connected(root, id)?)
}

/// Whose the things are that a package of this name kept, when they aren't the own ones of a newer version. Without names nobody knows.
/// None: there are none. An error: nobody can say now, so nothing by another author may go in. `is_trusted`: as `Change` has it.
pub fn kept(
    root: &Path,
    list: &List,
    id: &str,
    new: &Record,
    is_trusted: bool,
) -> Result<Option<Kept>, Refused> {
    let before = list.packages.get(id).filter(|before| before.was_here());
    let before = before.map(|before| whose(root, id, before));
    let is_own = |before: &Kept| !is_others(before, new, is_trusted);
    if before.as_ref().is_some_and(is_own) || !keeps(root, id)? {
        return Ok(None);
    }
    let nobody = || Kept {
        title: String::new(),
        author: String::new(),
        signed: true,
    };
    let known = before.or_else(|| list.kept.get(id).cloned());
    Ok(Some(known.unwrap_or_else(nobody)))
}

/// Who made it is only the package's own word, so what a signed one kept isn't for one that nobody signed.
fn is_others(kept: &Kept, new: &Record, is_trusted: bool) -> bool {
    kept.author != new.author || (kept.signed && !is_trusted)
}

fn has_code(record: &Record) -> bool {
    runs_code(&record.agreed)
}

/// Whether what a package may do says that it brings a script or a data source of its own.
pub fn runs_code(agreed: &[Access]) -> bool {
    agreed.iter().any(|a| CODE.contains(&a.id.as_str()))
}

fn is_older(new: &Record, before: &Record) -> bool {
    version::compare(&new.version, &before.version) == Ordering::Less
}

/// Whether Themely signed the new one, and the one that is installed.
#[derive(Clone, Copy)]
struct Vouched {
    now: bool,
    before: bool,
}

/// How the user is asked, and about what: all it may do the first time, and what is new after that. One by somebody else that has the
/// name of what is installed is a first time too, and so is one that nobody signed in the place of one that Themely did. With code in it
/// that nobody signed another version always asks: nobody knows who made it, and what it does can be all different while what it may do is
/// the same. One that was changed here is asked about in full: the yes
/// was to other files. One that somebody was simply given has no publisher, so what it says of who made it is no word on whether it is by
/// the same: only the very same files are.
fn asked(
    before: Option<&Record>,
    (id, new): (&str, &Record),
    is_changed: bool,
    signed: Vouched,
) -> (Ask, Vec<Access>) {
    let is_unknown = has_code(new) && !signed.now;
    let yes = if is_unknown { Ask::Hold } else { Ask::Yes };
    let is_same = |b: &&Record| match is_shared(id) {
        true => b.folder == new.folder,
        false => b.author == new.author && (signed.now || !signed.before),
    };
    let before = before.filter(|b| !is_changed && b.was_here() && is_same(b));
    let Some(before) = before else {
        return (yes, new.agreed.clone());
    };
    let more = asks_again(&before.agreed, &new.agreed);
    let ask = match more.is_empty() {
        false => yes,
        true if is_unknown && new.folder != before.folder => Ask::Hold,
        true if is_older(new, before) => Ask::Yes,
        // It can be their own, from a folder.
        true if signed.now && !signed.before => Ask::Yes,
        true => Ask::No,
    };
    (ask, more)
}

pub fn own_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Whether this version of Sidegrid is new enough for it.
fn can_run(manifest: &Value) -> Result<(), Not> {
    let own = own_version();
    let needs = oldest(&manifest["needs"]["sidegrid"]).unwrap_or("0.0.0");
    if version::numbers(own, needs) == Ordering::Less {
        let say = format!("This package needs Sidegrid {needs} or newer. This is {own}.");
        return Err(Not::Say(say));
    }
    Ok(())
}

/// The oldest version of something that a package asks for. What isn't written as one is nothing here: the check says so.
pub fn oldest(needs: &Value) -> Option<&str> {
    let is_one = |v: &&str| v.len() <= 20 && v.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    needs.as_str().filter(is_one)
}

pub fn is_new_enough(version: &str, oldest: &str) -> bool {
    version::numbers(version, oldest) != Ordering::Less
}

/// The packages it needs, with what their folders are. All of them have to be here: without one nobody can say what it does with that.
fn needed(
    root: &Path,
    package: &Unpacked,
    manifest: &Value,
    here: &Here,
) -> Result<BTreeMap<String, String>, Not> {
    let own = package.path().file_name().unwrap_or_default();
    let needs = manifest["needs"]["packages"].as_object();
    let needs = needs.into_iter().flatten();
    let needs = needs.filter(|(id, _)| is_package(id) && own != id.as_str());
    let needs = needs.filter_map(|(id, version)| Some((id, oldest(version)?)));
    let (mut found, mut missing) = (BTreeMap::new(), Vec::new());
    for (id, version) in needs {
        let own = here.list.packages.get(id);
        let own = own
            .filter(|own| is_new_enough(&own.version, version) && here.state(root, id) == Use::Yes);
        match own {
            Some(own) => _ = found.insert(id.clone(), own.folder.clone()),
            None => missing.push(format!("{id} {version}")),
        }
    }
    if missing.is_empty() {
        return Ok(found);
    }
    missing.truncate(MOST_NEEDED);
    let first = if missing.len() == 1 { "that" } else { "those" };
    let missing = missing.join(" and ");
    Err(Not::Say(format!(
        "It needs {missing}. Install {first} first."
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOBODY: Vouched = Vouched {
        now: false,
        before: false,
    };

    #[test]
    fn another_version_with_code_always_asks() {
        let record = |folder: &str, may: &[&str]| Record {
            title: "One".into(),
            version: "1.0.0".into(),
            author: "Somebody".into(),
            file: "f".into(),
            folder: folder.into(),
            installed: String::new(),
            agreed: may
                .iter()
                .map(|id| Access {
                    id: (*id).into(),
                    title: String::new(),
                    detail: String::new(),
                })
                .collect(),
            with: BTreeMap::new(),
        };
        let how = |may: &[&str], folder: &str| {
            let new = record(folder, may);
            let how = |signed| asked(Some(&record("a", may)), ("acme.one", &new), false, signed);
            let (ask, more) = how(NOBODY);
            assert!(more.is_empty());
            // One that Themely signed goes in as it is, and the next one that it didn't is asked about in full.
            let by_themely = |before| Vouched { now: true, before };
            assert!(how(by_themely(true)).0 == Ask::No);
            assert!(how(by_themely(false)).0 == Ask::Yes);
            let (_, all) = how(Vouched {
                now: false,
                before: true,
            });
            assert_eq!(all.len(), may.len());
            ask
        };
        assert!(how(&[CODE[0]], "b") == Ask::Hold);
        assert!(how(&[CODE[0]], "a") == Ask::No, "it is the same");
        assert!(how(&[], "b") == Ask::No);

        // One that has no publisher asks each time it is another one, whoever it says made it.
        let shared = |folder: &str| {
            let new = record(folder, &[]);
            asked(
                Some(&record("a", &[])),
                ("shared.desk-1a2b3c4d", &new),
                false,
                NOBODY,
            )
            .0
        };
        assert!(shared("b") == Ask::Yes && shared("a") == Ask::No);
    }
}
