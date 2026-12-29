//! The user's account on Themely: signing in with a code, what it bought, likes and downloaded, and signing out. No money and no card is
//! ever here.
//!
//! The token goes to Themely's own host and nowhere else, and only with what needs it: the questions what was bought and what is in the
//! library, the file of a package that Themely wants a sign-in for, and that of a free one which is installed, so that it is among the user's
//! downloads there. No page is ever told it, and nothing here says it: not in an error, and not in the log.
use super::ask::{self, How};
use super::kept::{self, Bought, Library};
use super::{Not, away};
use crate::connections::Saved;
use crate::store::{Refused, Store};
use crate::{clock, log, packages};
use serde_json::{Value, json};
use sidegrid_formats::names::is_package;
use sidegrid_sources::Secret;
use sidegrid_sources::asking::{Pace, Said};
use std::collections::{BTreeSet, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const CODE: &str = "/api/v1/device/code";
const TOKEN: &str = "/api/v1/device/token";
const PURCHASES: &str = "/api/v2/purchases";
const LIBRARY: &str = "/api/v2/library";
const GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";
/// What Sidegrid is called there.
const CLIENT: (&str, &str) = ("client_id", "sidegrid");
/// All that it wants: to download what the user bought, and to see their favourites and downloads. A Themely that doesn't know the second is
/// asked for the first alone.
const SCOPES: [&str; 2] = ["download library", "download"];
/// What each token for that begins with.
const FRONT: &str = "thm_app_";
const OWN: Wish = Wish {
    scopes: &SCOPES,
    front: FRONT,
    unknown: NO_CODE,
};
/// Kept in the place of a token that Themely takes no more, so the user is told that also after a restart. It is no token.
const OVER: &str = "over";
const LARGEST: usize = 1024 * 1024;
/// So many of each Themely says.
const MOST: usize = 500;
const LONGEST: usize = 512;
/// Themely says itself how many seconds its code is good for, but never longer than this.
const CODE_LASTS: u64 = 30 * 60;
/// Who asked what was bought waits so long for the library too. After that it comes by itself.
const SOON: Duration = Duration::from_secs(3);
/// So long it is said why something didn't work.
const LATELY: Duration = Duration::from_secs(5 * 60);

pub(super) const LATE: &str = "Code expired. Request a new one.";
const REFUSED: &str = "Themely sign-in cancelled. Sign in again to connect.";
const NOT_TAKEN: &str = "Themely sign-in failed. Request a new code.";
const NOT_SAVED: &str = "The sign-in couldn't be saved. Get a new code.";
const NO_CODE: &str = "Can't get a Themely code. Try again later.";
const STAYS: &str = "Signed out for now. Sidegrid couldn't save this change. After restarting, check your account and sign out again if needed.";
const ELSEWHERE: &str = "Themely named a page that isn't its own, so Sidegrid doesn't open it. You aren't signed in. Try again later.";

#[derive(Clone, PartialEq)]
pub enum Token {
    /// Nobody is signed in.
    Out,
    In(Secret),
    /// It ran out, or was taken back on Themely.
    Over,
}

/// What a sign-in is for.
pub(super) struct Wish {
    /// What it wants. When Themely doesn't know that, the next one.
    pub scopes: &'static [&'static str],
    /// What each token for that begins with.
    pub front: &'static str,
    /// Said when Themely knows none of them.
    pub unknown: &'static str,
}

/// A code that the user is to type in. No `Debug`: whoever has `device` gets the token.
pub(super) struct Code {
    device: Secret,
    pub code: String,
    pub page: String,
    pub lasts: Duration,
    pub every: Duration,
    front: &'static str,
}

/// The same while Themely is asked whether they did.
struct Waits {
    code: String,
    page: String,
    until: Instant,
    /// The same by the clock, in milliseconds since 1970.
    until_clock: u64,
}

#[derive(Default)]
struct Now {
    /// None: it wasn't read yet.
    token: Option<Token>,
    /// Goes up with each sign-in that is begun, and with each sign-out: the one before counts no more.
    number: u64,
    waits: Option<Waits>,
    bought: Bought,
    /// Why the last sign-in or the last look at what was bought didn't work.
    said: Option<(Instant, String)>,
}

pub struct Account {
    store: Arc<Store>,
    saved: Arc<Saved>,
    /// Held while the files are changed and `now` with them, so that they never say two things. Taken before `now`.
    files: Mutex<()>,
    /// Never held while something waits.
    now: Mutex<Now>,
    /// Held while Themely is asked what was bought, with when it was asked last.
    asking: tokio::sync::Mutex<Option<Instant>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What came of asking whether the code was typed in.
pub(super) enum Asked {
    Waiting,
    Slower,
    /// With how long Themely takes it, when it says so.
    Done(Secret, Option<Duration>),
    Over(&'static str),
}

fn is_token(text: &str, front: &str) -> bool {
    text.starts_with(front) && text.len() <= LONGEST && text.bytes().all(|b| b.is_ascii_graphic())
}

impl Code {
    pub async fn get(wish: &'static Wish) -> Result<Self, Not> {
        let is_unknown =
            |said: &Said| said.status == 400 && said.json()["error"] == "invalid_scope";
        let (mut scopes, mut pace) = (wish.scopes.iter(), Pace::Person);
        let said = loop {
            let scope = scopes.next().ok_or_else(|| Not::Say(wish.unknown.into()))?;
            let said = ask::form(CODE, &[CLIENT, ("scope", scope)], pace).await?;
            if !is_unknown(&said) {
                break said;
            }
            pace = Pace::Own;
        };
        let answer = said.json();
        let text = |name: &str| answer[name].as_str().unwrap_or_default().to_string();
        let seconds = |name: &str| answer[name].as_u64().unwrap_or_default();
        let (device, code) = (text("device_code"), text("user_code"));
        let is_one = |c: char| c.is_ascii_alphanumeric() || c == '-';
        let is_good = said.status == 200
            && (1..=LONGEST).contains(&device.len())
            && (1..=20).contains(&code.len())
            && code.chars().all(is_one)
            && seconds("expires_in") > 0;
        if !is_good {
            return Err(Not::Say(NO_CODE.into()));
        }
        let page = ask::page(&text("verification_uri"));
        Ok(Self {
            device: Secret::new(device),
            code,
            page: page.ok_or_else(|| Not::Say(ELSEWHERE.into()))?,
            lasts: Duration::from_secs(seconds("expires_in").min(CODE_LASTS)),
            every: Duration::from_secs(seconds("interval").clamp(1, 60)),
            front: wish.front,
        })
    }

    /// Whether it was typed in. When Themely can't be reached that is as if it wasn't yet.
    pub async fn asked(&self) -> Asked {
        let form = [
            CLIENT,
            ("grant_type", GRANT),
            ("device_code", self.device.expose()),
        ];
        let Ok(said) = ask::form(TOKEN, &form, Pace::Own).await else {
            return Asked::Waiting;
        };
        let answer = said.json();
        if said.status == 200 {
            let token = answer["access_token"].as_str();
            let token = token.filter(|own| is_token(own, self.front));
            let lasts = answer["expires_in"].as_u64().map(Duration::from_secs);
            return token.map_or(Asked::Over(NOT_TAKEN), |own| {
                Asked::Done(Secret::new(own), lasts)
            });
        }
        match answer["error"].as_str() {
            Some("authorization_pending") => Asked::Waiting,
            Some("slow_down") => Asked::Slower,
            Some("access_denied") => Asked::Over(REFUSED),
            Some("expired_token" | "invalid_grant") => Asked::Over(LATE),
            _ => Asked::Over(NOT_TAKEN),
        }
    }
}

/// What was bought, as Themely says it. None: that is no answer to this.
fn purchases(answer: &Value) -> Option<BTreeSet<String>> {
    let all = answer["packages"].as_array()?.iter();
    let all = all.filter_map(Value::as_str).filter(|id| is_package(id));
    Some(all.map(str::to_string).collect())
}

/// The library, as Themely says it. None: that is no answer to this.
fn library(answer: &Value) -> Option<Library> {
    if answer["format"] != 1 {
        return None;
    }
    let ids = |name: &str| {
        let all = answer[name].as_array()?.iter();
        let all = all.filter_map(|own| own["id"].as_str());
        let mut seen = HashSet::new();
        let all = all.filter(|id| is_package(id) && seen.insert(*id));
        Some(all.take(MOST).map(str::to_string).collect())
    };
    Some(Library {
        favorites: ids("favorites")?,
        downloads: ids("downloads")?,
    })
}

/// What came of asking for the library. When nothing did, what was known stays.
enum Heard {
    Library(Library),
    /// This sign-in is good, and may not see it.
    MayNot,
    Nothing,
}

fn heard(said: Result<Said, Not>) -> Heard {
    let why = match said {
        Ok(said) if said.status == 200 => match library(&said.json()) {
            Some(all) => return Heard::Library(all),
            None => away("its answer can't be used"),
        },
        // Any other 403 can be from somebody between.
        Ok(said) if said.status == 403 && said.json()["error"]["code"] == "insufficient_scope" => {
            return Heard::MayNot;
        }
        // Whether the sign-in is good at all is for the other question to say.
        Ok(said) => away(&format!("HTTP {}", said.status)),
        Err(why) => why,
    };
    log::say(&format!("the library on Themely isn't known: {why:?}"));
    Heard::Nothing
}

impl Account {
    pub fn open(store: Arc<Store>, saved: Arc<Saved>) -> Arc<Self> {
        Arc::new(Self {
            store,
            saved,
            files: Mutex::default(),
            now: Mutex::default(),
            asking: tokio::sync::Mutex::default(),
        })
    }

    /// Runs something that reads or writes the files.
    async fn with_files<T: Send + 'static>(
        self: &Arc<Self>,
        work: impl FnOnce(&Self) -> Result<T, Refused> + Send + 'static,
    ) -> Result<T, Not> {
        let own = Arc::clone(self);
        let done = tokio::task::spawn_blocking(move || {
            let _files = lock(&own.files);
            work(&own)
        });
        let done = done.await.map_err(|_| Not::Failed)?;
        done.map_err(|why| packages::Not::from(why).into())
    }

    /// Whether somebody is signed in, and with what.
    pub async fn token(self: &Arc<Self>) -> Result<Token, Not> {
        if let Some(token) = lock(&self.now).token.clone() {
            return Ok(token);
        }
        self.with_files(|own| {
            if let Some(token) = lock(&own.now).token.clone() {
                return Ok(token);
            }
            let token = match own.saved.account()? {
                None => Token::Out,
                Some(kept) if is_token(kept.expose(), FRONT) => Token::In(kept),
                Some(_) => Token::Over,
            };
            let mut now = lock(&own.now);
            if token != Token::Out {
                now.bought = own.store.within(Bought::read);
            }
            now.token = Some(token.clone());
            Ok(token)
        })
        .await
    }

    /// For the studio, as `WireMarketAccount`. The token isn't in it.
    pub async fn told(self: &Arc<Self>) -> Result<Value, Not> {
        let token = self.token().await?;
        let now = lock(&self.now);
        let state = match token {
            Token::Out => "out",
            Token::In(_) => "in",
            Token::Over => "again",
        };
        let Bought {
            packages,
            back,
            asked,
            library,
            no_library,
        } = &now.bought;
        let mut told = json!({ "state": state, "packages": packages, "back": back });
        if let Some(asked) = asked {
            told["asked"] = (*asked).into();
        }
        if let Some(own) = library {
            told["library"] = json!({ "favorites": own.favorites, "downloads": own.downloads });
        }
        if *no_library {
            told["noLibrary"] = true.into();
        }
        if let Some((_, say)) = now.said.as_ref().filter(|(at, _)| at.elapsed() < LATELY) {
            told["say"] = say.as_str().into();
        }
        if let Some(own) = now.waits.as_ref().filter(|own| own.until > Instant::now()) {
            told["signIn"] =
                json!({ "code": own.code, "page": own.page, "until": own.until_clock });
        }
        Ok(told)
    }

    /// Whether it was paid back, by what Themely said last.
    pub fn is_back(&self, id: &str) -> bool {
        lock(&self.now).bought.back.contains(id)
    }

    /// Whether it was bought, by what Themely said last. None: it said nothing of this account yet.
    pub fn has_bought(&self, id: &str) -> Option<bool> {
        let now = lock(&self.now);
        now.bought.asked.map(|_| now.bought.packages.contains(id))
    }

    /// What goes along with a file that is free, so that it is among the user's downloads on Themely. None: nobody is signed in, or it wasn't
    /// said to them that this is so.
    pub async fn for_free(self: &Arc<Self>) -> Option<Secret> {
        let Ok(Token::In(token)) = self.token().await else {
            return None;
        };
        let is_said = lock(&self.now).bought.library.is_some();
        is_said.then_some(token)
    }

    /// This was downloaded just now with this token, so it is the first of the downloads there.
    pub async fn got(self: &Arc<Self>, token: &Secret, id: &str) {
        let id = id.to_string();
        self.change(token.clone(), move |own| {
            if let Some(library) = &mut own.bought.library {
                library.downloads.retain(|one| *one != id);
                library.downloads.insert(0, id);
                library.downloads.truncate(MOST);
            }
        })
        .await;
    }

    /// Asks for a code, and from then on whether it was typed in. One that was given out before counts no more.
    pub async fn sign_in(self: &Arc<Self>) -> Result<(), Not> {
        let number = {
            let mut now = lock(&self.now);
            now.number += 1;
            (now.waits, now.said) = (None, None);
            now.number
        };
        let code = Code::get(&OWN).await?;
        {
            let mut now = lock(&self.now);
            // Another one was begun meanwhile, or all of it was ended.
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
        loop {
            tokio::time::sleep(every).await;
            let until = {
                let now = lock(&self.now);
                let own = now.waits.as_ref().filter(|_| now.number == number);
                own.map(|own| own.until)
            };
            let Some(until) = until else { return };
            if until <= Instant::now() {
                return self.fail(number, LATE);
            }
            // The token comes only once, so a stop waits until it is written.
            let busy = self.saved.busy();
            match code.asked().await {
                Asked::Waiting => {}
                Asked::Slower => every += Duration::from_secs(5),
                Asked::Over(why) => return self.fail(number, why),
                Asked::Done(token, _) => {
                    let done = self.with_files(move |own| own.signed_in(number, token));
                    match done.await {
                        Ok(true) => {}
                        Ok(false) => return,
                        Err(_) => return self.fail(number, NOT_SAVED),
                    }
                    drop(busy);
                    self.look(Pace::Own).await;
                    return;
                }
            }
        }
    }

    fn fail(&self, number: u64, why: &str) {
        let mut now = lock(&self.now);
        if now.number == number {
            (now.waits, now.said) = (None, Some((Instant::now(), why.into())));
        }
    }

    /// Keeps the token of this sign-in. False: it counts no more. It can be another account than before, so what that one bought is
    /// forgotten. For who holds `files`.
    fn signed_in(&self, number: u64, token: Secret) -> Result<bool, Refused> {
        if lock(&self.now).number != number {
            return Ok(false);
        }
        self.saved.keep_account(Some(&token))?;
        self.store.within(Bought::forget);
        let mut now = lock(&self.now);
        (now.token, now.bought) = (Some(Token::In(token)), Bought::default());
        // While the files are held nobody signs out, but another sign-in can have been begun.
        if now.number == number {
            (now.waits, now.said) = (None, None);
        }
        Ok(true)
    }

    /// Forgets the sign-in here, and what was bought with it. Themely isn't asked for that, so it is the same when it is away.
    pub async fn sign_out(self: &Arc<Self>) -> Result<(), Not> {
        self.with_files(|own| {
            // Before the file: a token that comes now isn't kept, and the one there was goes nowhere any more.
            let mut now = lock(&own.now);
            now.number += 1;
            (now.waits, now.said) = (None, None);
            (now.token, now.bought) = (Some(Token::Out), Bought::default());
            drop(now);
            own.store.within(Bought::forget);
            own.saved.keep_account(None)
        })
        .await
        .map_err(|_| Not::Say(STAYS.into()))
    }

    /// Themely takes this token no more.
    pub async fn over(self: &Arc<Self>, used: &Secret) {
        let used = used.clone();
        let done = self.with_files(move |own| {
            // Somebody signed in again meanwhile, or out.
            if lock(&own.now).token != Some(Token::In(used)) {
                return Ok(());
            }
            lock(&own.now).token = Some(Token::Over);
            own.saved.keep_account(Some(&Secret::new(OVER)))
        });
        if done.await.is_err() {
            // It is found out again after the next start.
            log::say("that the sign-in to Themely is over can't be written down");
        }
    }

    /// Asks Themely what was bought and what is in the library, when somebody is signed in. What was known stays when that doesn't work. When
    /// only the library can't be had, nothing is said of that but in the log. What was bought counts before the library is asked for.
    pub async fn look(self: &Arc<Self>, pace: Pace) {
        let came = Instant::now();
        let mut last = self.asking.lock().await;
        // Somebody else asked while this one waited.
        if last.is_some_and(|at| at > came) {
            return;
        }
        let Ok(Token::In(token)) = self.token().await else {
            return;
        };
        let began = Instant::now();
        let how = How {
            pace,
            largest: LARGEST,
            known: None,
            token: Some(&token),
            is_file: false,
        };
        let why = match ask::any(PURCHASES, how).await {
            Ok(said) if said.status == 200 => match purchases(&said.json()) {
                Some(all) => {
                    let know = |now: &mut Now| {
                        now.said = None;
                        now.bought.now_has(all);
                    };
                    self.change(token.clone(), know).await;
                    None
                }
                None => Some(away("its answer can't be used")),
            },
            Ok(said) if ask::is_no_token(&said) => {
                self.over(&token).await;
                *last = Some(began);
                return;
            }
            Ok(said) => Some(away(&format!("HTTP {}", said.status))),
            Err(why) => Some(why),
        };
        *last = Some(began);
        if let Some(why) = why {
            log::say(&format!("what was bought on Themely isn't known: {why:?}"));
            let mut now = lock(&self.now);
            // Somebody can have signed out meanwhile, or in with another account.
            if now.token == Some(Token::In(token.clone())) {
                now.said = Some((Instant::now(), why.to_string()));
            }
        }
        let own = Arc::clone(self);
        let library = tokio::spawn(async move { own.look_in_library(token, pace).await });
        let _ = tokio::time::timeout(SOON, library).await;
    }

    async fn look_in_library(self: &Arc<Self>, token: Secret, pace: Pace) {
        let how = How {
            pace,
            largest: LARGEST,
            known: None,
            token: Some(&token),
            is_file: false,
        };
        let (library, no_library) = match heard(ask::any(LIBRARY, how).await) {
            Heard::Library(own) => (Some(own), false),
            Heard::MayNot => (None, true),
            Heard::Nothing => return,
        };
        let know = move |now: &mut Now| {
            (now.bought.library, now.bought.no_library) = (library, no_library)
        };
        self.change(token, know).await;
    }

    /// Changes what is known of the account that this token is of, and keeps it.
    async fn change(
        self: &Arc<Self>,
        token: Secret,
        change: impl FnOnce(&mut Now) + Send + 'static,
    ) {
        let _ = self
            .with_files(move |own| {
                let bought = {
                    let mut now = lock(&own.now);
                    // It is of another sign-in than the one there is now.
                    if now.token != Some(Token::In(token)) {
                        return Ok(());
                    }
                    change(&mut now);
                    now.bought.clone()
                };
                own.store.within(|root| kept::keep_bought(root, &bought));
                Ok(())
            })
            .await;
    }
}

#[test]
fn only_a_token_for_downloads_is_one_and_only_names_of_packages_count() {
    assert!(is_token("thm_app_A-z_9", FRONT));
    for no in [
        "",
        OVER,
        "thm_pub_abc",
        "thm_app_a\r\nHost: x",
        "thm_app_a b",
    ] {
        assert!(!is_token(no, FRONT), "{no}");
    }
    let said = json!({ "packages": ["acme.box", "../x", 3, "acme.box"] });
    assert_eq!(purchases(&said), Some(["acme.box".to_string()].into()));
    assert_eq!(purchases(&json!({ "error": "no" })), None);

    let ids = |all: &[&str]| all.iter().map(|id| json!({ "id": id })).collect::<Value>();
    let some = ids(&["acme.wall", "../x", "acme.box", "acme.wall"]);
    let mut said = json!({ "format": 1, "favorites": some, "downloads": [3] });
    let known = library(&said).expect("an answer");
    assert_eq!(known.favorites, ["acme.wall", "acme.box"]);
    assert_eq!(known.downloads, [""; 0]);
    said["format"] = 2.into();
    assert_eq!(library(&said), None);
}
