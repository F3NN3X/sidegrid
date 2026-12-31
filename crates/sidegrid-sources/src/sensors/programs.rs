//! The programs that have the readings: where they listen, what they say they are, and which one is read. That is the main one, and any
//! other that answers is extra.
use super::{infopanel, rust_panel, wire};
use crate::connection::{Connection, Secret};
use crate::host::{Context, PICTURE_LARGEST};
use crate::reading::Stop;
use futures_util::stream::{self, Stream, StreamExt};
use serde_json::Value;
use std::fmt;
use std::future::ready;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// Where Rust Panel and the test builds of InfoPanel 1.4 listen, in the order they are asked.
const USUAL: [u16; 2] = [39210, 3921];
/// Rust Panel on this PC, as the settings have it when somebody chose it. The studio writes the same.
const HERE: &str = "http://127.0.0.1:39210";
/// Other ports on this PC to look at, for stand-ins: `5000,5001`.
const GIVEN: &str = "SIDEGRID_SENSOR_PORTS";
/// The setting that says which one to read.
const CHOSEN: &str = "network.data.address";
/// How long somebody waits who tries an address.
const PATIENCE: Duration = Duration::from_secs(match cfg!(feature = "stand-in") {
    // A test has a stand-in wait while it does something else, which can take long on a busy PC.
    true => 30,
    false => 5,
});
/// One that doesn't say what it is.
const SOME: &str = "A sensor program";
/// The longest name of a program that is shown.
const LONGEST: usize = 60;
/// The crypto of rustls is chosen once for the process.
static PROVIDER: std::sync::Once = std::sync::Once::new();
/// The address that is read now. There is one such source in a process.
static READS: Mutex<Option<String>> = Mutex::new(None);

/// A program that answers, or the one that was chosen and doesn't.
#[derive(Debug, PartialEq, Eq)]
pub struct Program {
    pub address: String,
    /// None: it doesn't say what it is.
    pub title: Option<String>,
    pub main: bool,
    pub answers: bool,
}

/// Why there is no answer that can be used.
pub(super) enum Miss {
    Gone(String),
    Says(reqwest::StatusCode),
    /// Rust Panel on another PC wants a key, and has none or a wrong one.
    Pair,
    Large,
    /// It can't be read.
    Nonsense,
}

impl fmt::Display for Miss {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Gone(why) => f.write_str(why),
            Self::Says(status) => write!(f, "it says {status}"),
            Self::Pair => f.write_str("it wants a key"),
            Self::Large => f.write_str("the answer is too large"),
            Self::Nonsense => f.write_str("the answer can't be read"),
        }
    }
}

/// What is found where a program should be, and isn't one with readings. The later ones say more, when several places were looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Not {
    Nobody,
    Nonsense,
    Shut,
    /// It has more to say than is read of it.
    Large,
}

/// What a source stops with when an answer is too large.
pub(super) const TOO_LARGE: &str = "too-large";

/// `who` says more than `most` bytes.
pub(super) fn large(who: &str, most: usize) -> Stop {
    let most = most / (1024 * 1024);
    let say = format!(
        "{who} sends more than Sidegrid can read ({most} MB). Turn off some sensors or plugins there."
    );
    Stop::new(TOO_LARGE, say)
}

impl From<&Miss> for Not {
    fn from(miss: &Miss) -> Self {
        match miss {
            Miss::Gone(_) => Self::Nobody,
            Miss::Pair => Self::Shut,
            Miss::Says(status) if matches!(status.as_u16(), 401 | 403) => Self::Shut,
            Miss::Large => Self::Large,
            Miss::Says(_) | Miss::Nonsense => Self::Nonsense,
        }
    }
}

impl Not {
    /// What it is and what helps. `place` is where: a source never says the address itself, because every display hears what it says.
    pub(super) fn stop(self, place: &str) -> Stop {
        match self {
            Self::Nobody => Stop::new(
                "not-found",
                format!(
                    "No response {place}. Check the port and enable Data API in the sensor app."
                ),
            ),
            Self::Nonsense => Stop::new(
                "unreadable",
                format!("No sensor data {place}. Verify the Rust Panel address."),
            ),
            Self::Large => large("Rust Panel", wire::LARGEST),
            Self::Shut => Stop::new(
                "not-allowed",
                format!(
                    "Access denied {place}. Allow this PC in Data API settings. Sidegrid has no key."
                ),
            ),
        }
    }
}

/// Where the source looks, in words.
pub(super) fn place(chosen: Option<&String>) -> &'static str {
    match chosen {
        Some(address) if address != HERE => "at the address in the settings",
        _ => "on this PC",
    }
}

/// Of a program that answers with no readings at all.
pub(super) fn empty(who: Option<String>) -> String {
    let who = who.unwrap_or_else(|| SOME.into());
    format!("{who} connected without readings. Check that sensors are enabled.")
}

pub(super) fn reads(address: Option<&str>) {
    *READS.lock().unwrap_or_else(PoisonError::into_inner) = address.map(str::to_string);
}

/// The ports to look at when no address was chosen. As with the Stream Deck, a debug build never looks for the real programs by itself.
fn ports() -> Vec<u16> {
    if let Some(given) = std::env::var_os(GIVEN) {
        return stand_ins(given.to_str().unwrap_or_default());
    }
    if cfg!(any(debug_assertions, test, feature = "stand-in")) {
        return Vec::new();
    }
    USUAL.into()
}

/// Something wrong is never taken for "the real ones".
fn stand_ins(given: &str) -> Vec<u16> {
    let ports = given.split(',').filter_map(|port| port.trim().parse().ok());
    ports
        .filter(|port| *port != 0 && !USUAL.contains(port))
        .collect()
}

fn usual() -> Vec<String> {
    let ports = ports().into_iter();
    ports
        .map(|port| format!("http://127.0.0.1:{port}"))
        .collect()
}

/// How long a port on this PC has to take a connection when somebody waits. One where something listens does at once, and Windows needs
/// two seconds to say that nothing does.
const TAKEN: Duration = Duration::from_millis(300);

/// Whether something takes a connection there at once.
async fn is_taken(base: &str) -> bool {
    let there = tokio::net::TcpStream::connect(base.trim_start_matches("http://"));
    let there = tokio::time::timeout(TAKEN, there).await;
    there.is_ok_and(|there| there.is_ok())
}

/// Where Rust Panel is on this PC.
pub(super) fn usual_first() -> Option<String> {
    usual().into_iter().next()
}

fn trimmed(address: &str) -> String {
    address.trim_end_matches('/').to_string()
}

/// The address in the settings.
pub(super) fn chosen(context: &Context) -> Option<String> {
    let address = context.setting(CHOSEN)?;
    Some(trimmed(address.as_str()?))
}

/// Where to look: at the address that was chosen, or else where the programs usually are, in their order. `is_quick`: of those only the ones
/// that take a connection at once. They are tried together, and the first waits for no other.
pub(super) fn candidates(
    chosen: Option<&String>,
    is_quick: bool,
) -> impl Stream<Item = String> + use<> {
    let is_quick = is_quick && chosen.is_none();
    let all = chosen.map_or_else(usual, |address| real(address).into_iter().collect());
    let one =
        move |base: String| async move { (!is_quick || is_taken(&base).await).then_some(base) };
    stream::iter(all)
        .map(one)
        .buffered(USUAL.len())
        .filter_map(ready)
}

/// Where an address leads to. Of Rust Panel on this PC that is the first of the usual ones, so that a debug build never asks the real one.
pub(super) fn real(address: &str) -> Option<String> {
    match address {
        HERE => usual_first(),
        _ => Some(address.to_string()),
    }
}

/// Whether two addresses are one place. This PC has several names for itself. InfoPanel 2's is no place where anything is asked.
pub(super) fn is_same(one: &str, other: &str) -> bool {
    if one == other || [one, other].contains(&infopanel::PLACE) {
        return one == other;
    }
    let here = |address: &str| {
        let url = reqwest::Url::parse(address).ok()?;
        let port = url
            .host_str()
            .filter(|host| is_this_pc(host))
            .and(url.port_or_known_default())?;
        Some((url.scheme().to_string(), port, url.path().to_string()))
    };
    here(one).is_some_and(|one| Some(one) == here(other))
}

/// An address on this PC is asked straight: a proxy that the environment names must not get what is meant for it.
#[derive(Clone)]
pub(super) struct Client {
    near: reqwest::Client,
    far: reqwest::Client,
}

impl Client {
    /// One that asks everybody straight, for what no proxy should hear of.
    pub fn straight(self) -> Self {
        let far = self.near.clone();
        Self { far, ..self }
    }

    fn to(&self, address: &str) -> &reqwest::Client {
        let url = reqwest::Url::parse(address).ok();
        let host = url.as_ref().and_then(reqwest::Url::host_str);
        match host.is_some_and(is_this_pc) {
            true => &self.near,
            false => &self.far,
        }
    }

    /// Sends this to a program on this PC, with its key.
    pub async fn post(&self, address: String, key: &Secret, what: &Value) -> Result<Vec<u8>, Miss> {
        let sent = self.near.post(address).bearer_auth(key.expose());
        let sent = sent.header("Content-Type", "application/json");
        answer(sent.body(what.to_string())).await
    }

    /// Asks Rust Panel to let this PC in. As with a key, no proxy hears it.
    pub async fn pair(&self, address: String, what: &Value) -> Result<Vec<u8>, Miss> {
        let sent = self.near.post(address);
        let sent = sent.header("Content-Type", "application/json");
        answer(sent.body(what.to_string())).await
    }

    pub async fn delete(&self, address: String, key: &Secret) -> Result<Vec<u8>, Miss> {
        answer(self.near.delete(address).bearer_auth(key.expose())).await
    }
}

pub(super) fn is_this_pc(host: &str) -> bool {
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    let name = bare.trim_end_matches('.');
    let is_local = name == "localhost" || name.ends_with(".localhost");
    is_local || bare.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

pub(super) fn client(within: Duration) -> Result<Client, String> {
    // ring has no post-quantum key exchange, which rustls says by deprecating it; it is what builds without a C compiler.
    #[allow(deprecated)]
    PROVIDER.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
    let builder = || {
        let builder = reqwest::Client::builder().timeout(within);
        builder.redirect(reqwest::redirect::Policy::none())
    };
    let near = builder().no_proxy().build().map_err(|e| e.to_string())?;
    let far = builder().build().map_err(|e| e.to_string())?;
    Ok(Client { near, far })
}

/// One that waits as long as a person does.
pub(super) fn patient() -> Result<Client, String> {
    client(PATIENCE)
}

/// `key`: only for a program that has given one, and never for the others.
fn asked(client: &Client, address: String, key: Option<&Secret>) -> reqwest::RequestBuilder {
    match key {
        // Straight there: a proxy would hear it.
        Some(key) => client.near.get(address).bearer_auth(key.expose()),
        None => client.to(&address).get(address),
    }
}

pub(super) async fn get(
    client: &Client,
    address: String,
    key: Option<&Secret>,
) -> Result<Vec<u8>, Miss> {
    answer(asked(client, address, key)).await
}

/// A picture, and no more of it than one can have.
pub(super) async fn picture(
    client: &Client,
    address: String,
    key: Option<&Secret>,
) -> Result<Vec<u8>, Miss> {
    at_most(PICTURE_LARGEST, asked(client, address, key)).await
}

async fn answer(asked: reqwest::RequestBuilder) -> Result<Vec<u8>, Miss> {
    at_most(wire::LARGEST, asked).await
}

/// One answer, never more than `most` of it: not by what it says it has, and not by what comes.
async fn at_most(most: usize, asked: reqwest::RequestBuilder) -> Result<Vec<u8>, Miss> {
    let gone = |e: reqwest::Error| Miss::Gone(e.without_url().to_string());
    let mut response = asked.send().await.map_err(gone)?;
    let status = response.status();
    if status == reqwest::StatusCode::UNAUTHORIZED {
        // Enough for its answer, and no more of anybody else's.
        let part = response.chunk().await.ok().flatten().unwrap_or_default();
        let said = serde_json::from_slice::<Value>(&part).unwrap_or_default();
        if said["error"] == "pair" {
            return Err(Miss::Pair);
        }
    }
    if !status.is_success() {
        return Err(Miss::Says(status));
    }
    if response.content_length().is_some_and(|n| n > most as u64) {
        return Err(Miss::Large);
    }
    let mut body = Vec::new();
    while let Some(part) = response.chunk().await.map_err(gone)? {
        if body.len() + part.len() > most {
            return Err(Miss::Large);
        }
        body.extend_from_slice(&part);
    }
    Ok(body)
}

pub(super) async fn readings(
    client: &Client,
    base: &str,
    key: Option<&Secret>,
) -> Result<Vec<u8>, Miss> {
    readings_within(wire::LARGEST, client, base, key).await
}

/// Never more than this of them: a program can say whatever it likes, and another PC can too.
pub(super) async fn readings_within(
    most: usize,
    client: &Client,
    base: &str,
    key: Option<&Secret>,
) -> Result<Vec<u8>, Miss> {
    at_most(most, asked(client, format!("{base}/api/sensors"), key)).await
}

/// Whether one of those that are asked first answers with readings now. One that has none doesn't take the place of another.
pub(super) async fn is_usual_there(client: Client) -> bool {
    for base in usual() {
        let body = readings(&client, &base, None).await;
        if body.is_ok_and(|body| wire::parse(&body).is_ok_and(|a| !a.sensors.is_empty())) {
            return true;
        }
    }
    false
}

/// What a program says it is, such as "Rust Panel 0.3.1". One without `app` that has a name is InfoPanel.
fn title(index: &Value) -> Option<String> {
    let text = |key: &str| {
        let text = index[key].as_str()?.trim();
        (!text.is_empty()).then_some(text)
    };
    let name = match text("app") {
        Some("rust-panel") => "Rust Panel",
        Some(app) => text("name").unwrap_or(app),
        None => text("name").map(|_| "InfoPanel")?,
    };
    let version = text("version").map(|v| format!(" {v}"));
    let whole = format!("{name}{}", version.unwrap_or_default());
    let whole = whole.chars().filter(|c| !c.is_control());
    Some(whole.take(LONGEST).collect())
}

pub(super) async fn title_of(client: &Client, base: &str) -> Option<String> {
    let index = get(client, format!("{base}/api"), None).await.ok()?;
    title(&serde_json::from_slice(&index).ok()?)
}

/// The programs there are now: the one that is read or was chosen, and those that answer where they usually do. `infopanel` is what is
/// saved for InfoPanel 2.
pub async fn programs(chosen: Option<&str>, infopanel: Option<&Connection>) -> Vec<Program> {
    let reads = READS.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let chosen = chosen.map(trimmed);
    let chosen = chosen.map(|address| real(&address).unwrap_or(address));
    let main = chosen.clone().or_else(|| reads.clone());
    let mut all: Vec<_> = main.iter().cloned().collect();
    let own = infopanel.map(|_| infopanel::PLACE.to_string());
    let others: Vec<_> = candidates(None, true).collect().await;
    let others = others.into_iter().chain(own);
    all.extend(others.filter(|a| main.as_ref().is_none_or(|main| !is_same(a, main))));
    let Ok(client) = patient() else {
        return Vec::new();
    };
    let one = |address: String| {
        let (client, main, reads) = (&client, &main, &reads);
        async move {
            let title = match address == infopanel::PLACE {
                true => infopanel::title_of(client, infopanel).await,
                false => match real(&address) {
                    Some(at) => title_of(client, &at).await,
                    None => None,
                },
            };
            let is = |other: &Option<String>| {
                other.as_ref().is_some_and(|other| is_same(other, &address))
            };
            Program {
                main: is(main),
                answers: title.is_some() || is(reads),
                title,
                address,
            }
        }
    };
    let found = futures_util::future::join_all(all.into_iter().map(one)).await;
    found.into_iter().filter(|p| p.main || p.answers).collect()
}

/// An address as it can be asked and shown. None when it is none, or has something in it that is no part of where a program is: a name, a
/// password or a key.
fn plain(address: &str) -> Option<String> {
    let url = reqwest::Url::parse(address.trim()).ok()?;
    let is_plain = matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some_and(|host| !host.is_empty())
        && url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none();
    is_plain.then(|| trimmed(url.as_str()))
}

/// Why something isn't so, in a sentence. `pairs`: a code that Rust Panel shows helps.
#[derive(Debug, PartialEq, Eq)]
pub struct Refusal {
    pub say: String,
    pub pairs: bool,
}

impl From<String> for Refusal {
    fn from(say: String) -> Self {
        Self { say, pairs: false }
    }
}

/// Where an address that somebody typed is asked, and how that place is called.
pub(super) fn there(address: &str) -> Result<(String, String), String> {
    let base = plain(address)
        .ok_or("Enter only the server URL and port, for example http://192.168.1.20:39210.")?;
    let place = match base.as_str() {
        HERE => place(None).to_string(),
        _ => format!("at {base}"),
    };
    let base = real(&base).ok_or_else(|| Not::Nobody.stop(&place).say)?;
    Ok((base, place))
}

/// Asks once at this address. What came of it, in a sentence: `Ok` when there are readings. `infopanel` is what is saved for InfoPanel 2,
/// and `panels` for Rust Panel on other PCs.
pub async fn attempt(
    address: &str,
    infopanel: Option<&Connection>,
    panels: &[Connection],
) -> Result<String, Refusal> {
    let client = patient()?;
    if plain(address).as_deref() == Some(infopanel::PLACE) {
        let (who, count) = infopanel::count(&client, infopanel).await?;
        return Ok(answers_with(Some(who), count)?);
    }
    let (base, place) = there(address)?;
    let who = title_of(&client, &base).await;
    let key = rust_panel::key_for(&base, panels);
    let body = match readings(&client, &base, key.as_ref()).await {
        Ok(body) => Arc::new(body),
        Err(Miss::Pair) => {
            let say = rust_panel::refused(key.is_some()).say;
            return Err(Refusal { say, pairs: true });
        }
        Err(miss) => {
            let not = match Not::from(&miss) {
                Not::Nobody if who.is_some() => Not::Nonsense,
                not => not,
            };
            return Err(not.stop(&place).say.into());
        }
    };
    let Ok(answer) = super::parse(&super::Body::Api(body)).await else {
        return Err(Not::Nonsense.stop(&place).say.into());
    };
    Ok(answers_with(who, answer.sensors.len())?)
}

fn answers_with(who: Option<String>, count: usize) -> Result<String, String> {
    if count == 0 {
        return Err(empty(who));
    }
    let who = who.unwrap_or_else(|| SOME.into());
    let readings = if count == 1 { "reading" } else { "readings" };
    Ok(format!("{who} connected · {count} {readings}."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn this_pc_is_one_place_by_each_of_its_names() {
        for name in ["http://localhost:39210", "http://[::1]:39210", HERE] {
            assert!(is_same(name, HERE), "{name}");
        }
        for name in [
            "http://localhost:39211",
            "http://pc.example:39210",
            "https://localhost:39210",
            infopanel::PLACE,
        ] {
            assert!(!is_same(name, HERE), "{name}");
        }
        assert!(!is_same("http://localhost", infopanel::PLACE));
    }

    #[test]
    fn only_an_address_on_this_pc_goes_past_a_proxy() {
        for here in ["127.0.0.1", "127.1.2.3", "[::1]", "localhost"] {
            assert!(is_this_pc(here), "{here}");
        }
        for elsewhere in ["192.168.1.20", "pc.example", "localhost.example"] {
            assert!(!is_this_pc(elsewhere), "{elsewhere}");
        }
    }

    #[test]
    fn a_test_never_finds_the_real_programs() {
        assert_eq!(stand_ins("39210,5000, 3921,x,0"), [5000]);
        if std::env::var_os(GIVEN).is_none() {
            assert_eq!(ports(), Vec::<u16>::new());
            assert_eq!(real(HERE), None);
        }
    }

    #[test]
    fn an_address_has_no_secret_in_it() {
        assert_eq!(
            plain(" http://pc.example:39210/ ").as_deref(),
            Some("http://pc.example:39210")
        );
        for wrong in [
            "pc.example",
            "ftp://pc.example",
            "http://name:key-1@pc.example",
            "http://pc.example/?token=key-1",
            "http://pc.example/#key-1",
        ] {
            assert_eq!(plain(wrong), None, "{wrong}");
        }
        let named = json!({ "name": "InfoPanel Data API" });
        assert_eq!(title(&named).as_deref(), Some("InfoPanel"));
        let named = json!({ "name": "Rust Panel Data API", "app": "rust-panel", "version": "1.2" });
        assert_eq!(title(&named).as_deref(), Some("Rust Panel 1.2"));
        assert_eq!(title(&json!({ "sensors": {} })), None);
    }
}
