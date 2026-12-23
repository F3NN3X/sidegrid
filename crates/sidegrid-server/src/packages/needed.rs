//! The packages that are installed and need the one that is put in. What each does with that was worked out with another version of it,
//! so it is worked out again, as if it were chosen now, and the user is asked about what is new.
use super::Not;
use super::here::Here;
use super::offer::{is_new_enough, manifest, oldest, setup};
use crate::store::{Refused, Store};
use sidegrid_formats::installed::{self, List, Record, Use};
use sidegrid_formats::{Access, Known, asks_again, check_with};
use std::collections::BTreeMap;
use std::path::Path;

/// One of them.
pub struct Other {
    pub id: String,
    pub title: String,
    /// What it can do now that the user never said yes to.
    pub more: Vec<Access>,
    /// It works with the new one.
    pub works: bool,
}

/// What the list says of one of them, and what it says when the new one is in. None: that stays, and it doesn't use the new one.
pub type Changes = BTreeMap<String, (Record, Option<Record>)>;

/// Those that need this package, by the list.
pub fn needing<'a>(list: &'a List, id: &str) -> impl Iterator<Item = (&'a String, &'a Record)> {
    let needs = move |(own, record): &(&String, &Record)| {
        own.as_str() != id && record.with.contains_key(id)
    };
    list.packages.iter().filter(needs)
}

/// The one that is put in: its id, where it lies until then, and what the list will say of it.
#[derive(Clone, Copy)]
pub struct New<'a> {
    pub id: &'a str,
    pub folder: &'a Path,
    pub record: &'a Record,
}

/// Whether this one can be checked. One that Themely's word is missing for can: it is used again when that is there, and then with what
/// is worked out now.
fn state(store: &Store, here: &Here, id: &str) -> Use {
    match here.state(store.root(), id) {
        Use::Pulled | Use::Unvouched => match installed::is_untouched(store.root(), id) {
            Ok(true) => Use::Yes,
            Ok(false) => Use::Changed,
            Err(why) => why,
        },
        state => state,
    }
}

/// Checks all of them with the new one. Gives those that can do more with it, or don't work with it any more.
pub fn check(store: &Store, here: &Here, new: New<'_>) -> Result<(Vec<Other>, Changes), Not> {
    let (mut others, mut changes) = (Vec::new(), Changes::new());
    let list = &here.list;
    let before = list.packages.get(new.id);
    for (id, own) in needing(list, new.id) {
        let after = match state(store, here, id) {
            Use::Yes => with(store, here, (id, own), new)?,
            Use::Later => return Err(Refused::Busy.into()),
            // It isn't used, and is checked with what is here before it is again.
            _ => {
                changes.insert(id.clone(), (own.clone(), None));
                continue;
            }
        };
        let mut after = after;
        let more = after
            .as_ref()
            .map(|after| asks_again(&own.agreed, &after.agreed));
        let more = more.unwrap_or_default();
        // One that doesn't work with what is here now loses nothing.
        let worked = before.is_none_or(|b| !b.was_here()) || list.is_agreed(id, new.id);
        if here.is_to_come(id) {
            // The one that is here can't do more until then either: it isn't used when it would. So what was agreed is still what the user
            // said yes to, and all that its next version adds to that is asked.
            after = after.filter(|_| more.is_empty());
            if let Some(after) = &mut after {
                after.agreed.clone_from(&own.agreed);
            }
        } else if !more.is_empty() || (after.is_none() && worked) {
            others.push(Other {
                id: id.clone(),
                title: own.title.clone(),
                more,
                works: after.is_some(),
            });
        }
        changes.insert(id.clone(), (own.clone(), after));
    }
    Ok((others, changes))
}

/// What the list says of this one when `new` is in. None: it doesn't work with that.
fn with(
    store: &Store,
    here: &Here,
    (id, own): (&String, &Record),
    new: New<'_>,
) -> Result<Option<Record>, Not> {
    let (root, list) = (store.root(), &here.list);
    let folder = here.folder(root, id);
    let needs = manifest(&folder);
    let version = oldest(&needs["needs"]["packages"][new.id]);
    if !version.is_some_and(|version| is_new_enough(&new.record.version, version)) {
        return Ok(None);
    }
    // Of the rest only what it uses: what it doesn't work with is none of the new one's doing.
    let (mut rest, mut is_all) = (Vec::new(), true);
    for other in own.with.keys() {
        if other != new.id && list.is_agreed(id, other) {
            // What was agreed with one that is off stays, whatever can be found of it now.
            is_all &= here.state(root, other) == Use::Yes;
            match state(store, here, other) {
                Use::Yes => rest.push(other),
                Use::Later => return Err(Refused::Busy.into()),
                _ => is_all = false,
            }
        }
    }
    let given = store.within(|root| {
        let rest = rest.into_iter().map(|other| here.read(root, other));
        let mut given: Vec<_> = rest.collect();
        given.push(Known::read(new.folder, new.id));
        here.and_behind(root, given)
    });
    let report = check_with(&folder, &[], &given, &setup());
    if report.errors() > 0 {
        return Ok(None);
    }
    let mut after = own.clone();
    after.agreed = report.access;
    if !is_all {
        // What it does with one that can't be read now isn't found, and it does that again once that one is back.
        let also = asks_again(&after.agreed, &own.agreed);
        after.agreed.extend(also);
    }
    let folder = new.record.folder.clone();
    after.with.insert(new.id.to_string(), folder);
    Ok(Some(after))
}
