//! Sending a package of the user's own to Themely: a sign-in of its own, a look at what would be sent, and the sending itself.
//!
//! Whoever has the token of that sign-in can send an update that goes live by itself, and that every Sidegrid then installs by itself. So it
//! is only in memory, until the user is done or Sidegrid closes. It is in no file, no log and no answer, and goes to Themely's own host only.
mod going;
mod look;
mod said;
mod sign_in;
mod version;

use super::account::{Asked, Code, LATE, Wish};
use super::ask::{self, How};
use super::get::By;
use super::{Not, Seen, Shop, lock};
use crate::displays::keys;
use crate::packages::sent::{self, Last, Names, Own};
use crate::packages::short;
use crate::packages::{self, Cover, Packages, Ready, Wanted, compare, sentences};
use crate::store::{Kind, Refused, Store};
use crate::{clock, log};
use said::{is_name, learn, outcome, place, refused, told_of};
use serde_json::{Value, json};
use sidegrid_formats::names::is_package;
use sidegrid_formats::{Access, Finding, Known, Level, Rule};
use sidegrid_sources::Secret;
use sidegrid_sources::asking::{Pace, Said};
use sign_in::{Waits, Who};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use version::{is_free_to_go, is_version, next};

const WISH: Wish = Wish {
    scopes: &["publish"],
    front: "thm_pub_",
    unknown: "Sending packages from Sidegrid isn't available on Themely yet. Save the file with File › Export, and send it in on Themely's website.",
};
const AUTHOR: &str = "/api/v1/author";
const PACKAGES: &str = "/api/v1/author/packages";
const SUBMISSIONS: &str = "/api/v1/submissions";
const BECOME: &str = "https://themely.dev/become-author";
const PUBLISHER: &str = "https://themely.dev/author/settings/packages";
const LARGEST: usize = 1024 * 1024;
/// Themely takes no larger file.
const LARGEST_SENT: usize = 8 * 1024 * 1024;
const LONGEST_AUTHOR: usize = 60;
/// So long what Themely says can be.
const LONGEST_SAID: usize = 500;
const MOST_FINDINGS: usize = 50;
const OVER: &str = "Your sign-in to send packages is over. Sign in again. Nothing was sent.";
/// What Themely says and nobody understands.
const ODD: &str = "Themely's answer can't be used. Update Sidegrid, or try again later.";
const LOST: &str = "The connection broke off, so it isn't known whether Themely has it. Send it again: the same file counts only once there.";
/// What has a maker of its own, by how its file ends.
const OF_SOMEBODY: [&str; 11] = [
    ".jpg", ".jpeg", ".png", ".webp", ".gif", ".avif", ".svg", ".mp4", ".webm", ".woff2", ".ttf",
];

/// What the user sends.
#[derive(Clone, PartialEq)]
pub struct Thing {
    /// A widget or a theme. None: a package that was installed from a folder.
    kind: Option<Kind>,
    /// `mine/load`, or the id of the package.
    name: String,
}

impl Thing {
    pub fn of(kind: &str, name: String) -> Option<Self> {
        let is_mine = || name.starts_with("mine/");
        let kind = match kind {
            "widget" if is_mine() => Some(Kind::Widgets),
            "theme" if is_mine() => Some(Kind::Themes),
            "package" if is_package(&name) => None,
            _ => return None,
        };
        Some(Self { kind, name })
    }

    /// As the list of what was sent has it.
    fn word(&self) -> String {
        let kind = self.kind.map_or("packages", Kind::word);
        format!("{kind} {}", self.name)
    }

    fn doc(&self, known: &Known) -> Option<Value> {
        let (_, id) = self.name.split_once('/')?;
        let all = match self.kind? {
            Kind::Widgets => &known.widgets,
            _ => &known.themes,
        };
        all.get(id).cloned()
    }
}

/// What was looked at last, and can be sent as it is.
#[derive(Clone)]
struct Draft {
    look: String,
    id: String,
    version: String,
    title: String,
    /// The same bytes are the same version at Themely, so they stay when nobody knows whether they arrived.
    bytes: Arc<Vec<u8>>,
    is_of_others: bool,
    stops: bool,
}

/// No `Debug`: the token is in it.
#[derive(Default)]
struct Now {
    token: Option<Secret>,
    who: Option<Who>,
    /// Goes up with each sign-in that is begun, and with each end: the one before counts no more.
    number: u64,
    waits: Option<Waits>,
    said: Option<String>,
    draft: Option<Draft>,
}

pub struct Sender {
    store: Arc<Store>,
    now: Mutex<Now>,
    /// One is sent at a time.
    sending: tokio::sync::Mutex<()>,
}

/// A text of Themely's as it is shown: one line of it, and not too long.
fn line(text: &str) -> String {
    let plain = sidegrid_scripts::clean(text);
    plain.trim().chars().take(LONGEST_SAID).collect()
}

fn asked(token: &Secret, pace: Pace) -> How<'_> {
    How {
        pace,
        largest: LARGEST,
        known: None,
        token: Some(token),
        is_file: false,
    }
}

fn code_of(said: &Said) -> String {
    let answer = said.json();
    answer["error"]["code"].as_str().unwrap_or_default().into()
}

impl Sender {
    pub fn new(store: Arc<Store>) -> Self {
        Self {
            store,
            now: Mutex::default(),
            sending: tokio::sync::Mutex::default(),
        }
    }

    /// Runs something that reads or writes the files.
    async fn with_store<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Store) -> Result<T, Refused> + Send + 'static,
    ) -> Result<T, Not> {
        let store = Arc::clone(&self.store);
        let done = tokio::task::spawn_blocking(move || work(&store)).await;
        let done = done.map_err(|_| Not::Failed)?;
        done.map_err(|why| packages::Not::from(why).into())
    }

    fn token(&self) -> Result<Secret, Not> {
        lock(&self.now).token.clone().ok_or(Not::NoSender)
    }

    /// As `WireSend`. The token isn't in it.
    fn told(&self) -> Value {
        let now = lock(&self.now);
        let mut told = json!({ "state": if now.token.is_some() { "in" } else { "out" } });
        if let Some(who) = &now.who {
            told["name"] = who.name.as_str().into();
            let missing = match &who.publisher {
                _ if !who.is_author => Some(("author", BECOME)),
                None => Some(("publisher", PUBLISHER)),
                Some(publisher) => {
                    told["publisher"] = publisher.as_str().into();
                    None
                }
            };
            if let Some((missing, page)) = missing {
                (told["missing"], told["page"]) = (missing.into(), page.into());
            }
        }
        if let Some(say) = &now.said {
            told["say"] = say.as_str().into();
        }
        if let Some(own) = now.waits.as_ref().filter(|own| own.until > Instant::now()) {
            told["signIn"] =
                json!({ "code": own.code, "page": own.page, "until": own.until_clock });
        }
        told
    }

    /// Forgets the sign-in, and what was looked at with it.
    fn end(&self, say: Option<&str>) {
        let mut now = lock(&self.now);
        let number = now.number + 1;
        *now = Now {
            number,
            said: say.map(str::to_string),
            ..Now::default()
        };
    }

    /// Themely takes this token no more. Somebody can have signed in again meanwhile.
    fn over(&self, used: &Secret) -> Not {
        let is_it = lock(&self.now).token.as_ref() == Some(used);
        if is_it {
            self.end(Some(OVER));
        }
        Not::NoSender
    }
}

impl Shop {
    /// Whether somebody is signed in to send, as `WireSend`. `is_now`: Themely is asked who it is.
    pub async fn sender(&self, is_now: bool) -> Value {
        let token = lock(&self.sender.now).token.clone();
        if let Some(token) = token.filter(|_| is_now && self.is_on) {
            self.sender.look_who(&token, Pace::Person).await;
        }
        self.sender.told()
    }

    pub async fn sign_in_to_send(&self) -> Result<Value, Not> {
        if !self.is_on {
            return Err(self.is_off());
        }
        self.sender.sign_in().await?;
        Ok(self.sender.told())
    }

    /// The user is done: nothing is left of the sign-in.
    pub fn done_sending(&self) -> Value {
        self.sender.end(None);
        self.sender.told()
    }
}
