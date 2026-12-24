//! Getting packages from Themely: the one that was chosen, and those it needs that aren't here. Each file is what the catalog says, and
//! Themely's word for it is about that file, before any of it is unpacked.
use super::account::Token;
use super::ask::{self, How};
use super::{Account, Not, Seen, Shop, away};
use crate::packages::{Packages, Signed, is_new_enough, own_version};
use serde_json::Value;
use sidegrid_formats::LARGEST_FILE;
use sidegrid_formats::signed::{About, Listed, Statement, Version};
use sidegrid_sources::asking::{self, Pace};
use std::sync::Arc;

pub(super) const LARGEST_STATEMENT: usize = 64 * 1024;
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

/// This package, and the version of it that is to be got.
pub fn wanted<'a>(seen: &'a Seen, id: &str) -> Result<(&'a Listed, &'a Version), Not> {
    let listed = seen.catalog.package(id).ok_or(Not::Missing)?;
    if let (None, Some(pulled)) = (listed.latest(), listed.pulled.first()) {
        return Err(Not::Pulled(pulled.reason.clone()));
    }
    Ok((listed, newest(listed)?))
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

/// Whether the token may go along when nobody pressed for it: only for what this account is known to have bought.
fn may_send(account: &Account, listed: &Listed, is_free: bool) -> Result<(), Not> {
    let title = || listed.title.clone();
    if is_free {
        return Err(away("it wants a sign-in for what is free"));
    }
    match account.has_bought(&listed.id) {
        Some(true) => Ok(()),
        Some(false) if account.is_back(&listed.id) => Err(Not::Back(title())),
        Some(false) => Err(Not::Buy(title())),
        None => Err(away("it didn't say what was bought")),
    }
}

/// Who wants a file.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum By {
    /// Somebody pressed for it.
    Person,
    /// It is an update that goes in by itself.
    Itself,
    /// It is only tried, so nobody's token goes along.
    Trying,
}

/// Whether Themely says that it isn't bought. Any other 403 can be from somebody between, and says nothing of that.
fn is_unbought(said: &asking::Said) -> bool {
    said.status == 403 && said.json()["error"]["code"] == "not_purchased"
}

/// The file of this version. What is refused says why. The user's token goes along when Themely wants one for it. When somebody
/// pressed, that is so for each file that Themely wants one for, whatever the shelf says it costs. An update by itself asks [`may_send`] first.
/// It goes along at once with what is free and `is_new` here, when the user was told that this is among their downloads then.
async fn file(
    account: &Arc<Account>,
    (seen, by, is_new): (&Seen, By, bool),
    (listed, version): (&Listed, &Version),
) -> Result<Vec<u8>, Not> {
    let title = || listed.title.clone();
    if version.size > LARGEST_FILE {
        let title = title();
        return Err(Not::Say(format!(
            "{title} is larger than a package can be."
        )));
    }
    let how = How {
        pace: Pace::Person,
        // One more than it is, so a file that is too large is told as another file and not as a failure.
        largest: version.size as usize + 1,
        known: None,
        token: None,
        is_file: true,
    };
    let is_free = seen.shelf.get(&listed.id).is_some_and(|own| own.is_free());
    // It isn't asked too often: this belongs to what was asked just now.
    let again = How {
        pace: Pace::Own,
        ..how
    };
    let mut with = match by {
        By::Person if is_free && is_new => account.for_free().await,
        _ => None,
    };
    let how = How {
        token: with.as_ref(),
        ..how
    };
    let mut said = ask::any(&version.download, how).await?;
    if let Some(token) = with.take_if(|_| ask::is_no_token(&said)) {
        account.over(&token).await;
        // Nobody needs a sign-in for what is free.
        said = ask::any(&version.download, again).await?;
    }
    // Nobody's token goes along and nobody's purchases are asked for, so whatever it is, it isn't bought.
    if by == By::Trying && (said.status == 401 || is_unbought(&said)) {
        return Err(Not::Say(format!(
            "{} costs something, so it can't be tried here.",
            listed.title
        )));
    }
    if said.status == 401 {
        let token = match account.token().await? {
            Token::Out => return Err(Not::SignIn(title())),
            Token::Over => return Err(Not::SignInAgain(title())),
            Token::In(token) => token,
        };
        if by == By::Itself {
            may_send(account, listed, is_free)?;
        }
        let how = How {
            token: Some(&token),
            ..again
        };
        said = ask::any(&version.download, how).await?;
        if ask::is_no_token(&said) {
            account.over(&token).await;
            return Err(Not::SignInAgain(title()));
        }
        with = Some(token);
    }
    match said.status {
        200 => {
            version.check(&said.body).map_err(Not::Wrong)?;
            if let Some(token) = &with {
                account.got(token, &listed.id).await;
            }
            Ok(said.body)
        }
        403 if said.json()["error"]["code"] == "download_limit" => Err(Not::Limit(title())),
        _ if is_unbought(&said) => {
            // Something else was known of it until now, or it is one that this one needs.
            account.look(Pace::Own).await;
            let is_back = account.is_back(&listed.id);
            Err(if is_back { Not::Back } else { Not::Buy }(title()))
        }
        404 => Err(Not::Missing),
        410 => {
            let why = said.json()["reason"].as_str().unwrap_or_default().into();
            Err(Not::Pulled(why))
        }
        status => Err(Not::Away(format!("HTTP {status}"))),
    }
}

/// What Themely says of a file, and it is believed.
struct Said {
    word: Value,
    /// The number of the folder that has to come out of it.
    folder: String,
}

async fn said(seen: &Seen, (listed, version): (&Listed, &Version)) -> Result<Said, Not> {
    let how = How {
        pace: Pace::Person,
        largest: LARGEST_STATEMENT,
        known: None,
        token: None,
        is_file: false,
    };
    let word = ask::get(&version.statement, how).await?.body;
    let about = About {
        id: &listed.id,
        version: &version.version,
        file: &version.sha256,
    };
    let statement = Statement::read(&word, &seen.keys, &about).map_err(Not::Wrong)?;
    Ok(Said {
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
            return Err(self.is_off());
        }
        let got = self.got(packages, (seen, By::Person), chosen, own).await?;
        let packages = Arc::clone(packages);
        let looked = tokio::task::spawn_blocking(move || packages.offer_signed(&got)).await;
        looked.map_err(|_| Not::Failed)?.map_err(Not::Package)
    }

    /// Gets this one behind those it needs. None of it is looked into yet.
    pub(super) async fn got(
        &self,
        packages: &Arc<Packages>,
        (seen, by): (&Seen, By),
        chosen: (&Listed, &Version),
        own: Option<Vec<u8>>,
    ) -> Result<Vec<Signed>, Not> {
        let mut all = Vec::new();
        add(seen, packages, chosen, &mut Vec::new(), &mut all)?;
        let (mut own, mut got) = (own, Vec::new());
        for (listed, version) in all {
            let is_chosen = listed.id == chosen.0.id;
            // Before the file: one that can't go in isn't downloaded each time.
            let first = match by {
                By::Itself => Some(said(seen, (listed, version)).await?),
                By::Person | By::Trying => None,
            };
            let bytes = match own.take_if(|_| is_chosen) {
                Some(bytes) => bytes,
                None => {
                    let is_new = !packages.is_listed(&listed.id)?;
                    file(&self.account, (seen, by, is_new), (listed, version)).await?
                }
            };
            let Said { word, folder } = match first {
                Some(said) => said,
                None => said(seen, (listed, version)).await?,
            };
            got.push(Signed {
                id: listed.id.clone(),
                version: version.version.clone(),
                publisher: listed.author.login.clone(),
                bytes,
                word,
                folder,
            });
        }
        Ok(got)
    }
}
