//! Signing in: one at a time, and for five minutes. The user says yes on the service's own page. What comes back is taken only when this
//! server asked for it: the browser brings the `state` that was made for it, or Twitch the code that was typed in.
use super::flow::{LASTS, LATE, REPLACED};
use super::kinds::{self, SignIn};
use super::one::listed;
use super::tokens::{TOKENS, client_of, seal};
use super::{Not, Saved, lock};
use crate::displays::keys;
use serde_json::Value;
use sidegrid_formats::types::WireSignIn;
use sidegrid_sources::Connection;
use sidegrid_sources::accounts::{Ticket, Tokens, discord, google, spotify, steam, twitch};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::time::timeout;

/// Twitch says itself how long its code is good for, but never longer than this.
const CODE_LASTS: u64 = 30 * 60;
/// Where the browser comes back to.
pub const BACK: &str = "/sign-in/back";
/// The page it is sent on to, which says how it went. Nothing is in this address, so nothing stays in the browser's history.
pub const DONE: &str = "/sign-in/done";

const NOT_ASKED: &str = "Sign-in expired or wasn't requested. Start again in Sidegrid.";
/// What there is to say when the page sends the browser back without a code: the user said no there, or something else is wrong.
const GOOGLE: [&str; 2] = [
    "Google sign-in cancelled. Sign in again to connect.",
    "Google couldn't sign you in. Try again.",
];
const SPOTIFY: [&str; 2] = [
    "Spotify sign-in cancelled. Sign in again to connect.",
    "Spotify couldn't sign you in. Try again.",
];
const NOT_SAVED: &str = "The sign-in couldn't be saved. Try again.";

const READS: &str = "Open Twitch's page and type in the code.";
const WITH_BUTTONS: &str = "Open Twitch's page and type in the code. Twitch buttons are on, so Twitch also asks whether Sidegrid may make clips, change your title and category, run ads and give shout-outs. Turn them off in Settings › Safety to sign in without that.";

/// What a sign-in gave.
enum Gave {
    Tokens(Tokens),
    /// Who the user is, in this field.
    Field(&'static str, String),
}

/// What came under this name, when it came once.
fn one<'a>(answer: &'a [(String, String)], name: &str) -> Option<&'a str> {
    let mut all = answer.iter().filter(|(n, _)| n == name);
    let found = all.next().map(|(_, value)| value.as_str());
    found.filter(|_| all.next().is_none())
}

impl Saved {
    /// Starts one, and says what the user has to do. `port` is where the browser finds this server.
    /// `with_buttons`: the user has the buttons for streamers on, which need more rights at Twitch.
    pub async fn sign_in(
        self: Arc<Self>,
        id: &str,
        port: u16,
        with_buttons: bool,
    ) -> Result<WireSignIn, Not> {
        let known = Arc::clone(&lock(&self.known));
        let one = known.iter().find(|c| c.id == id).ok_or(Not::Missing)?;
        let kind = kinds::own(&one.belongs).ok_or(Not::Missing)?;
        let no_need =
            || Not::Typed("This connection doesn't support sign-in. Check its settings.".into());
        let how = kind.sign_in.ok_or_else(no_need)?;
        let own = one.own.clone();
        let own = own.ok_or_else(|| Not::Typed("Enter the key first.".into()))?;
        if how == SignIn::Code {
            return self.with_code(id, &one.belongs, with_buttons).await;
        }
        let random = || {
            let failed = "Windows couldn't generate a secure code. Try again later.";
            keys::new().ok_or_else(|| Not::Service(failed.into()))
        };
        let ticket = Ticket {
            back: format!("http://127.0.0.1:{port}{BACK}"),
            state: random()?,
            verifier: random()?,
        };
        if how == SignIn::Program {
            return Ok(self.with_program(id, &one.belongs, own, ticket));
        }
        let (page, service) = match (how, one.belongs.as_str()) {
            (SignIn::Account, _) => (steam::page(&ticket), "Steam"),
            (_, "spotify") => (spotify::page(&own, &ticket), "Spotify"),
            _ => (google::page(&own, &ticket), "Google"),
        };
        let page = page.map_err(Not::Typed)?;
        let to_do = WireSignIn {
            page: Some(page),
            code: None,
            say: format!("Open {service}'s page and sign in there, within five minutes."),
        };
        let mut flow = lock(&self.flow);
        flow.begin(id, LASTS, Some(ticket));
        if let Some(now) = &mut flow.now {
            now.to_do = Some(to_do.clone());
        }
        Ok(to_do)
    }

    /// What the user has to do for a sign-in that is on: a code is still good when the form was closed.
    pub fn to_do(&self, id: &str) -> Result<WireSignIn, Not> {
        lock(&self.flow).to_do(id).ok_or(Not::Missing)
    }

    /// Keeps how it went for the page that the browser is sent on to.
    pub fn tell_browser(&self, done: Result<(), String>) {
        lock(&self.flow).said = Some((Instant::now(), done));
    }

    /// How the last one went. None: that is too long ago.
    pub fn told_browser(&self) -> Option<Result<(), String>> {
        let said = lock(&self.flow).said.clone();
        said.filter(|(at, _)| at.elapsed() < LASTS)
            .map(|(_, done)| done)
    }

    async fn with_code(
        self: Arc<Self>,
        id: &str,
        source: &str,
        with_buttons: bool,
    ) -> Result<WireSignIn, Not> {
        // Before the code is asked for: what was begun after this one counts, whichever code comes first.
        let number = lock(&self.flow).begin(id, LASTS, None);
        let code = twitch::code(with_buttons).await.inspect_err(|why| {
            lock(&self.flow).fail(number, why);
        });
        let code = code.map_err(Not::Service)?;
        let lasts = Duration::from_secs(code.lasts.min(CODE_LASTS));
        let said = WireSignIn {
            page: Some(code.page.clone()),
            code: Some(code.code.clone()),
            say: if with_buttons { WITH_BUTTONS } else { READS }.into(),
        };
        {
            let mut flow = lock(&self.flow);
            let now = flow.now.as_mut().filter(|now| now.number == number);
            let now = now.ok_or_else(|| Not::Service(REPLACED.into()))?;
            (now.until, now.to_do) = (Instant::now() + lasts, Some(said.clone()));
        }
        let (id, source) = (id.to_string(), source.to_string());
        tokio::spawn(async move { self.until_typed_in(number, &id, &source, code).await });
        Ok(said)
    }

    /// Has the program ask the user, and waits for the answer. It says why when it isn't there.
    fn with_program(
        self: Arc<Self>,
        id: &str,
        source: &str,
        own: Connection,
        ticket: Ticket,
    ) -> WireSignIn {
        let to_do = WireSignIn {
            page: None,
            code: None,
            say: "Look at Discord on this PC. It asks whether your app may do this. Press Authorize there, within five minutes.".into(),
        };
        let number = {
            let mut flow = lock(&self.flow);
            let number = flow.begin(id, LASTS, None);
            if let Some(now) = &mut flow.now {
                now.to_do = Some(to_do.clone());
            }
            number
        };
        let (id, source) = (id.to_string(), source.to_string());
        tokio::spawn(async move {
            let ended = async {
                while lock(&self.flow).is_now(number) {
                    tokio::time::sleep(Duration::from_millis(250)).await;
                }
            };
            // When another sign-in was begun, or this was removed, nobody waits in Discord's way any more.
            let code = tokio::select! {
                () = ended => return,
                code = timeout(LASTS, discord::code(&own, &ticket)) => code,
            };
            let code = match code.unwrap_or_else(|_| Err(LATE.into())) {
                Ok(code) => code,
                Err(why) => return lock(&self.flow).fail(number, &why),
            };
            // The tokens come only once, so a stop waits until they are written.
            let _busy = self.signed.busy();
            match discord::trade(&own, &ticket, &code).await {
                Ok(tokens) => {
                    let gave = Gave::Tokens(tokens);
                    let client = client_of(&own);
                    let _ = self.finish(number, &id, &source, client, gave).await;
                }
                Err(why) => lock(&self.flow).fail(number, why),
            }
        });
        to_do
    }

    /// Asks Twitch until the code was typed in, ran out, or another sign-in was begun.
    async fn until_typed_in(
        self: Arc<Self>,
        number: u64,
        id: &str,
        source: &str,
        code: twitch::Code,
    ) {
        let mut every = Duration::from_secs(code.every);
        loop {
            tokio::time::sleep(every).await;
            let until = {
                let flow = lock(&self.flow);
                let now = flow.now.as_ref().filter(|now| now.number == number);
                now.map(|now| now.until)
            };
            let Some(until) = until else { return };
            if until <= Instant::now() {
                return lock(&self.flow).fail(number, LATE);
            }
            // The tokens come only once, so a stop waits until they are written.
            let _busy = self.signed.busy();
            match twitch::asked(&code).await {
                twitch::Asked::Waiting => {}
                twitch::Asked::Slower => every += Duration::from_secs(5),
                twitch::Asked::Over(why) => return lock(&self.flow).fail(number, why),
                twitch::Asked::Done(tokens) => {
                    let gave = Gave::Tokens(tokens);
                    let _ = self.finish(number, id, source, "", gave).await;
                    return;
                }
            }
        }
    }

    /// The browser came back from a service's page, with this after the question mark. An error is for the user, and says nothing of it.
    pub async fn came_back(self: Arc<Self>, answer: Vec<(String, String)>) -> Result<(), String> {
        let state = one(&answer, "state").unwrap_or_default();
        let taken = lock(&self.flow).take(state);
        let (number, id, ticket) = taken.ok_or(NOT_ASKED)?;
        let own = {
            let known = Arc::clone(&lock(&self.known));
            let own = known.iter().find(|c| c.id == id);
            own.and_then(|c| Some((c.belongs.clone(), c.own.clone()?)))
        };
        // The tokens come only once, so a stop waits until they are written.
        let is_token = own.as_ref().is_some_and(|(source, _)| source != "steam");
        let _busy = is_token.then(|| self.signed.busy());
        let gave = match own {
            None => Err(NOT_ASKED),
            Some((source, own)) => {
                let gave = self.gave(&source, &own, &ticket, &answer);
                let client = client_of(&own).to_string();
                gave.await.map(|gave| (source, client, gave))
            }
        };
        match gave {
            Ok((source, client, gave)) => self.finish(number, &id, &source, &client, gave).await,
            Err(why) => {
                lock(&self.flow).fail(number, why);
                Err(why.into())
            }
        }
    }

    async fn gave(
        &self,
        source: &str,
        own: &Connection,
        ticket: &Ticket,
        answer: &[(String, String)],
    ) -> Result<Gave, &'static str> {
        if source == "steam" {
            let account = steam::confirm(ticket, answer).await?;
            return Ok(Gave::Field(steam::ACCOUNT, account));
        }
        let is_spotify = source == "spotify";
        let [refused, not_in] = if is_spotify { SPOTIFY } else { GOOGLE };
        let why = match one(answer, "error") {
            Some("access_denied") => refused,
            _ => not_in,
        };
        let code = one(answer, "code").ok_or(why)?;
        let traded = match is_spotify {
            true => spotify::trade(own, ticket, code).await,
            false => google::trade(own, ticket, code).await,
        };
        traded.map(Gave::Tokens)
    }

    /// Saves what a sign-in gave. `client`: the user's own app it was for, if it was one.
    async fn finish(
        self: &Arc<Self>,
        number: u64,
        id: &str,
        source: &str,
        client: &str,
        gave: Gave,
    ) -> Result<(), String> {
        let tokens = match &gave {
            Gave::Tokens(tokens) => Some(tokens.clone()),
            Gave::Field(..) => None,
        };
        let done = {
            let (saved, id) = (Arc::clone(self), id.to_string());
            let save = move || saved.keep_sign_in(number, &id, &gave);
            tokio::task::spawn_blocking(save).await
        };
        let why = match done {
            Ok(Ok(old)) => {
                if let Some(old) = old {
                    self.revoke(source, client, old);
                }
                return Ok(());
            }
            Ok(Err(Not::Missing)) => REPLACED,
            _ => NOT_SAVED,
        };
        // Nobody has them now.
        if let Some(tokens) = tokens {
            self.revoke(source, client, tokens);
        }
        lock(&self.flow).fail(number, why);
        Err(why.into())
    }

    /// Gives the tokens that were there before.
    fn keep_sign_in(&self, number: u64, id: &str, gave: &Gave) -> Result<Option<Tokens>, Not> {
        // A change and a removal hold this too, and end the sign-in: so this is still the connection it was begun for.
        let mut read = lock(&self.files);
        if !lock(&self.flow).is_now(number) {
            return Err(Not::Missing);
        }
        let all = self.stored()?;
        let own = all.iter().find(|c| c["id"] == id).ok_or(Not::Missing)?;
        let mut keys = self.keys()?;
        let mut names = listed(own);
        if let Gave::Tokens(tokens) = gave {
            let belongs = own["for"].as_str().unwrap_or_default();
            seal(&mut keys.new, belongs, id, tokens)?;
            names.retain(|name| !TOKENS.contains(&name.as_str()));
            names.extend(TOKENS.map(String::from));
        }
        let change = |all: &mut Vec<Value>| {
            for own in all.iter_mut().filter(|c| c["id"] == id) {
                own["secrets"] = names.as_slice().into();
                if let Gave::Field(field, value) = gave {
                    own["fields"][field] = value.as_str().into();
                }
            }
        };
        let old = self.signed.of(id);
        self.write(&mut read, id, &keys, &change)?;
        lock(&self.flow).forget(id);
        Ok(old.filter(|_| matches!(gave, Gave::Tokens(_))))
    }
}
