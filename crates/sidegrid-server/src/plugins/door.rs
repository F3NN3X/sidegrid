//! The one way out of a connection: to the address the user typed or the plugin's own, with the sign-in added here. The script says
//! which of the listed paths, and gets what came back. It never sees a key, and no answer can send one anywhere else: a redirect is an
//! error, and a link in an answer is only text.
use super::keys::Keys;
use super::limit::Limit;
use super::sending::{Sends, texts};
use super::session::{Session, Signed, is_refusal};
use crate::connections::origin;
use serde_json::{Map, Value};
use sidegrid_formats::{braces, fill_path, percent_decode};
use sidegrid_sources::asking::{Ask, Fail, Reach, Said, Stream, basic};
use sidegrid_sources::{Connection, Net, Secret};
use std::collections::BTreeSet;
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
const MOVED: &str = "Where it connects to was changed just now. Try again.";

/// Said of a connection whose server answers with a key of it.
pub const REPEATS: &str = "The server repeats the key in an answer, so the plugin isn't given that answer. A password that is an ordinary word can look like that: choose another one.";

const NOT_TAKEN: &str = "It doesn't take the name and the password. Correct them here. With the same ones Sidegrid tries again in half an hour, so that the server doesn't lock you out.";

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
    Key,
    /// The connection is read no more.
    Over,
    /// The name and the password aren't taken, so there is no session.
    SignIn,
}

impl No {
    /// For a person: never where it was, and nothing that came back.
    pub fn plain(&self) -> String {
        match self {
            Self::Net(fail) => fail.plain(),
            Self::Limit => {
                "The service allows no more for now. It is asked again by itself.".into()
            }
            Self::Path(_) => "Something it needs to ask isn't filled in.".into(),
            Self::Form => {
                "It answers with something that can't be used. Look at the address.".into()
            }
            Self::Key => REPEATS.into(),
            Self::Over => "It isn't read now.".into(),
            Self::SignIn => NOT_TAKEN.into(),
        }
    }

    /// Whether the server answered, and only said no to this one thing. One that doesn't know the key says no to everything.
    pub fn is_only_this(&self) -> bool {
        matches!(self, Self::Net(Fail::Error(why)) if why.starts_with("HTTP 4") && why != "HTTP 401")
    }

    pub fn certificate(&self) -> Option<&str> {
        match self {
            Self::Net(Fail::Certificate(shown)) => Some(shown),
            _ => None,
        }
    }
}

impl From<Fail> for No {
    fn from(fail: Fail) -> Self {
        Self::Net(fail)
    }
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
    /// What was filled in, without the secrets, and with the usual in the place of what wasn't.
    pub fields: Map<String, Value>,
    limit: Option<Arc<Limit>>,
    keys: Keys,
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

    /// The sign-in by a session, unless its secret was left empty.
    fn session(&self, says: &Value, base: &Url) -> Result<Option<Session>, String> {
        let mut sent = [&says["form"], &says["body"]].into_iter().flat_map(texts);
        if !says.is_object() || sent.any(|text| self.is_empty(text)) {
            return Ok(None);
        }
        let mut from = self.fields.clone();
        let secrets = self.secrets.iter();
        from.extend(secrets.filter_map(|id| Some((id.to_string(), self.part(id)?.into()))));
        let path = says["path"].as_str().unwrap_or_default();
        let to = fill_path(path, &Value::Object(self.fields.clone()), base);
        let (_, url) = to.map_err(|_| "Something it needs to sign in isn't filled in.")?;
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

    fn keys(&self, auth: &Value) -> Keys {
        let part = |name: &Value| name.as_str().and_then(|name| self.part(name));
        let basic = match auth["basic"].as_array().map(Vec::as_slice) {
            Some([name, password]) => part(name).zip(part(password)),
            _ => None,
        };
        let secrets = self.connection.secrets.values();
        let mut pairs = Vec::new();
        if let Some(form) = auth["session"]["form"].as_object() {
            for (name, text) in self.with_secrets(form) {
                let sent = Serializer::new(String::new())
                    .append_pair(name, &text)
                    .finish();
                pairs.extend([sent.replace('+', " "), sent, format!("{name}={text}")]);
            }
        }
        self.pairs_in(&auth["session"]["body"], &mut pairs);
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
    /// taken: another plugin.json can have come in between, and the key was given for what the last one said.
    pub fn new(
        kind: &Value,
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
        };
        let auth = &kind["auth"];
        let (headers, query) = (sign_in.headers(auth), sign_in.all(&auth["query"]));
        let session = sign_in.session(&auth["session"], &base)?;
        let keys = sign_in.keys(auth);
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
            fields,
            limit,
            keys,
            pictures: Semaphore::new(PICTURES),
        })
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
        let said = match &self.session {
            None => self.service(url, sends, None).await?,
            Some(session) => {
                let is_no = |said: &Said| is_refusal(said.status) || session.is_over(&said.body);
                let signed = session.get(self).await?;
                let mut said = self.service(url.clone(), sends, Some(&signed)).await?;
                let mut is_refused = is_no(&said);
                if is_refused && let Some(signed) = session.renew(&signed, &url, self).await? {
                    said = self.service(url.clone(), sends, Some(&signed)).await?;
                    is_refused = is_no(&said);
                    session.renewed(is_refused).await;
                }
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

    /// A picture or a stream of the connection's own, with the sign-in.
    pub async fn stream(&self, url: Url) -> Result<Stream, No> {
        let Some(session) = &self.session else {
            return self.passed(url, None).await;
        };
        let is_no = |begun: &Result<Stream, No>| {
            let Err(No::Net(Fail::Error(why))) = begun else {
                return false;
            };
            let status = why.strip_prefix("HTTP ").and_then(|s| s.parse().ok());
            status.is_some_and(is_refusal)
        };
        let signed = session.get(self).await?;
        let mut begun = self.passed(url.clone(), Some(&signed)).await;
        if is_no(&begun)
            && let Some(signed) = session.renew(&signed, &url, self).await?
        {
            begun = self.passed(url.clone(), Some(&signed)).await;
            session.renewed(is_no(&begun)).await;
        }
        if begun.is_ok() {
            session.has_worked(&url);
        }
        begun
    }

    async fn passed(&self, url: Url, signed: Option<&Signed>) -> Result<Stream, No> {
        self.ask(url, None, (true, false), signed, async |net, ask| {
            net.stream(ask).await
        })
        .await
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
    pub async fn stream_of_others(&self, url: Url) -> Result<Stream, No> {
        let ask = Ask {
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

    fn door(kind: &Value, connection: &Connection) -> Door {
        let mut connection = connection.clone();
        let address = connection.address.as_ref().map(Secret::expose);
        connection.origin = address.and_then(origin);
        Door::new(kind, &connection, None).expect("a door")
    }

    #[test]
    fn a_key_isnt_taken_along_to_another_address() {
        let to = |address: &str| json!({ "address": address, "auth": { "bearer": "key" } });
        let mut connection = Connection::new("a", "A").with_secret("key", "s3cret");
        let open = |connection: &Connection, address: &str| {
            Door::new(&to(address), connection, None).is_ok()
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
}
