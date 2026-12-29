//! Sending a package of the user's own to Themely: a sign-in of its own, a look at what would be sent, and the sending itself.
//!
//! Whoever has the token of that sign-in can send an update that goes live by itself, and that every Sidegrid then installs by itself. So it
//! is only in memory, until the user is done or Sidegrid closes. It is in no file, no log and no answer, and goes to Themely's own host only.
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
use serde_json::{Value, json};
use sidegrid_formats::names::is_package;
use sidegrid_formats::{Access, Finding, Known, Level, Rule};
use sidegrid_sources::Secret;
use sidegrid_sources::asking::{Pace, Said};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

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

/// Who is signed in, as Themely says it.
#[derive(Clone, Default)]
struct Who {
    name: String,
    publisher: Option<String>,
    is_author: bool,
}

/// The same while the code isn't typed in yet.
struct Waits {
    code: String,
    page: String,
    until: Instant,
    until_clock: u64,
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

/// The version after this one.
fn next(version: &str) -> String {
    let front = version.split('-').next().unwrap_or_default();
    let numbers: Vec<u64> = front.split('.').filter_map(|n| n.parse().ok()).collect();
    match numbers.as_slice() {
        [a, b, c] => format!("{a}.{b}.{}", c.saturating_add(1)),
        _ => "1.0.0".into(),
    }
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

/// How a submission stands, by what Themely says of it.
fn state(own: &Value) -> Option<(&'static str, Option<String>)> {
    let why = |text: &Value| text.as_str().map(line).filter(|text| !text.is_empty());
    if own["pulled"].is_object() {
        return Some(("pulled", why(&own["pulled"]["reason"])));
    }
    let is_over = own["check"]["status"] == "passed"
        && matches!(own["scan"]["status"].as_str(), Some("clean" | "skipped"));
    Some(match own["status"].as_str()? {
        "pending" if is_over && own["goesLive"] == "person" => ("person", None),
        "pending" => ("checking", None),
        // Its author hasn't shown it to anybody.
        "live" | "superseded" if own["productUrl"].is_null() => ("accepted", None),
        "live" | "superseded" => ("live", None),
        "rejected" => {
            let issues = own["check"]["report"]["issues"].as_array();
            let mut issues = issues.into_iter().flatten();
            let first = issues.find(|one| one["severity"] == "error");
            let first = first.and_then(|one| why(&one["message"]));
            ("refused", why(&own["reviewNote"]).or(first))
        }
        _ => return None,
    })
}

/// Puts what Themely says of it now into what is known of it.
fn learn(last: &mut Last, own: &Value) {
    if let Some((state, why)) = state(own) {
        (last.state, last.why) = (state.into(), why);
    }
    let page = |name: &str| own[name].as_str().and_then(ask::page);
    if let Some(page) = page("editUrl") {
        last.edit_url = Some(page);
    }
    last.product_url = page("productUrl");
}

/// As `WireSent`.
fn told_of(id: &str, own: &Own) -> Option<Value> {
    let last = own.last.as_ref()?;
    let mut told = json!({
        "id": id, "title": own.title, "version": last.version, "at": last.at, "state": last.state,
    });
    let more = [
        ("why", &last.why),
        ("page", &last.product_url),
        ("edit", &last.edit_url),
    ];
    for (name, text) in more {
        if let Some(text) = text {
            told[name] = text.as_str().into();
        }
    }
    Some(told)
}

/// What Themely has against it, as the checker here says such things.
fn refused(answer: &Value) -> packages::Not {
    let text = |own: &Value, key: &str| own[key].as_str().map(line).unwrap_or_default();
    let issues = answer["report"]["issues"].as_array();
    let issues = issues.into_iter().flatten();
    let mut errors: Vec<Finding> = issues
        .filter(|one| one["severity"] == "error")
        .map(|one| Finding {
            rule: Rule::Format,
            level: Level::Error,
            file: text(one, "file"),
            at: place(&text(one, "file"), &text(one, "field")),
            problem: text(one, "message"),
            fix: String::new(),
        })
        .collect();
    let more = errors.len().saturating_sub(MOST_FINDINGS);
    errors.truncate(MOST_FINDINGS);
    packages::Not::Refused(errors, more)
}

/// Where something is in a package: the page doesn't know which file it is about.
fn place(file: &str, at: &str) -> String {
    match (file, at) {
        (file, "") => file.into(),
        ("", at) => at.into(),
        (file, at) => format!("{file}: {at}"),
    }
}

/// What it may do that the version before couldn't, or that is said in other words now.
struct Changed {
    new: Vec<Access>,
    is_reworded: bool,
}

/// `before` as Themely has it. None: that can't be read.
fn changed(before: &Value, now: &[Access]) -> Option<Changed> {
    let one = |own: &Value| {
        let text = |key: &str| own[key].as_str().map(str::to_string);
        Some((text("id")?, (text("title")?, text("detail")?)))
    };
    let before: Option<BTreeMap<_, _>> = before.as_array()?.iter().map(one).collect();
    let before = before?;
    let new = now.iter().filter(|own| !before.contains_key(&own.id));
    let is_other = |own: &Access| {
        let known = before.get(&own.id);
        known.is_some_and(|(title, detail)| *title != own.title || *detail != own.detail)
    };
    Some(Changed {
        new: new.cloned().collect(),
        is_reworded: now.iter().any(is_other),
    })
}

/// What happens to it after the checks: `goes`, `because` and `more` of `WireSendLook`. Only what is certain is said to be so.
fn outcome(own: &Value, now: &[Access]) -> (&'static str, Option<&'static str>, Vec<Access>) {
    let signed = &own["signed"];
    if own["exists"] == false || (signed.is_null() && own["nextGoesLive"] == "person") {
        return ("person", Some("first"), Vec::new());
    }
    match (own["nextGoesLive"].as_str(), changed(&signed["may"], now)) {
        (Some("person"), _) if own["productUrl"].is_null() => {
            ("person", Some("unpublished"), Vec::new())
        }
        (Some("person"), _) => ("person", Some("other"), Vec::new()),
        (Some("itself"), Some(changed)) if !changed.new.is_empty() => {
            ("person", Some("more"), changed.new)
        }
        // The words can be another version's of the checker, and Themely's own are the same as before then.
        (Some("itself"), Some(changed)) if !changed.is_reworded => ("itself", None, Vec::new()),
        _ => ("unknown", None, Vec::new()),
    }
}

/// The names in the version that people have, for when nobody here knows them any more. An error: it isn't one of this thing.
fn names_there(thing: &Thing, title: &str, known: &Known, has_plugin: bool) -> Result<Names, Not> {
    let (own, others) = match thing.kind {
        Some(Kind::Widgets) => (&known.widgets, known.themes.len()),
        _ => (&known.themes, known.widgets.len()),
    };
    let is_like_it = own.len() == 1 && others == 0 && known.screens.is_empty() && !has_plugin;
    let (true, Some(name)) = (is_like_it, own.keys().next()) else {
        let say = format!(
            "What is on Themely as {} has other things in it than “{title}”, and whoever has it would lose those. Choose another name.",
            known.id
        );
        return Err(Not::Say(say));
    };
    let names = BTreeMap::from([(thing.name.clone(), name.clone())]);
    Ok(match thing.kind {
        Some(Kind::Widgets) => Names {
            widgets: names,
            ..Names::default()
        },
        _ => Names {
            themes: names,
            ..Names::default()
        },
    })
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

    async fn sign_in(self: &Arc<Self>) -> Result<(), Not> {
        let number = {
            let mut now = lock(&self.now);
            now.number += 1;
            (now.waits, now.said) = (None, None);
            now.number
        };
        let code = Code::get(&WISH).await?;
        {
            let mut now = lock(&self.now);
            if now.number != number {
                return Ok(());
            }
            now.waits = Some(Waits {
                code: code.code.clone(),
                page: code.page.clone(),
                until: Instant::now() + code.lasts,
                until_clock: clock::millis() + code.lasts.as_millis() as u64,
            });
        }
        let own = Arc::clone(self);
        tokio::spawn(async move { own.until_typed_in(number, code).await });
        Ok(())
    }

    async fn until_typed_in(self: Arc<Self>, number: u64, code: Code) {
        let mut every = code.every;
        let (token, why) = loop {
            tokio::time::sleep(every).await;
            let until = {
                let now = lock(&self.now);
                let own = now.waits.as_ref().filter(|_| now.number == number);
                own.map(|own| own.until)
            };
            let Some(until) = until else { return };
            if until <= Instant::now() {
                break (None, Some(LATE));
            }
            match code.asked().await {
                Asked::Waiting => {}
                Asked::Slower => every += Duration::from_secs(5),
                Asked::Over(why) => break (None, Some(why)),
                Asked::Done(token) => break (Some(token), None),
            }
        };
        {
            let mut now = lock(&self.now);
            // Ended, or begun anew: this one counts no more.
            if now.number != number {
                return;
            }
            now.waits = None;
            now.said = why.map(str::to_string);
            if let Some(token) = &token {
                (now.token, now.who, now.draft) = (Some(token.clone()), None, None);
            }
        }
        if let Some(token) = token {
            self.look_who(&token, Pace::Own).await;
        }
    }

    /// Asks Themely who is signed in. Why not is said where that is told.
    async fn look_who(&self, token: &Secret, pace: Pace) {
        let who = match ask::any(AUTHOR, asked(token, pace)).await {
            Ok(said) if said.status == 200 => {
                let own = said.json()["author"].take();
                let publisher = own["publisherName"].as_str();
                // What would be no name of a package is none to send one by.
                let publisher = publisher.filter(|own| is_package(&format!("{own}.a")));
                Ok(Who {
                    name: line(own["name"].as_str().unwrap_or_default()),
                    publisher: publisher.map(str::to_string),
                    is_author: own.is_object(),
                })
            }
            Ok(said) if said.status == 403 && code_of(&said) == "insufficient_scope" => {
                Ok(Who::default())
            }
            Ok(said) if ask::is_no_token(&said) => {
                self.over(token);
                return;
            }
            Ok(said) => Err(Not::Away(format!("HTTP {}", said.status))),
            Err(why) => Err(why),
        };
        let mut now = lock(&self.now);
        if now.token.as_ref() != Some(token) {
            return;
        }
        match who {
            Ok(who) => (now.who, now.said) = (Some(who), None),
            Err(why) => now.said = Some(why.to_string()),
        }
    }

    /// What Themely has of this package.
    async fn standing(&self, token: &Secret, id: &str, version: &str) -> Result<Value, Not> {
        let path = format!("{PACKAGES}/{id}?version={version}");
        let said = ask::any(&path, asked(token, Pace::Person)).await?;
        match said.status {
            200 => Ok(said.json()["package"].take()),
            _ if ask::is_no_token(&said) => Err(self.over(token)),
            status => Err(self.why_not(status, &said.json(), id)),
        }
    }

    /// Why Themely doesn't take it, for the user.
    fn why_not(&self, status: u16, answer: &Value, id: &str) -> Not {
        let error = &answer["error"];
        let say = match error["code"].as_str().unwrap_or_default() {
            "namespace_denied" => format!(
                "{id} belongs to somebody else on Themely, or its name begins with another publisher than yours. Choose another name."
            ),
            "too_large" => "Themely takes packages of 8 MB at most. Use smaller pictures.".into(),
            "invalid_package" if answer["report"]["issues"].is_array() => {
                return refused(answer).into();
            }
            _ => match error["message"].as_str().map(line) {
                Some(why) if !why.is_empty() && status < 500 => {
                    format!("Themely didn't take it: {why}")
                }
                _ => return Not::Away(format!("HTTP {status}")),
            },
        };
        Not::Say(say)
    }

    /// Asks how what was sent stands now, and keeps it.
    async fn look_again(&self, id: String, own: Last, token: &Secret) -> Result<(), Not> {
        // It is what Themely said, and becomes a part of an address.
        if !is_name(&own.submission) {
            return Ok(());
        }
        let path = format!("{SUBMISSIONS}/{}", own.submission);
        let said = ask::any(&path, asked(token, Pace::Own)).await?;
        if ask::is_no_token(&said) {
            return Err(self.over(token));
        }
        // It can be of another account.
        if said.status != 200 {
            return Ok(());
        }
        let submission = said.json()["submission"].take();
        self.with_store(move |store| {
            sent::change(store, |list| {
                let last = list.packages.get_mut(&id).and_then(|own| own.last.as_mut());
                if let Some(last) = last.filter(|last| last.submission == own.submission) {
                    learn(last, &submission);
                }
            })
        })
        .await
    }
}

/// What Themely may call a submission.
fn is_name(name: &str) -> bool {
    let is_one = |b: u8| b.is_ascii_alphanumeric() || b == b'-';
    (1..=80).contains(&name.len()) && name.bytes().all(is_one)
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

    /// What a package of this says of itself to begin with, as `WireSendAbout`.
    pub async fn about_to_send(
        &self,
        packages: &Arc<Packages>,
        thing: Thing,
    ) -> Result<Value, Not> {
        let packages = Arc::clone(packages);
        let told = self.sender.with_store(move |store| {
            let list = store.within(sent::read)?;
            let before = list.of(&thing.word());
            let last = before.and_then(|(id, own)| told_of(id, own));
            let mut told = if thing.kind.is_none() {
                let Ok(own) = packages.to_send(&thing.name) else {
                    return Err(Refused::Missing);
                };
                let text = |key: &str| own[key].as_str().unwrap_or_default();
                let credits = own["credits"].as_array().cloned().unwrap_or_default();
                let name = thing.name.split_once('.').map_or("", |(_, name)| name);
                json!({
                    "short": name, "title": text("title"), "about": text("about"), "license": text("license"),
                    "credits": credits, "version": text("version"), "fixed": true,
                })
            } else {
                let known = store.within(|root| Known::read(&root.join("mine"), "mine"));
                let doc = thing.doc(&known).ok_or(Refused::Missing)?;
                let title = doc["title"].as_str().unwrap_or_default();
                match before {
                    Some((id, own)) => json!({
                        "short": id.split_once('.').map_or("", |(_, name)| name), "title": own.title, "about": own.about,
                        "license": own.license, "credits": own.credits, "fixed": false,
                        "version": own.last.as_ref().map_or("1.0.0".into(), |last| next(&last.version)),
                    }),
                    None => json!({
                        "short": short(title, ""), "title": title, "about": doc["about"].as_str().unwrap_or_default(),
                        "license": "", "credits": [], "version": "1.0.0", "fixed": false,
                    }),
                }
            };
            if let Some((id, _)) = before {
                told["id"] = id.as_str().into();
            }
            if let Some(last) = last {
                told["last"] = last;
            }
            Ok(told)
        });
        told.await
    }

    /// Puts it together, asks Themely what it has of it, and says what would happen, as `WireSendLook`. Nothing is sent.
    pub async fn look_at_send(
        &self,
        packages: &Arc<Packages>,
        (thing, name, mut cover): (Thing, String, Cover),
        pc: String,
    ) -> Result<Value, Not> {
        if !self.is_on {
            return Err(self.is_off());
        }
        let sender = &self.sender;
        let token = sender.token()?;
        let who = lock(&sender.now).who.clone().unwrap_or_default();
        let publisher = who.publisher.ok_or(Not::NoSender)?;
        // What was looked at before isn't what the user sees from here on.
        lock(&sender.now).draft = None;
        let id = match thing.kind {
            Some(_) => format!("{publisher}.{}", name.trim()),
            None => thing.name.clone(),
        };
        if !is_package(&id) {
            let say = "The name on Themely is small letters, digits and dashes, such as load-tile, at most 48. A few words are taken.";
            return Err(Not::Say(say.into()));
        }
        if let Some(why) = lacks(&cover).filter(|_| thing.kind.is_some()) {
            return Err(Not::Say(why.into()));
        }
        let (own_packages, own_thing) = (Arc::clone(packages), thing.clone());
        let fixed = move |_: &Store| match own_thing.kind {
            Some(_) => Ok(Value::Null),
            None => own_packages
                .to_send(&own_thing.name)
                .map_err(|_| Refused::Missing),
        };
        let fixed = sender.with_store(fixed).await?;
        if let Some(version) = fixed["version"].as_str() {
            cover.version = version.into();
        }
        let there = sender.standing(&token, &id, &cover.version).await?;
        let is_there = there["exists"].as_bool();
        let is_there = is_there.ok_or_else(|| Not::Say(ODD.into()))?;
        is_free_to_go(&there, &cover.version)?;

        let list = sender.with_store(|store| store.within(sent::read)).await?;
        cover.names = match list.packages.get(&id) {
            Some(own) if own.of == thing.word() => own.names.clone(),
            Some(own) => self.taken_over(&thing, &id, own).await?,
            None if is_there && thing.kind.is_some() => {
                self.names_of(packages, &thing, &id, &cover.title).await?
            }
            None => Names::default(),
        };
        cover.id = Some(id.clone());
        cover.author = match who.name.is_empty() {
            true => publisher,
            false => who.name.chars().take(LONGEST_AUTHOR).collect(),
        };
        let (own_packages, own_thing) = (Arc::clone(packages), thing.clone());
        let own_cover = cover.clone();
        let ready = tokio::task::spawn_blocking(move || match own_thing.kind {
            None => own_packages.ready_installed(&own_thing.name),
            Some(kind) => {
                let wanted = Wanted {
                    page: None,
                    name: own_thing.name,
                    kind,
                    alerts: None,
                    title: Some(own_cover.title.clone()),
                    author: Some(own_cover.author.clone()),
                };
                own_packages.ready(&wanted, own_cover, &pc)
            }
        });
        let ready = ready.await.map_err(|_| Not::Failed)??;
        if ready.bytes.len() > LARGEST_SENT {
            let say = "It is larger than the 8 MB that Themely takes. Use smaller pictures.";
            return Err(Not::Say(say.into()));
        }
        let costs = self.needed(&ready).await?;
        self.keep_names(&thing, &id, &cover, &ready).await?;
        let (draft, told) = looked(&id, ready, &there, costs)?;
        let mut now = lock(&sender.now);
        // Signed out meanwhile, or in as somebody else.
        if now.token.as_ref() != Some(&token) {
            return Err(Not::NoSender);
        }
        now.draft = Some(draft);
        Ok(told)
    }

    /// Another thing was sent by this name. When that is gone, this one is in its place from now on.
    async fn taken_over(&self, thing: &Thing, id: &str, own: &Own) -> Result<Names, Not> {
        let other = own.of.clone();
        let (kind, name) = other.split_once(' ').unwrap_or_default();
        let is_same_kind = thing.kind.is_some_and(|own| own.word() == kind);
        let (own_kind, own_name) = (thing.kind, name.to_string());
        let is_gone = self.sender.with_store(move |store| {
            let known = store.within(|root| Known::read(&root.join("mine"), "mine"));
            let before = Thing {
                kind: own_kind,
                name: own_name,
            };
            Ok(before.doc(&known).is_none())
        });
        if !is_same_kind || !is_gone.await? {
            let title = &own.title;
            return Err(Not::Say(format!(
                "“{title}” was sent as {id} already, and whoever has it would get this in its place. Choose another name."
            )));
        }
        let mut names = own.names.clone();
        let all = match thing.kind {
            Some(Kind::Widgets) => &mut names.widgets,
            _ => &mut names.themes,
        };
        if let Some(there) = all.remove(name) {
            all.insert(thing.name.clone(), there);
        }
        Ok(names)
    }

    /// Reads the names from the version that people have. When nobody can have one, any name will do.
    async fn names_of(
        &self,
        packages: &Arc<Packages>,
        thing: &Thing,
        id: &str,
        title: &str,
    ) -> Result<Names, Not> {
        let seen: Arc<Seen> = self.current().await?;
        let Some(listed) = seen.catalog.package(id) else {
            return Ok(Names::default());
        };
        let Some(version) = listed.latest() else {
            return Ok(Names::default());
        };
        let got = self.got(packages, (&seen, By::Person), (listed, version), None);
        let own = got.await?.pop().ok_or(Not::Missing)?;
        let (packages, thing) = (Arc::clone(packages), thing.clone());
        let title = title.to_string();
        let read = tokio::task::spawn_blocking(move || {
            let (package, _) = packages.unpacked(&own)?;
            let known = Known::read(package.path(), &own.id);
            let has_plugin = package.path().join("plugin").is_dir();
            names_there(&thing, &title, &known, has_plugin)
        });
        read.await.map_err(|_| Not::Failed)?
    }

    /// What it needs has to be on Themely, or nobody could install it. Gives what of that costs something.
    async fn needed(&self, ready: &Ready) -> Result<Vec<String>, Not> {
        let needs = ready.manifest["needs"]["packages"].as_object();
        let needs: Vec<&String> = needs.into_iter().flatten().map(|(id, _)| id).collect();
        if needs.is_empty() {
            return Ok(Vec::new());
        }
        let seen = self.current().await?;
        let mut costs = Vec::new();
        for id in needs {
            let listed = seen.catalog.package(id);
            let Some(listed) = listed.filter(|own| own.latest().is_some()) else {
                return Err(Not::Say(format!(
                    "It needs {id}, which isn't on Themely, so nobody could use it. Take that out of it, or send {id} first."
                )));
            };
            if seen.shelf.get(id).is_none_or(|own| !own.is_free()) {
                costs.push(listed.title.clone());
            }
        }
        Ok(costs)
    }

    /// Writes down what everything in it is called, before anybody can have it.
    async fn keep_names(
        &self,
        thing: &Thing,
        id: &str,
        cover: &Cover,
        ready: &Ready,
    ) -> Result<(), Not> {
        let title = ready.manifest["title"].as_str().unwrap_or_default();
        let (id, own) = (
            id.to_string(),
            Own {
                of: thing.word(),
                title: title.into(),
                about: cover.about.clone(),
                license: cover.license.clone(),
                credits: cover.credits.clone(),
                names: ready.names.clone(),
                last: None,
            },
        );
        self.sender
            .with_store(move |store| {
                sent::change(store, |list| {
                    let last = list.packages.remove(&id).and_then(|before| before.last);
                    list.packages.insert(id, Own { last, ..own });
                })
            })
            .await
    }

    /// Sends what was looked at, and nothing else. Gives how it stands, as `WireSent`.
    pub async fn send(&self, look: &str, changes: &str, is_mine: bool) -> Result<Value, Not> {
        if !self.is_on {
            return Err(self.is_off());
        }
        let sender = &self.sender;
        let _one = sender.sending.lock().await;
        let token = sender.token()?;
        let draft = lock(&sender.now).draft.clone();
        let draft = draft.filter(|own| own.look == look).ok_or(Not::Missing)?;
        if draft.stops {
            let say =
                "Themely takes no theme that the checker has a warning for. Mend those first.";
            return Err(Not::Say(say.into()));
        }
        if draft.is_of_others && !is_mine {
            let say = "Say first that you made the pictures and fonts in it, or may share them.";
            return Err(Not::Say(say.into()));
        }
        let texts = [("changelog", changes)];
        let file = ("file", draft.bytes.as_slice());
        let said = ask::file(SUBMISSIONS, &token, file, &texts).await;
        let said = said.map_err(|why| match why {
            Not::Away(why) => {
                log::say(&format!("a package didn't get to Themely: {why}"));
                Not::Say(LOST.into())
            }
            why => why,
        })?;
        let mut answer = said.json();
        if said.status != 202 {
            if ask::is_no_token(&said) {
                return Err(sender.over(&token));
            }
            return Err(sender.why_not(said.status, &answer, &draft.id));
        }
        let submission = answer["submission"].take();
        let name = submission["id"].as_str().filter(|name| is_name(name));
        let mut last = Last {
            version: draft.version.clone(),
            submission: name.unwrap_or_default().into(),
            at: clock::millis(),
            state: "checking".into(),
            why: None,
            product_url: None,
            edit_url: None,
        };
        learn(&mut last, &submission);
        let own = Own {
            title: draft.title.clone(),
            last: Some(last.clone()),
            ..Own::default()
        };
        let told = told_of(&draft.id, &own).ok_or(Not::Failed)?;
        log::say(&format!(
            "{} {} was sent to Themely",
            draft.id, draft.version
        ));
        let id = draft.id;
        let kept = sender.with_store(move |store| {
            sent::change(store, |list| {
                if let Some(own) = list.packages.get_mut(&id) {
                    own.last = Some(last);
                }
            })
        });
        if kept.await.is_err() {
            // It is there all the same, and its names were written before.
            log::say("what was sent to Themely can't be written down");
        }
        Ok(told)
    }

    /// The last version of all that was sent, as `WireSentAll`. `is_now`: Themely is asked, when somebody is signed in.
    pub async fn sent(&self, is_now: bool) -> Result<Value, Not> {
        let sender = &self.sender;
        let read = || sender.with_store(|store| store.within(sent::read));
        let mut say = None;
        let token = lock(&sender.now).token.clone();
        if let Some(token) = token.filter(|_| is_now && self.is_on) {
            for (id, own) in read().await?.packages {
                let is_over = |last: &Last| matches!(last.state.as_str(), "refused" | "pulled");
                let Some(last) = own.last.filter(|last| !is_over(last)) else {
                    continue;
                };
                if let Err(why) = sender.look_again(id, last, &token).await {
                    say = Some(why.to_string());
                    break;
                }
            }
        }
        // What everybody can get is live, whoever is signed in.
        let seen = self.kept().await;
        let is_live = |id: &str, version: &str| {
            let own = seen.as_ref().and_then(|seen| seen.catalog.package(id));
            own.is_some_and(|own| own.versions.iter().any(|one| one.version == version))
        };
        let list = read().await?;
        let mut all: Vec<Value> = list
            .packages
            .iter()
            .filter_map(|(id, own)| {
                let mut told = told_of(id, own)?;
                let version = told["version"].as_str().unwrap_or_default();
                if told["state"] != "pulled" && is_live(id, version) {
                    told["state"] = "live".into();
                }
                Some(told)
            })
            .collect();
        all.sort_by_key(|own| std::cmp::Reverse(own["at"].as_u64()));
        let mut told = json!({ "sent": all });
        if let Some(say) = say {
            told["say"] = say.into();
        }
        Ok(told)
    }
}

/// What the user has to fill in first.
fn lacks(cover: &Cover) -> Option<&'static str> {
    if cover.title.is_empty() {
        return Some("Give it a title first.");
    }
    if cover.license.is_empty() {
        return Some("Choose a licence first. It says what others may do with it.");
    }
    if !is_version(&cover.version) {
        return Some("A version is three numbers with dots between, such as 1.2.0.");
    }
    None
}

/// As `sidegrid.json` has it, and nothing that would be more than that in an address.
fn is_version(version: &str) -> bool {
    let (numbers, word) = version.split_once('-').unwrap_or((version, "a"));
    let is_number = |n: &str| {
        !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && (n == "0" || !n.starts_with('0'))
    };
    let is_letter = |b: u8| b.is_ascii_alphanumeric() || b == b'.' || b == b'-';
    version.len() <= 40
        && numbers.split('.').count() == 3
        && numbers.split('.').all(is_number)
        && !word.is_empty()
        && word.bytes().all(is_letter)
}

/// Whether Themely takes this version now. One it refused is not higher than any, and still can't be used again.
fn is_free_to_go(there: &Value, version: &str) -> Result<(), Not> {
    if let Some(waiting) = there["waiting"]["version"].as_str().map(line) {
        return Err(Not::Say(format!(
            "Version {waiting} still waits at Themely, and only one can. Wait for it, or withdraw it there first."
        )));
    }
    let taken = there["taken"].as_array().map_or(&[][..], Vec::as_slice);
    let is_taken = |version: &str| taken.iter().any(|own| own == version);
    let free = |after: &str| {
        let mut free = next(after);
        while is_taken(&free) {
            free = next(&free);
        }
        free
    };
    let highest = there["highest"].as_str().map(line);
    if let Some(highest) = highest.filter(|own| compare(version, own) != Ordering::Greater) {
        return Err(Not::Say(format!(
            "Version {highest} is on Themely already, so this one has to be higher, such as {}.",
            free(&highest)
        )));
    }
    if is_taken(version) {
        return Err(Not::Say(format!(
            "Version {version} was sent before, and Themely takes a number only once. Choose another, such as {}.",
            free(version)
        )));
    }
    Ok(())
}

/// What there is to send, and what the user has to know of it.
fn looked(
    id: &str,
    ready: Ready,
    there: &Value,
    costs: Vec<String>,
) -> Result<(Draft, Value), Not> {
    let kinds = |kind: &str| ready.files.iter().any(|file| file.starts_with(kind));
    let is_of_others = ready.files.iter().any(|file| {
        let file = file.to_lowercase();
        OF_SOMEBODY.iter().any(|ending| file.ends_with(ending))
    });
    let only_screens =
        kinds("screens/") && !["plugin/", "widgets/", "themes/"].into_iter().any(kinds);
    if only_screens {
        let say = "Themely doesn't take a package with nothing but screens yet.";
        return Err(Not::Say(say.into()));
    }
    // As Themely has it: whatever isn't in the folder of something else is about the theme.
    let is_of_theme = |file: &str| {
        let elsewhere = ["plugin/", "widgets/", "screens/"];
        kinds("themes/") && !elsewhere.iter().any(|kind| file.starts_with(kind))
    };
    let findings: Vec<&Finding> = ready.report.findings.iter().take(MOST_FINDINGS).collect();
    let mut warnings = ready
        .report
        .findings
        .iter()
        .filter(|f| f.level == Level::Warning);
    let stops = warnings.any(|f| is_of_theme(&f.file));
    let findings: Vec<Value> = findings
        .into_iter()
        .map(|f| json!({ "level": f.level, "at": place(&f.file, &f.at), "problem": f.problem, "fix": f.fix }))
        .collect();
    let (goes, because, more) = outcome(there, &ready.report.access);
    let text = |key: &str| ready.manifest[key].as_str().unwrap_or_default().to_string();
    let draft = Draft {
        look: keys::new().ok_or(Not::Failed)?,
        id: id.into(),
        version: text("version"),
        title: text("title"),
        bytes: Arc::new(ready.bytes),
        is_of_others,
        stops,
    };
    let mut told = json!({
        "look": draft.look, "id": id, "title": draft.title, "version": draft.version, "bytes": draft.bytes.len(),
        "inside": ready.inside, "left": ready.left, "may": sentences(&ready.report.access), "findings": findings,
        "stops": stops, "others": is_of_others, "costs": costs, "goes": goes, "more": sentences(&more),
    });
    if let Some(because) = because {
        told["because"] = because.into();
    }
    if let Some(before) = there["signed"]["version"].as_str() {
        told["before"] = line(before).into();
    }
    Ok((draft, told))
}
