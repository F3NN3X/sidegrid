//! Which of the installed packages are off, because Themely took that version back or its word for it doesn't hold any more. It is written
//! in `market.json`, which everybody who uses a package looks at, so it is so without a network and after a restart. What isn't from
//! Themely, or was changed by the user, is never off by this.
use super::ask::{self, How};
use super::get::LARGEST_STATEMENT;
use super::{Not, Seen, Shop, kept, lock};
use crate::log;
use crate::packages::{Word, installed_now, keep_word, whose_word};
use crate::store::{Refused, Store, disk};
use serde_json::Value;
use sidegrid_formats::installed::Record;
use sidegrid_formats::signed::{self, About, Catalog, Keys, MARKET, Market, Off, State, Statement};
use sidegrid_sources::asking::Pace;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// So long Themely is asked for a new word at most. What it doesn't have by then is off, until a later look gets it.
const LONGEST: Duration = Duration::from_secs(30);

fn about<'a>(id: &'a str, own: &'a Record) -> About<'a> {
    About {
        id,
        version: &own.version,
        file: &own.file,
    }
}

fn is_pulled(catalog: &Catalog, id: &str, own: &Record) -> bool {
    let listed = catalog.package(id);
    listed.is_some_and(|all| all.pulled(&own.version).is_some())
}

/// Whether this one is off, by the newest that is known. `was`: what was said of this very file before.
fn is_off(
    word: &Word,
    (id, own): (&str, &Record),
    was: Option<&Off>,
    keys: &Keys,
    catalog: Option<&Catalog>,
) -> Option<Off> {
    let is_listed = catalog.is_some_and(|all| all.package(id).is_some());
    match word {
        Word::Nobodys => None,
        // That it was pulled is known without what was said of it.
        Word::Damaged if catalog.is_some_and(|all| is_pulled(all, id, own)) => {
            signed::off(&about(id, own), b"", keys, catalog)
        }
        // Nobody can say now, so it stays as it was.
        Word::Unread | Word::Damaged => was.cloned(),
        // What was pulled stays so when Themely says nothing of it any more.
        Word::Theirs(_) if !is_listed && was.is_some_and(|off| off.state == State::Pulled) => {
            was.cloned()
        }
        Word::Theirs(word) => {
            signed::off(&about(id, own), word.to_string().as_bytes(), keys, catalog)
        }
    }
}

fn all_off(
    root: &Path,
    before: &BTreeMap<String, Off>,
    keys: &Keys,
    catalog: Option<&Catalog>,
) -> Result<BTreeMap<String, Off>, Refused> {
    let list = match installed_now(root) {
        // None of them is used then, and they can be back.
        Err(Refused::Unusable(_)) => return Ok(before.clone()),
        list => list?,
    };
    let here = list.packages.iter().filter(|(_, own)| own.was_here());
    let one = |(id, own): (&String, &Record)| {
        let was = before.get(id).filter(|off| off.file == own.file);
        let word = whose_word(root, id, own);
        Some((id.clone(), is_off(&word, (id, own), was, keys, catalog)?))
    };
    Ok(here.filter_map(one).collect())
}

/// Writes down what is higher than what was seen before, and what is off, in one go. True: something else is off than before.
fn write(
    root: &Path,
    seen: &Market,
    keys: &Keys,
    catalog: Option<&Catalog>,
) -> Result<bool, Refused> {
    let file = root.join(MARKET);
    let bytes = disk::read(root, &file).map_err(|e| disk::refused(&e))?;
    let old = bytes.and_then(|bytes| Market::parse(&bytes));
    let before = old.clone().unwrap_or_default();
    let mut new = before.clone();
    new.keys = new.keys.max(seen.keys);
    for (key, number) in &seen.catalog {
        let highest = new.catalog.entry(key.clone()).or_default();
        *highest = (*highest).max(*number);
    }
    new.off = all_off(root, &before.off, keys, catalog)?;
    if old.as_ref() == Some(&new) {
        return Ok(false);
    }
    let json = serde_json::to_vec(&new).map_err(|e| Refused::Failed(e.to_string()))?;
    disk::write(root, &file, &json).map_err(|e| disk::refused(&e))?;
    for (id, off) in new
        .off
        .iter()
        .filter(|(id, off)| before.off.get(*id) != Some(off))
    {
        log::say(&format!(
            "the package {id} is off: {:?}, {}",
            off.state, off.why
        ));
    }
    Ok(before.off != new.off)
}

/// For who has just asked Themely. Nobody else asks at the same time, so nothing newer is known.
pub fn note(
    store: &Store,
    seen: &Market,
    keys: &Keys,
    catalog: Option<&Catalog>,
) -> Result<bool, Refused> {
    let done = store.alone(|root| write(root, seen, keys, catalog));
    if let Err(why) = &done {
        log::say(&format!(
            "what Themely's catalog says of the installed packages can't be kept: {why:?}"
        ));
    }
    done
}

/// One whose word a key signed that doesn't count any more, or whose word is damaged.
struct Lost {
    id: String,
    own: Record,
}

fn lost(root: &Path, keys: &Keys, catalog: Option<&Catalog>) -> Vec<Lost> {
    let is_pulled = |id: &str, own: &Record| catalog.is_some_and(|all| is_pulled(all, id, own));
    let list = installed_now(root).unwrap_or_default().packages.into_iter();
    let here = list.filter(|(id, own)| own.was_here() && !is_pulled(id, own));
    let is_lost = |(id, own): &(String, Record)| match whose_word(root, id, own) {
        Word::Theirs(word) => {
            Statement::read(word.to_string().as_bytes(), keys, &about(id, own)).is_err()
        }
        Word::Damaged => true,
        Word::Nobodys | Word::Unread => false,
    };
    here.filter(is_lost)
        .map(|(id, own)| Lost { id, own })
        .collect()
}

impl Shop {
    /// Asks for the same versions signed again, of those whose word doesn't hold any more. What isn't there, or isn't believed, is left:
    /// that one is off then. One that can't be had keeps nobody from the next. True: Themely couldn't be asked for all of them. The next
    /// look begins behind the one that was asked for last, so those at the end have their turn too.
    pub(super) async fn signed_again(
        &self,
        keys: &Arc<Keys>,
        seen: Option<&Arc<Seen>>,
        how: How<'_>,
    ) -> bool {
        let (store, by, all) = (Arc::clone(&self.store), Arc::clone(keys), seen.cloned());
        let look = move || store.within(|root| lost(root, &by, all.as_ref().map(|s| &s.catalog)));
        let lost = tokio::task::spawn_blocking(look).await;
        let mut lost = lost.unwrap_or_default();
        if let Some(last) = &*lock(&self.last_again) {
            let first = lost.partition_point(|one| one.id <= *last);
            lost.rotate_left(first);
        }
        let ask = async {
            let mut is_left = false;
            for one in lost {
                *lock(&self.last_again) = Some(one.id.clone());
                match self.one_again(one, keys, seen, how).await {
                    Ok(()) => {}
                    Err(why) if why.is_of_all() => return true,
                    Err(why) => {
                        log::say(&format!("a package isn't signed again: {why:?}"));
                        is_left = true;
                    }
                }
            }
            is_left
        };
        let done = tokio::time::timeout(LONGEST, ask).await;
        done.unwrap_or(true)
    }

    async fn one_again(
        &self,
        Lost { id, own }: Lost,
        keys: &Keys,
        seen: Option<&Arc<Seen>>,
        how: How<'_>,
    ) -> Result<(), Not> {
        let listed = seen.and_then(|seen| seen.catalog.package(&id)?.version(&own.version));
        let path = listed.map_or_else(
            || format!("/api/v1/packages/{id}/{}/themely.json", own.version),
            |version| version.statement.clone(),
        );
        let how = How {
            // One that failed is asked for again at each look, and only a wait that Themely asked for counts.
            pace: Pace::Own,
            largest: LARGEST_STATEMENT,
            ..how
        };
        let said = ask::any(&path, how).await?;
        match said.status {
            200 => {}
            // It has none.
            404 | 410 => return Ok(()),
            status => return Err(Not::Away(format!("HTTP {status}"))),
        }
        let is_good = Statement::read(&said.body, keys, &about(&id, &own))
            .is_ok_and(|new| new.check(&own.folder).is_ok());
        let Ok(word) = serde_json::from_slice::<Value>(&said.body) else {
            return Ok(());
        };
        if !is_good {
            return Ok(());
        }
        let store = Arc::clone(&self.store);
        let keep = move || {
            store.alone(|root| {
                // Another one can have been installed meanwhile, with a word of its own.
                if installed_now(root)?.packages.get(&id) != Some(&own) {
                    return Ok(());
                }
                log::say(&format!("{id} {} is signed again", own.version));
                keep_word(root, &id, Some(&word)).map_err(|e| disk::refused(&e))
            })
        };
        let _ = tokio::task::spawn_blocking(keep).await;
        Ok(())
    }

    /// Looks again which of the installed ones are off, by what was heard last: after one was installed, and at the start, because a stop
    /// can have come between hearing it and writing it down.
    pub async fn judge(&self) {
        if self.kept().await.is_none() {
            return;
        }
        let (store, seen) = (Arc::clone(&self.store), Arc::clone(&self.seen));
        let judge = move || {
            store.alone(|root| {
                // Read here, while nobody else writes it: a newer one may have been heard since this was asked for.
                let Some(seen) = lock(&seen).clone() else {
                    return Ok(false);
                };
                write(root, &kept::numbers(root), &seen.keys, Some(&seen.catalog))
            })
        };
        if let Ok(Ok(true)) = tokio::task::spawn_blocking(judge).await {
            self.changed.notify_one();
        }
    }
}
