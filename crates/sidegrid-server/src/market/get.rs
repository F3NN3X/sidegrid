//! Getting packages from Themely: the one that was chosen, and those it needs that aren't here. Each file is what the catalog says, and
//! Themely's word for it is about that file, before any of it is unpacked.
use super::ask::{self, How};
use super::{Not, Seen, Shop};
use crate::packages::{Packages, Signed, is_new_enough, own_version};
use serde_json::Value;
use sidegrid_formats::LARGEST_FILE;
use sidegrid_formats::signed::{About, Listed, Statement, Version};
use sidegrid_sources::asking::Pace;
use std::sync::Arc;

const LARGEST_STATEMENT: usize = 64 * 1024;
/// So many go in at once.
const MOST: usize = 12;

/// Whether this Sidegrid is new enough for it.
pub fn works(version: &Version) -> bool {
    let needs = version.needs.sidegrid.as_deref();
    needs.is_none_or(|needs| is_new_enough(own_version(), needs))
}

/// The newest one that works here.
pub fn newest(listed: &Listed) -> Result<&Version, Not> {
    let latest = listed.latest().ok_or(Not::Missing)?;
    let own = listed.versions.iter().find(|version| works(version));
    own.ok_or_else(|| {
        let needs = latest.needs.sidegrid.as_deref().unwrap_or_default();
        let title = &listed.title;
        Not::Say(format!(
            "{title} needs Sidegrid {needs} or newer. This is {}.",
            own_version()
        ))
    })
}

type Chosen<'a> = Vec<(&'a Listed, &'a Version)>;

/// Puts one on the list behind those it needs. What is here and new enough stays.
fn add<'a>(
    seen: &'a Seen,
    packages: &Packages,
    (listed, version): (&'a Listed, &'a Version),
    way: &mut Vec<&'a str>,
    all: &mut Chosen<'a>,
) -> Result<(), Not> {
    if all.iter().any(|(own, _)| own.id == listed.id) {
        return Ok(());
    }
    if way.contains(&listed.id.as_str()) || way.len() + all.len() >= MOST {
        let title = &listed.title;
        return Err(Not::Say(format!(
            "{title} can't be installed: it needs too many others, or one that needs it itself."
        )));
    }
    way.push(&listed.id);
    for (id, oldest) in &version.needs.packages {
        if packages.has(id, oldest)? {
            continue;
        }
        let title = &listed.title;
        let missing = || {
            Not::Say(format!(
                "{title} needs {id} {oldest} or newer, and Themely doesn't have that."
            ))
        };
        let other = seen.catalog.package(id).ok_or_else(missing)?;
        let own = newest(other)?;
        if !is_new_enough(&own.version, oldest) {
            return Err(missing());
        }
        add(seen, packages, (other, own), way, all)?;
    }
    way.pop();
    all.push((listed, version));
    Ok(())
}

/// The file of this version. What is refused says why.
async fn file(listed: &Listed, version: &Version) -> Result<Vec<u8>, Not> {
    if version.size > LARGEST_FILE {
        let title = &listed.title;
        return Err(Not::Say(format!(
            "{title} is larger than a package can be."
        )));
    }
    let how = How {
        pace: Pace::Person,
        // One more than it is, so a file that is too large is told as another file and not as a failure.
        largest: version.size as usize + 1,
        known: None,
        is_file: true,
    };
    let said = ask::any(&version.download, how).await?;
    match said.status {
        200 => {
            version.check(&said.body).map_err(Not::Wrong)?;
            Ok(said.body)
        }
        401 => Err(Not::SignIn),
        403 => Err(Not::Buy),
        404 => Err(Not::Missing),
        410 => {
            let why = said.json()["reason"].as_str().unwrap_or_default().into();
            Err(Not::Pulled(why))
        }
        status => Err(Not::Away(format!("HTTP {status}"))),
    }
}

/// What Themely says of this file, and it is believed. `bytes` is the file.
async fn signed(
    seen: &Seen,
    (listed, version): (&Listed, &Version),
    bytes: Vec<u8>,
) -> Result<Signed, Not> {
    let how = How {
        pace: Pace::Person,
        largest: LARGEST_STATEMENT,
        known: None,
        is_file: false,
    };
    let word = ask::get(&version.statement, how).await?.body;
    let about = About {
        id: &listed.id,
        version: &version.version,
        file: &version.sha256,
    };
    let statement = Statement::read(&word, &seen.keys, &about).map_err(Not::Wrong)?;
    Ok(Signed {
        id: listed.id.clone(),
        version: version.version.clone(),
        publisher: listed.author.login.clone(),
        bytes,
        word: serde_json::from_slice(&word).unwrap_or_default(),
        folder: statement.folder,
    })
}

impl Shop {
    /// Gets this one with what it needs, looks at all of it, and gives what the user is asked, as `WireOffer`. `own`: its file is here.
    pub(super) async fn offer_of(
        &self,
        packages: &Arc<Packages>,
        seen: &Seen,
        chosen: (&Listed, &Version),
        own: Option<Vec<u8>>,
    ) -> Result<Value, Not> {
        if !self.is_on {
            return Err(Not::Away("it isn't to be asked".into()));
        }
        let mut all = Vec::new();
        add(seen, packages, chosen, &mut Vec::new(), &mut all)?;
        let (mut own, mut got) = (own, Vec::new());
        for (listed, version) in all {
            let is_chosen = listed.id == chosen.0.id;
            let bytes = match own.take_if(|_| is_chosen) {
                Some(bytes) => bytes,
                None => file(listed, version).await?,
            };
            got.push(signed(seen, (listed, version), bytes).await?);
        }
        let packages = Arc::clone(packages);
        let looked = tokio::task::spawn_blocking(move || packages.offer_signed(&got)).await;
        looked.map_err(|_| Not::Failed)?.map_err(Not::Package)
    }
}
