//! What a service with an account is asked, with a key in the address, a header or a form. Such a request follows no redirect, so
//! what is in it goes nowhere else. An answer of 400 to 499 is no failure here: who asked knows what it means.
use super::plain::{ELSEWHERE, NOT_VALID};
use super::range::Wanted;
use super::{
    Fail, Held, Left, Net, Pace, Reach, TIMEOUT, TOO_LARGE, Turn, asked_to_wait, not_allowed,
    not_sent, packed, read,
};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use reqwest::header::{AGE, CACHE_CONTROL, HeaderMap, HeaderName, HeaderValue, VARY};
use serde_json::Value;
use std::time::Duration;
use tokio::time::{Instant, timeout};
use url::Url;
use url::form_urlencoded::Serializer;

/// The longest somebody can look at one stream before it is opened again.
const STREAM: Duration = Duration::from_secs(6 * 3600);

/// How long the rest of an answer is waited for when it counts without that too.
const REST: Duration = Duration::from_secs(5);

/// The longest something is kept without being asked for again, whatever its server says.
const KEPT: Duration = Duration::from_secs(3600);

/// The header that says what whoever asks has already. With it an answer of 304 is one.
pub const KNOWN: &str = "If-None-Match";
/// The header that asks for another protocol on the same connection.
pub(super) const UPGRADE: &str = "Upgrade";

/// What is sent, when something is.
#[derive(Clone, Copy)]
pub enum Sent<'a> {
    Form(&'a [(&'a str, &'a str)]),
    /// These bytes, with what kind they are.
    Bytes(&'a str, &'a [u8]),
    /// `POST`, `PUT`, `PATCH` or `DELETE`, with this as JSON.
    Json(&'a str, Option<&'a Value>),
}

/// No `Debug`: there is a key in it.
pub struct Ask<'a> {
    pub url: Url,
    /// Whether it is a service's own address or one that somebody typed.
    pub reach: Reach,
    /// The fingerprint of the certificate that was accepted for a typed address.
    pub certificate: Option<&'a str>,
    pub headers: &'a [(&'a str, &'a str)],
    /// Without it nothing is sent, only asked.
    pub sent: Option<Sent<'a>>,
    pub pace: Pace,
    /// Who asks, when that is one who waits only for itself.
    pub whose: Option<&'a str>,
    /// It waits for nobody else, and nobody for it: for what can take long and is asked beside all the rest.
    pub aside: bool,
    /// The most bytes an answer may have.
    pub largest: usize,
    /// Not sent any more when its turn comes later than this: whoever asks would be gone before the answer.
    pub by: Option<Instant>,
    /// Asked right before it is sent, when its turn has come and the address is known. False: nothing is sent.
    pub go: Option<&'a (dyn Fn() -> bool + Sync)>,
    /// All of it may take so long, when that is more than usual: for a large file.
    pub longest: Option<Duration>,
    /// Whatever the server says is an answer, also a redirect, which is not followed, and one of which the end is missing. For a request
    /// that must not be sent again only because it was answered in an unusual way.
    pub takes_any: bool,
    /// Only this part of it. A server may give all of it instead.
    pub part: Option<Wanted>,
    /// The host may pack the answer with gzip. Only for [`Net::service`], and not with `takes_any`: nothing else unpacks.
    pub packed: bool,
}

impl Ask<'_> {
    /// Of a service, by its own rules for how often.
    pub fn of(url: Url) -> Self {
        Self {
            url,
            reach: Reach::Public,
            certificate: None,
            headers: &[],
            sent: None,
            pace: Pace::Own,
            whose: None,
            aside: false,
            largest: 1 << 20,
            by: None,
            go: None,
            longest: None,
            takes_any: false,
            part: None,
            packed: false,
        }
    }

    /// A service gets one request at a time. Whoever asks for itself waits only for itself: one that is slow, or that a service asked to
    /// wait, holds nobody else.
    pub(super) fn turn(&self) -> Turn {
        let turn = Turn {
            aside: self.aside,
            ..Turn::of(&self.url)
        };
        let Some(whose) = self.whose else {
            return turn;
        };
        let port = self.url.port_or_known_default().unwrap_or_default();
        Turn {
            host: format!("{whose} {} {}:{port}", self.url.scheme(), turn.host),
            address: format!("{whose} {}", turn.address),
            aside: turn.aside,
        }
    }
}

/// No `Debug`: it can be a new key.
pub struct Said {
    pub status: u16,
    pub body: Vec<u8>,
    /// Whether the server said all of it. Only for [`Ask::takes_any`] it can be false, and then the body is empty.
    pub is_whole: bool,
    pub headers: HeaderMap,
}

impl Said {
    /// Null when it is no JSON.
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or_default()
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name)?.to_str().ok()
    }
}

/// An answer that is read bit by bit, and may have no end.
pub struct Stream {
    pub media_type: String,
    /// How long it is, when the server says so.
    pub length: Option<u64>,
    /// Which part it is, as the server says it, when it is only one.
    pub part: Option<String>,
    /// How long from now its server lets it be kept. None: it is asked for each time.
    pub keeps: Option<Duration>,
    /// Whether it broke off: what came is then not all of it.
    pub broke: bool,
    response: reqwest::Response,
}

impl Stream {
    /// The next bit. None at its end, and when it broke off.
    pub async fn next(&mut self) -> Option<Vec<u8>> {
        let bit = self.response.chunk().await;
        self.broke |= bit.is_err();
        bit.ok()?.map(|bit| bit.to_vec())
    }
}

/// Only what says for how long, and nothing against it: whatever can't be read counts as against.
fn keeps(headers: &HeaderMap) -> Option<Duration> {
    // `*`: no later ask may have this answer.
    for said in headers.get_all(VARY) {
        if said
            .to_str()
            .ok()?
            .split(',')
            .any(|word| word.trim() == "*")
        {
            return None;
        }
    }
    let mut most: Option<u64> = None;
    for said in headers.get_all(CACHE_CONTROL) {
        for word in said.to_str().ok()?.split(',') {
            let (name, value) = word.split_once('=').unwrap_or((word, ""));
            match name.trim().to_ascii_lowercase().as_str() {
                "no-store" | "no-cache" | "private" => return None,
                "max-age" => {
                    let seconds = value.trim().parse().ok()?;
                    most = Some(most.map_or(seconds, |other| other.min(seconds)));
                }
                _ => {}
            }
        }
    }
    // How long it has been on its way, when something between held it.
    let age = match headers.get(AGE) {
        Some(age) => age.to_str().ok()?.trim().parse().ok()?,
        None => 0,
    };
    let left = Duration::from_secs(most?.saturating_sub(age)).min(KEPT);
    (!left.is_zero()).then_some(left)
}

/// A name and a password as the `Authorization` header has them.
pub fn basic(name: &str, password: &str) -> String {
    let both = format!("{name}:{password}");
    format!("Basic {}", BASE64_STANDARD.encode(both))
}

impl Net {
    pub async fn service(&self, ask: &Ask<'_>) -> Result<Said, Fail> {
        self.rule(&ask.url, ask.reach)?;
        let said = async {
            let mut response = self.send(ask, ask.longest).await?;
            let status = response.status().as_u16();
            let headers = std::mem::take(response.headers_mut());
            let (body, is_whole) = if ask.takes_any {
                match timeout(REST, read(&mut response, ask.largest)).await {
                    Ok(Ok(body)) => (body, true),
                    // It said more than anybody wants to hear.
                    Ok(Err((Fail::Error(why), _))) if why == TOO_LARGE => (Vec::new(), true),
                    _ => (Vec::new(), false),
                }
            } else {
                let mut body = read(&mut response, ask.largest).await?;
                if ask.packed {
                    let encoding = headers.get_all("content-encoding");
                    let encoding: Vec<_> = encoding.iter().cloned().collect();
                    body = packed::unpacked(body, &encoding, ask.largest).await?;
                }
                (body, true)
            };
            Ok(Said {
                status,
                body,
                is_whole,
                headers,
            })
        };
        let longest = ask.longest.unwrap_or(TIMEOUT);
        self.in_turn(ask.turn(), ask.pace, longest, said).await
    }

    /// The same for what is passed on as it comes. Its turn is over once it has begun.
    pub async fn stream(&self, ask: &Ask<'_>) -> Result<Stream, Fail> {
        self.rule(&ask.url, ask.reach)?;
        let begun = async {
            let response = self.send(ask, Some(STREAM)).await?;
            let status = response.status().as_u16();
            if status >= 400 {
                return Err((Fail::Error(format!("HTTP {status}")), Held::default()));
            }
            let media_type = response.headers().get("content-type");
            let media_type = media_type.and_then(|v| v.to_str().ok());
            let media_type = media_type.unwrap_or_default().to_string();
            let part = response.headers().get("content-range");
            let part = part.and_then(|v| v.to_str().ok()).unwrap_or_default();
            Ok(Stream {
                media_type,
                length: response.content_length(),
                part: (status == 206).then(|| part.to_string()),
                keeps: keeps(response.headers()),
                broke: false,
                response,
            })
        };
        self.in_turn(ask.turn(), ask.pace, TIMEOUT, begun).await
    }

    /// Sends it, and gives what came back once it has a status that who asked can use.
    pub(super) async fn send(
        &self,
        ask: &Ask<'_>,
        longest: Option<Duration>,
    ) -> Result<reqwest::Response, (Fail, Held)> {
        let failed = |why: String| (Fail::Error(why), Held::default());
        let too_late = || {
            let left = Left {
                time: Duration::from_secs(1),
                asked: false,
            };
            Err((Fail::Wait(left), Held::default()))
        };
        if ask.by.is_some_and(|by| Instant::now() > by) {
            return too_late();
        }
        let target = self.target(&ask.url);
        let ips = self.allowed(&target, ask.reach).await;
        let mut ips = ips.map_err(not_allowed)?;
        if ask.reach != Reach::Public {
            self.nearest(&mut ips);
        }
        let is_own = self.is_own(&ips);
        let accepted = ask.certificate.filter(|_| is_own);
        let way = self.way(&target, ask.reach, accepted);
        let way = way.map_err(|fail| (fail, Held::default()))?;
        let (client, pinned) = way
            .as_ref()
            .map_or((&self.client, &self.pinned), |w| (&w.client, &w.pinned));
        pinned.pin(&target, ips);
        let mut request = with_sent(client, target.clone(), ask.sent)
            .ok_or_else(|| failed("the request failed".into()))?;
        if let Some(longest) = longest {
            request = request.timeout(longest);
        }
        #[cfg(feature = "stand-in")]
        if let Some(meant) = ask.url.host_str().filter(|_| self.instead.is_some()) {
            // The stand-in is asked for every host, and hears which one was meant.
            request = request.header("X-Meant", meant);
        }
        if ask.packed {
            request = request.header("Accept-Encoding", "gzip");
        }
        if let Some(part) = ask.part {
            request = request.header("Range", part.header());
        }
        let request = with_headers(request, ask.headers)
            .ok_or_else(|| failed("the request failed".into()))?;
        if ask.go.is_some_and(|go| !go()) {
            return too_late();
        }
        let response = request.send().await.map_err(|error| {
            let shown = way.as_ref().and_then(|way| way.refused(&target));
            shown.map_or_else(
                || {
                    let is_unsent = ask.takes_any && error.is_connect();
                    let (fail, held) = not_sent(error);
                    // Whoever sends a password wants to know that nobody heard it, also when that took long.
                    let unsent = || Fail::Error("it could not be reached".into());
                    (if is_unsent { unsent() } else { fail }, held)
                },
                |shown| (not_trusted(shown, is_own), Held::default()),
            )
        })?;
        let status = response.status().as_u16();
        let after = response.headers().get("retry-after");
        let after = after.and_then(|v| v.to_str().ok());
        match status {
            _ if ask.takes_any => Ok(response),
            // Asked to become a live connection.
            101 if ask.headers.iter().any(|(name, _)| *name == UPGRADE) => Ok(response),
            200..=299 | 400..=428 | 430..=499 => Ok(response),
            // What whoever asks has already is still right.
            304 if ask.headers.iter().any(|(name, _)| *name == KNOWN) => Ok(response),
            429 | 503 => Err(asked_to_wait(status, after)),
            300..=399 => Err(failed(ELSEWHERE.into())),
            _ => Err(failed(format!("HTTP {status}"))),
        }
    }
}

/// What there is to say of a certificate that wasn't taken. The user is asked about one only on their own network: elsewhere a wrong
/// one means that somebody is in between.
pub(super) fn not_trusted(shown: String, is_own: bool) -> Fail {
    if is_own {
        Fail::Certificate(shown)
    } else {
        Fail::Error(NOT_VALID.into())
    }
}

fn with_headers(
    mut request: reqwest::RequestBuilder,
    headers: &[(&str, &str)],
) -> Option<reqwest::RequestBuilder> {
    for (name, value) in headers {
        let name = HeaderName::from_bytes(name.as_bytes()).ok()?;
        let mut value = HeaderValue::from_str(value).ok()?;
        value.set_sensitive(true);
        request = request.header(name, value);
    }
    Some(request)
}

fn with_sent(
    client: &reqwest::Client,
    to: Url,
    sent: Option<Sent<'_>>,
) -> Option<reqwest::RequestBuilder> {
    Some(match sent {
        None => client.get(to),
        Some(Sent::Form(form)) => {
            let form = Serializer::new(String::new()).extend_pairs(form).finish();
            let kind = "application/x-www-form-urlencoded";
            client.post(to).header("Content-Type", kind).body(form)
        }
        Some(Sent::Bytes(kind, body)) => client
            .post(to)
            .header("Content-Type", kind)
            .body(body.to_vec()),
        Some(Sent::Json(method, body)) => {
            let method = reqwest::Method::from_bytes(method.as_bytes()).ok()?;
            let request = client.request(method, to);
            match body {
                Some(body) => request
                    .header("Content-Type", "application/json")
                    .body(body.to_string()),
                // Some servers refuse one that doesn't say that it has nothing.
                None => request.header("Content-Length", "0"),
            }
        }
    })
}
