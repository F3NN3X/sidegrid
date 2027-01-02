//! The one way out of a connection: to the address the user typed or the plugin's own, with the sign-in added here. The script says
//! which of the listed paths, and gets what came back. It never sees a key, and no answer can send one anywhere else: a redirect is an
//! error, and a link in an answer is only text.
use super::device::Device;
use super::keys::{Keys, Repeated, SHORTEST};
use super::limit::Limit;
use super::sending::{Sends, body, texts};
use super::session::{Session, Signed, is_refusal};
use super::waits::KEY_REFUSED;
use crate::connections::origin;
use crate::store::disk;
use serde_json::{Map, Value};
use sidegrid_formats::{braces, fill_path, is_device, percent_decode};
use sidegrid_sources::asking::{Ask, Events, Fail, Live, Reach, Said, Stream, Wanted, basic};
use sidegrid_sources::{Connection, Net, Secret, snmp};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Semaphore, SemaphorePermit};
use tokio::time::timeout;
use url::Url;
use url::form_urlencoded::Serializer;

/// An answer larger than this is not read.
const LARGEST: usize = 4 * 1024 * 1024;
/// How long there may be no room in the service's limit before it is given up for now.
const HELD_BACK: Duration = Duration::from_secs(20);
/// No address is longer than this. A script can put anything in one.
pub const LONGEST: usize = 8 * 1024;
/// So many pictures are fetched for a connection at once. They wait for each other, and none of its asks or commands for them.
const PICTURES: usize = 3;
const MOVED: &str = "Connection settings changed. Try again.";

/// Said of a connection whose server answers with a key of it.
const REPEATS: &str = "Response blocked because it contained the access key. Check server settings. An ordinary word as password can cause this: choose another.";

/// The same with the name of the cookie that was in it, when it was one.
pub fn repeats(what: &Repeated) -> String {
    match what {
        Repeated::Own => REPEATS.into(),
        Repeated::Cookie(name) => format!(
            "Response blocked because it contained the access key, here the cookie \"{name}\" of the sign-in. If that cookie is no secret, the plugin's author can leave it out."
        ),
    }
}

const NOT_TAKEN: &str = "It doesn't take the name and the password. Correct them here. With the same ones Sidegrid tries again in half an hour, and later each time, so that the server doesn't lock you out.";
const UNANSWERED: &str = "Sign-in timed out. Retrying automatically.";
const UNREADY: &str = "Server not ready for sign-in. Retrying automatically.";
const UNSURE: &str = "The server sent Sidegrid on to another page, probably because it had signed it out. Sidegrid has signed in again. Look whether it was done, and try again if it wasn't.";

/// Why there is no answer.
#[derive(Debug, Clone, PartialEq)]
pub enum No {
    Net(Fail),
    /// The service allows no more now.
    Limit,
    /// The path can't be filled in: why, for the log.
    Path(String),
    /// It answers with something else than was asked for.
    Form,
    /// There is a key of the connection in the answer.
    Key(Repeated),
    /// The key wasn't taken, so it isn't sent now.
    Waits,
    /// The connection is read no more.
    Over,
    /// The name and the password aren't taken, so there is no session. With the name of a cookie that didn't come, for the log.
    SignIn(Option<String>),
    /// Nobody knows whether they are: the server didn't say.
    Unanswered,
    /// The server can't say yet whether they are.
    Unready,
    /// A device that speaks SNMP has none. Whether it was asked with a word, of which it never says that it is wrong.
    Device(snmp::Fail, bool),
    /// A command was answered as if the session was over, but it may have been done.
    Unsure,
}

impl No {
    /// For a person: never where it was, and nothing that came back.
    pub fn plain(&self) -> String {
        match self {
            Self::Net(fail) => fail.plain(),
            Self::Limit => "Rate limit reached. Retrying automatically.".into(),
            Self::Path(_) => "Complete the required connection fields.".into(),
            Self::Form => "Unexpected response. Check the server address.".into(),
            Self::Key(what) => repeats(what),
            Self::Waits => KEY_REFUSED.into(),
            Self::Over => "It isn't read now.".into(),
            Self::SignIn(_) => NOT_TAKEN.into(),
            Self::Unanswered => UNANSWERED.into(),
            Self::Unready => UNREADY.into(),
            Self::Unsure => UNSURE.into(),
            Self::Device(fail, has_word) => of_device(fail, *has_word).into(),
        }
    }

    /// Whether the server answered, and only said no to this one thing. One that doesn't know the key says no to everything.
    pub fn is_only_this(&self) -> bool {
        use snmp::Fail::{Broken, Large, NotAllowed};
        match self {
            Self::Net(Fail::Error(why)) => why.starts_with("HTTP 4") && why != "HTTP 401",
            Self::Device(fail, _) => matches!(fail, NotAllowed | Broken | Large),
            _ => false,
        }
    }

    /// Whether the server doesn't take the key. With 403 it often means this one path.
    pub fn is_refused(&self) -> bool {
        matches!(self, Self::Net(Fail::Error(why)) if why == "HTTP 401")
    }

    /// Whether the server can't have heard what was to be sent.
    pub(super) fn is_unsent(&self) -> bool {
        match self {
            Self::Net(fail) => fail.is_unsent(),
            Self::Limit => true,
            _ => false,
        }
    }

    fn is_elsewhere(&self) -> bool {
        matches!(self, Self::Net(fail) if fail.is_elsewhere())
    }

    pub fn certificate(&self) -> Option<&str> {
        match self {
            Self::Net(Fail::Certificate(shown)) => Some(shown),
            _ => None,
        }
    }
}

fn of_device(fail: &snmp::Fail, has_word: bool) -> &'static str {
    use snmp::Fail;
    match fail {
        Fail::NoName => "Device not found. Check its name or address.",
        Fail::Elsewhere => {
            "That isn't a device on your own network. Sidegrid reads SNMP only there."
        }
        Fail::Silent if has_word => {
            "No answer. Check that SNMP is on, and the address. A device doesn't answer to a wrong community either."
        }
        Fail::Silent => "No answer. Check that SNMP is on, and the address.",
        Fail::User => {
            "The user, a password, the sign-in method or the encryption isn't right. Correct it here. Until then Sidegrid waits longer after each try, so that the device doesn't lock you out."
        }
        Fail::NotAllowed => "The device doesn't allow this user to read that.",
        Fail::Large => "The device's answer is too large.",
        Fail::Broken | Fail::Lacks(_) => {
            "The device gave an answer that can't be read. Check that it speaks the chosen version."
        }
    }
}

impl From<Fail> for No {
    fn from(fail: Fail) -> Self {
        Self::Net(fail)
    }
}

/// What is sent when a connection that stays open was opened. No `Debug`: there is a key in it.
pub struct Opens {
    /// None: it needs none, or its secret was left empty.
    pub sign_in: Option<Value>,
    pub start: Vec<Value>,
}

/// No `Debug`: there are keys in it.
pub struct Door {
    net: Arc<Net>,
    /// The connection's id: it waits for nobody else's requests.
    whose: String,
    base: Url,
    reach: Reach,
    certificate: Option<String>,
    headers: Vec<(String, Secret)>,
    query: Vec<(String, Secret)>,
    /// In the place of those two, for a server that gives something for a name and a password.
    session: Option<Session>,
    /// A secret goes along with each request.
    sends_key: bool,
    /// What was filled in, without the secrets, and with the usual in the place of what wasn't.
    pub fields: Map<String, Value>,
    /// By the names under `live` in plugin.json.
    pub opens: BTreeMap<String, Opens>,
    limit: Option<Arc<Limit>>,
    keys: Keys,
    /// In the place of all that is asked over the web.
    pub device: Option<Device>,
    pictures: Semaphore,
}

fn is_secret(field: &Value) -> bool {
    field["type"] == "secret"
}

/// Whether one part of a path is a name to whoever reads it: nothing in it ends the part, goes up or begins something else, also not once
/// its codes are read, or read twice.
fn is_name(part: &str) -> bool {
    let read = percent_decode(part);
    let is_fine = |c: char| !c.is_control() && !"/\\?#%;\u{fffd}".contains(c);
    !matches!(&*read, "" | "." | "..") && read.chars().all(is_fine)
}

/// A number without a fraction is written without one: a page's 5 comes as 5.0, and no server has a port 443.0.
pub fn whole(value: Value) -> Value {
    match value.as_f64() {
        Some(number) if number.fract() == 0.0 && number.abs() < 1e15 => (number as i64).into(),
        _ => value,
    }
}

/// What the script may know of what was filled in. What the plugin calls a secret now is not in it, whatever it was before.
fn open_fields(kind: &Value, connection: &Connection) -> Map<String, Value> {
    let all = kind["fields"].as_array().into_iter().flatten();
    let all = all.filter(|field| !is_secret(field));
    let one = |field: &Value| {
        let id = field["id"].as_str()?;
        let own = connection.fields.get(id).or_else(|| field.get("default"));
        Some((id.to_string(), whole(own?.clone())))
    };
    all.filter_map(one).collect()
}

/// The parts a sign-in is made of.
struct SignIn<'a> {
    fields: &'a Map<String, Value>,
    connection: &'a Connection,
    secrets: BTreeSet<&'a str>,
    is_device: bool,
}

impl SignIn<'_> {
    fn part(&self, name: &str) -> Option<String> {
        if self.secrets.contains(name) {
            let secret = self.connection.secrets.get(name);
            return Some(secret.map_or("", Secret::expose).to_string());
        }
        match self.fields.get(name)? {
            Value::String(text) => Some(text.clone()),
            Value::Number(_) | Value::Bool(_) => Some(self.fields[name].to_string()),
            _ => None,
        }
    }

    /// The text with the names in braces filled in, in one pass: what is filled in is never read as one.
    fn fill(&self, text: &str) -> Secret {
        let (mut done, mut rest) = (String::new(), text);
        while let Some((before, after)) = rest.split_once('{') {
            done.push_str(before);
            let Some((name, after)) = after.split_once('}') else {
                break;
            };
            done.push_str(&self.part(name).unwrap_or_default());
            rest = after;
        }
        done.push_str(rest);
        Secret::new(done)
    }

    /// Whether it holds a secret that was left empty. Such a sign-in isn't sent: a server that asks for none would refuse it.
    fn is_empty(&self, text: &str) -> bool {
        let mut secrets = braces(text)
            .into_iter()
            .filter(|n| self.secrets.contains(n));
        secrets.any(|name| self.part(name).is_none_or(|part| part.is_empty()))
    }

    /// What was filled in, with the secrets. Only for what signs in.
    fn everything(&self) -> Map<String, Value> {
        let mut from = self.fields.clone();
        let secrets = self.secrets.iter();
        from.extend(secrets.filter_map(|id| Some((id.to_string(), self.part(id)?.into()))));
        from
    }

    fn opens(&self, live: &Value) -> Opens {
        let send = &live["signIn"]["send"];
        let is_sent = send.is_object() && !texts(send).iter().any(|text| self.is_empty(text));
        let start = live["start"].as_array().into_iter().flatten();
        Opens {
            sign_in: is_sent.then(|| body(send, &self.everything())),
            start: start.map(|message| body(message, self.fields)).collect(),
        }
    }

    /// The sign-in by a session, unless its secret was left empty.
    fn session(&self, says: &Value, base: &Url) -> Result<Option<Session>, String> {
        let mut sent = [&says["form"], &says["body"]].into_iter().flat_map(texts);
        if !says.is_object() || sent.any(|text| self.is_empty(text)) {
            return Ok(None);
        }
        let from = self.everything();
        let path = says["path"].as_str().unwrap_or_default();
        let to = fill_path(path, &Value::Object(self.fields.clone()), base);
        let (_, url) = to.map_err(|_| "Complete the missing sign-in fields.")?;
        Ok(Some(Session::new(url, says, &from)))
    }

    fn all(&self, parts: &Value) -> Vec<(String, Secret)> {
        let all = parts.as_object().into_iter().flatten();
        let all = all.filter(|(_, text)| !self.is_empty(text.as_str().unwrap_or_default()));
        let one = |(name, text): (&String, &Value)| {
            (name.clone(), self.fill(text.as_str().unwrap_or_default()))
        };
        all.map(one).collect()
    }

    fn headers(&self, auth: &Value) -> Vec<(String, Secret)> {
        let part = |name: &Value| {
            let part = name.as_str().and_then(|name| self.part(name));
            part.unwrap_or_default()
        };
        let authorization = |text: String| vec![("Authorization".to_string(), Secret::new(text))];
        if auth.get("bearer").is_some() {
            return match part(&auth["bearer"]) {
                key if key.is_empty() => Vec::new(),
                key => authorization(format!("Bearer {key}")),
            };
        }
        if let Some([name, password]) = auth["basic"].as_array().map(Vec::as_slice) {
            // A name alone is a sign-in too: some have no password.
            let (name, password) = (part(name), part(password));
            return match name.is_empty() && password.is_empty() {
                true => Vec::new(),
                false => authorization(basic(&name, &password)),
            };
        }
        self.all(&auth["headers"])
    }

    /// Whether any of it is a secret that was filled in.
    fn sends_key(&self, auth: &Value) -> bool {
        let is_filled = |name: &&str| {
            self.secrets.contains(name) && self.part(name).is_some_and(|part| !part.is_empty())
        };
        let named = [&auth["bearer"], &auth["basic"]]
            .into_iter()
            .flat_map(texts);
        let mut within = [&auth["headers"], &auth["query"]]
            .into_iter()
            .flat_map(texts);
        named.into_iter().any(|name| is_filled(&name))
            || within.any(|text| !self.is_empty(text) && braces(text).iter().any(is_filled))
    }

    fn keys(&self, auth: &Value, live: &Value) -> Keys {
        let part = |name: &Value| name.as_str().and_then(|name| self.part(name));
        let basic = match auth["basic"].as_array().map(Vec::as_slice) {
            Some([name, password]) => part(name).zip(part(password)),
            _ => None,
        };
        let secrets = self.connection.secrets.values();
        let mut pairs = Vec::new();
        if self.is_device {
            // What is no text comes as its bytes, and there it would be written like this.
            let long = secrets.clone().map(|secret| secret.expose().as_bytes());
            pairs.extend(long.filter(|own| own.len() >= SHORTEST).map(disk::hex));
        }
        if let Some(form) = auth["session"]["form"].as_object() {
            for (name, text) in self.with_secrets(form) {
                let sent = Serializer::new(String::new())
                    .append_pair(name, &text)
                    .finish();
                pairs.extend([sent.replace('+', " "), sent, format!("{name}={text}")]);
            }
        }
        self.pairs_in(&auth["session"]["body"], &mut pairs);
        for live in live.as_object().into_iter().flatten().map(|(_, live)| live) {
            self.pairs_in(&live["signIn"]["send"], &mut pairs);
        }
        Keys::new(secrets.map(Secret::expose), basic, pairs)
    }

    /// The parts of what is sent that hold a secret, filled in.
    fn with_secrets<'v>(&self, parts: &'v Map<String, Value>) -> Vec<(&'v String, String)> {
        let one = |(name, text): (&'v String, &'v Value)| {
            let text = text.as_str()?;
            let has = braces(text)
                .iter()
                .any(|field| self.secrets.contains(field));
            (has && !self.is_empty(text)).then(|| (name, self.fill(text).expose().to_string()))
        };
        parts.iter().filter_map(one).collect()
    }

    /// The same of a body, as JSON has a name and what it holds, with a space between them and without.
    fn pairs_in(&self, body: &Value, pairs: &mut Vec<String>) {
        match body {
            Value::Object(parts) => {
                for (name, text) in self.with_secrets(parts) {
                    let (name, text) = (Value::from(name.as_str()), Value::from(text));
                    pairs.extend([format!("{name}:{text}"), format!("{name}: {text}")]);
                }
                parts.values().for_each(|part| self.pairs_in(part, pairs));
            }
            Value::Array(all) => all.iter().for_each(|part| self.pairs_in(part, pairs)),
            _ => {}
        }
    }
}

impl Door {
    /// `kind` is what plugin.json says of this kind of connection. One that was opened for another address than this one goes to isn't
    /// taken: another plugin.json can have come in between, and the key was given for what the last one said. `live`: what plugin.json has
    /// under that name.
    pub fn new(
        (kind, live): (&Value, &Value),
        connection: &Connection,
        limit: Option<Arc<Limit>>,
    ) -> Result<Self, String> {
        let fixed = kind["address"]
            .as_str()
            .filter(|address| *address != "yours");
        let typed = connection.address.as_ref().map(Secret::expose);
        let base = fixed.or(typed).and_then(|address| Url::parse(address).ok());
        let base = base.ok_or("Its address can't be used.")?;
        let to = origin(base.as_str());
        if to.is_none() || to != connection.origin {
            return Err(MOVED.into());
        }
        let fields = open_fields(kind, connection);
        let all = kind["fields"].as_array().into_iter().flatten();
        let sign_in = SignIn {
            fields: &fields,
            connection,
            secrets: all
                .filter(|f| is_secret(f))
                .filter_map(|f| f["id"].as_str())
                .collect(),
            is_device: is_device(kind),
        };
        let auth = &kind["auth"];
        let (headers, query) = (sign_in.headers(auth), sign_in.all(&auth["query"]));
        let session = sign_in.session(&auth["session"], &base)?;
        let sends_key = sign_in.sends_key(auth);
        let keys = sign_in.keys(auth, live);
        let all = live.as_object().into_iter().flatten();
        let is_its =
            |live: &Value| live["connection"].is_null() || live["connection"] == kind["id"];
        let all = all.filter(|(_, live)| is_its(live));
        let opens = all.map(|(name, live)| (name.clone(), sign_in.opens(live)));
        let opens = opens.collect();
        let device = is_device(kind).then(|| Device::new(connection, &base));
        Ok(Self {
            net: Net::shared()?,
            whose: connection.id.clone(),
            base,
            reach: if fixed.is_some() {
                Reach::Public
            } else {
                Reach::Typed
            },
            certificate: connection.certificate.clone(),
            headers,
            query,
            session,
            sends_key,
            fields,
            opens,
            limit,
            keys,
            device: device.transpose()?,
            pictures: Semaphore::new(PICTURES),
        })
    }

    /// Whether a request takes the key along. One that is only sent for a session has waits of its own.
    pub fn sends_key(&self) -> bool {
        self.sends_key && self.session.is_none()
    }

    /// The same of a connection that stays open, which can send it in a message.
    pub fn sends_key_live(&self, name: &str) -> bool {
        let signs_in = || {
            self.opens
                .get(name)
                .is_some_and(|own| own.sign_in.is_some())
        };
        self.session.is_none() && (self.sends_key || signs_in())
    }

    /// What finds the connection's keys in an answer.
    pub fn keys(&self) -> &Keys {
        &self.keys
    }

    /// Waits until one more picture may be fetched.
    pub async fn turn(&self) -> Result<SemaphorePermit<'_>, No> {
        let turn = timeout(HELD_BACK, self.pictures.acquire()).await;
        let late = |_| Fail::Error("it did not answer in time".into());
        turn.map_err(late)?.map_err(|_| No::Over)
    }

    /// The address of a path of the plugin's, and nothing that isn't under the connection's own.
    pub fn url(&self, template: &str, from: &Map<String, Value>) -> Result<Url, No> {
        let from = Value::Object(from.clone());
        let filled = fill_path(template, &from, &self.base);
        let (_, url) = filled.map_err(No::Path)?;
        if url.as_str().len() > LONGEST {
            return Err(No::Path("the path is too long".into()));
        }
        Ok(url)
    }

    /// Sends something to an address that [`Door::url`] gave, with the sign-in. `aside`: nothing else waits for it.
    /// `takes_any`: whatever the server says is an answer.
    async fn ask<T>(
        &self,
        mut url: Url,
        sends: Option<&Sends>,
        (aside, takes_any): (bool, bool),
        signed: Option<&Signed>,
        go: impl AsyncFnOnce(&Net, &Ask<'_>) -> Result<T, Fail>,
    ) -> Result<T, No> {
        if let Some(limit) = &self.limit
            && !limit.turn(HELD_BACK).await
        {
            return Err(No::Limit);
        }
        let given = signed.iter().flat_map(|signed| &signed.query);
        let query: Vec<_> = self.query.iter().chain(given).collect();
        if !query.is_empty() {
            let mut pairs = url.query_pairs_mut();
            pairs.extend_pairs(query.iter().map(|(name, key)| (name, key.expose())));
        }
        let given = signed.iter().flat_map(|signed| &signed.headers);
        let headers = self.headers.iter().chain(given);
        let headers: Vec<_> = headers
            .map(|(name, key)| (name.as_str(), key.expose()))
            .collect();
        let pairs = sends.map(Sends::pairs).unwrap_or_default();
        let ask = Ask {
            reach: self.reach,
            certificate: self.certificate.as_deref(),
            headers: &headers,
            sent: sends.map(|sends| sends.sent(&pairs)),
            aside,
            takes_any,
            largest: LARGEST,
            whose: Some(&self.whose),
            // Only a plain ask of the plugin's own address. A server somebody typed, a session and whatever is sent are answered
            // as they are, and only what is read whole is unpacked.
            packed: self.reach == Reach::Public
                && sends.is_none()
                && signed.is_none()
                && !aside
                && !takes_any,
            ..Ask::of(url)
        };
        Ok(go(&self.net, &ask).await?)
    }

    /// Sends what a session is given for. Only [`Session`] asks for that.
    pub(super) async fn sign_in(&self, url: Url, sends: &Sends) -> Result<Said, No> {
        self.ask(url, Some(sends), (false, true), None, async |net, ask| {
            net.service(ask).await
        })
        .await
    }

    async fn service(
        &self,
        url: Url,
        sends: Option<&Sends>,
        signed: Option<&Signed>,
    ) -> Result<Said, No> {
        self.ask(url, sends, (false, false), signed, async |net, ask| {
            net.service(ask).await
        })
        .await
    }

    /// Asks or sends, and gives the bytes that came back. A status that isn't a yes is an error. When the server doesn't know the session
    /// any more, there is a new one, and it is asked once more: it did nothing with the first.
    pub async fn send(&self, url: Url, sends: Option<&Sends>) -> Result<Vec<u8>, No> {
        self.sent(url, sends, false).await
    }

    /// The same for a command, which does something. Many servers send whoever gave one on to a page when it is done, so after such an
    /// answer it isn't sent a second time.
    pub async fn command(&self, url: Url, sends: &Sends) -> Result<Vec<u8>, No> {
        self.sent(url, Some(sends), true).await
    }

    async fn sent(&self, url: Url, sends: Option<&Sends>, is_command: bool) -> Result<Vec<u8>, No> {
        let said = match &self.session {
            None => self.service(url, sends, None).await?,
            Some(session) => {
                let is_no = |said: &Result<Said, No>| match said {
                    Ok(said) => is_refusal(said.status) || session.is_over(&said.body),
                    // To its page for signing in, most likely.
                    Err(no) => no.is_elsewhere(),
                };
                let signed = session.get(self).await?;
                let mut said = self.service(url.clone(), sends, Some(&signed)).await;
                let mut is_refused = is_no(&said);
                if is_refused && let Some(signed) = session.renew(&signed, &url, self).await? {
                    if is_command && said.is_err() {
                        session.forget(&url);
                        return Err(No::Unsure);
                    }
                    said = self.service(url.clone(), sends, Some(&signed)).await;
                    is_refused = is_no(&said);
                    if is_refused || said.is_ok() {
                        session.renewed(is_refused, &url).await;
                    }
                }
                let said = said?;
                if !is_refused && (200..300).contains(&said.status) {
                    session.has_worked(&url);
                }
                said
            }
        };
        match said.status {
            200..=299 => Ok(said.body),
            status => Err(Fail::Error(format!("HTTP {status}")).into()),
        }
    }

    /// A picture or a stream of the connection's own, with the sign-in. Of a clip it can be a part, and the server says whether it is.
    pub async fn stream(&self, url: Url, wanted: Option<Wanted>) -> Result<Stream, No> {
        let go = async move |net: &Net, ask: &Ask<'_>| {
            let ask = Ask {
                url: ask.url.clone(),
                part: wanted,
                ..*ask
            };
            net.stream(&ask).await
        };
        self.begun(url, &self.whose, go).await
    }

    /// A connection that stays open. What its server says to that, also that it is to be left alone, is nothing to the asks.
    pub async fn live(&self, url: Url) -> Result<Live, No> {
        let whose = format!("{} live", self.whose);
        self.begun(url, &whose, async |net, ask| net.live(ask).await)
            .await
    }

    pub async fn events(&self, url: Url) -> Result<Events, No> {
        let whose = format!("{} live", self.whose);
        self.begun(url, &whose, async |net, ask| net.events(ask).await)
            .await
    }

    /// Something that goes on once it has begun. When the server doesn't know the session any more, there is a new one, once.
    async fn begun<T>(
        &self,
        url: Url,
        whose: &str,
        go: impl AsyncFn(&Net, &Ask<'_>) -> Result<T, Fail>,
    ) -> Result<T, No> {
        let begin = async |url: Url, signed: Option<&Signed>| {
            let go = async |net: &Net, ask: &Ask<'_>| {
                let ask = Ask {
                    url: ask.url.clone(),
                    whose: Some(whose),
                    ..*ask
                };
                go(net, &ask).await
            };
            self.ask(url, None, (true, false), signed, go).await
        };
        let Some(session) = &self.session else {
            return begin(url, None).await;
        };
        let is_no = |begun: &Result<T, No>| match begun {
            Err(No::Net(Fail::Error(why))) if why.starts_with("HTTP ") => {
                why[5..].parse().is_ok_and(is_refusal)
            }
            Err(no) => no.is_elsewhere(),
            Ok(_) => false,
        };
        let signed = session.get(self).await?;
        let mut begun = begin(url.clone(), Some(&signed)).await;
        if is_no(&begun)
            && let Some(signed) = session.renew(&signed, &url, self).await?
        {
            begun = begin(url.clone(), Some(&signed)).await;
            session.renewed(is_no(&begun), &url).await;
        }
        if begun.is_ok() {
            session.has_worked(&url);
        }
        begun
    }

    /// Whether an address is one that a path of the plugin's with a `*` stands for: each star for one whole part below the connection's
    /// address, which says nothing but a name, and all the rest is as it is there.
    pub fn stands_for(&self, template: &str, asked: &Url) -> bool {
        let Ok(listed) = self.url(template, &self.fields) else {
            return false;
        };
        let above = self.base.path().trim_end_matches('/').split('/').count();
        let parts = |url: &Url| {
            url.path()
                .split('/')
                .map(str::to_string)
                .collect::<Vec<_>>()
        };
        let (own, named) = (parts(&listed), parts(asked));
        let is_part = |(at, (own, named)): (usize, (&String, &String))| {
            own == named || (at >= above && own == "*" && is_name(named))
        };
        listed.origin() == asked.origin()
            && (listed.query(), listed.fragment()) == (asked.query(), asked.fragment())
            && own.len() == named.len()
            && own.iter().zip(&named).enumerate().all(is_part)
    }

    /// One from somewhere else that the plugin lists, and nothing of the sign-in goes there.
    pub async fn stream_of_others(&self, url: Url, wanted: Option<Wanted>) -> Result<Stream, No> {
        let ask = Ask {
            part: wanted,
            whose: Some(&self.whose),
            aside: true,
            ..Ask::of(url)
        };
        Ok(self.net.stream(&ask).await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};

    type Counted = Arc<AtomicUsize>;

    fn door(kind: &Value, connection: &Connection) -> Door {
        let mut connection = connection.clone();
        let address = connection.address.as_ref().map(Secret::expose);
        connection.origin = address.and_then(origin);
        Door::new((kind, &Value::Null), &connection, None).expect("a door")
    }

    #[test]
    fn a_key_isnt_taken_along_to_another_address() {
        let to = |address: &str| json!({ "address": address, "auth": { "bearer": "key" } });
        let mut connection = Connection::new("a", "A").with_secret("key", "s3cret");
        let open = |connection: &Connection, address: &str| {
            Door::new((&to(address), &Value::Null), connection, None).is_ok()
        };
        assert!(!open(&connection, "https://api.good.example"));
        connection.origin = origin("https://api.good.example/v1");
        assert!(open(&connection, "https://api.good.example/v2"));
        for other in [
            "https://api.evil.example",
            "https://api.good.example:8443",
            "yours",
        ] {
            assert!(!open(&connection, other), "{other}");
        }
    }

    #[test]
    fn every_way_to_sign_in_is_as_plugin_json_says() {
        let connection = Connection::new("a", "A")
            .with_address("https://nas.example:8006")
            .with_field("user", "me@pve!{key}")
            .with_field("port", 443.0)
            .with_secret("key", "s3cret");
        let kind = |auth: Value| {
            json!({ "address": "yours", "auth": auth, "fields": [
                { "type": "text", "id": "user" }, { "type": "secret", "id": "key" }, { "type": "number", "id": "port" },
                { "type": "text", "id": "folder", "default": "main" }] })
        };
        let told = |auth: Value| {
            let door = door(&kind(auth), &connection);
            let all = door.headers.iter().chain(&door.query);
            all.map(|(name, key)| format!("{name}: {}", key.expose()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            told(json!({ "bearer": "key" })),
            ["Authorization: Bearer s3cret"]
        );
        assert_eq!(
            told(json!({ "basic": ["folder", "key"] })),
            ["Authorization: Basic bWFpbjpzM2NyZXQ="]
        );
        // What is filled in is never read as a name.
        assert_eq!(
            told(json!({ "headers": { "Authorization": "T={user}={key}" } })),
            ["Authorization: T=me@pve!{key}=s3cret"]
        );
        assert_eq!(told(json!({ "query": { "k": "{key}" } })), ["k: s3cret"]);
        let door = door(&kind(json!({ "bearer": "key" })), &connection);
        assert_eq!(
            Value::Object(door.fields),
            json!({ "user": "me@pve!{key}", "folder": "main", "port": 443 })
        );
    }

    /// An update can call a plain field a secret, or a secret a plain field. The script is told neither.
    #[test]
    fn a_script_is_told_no_secret_after_an_update() {
        let connection = Connection::new("a", "A")
            .with_address("https://nas.example")
            .with_field("user", "was plain")
            .with_secret("key", "was secret");
        let kind = json!({ "address": "yours", "fields": [
            { "type": "secret", "id": "user" }, { "type": "text", "id": "key" }] });
        assert!(door(&kind, &connection).fields.is_empty());
    }

    #[test]
    fn a_path_stays_under_the_address() {
        let connection = Connection::new("a", "A").with_address("https://nas.example/dsm");
        let door = door(&json!({ "address": "yours" }), &connection);
        let url = |id: &str| {
            let from = Map::from_iter([("id".to_string(), id.into())]);
            door.url("api/{id}/x", &from)
        };
        let fine = url("a/b?c").expect("a path").to_string();
        assert_eq!(fine, "https://nas.example/dsm/api/a%2Fb%3Fc/x");
        for away in ["..", "", "%2e%2e", &"a".repeat(LONGEST)] {
            assert!(url(away).is_err(), "{away}");
        }
    }

    /// A star in the address or in what somebody filled in is only a letter: those were never said to be a pattern.
    #[test]
    fn only_a_star_of_the_plugins_own_stands_for_a_part() {
        let connection = Connection::new("a", "A")
            .with_address("https://nas.example/*/x")
            .with_field("folder", "*");
        let fields = json!([{ "type": "text", "id": "folder" }]);
        let door = door(
            &json!({ "address": "yours", "fields": fields }),
            &connection,
        );
        let fits = |template: &str, asked: &str| {
            let asked = Url::parse(&format!("https://nas.example/{asked}"));
            door.stands_for(template, &asked.expect("an address"))
        };
        assert!(fits("api/*/now", "*/x/api/a/now"));
        assert!(!fits("api/*/now", "b/x/api/a/now"));
        assert!(fits("api/{folder}/now", "*/x/api/%2A/now"));
        assert!(!fits("api/{folder}/now", "*/x/api/a/now"));
    }

    /// Gzip is asked for only where the answer is the plugin's own service's, and decides nothing about who is signed in.
    #[tokio::test]
    async fn only_a_plain_ask_of_the_plugins_own_address_may_come_packed() {
        let mut connection = Connection::new("a", "A");
        connection.origin = origin("https://api.good.example");
        let fixed = json!({ "address": "https://api.good.example" });
        let door = Door::new((&fixed, &Value::Null), &connection, None).expect("a door");
        let packed = async |sends: Option<&Sends>, how: (bool, bool), signed: Option<&Signed>| {
            let url = door.url("now", &Map::new()).expect("an address");
            let told = door.ask(url, sends, how, signed, async |_, ask| Ok(ask.packed));
            told.await.expect("told")
        };
        assert!(packed(None, (false, false), None).await);
        let sends = Sends::new("POST", &json!({}), &Map::new());
        assert!(!packed(Some(&sends), (false, false), None).await);
        // What goes on once it has begun, and a sign-in.
        assert!(!packed(None, (true, false), None).await);
        assert!(!packed(None, (false, true), None).await);
        let (signs_in, _) = at(|_, _| Some("200 OK\r\nSet-Cookie: SID=one".into()));
        let session = signs_in.session.as_ref().expect("a session");
        let signed = session.get(&signs_in).await.expect("signed in");
        assert!(!packed(None, (false, false), Some(&signed)).await);
    }

    #[tokio::test]
    async fn a_server_that_somebody_typed_isnt_asked_for_gzip() {
        let server = TcpListener::bind("127.0.0.1:0").expect("a port");
        let address = format!("http://{}", server.local_addr().expect("its address"));
        let heard = std::thread::spawn(move || {
            let mut stream = server.accept().expect("a request").0;
            let mut asked = String::new();
            while !asked.contains("\r\n\r\n") {
                let mut some = [0; 4096];
                let n = stream.read(&mut some).expect("its head");
                assert!(n > 0, "{asked}");
                asked.push_str(&String::from_utf8_lossy(&some[..n]));
            }
            let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{{}}");
            asked.to_ascii_lowercase()
        });
        let connection = Connection::new("a", "A").with_address(&address);
        let mut door = door(&json!({ "address": "yours" }), &connection);
        door.net = Net::relaxed();
        assert_eq!(asks(&door, "now").await, Ok(b"{}".to_vec()));
        let asked = heard.join().expect("what was asked");
        assert!(!asked.contains("accept-encoding"), "{asked}");
    }

    /// A door that signs in by a session at a server on this PC. `answers` gets the path and the cookie of each request; none hangs.
    fn at(answers: impl Fn(&str, &str) -> Option<String> + Send + 'static) -> (Door, Counted) {
        let server = TcpListener::bind("127.0.0.1:0").expect("a port");
        let address = format!("http://{}", server.local_addr().expect("its address"));
        let logins = Counted::default();
        let counted = Arc::clone(&logins);
        std::thread::spawn(move || {
            let mut open = Vec::new();
            for mut stream in server.incoming().flatten() {
                let mut asked = String::new();
                while !asked.contains("\r\n\r\n") {
                    let mut some = [0; 4096];
                    let n = stream.read(&mut some).unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    asked.push_str(&String::from_utf8_lossy(&some[..n]));
                }
                let path = asked.split(' ').nth(1).unwrap_or_default();
                let mut lines = asked.lines();
                let cookie = lines.find_map(|line| line.strip_prefix("cookie: "));
                if path == "/login" {
                    counted.fetch_add(1, Ordering::SeqCst);
                }
                match answers(path, cookie.unwrap_or_default()) {
                    Some(answer) => {
                        let head = format!("HTTP/1.1 {answer}\r\nConnection: close");
                        let _ = write!(stream, "{head}\r\nContent-Length: 2\r\n\r\n{{}}");
                    }
                    None => open.push(stream),
                }
            }
        });
        let connection = Connection::new("a", "A")
            .with_address(&address)
            .with_secret("key", "s3cret");
        let session = json!({ "path": "login", "form": { "password": "{key}" }, "cookie": "SID" });
        let kind = json!({ "address": "yours", "auth": { "session": session }, "fields": [{ "type": "secret", "id": "key" }] });
        let mut door = door(&kind, &connection);
        door.net = Net::relaxed();
        (door, logins)
    }

    async fn asks(door: &Door, path: &str) -> Result<Vec<u8>, No> {
        let url = door.url(path, &Map::new()).expect("an address");
        door.send(url, None).await
    }

    #[tokio::test]
    async fn a_login_that_hangs_is_not_sent_again_at_once() {
        let (door, logins) = at(|_, _| None);
        let gone = timeout(Duration::from_millis(500), asks(&door, "now")).await;
        assert!(gone.is_err(), "whoever asked is gone before the answer");
        let url = door.url("cover", &Map::new()).expect("an address");
        assert_eq!(door.stream(url, None).await.err(), Some(No::Unanswered));
        assert_eq!(asks(&door, "now").await, Err(No::Unanswered));
        assert_eq!(logins.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_server_that_is_not_ready_says_nothing_of_the_password() {
        let ready = Arc::new(AtomicUsize::new(0));
        let kept = Arc::clone(&ready);
        let (door, logins) = at(move |path, _| {
            let status = match (path, kept.load(Ordering::SeqCst)) {
                ("/login", 0) => "503 Service Unavailable",
                ("/login", _) => "200 OK\r\nSet-Cookie: SID=one",
                _ => "200 OK",
            };
            Some(status.into())
        });
        for _ in 0..2 {
            assert_eq!(asks(&door, "now").await, Err(No::Unready));
        }
        assert!(!No::Unready.plain().contains("password"));
        assert_eq!(logins.load(Ordering::SeqCst), 1);
        ready.store(1, Ordering::SeqCst);
        door.session.as_ref().expect("one").waited().await;
        assert!(asks(&door, "now").await.is_ok());
        assert_eq!(logins.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_session_is_over_when_the_server_sends_on_to_its_login() {
        let given = Arc::new(AtomicUsize::new(1));
        let kept = Arc::clone(&given);
        let (door, logins) = at(move |path, cookie| {
            let now = format!("SID=number-{}", kept.load(Ordering::SeqCst));
            Some(match path {
                "/login" => format!("200 OK\r\nSet-Cookie: {now}"),
                _ if cookie == now => "200 OK".into(),
                _ => "302 Found\r\nLocation: /login".into(),
            })
        });
        assert!(asks(&door, "now").await.is_ok());
        given.store(2, Ordering::SeqCst);
        assert!(asks(&door, "now").await.is_ok());
        assert_eq!(logins.load(Ordering::SeqCst), 2);

        // A command may have been done, so it isn't sent twice.
        let url = door.url("stop", &Map::new()).expect("an address");
        let sends = Sends::new("POST", &json!({}), &Map::new());
        assert!(door.command(url.clone(), &sends).await.is_ok());
        given.store(3, Ordering::SeqCst);
        assert_eq!(door.command(url.clone(), &sends).await, Err(No::Unsure));
        assert_eq!(logins.load(Ordering::SeqCst), 3);
        assert!(door.command(url, &sends).await.is_ok());
    }
}
