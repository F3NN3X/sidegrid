//! What is asked of Themely. By https, of its own two hosts and no other, and no redirect is followed. Each answer has a size and a time.
//!
//! What there is is asked for as a whole: the keys, the catalog and the shelf say nothing of what is installed here. A file and Themely's word
//! for it are asked for one by one, and that names the package: when it is got, when it is updated, and when it has to be signed again. So do
//! its pictures. The user's token goes along only where [`How::token`] has it, and never to another host than Themely's own.
use super::Not;
use crate::displays::keys;
use sidegrid_formats::signed::{What, Wrong};
use sidegrid_sources::asking::{Ask, Fail, KNOWN, Pace, Said, Sent, is_stand_in};
use sidegrid_sources::{Net, Secret, accounts};
use std::time::Duration;
use url::Url;

const HOST: &str = "themely.dev";
/// Where the pictures of the packages lie.
const PICTURES: &str = "storage.themely.dev";
const LARGEST_SIGNATURE: usize = 4 * 1024;
const LARGEST_FORM: usize = 64 * 1024;
/// What is wrong in a package that was sent can be a lot.
const LARGEST_ANSWER: usize = 1024 * 1024;
/// A package on a slow connection.
const LONGEST: Duration = Duration::from_secs(180);

/// Whether this is a page of Themely's.
pub fn is_page(address: &str) -> bool {
    is_at(address, &[HOST])
}

/// The page at this address as a browser is to be given it, when it is Themely's.
pub fn page(address: &str) -> Option<String> {
    let url = Url::parse(address).ok().filter(|_| is_page(address))?;
    Some(url.into())
}

pub fn is_picture(address: &str) -> bool {
    is_at(address, &[HOST, PICTURES])
}

fn is_at(address: &str, hosts: &[&str]) -> bool {
    let Ok(url) = Url::parse(address) else {
        return false;
    };
    let is_plain = url.username().is_empty() && url.password().is_none() && url.port().is_none();
    let is_theirs = url.host_str().is_some_and(|host| hosts.contains(&host));
    (url.scheme() == "https" && is_plain && is_theirs) || is_stand_in(&url)
}

/// The address of something on Themely, from `/api/` on.
fn at(path: &str) -> Result<Url, Not> {
    Url::parse(&format!("https://{HOST}{path}")).map_err(|_| Not::Missing)
}

/// How something is asked for.
#[derive(Clone, Copy)]
pub struct How<'a> {
    pub pace: Pace,
    pub largest: usize,
    /// What is here already, as its `ETag` has it. An answer that this is still right has the status 304.
    pub known: Option<&'a str>,
    /// The sign-in of the user, for what isn't for everybody.
    pub token: Option<&'a Secret>,
    /// A file: it can take long, and holds nobody else up.
    pub is_file: bool,
}

async fn said(url: Url, how: How<'_>) -> Result<Said, Not> {
    let is_home = url.scheme() == "https" && url.host_str() == Some(HOST) && url.port().is_none();
    let token = how.token.filter(|_| is_home);
    let token = token.map(|token| format!("Bearer {}", token.expose()));
    let known = how.known.map(|known| (KNOWN, known));
    let token = token.as_deref().map(|token| ("Authorization", token));
    let headers: Vec<_> = known.into_iter().chain(token).collect();
    let ask = Ask {
        headers: &headers,
        pace: how.pace,
        largest: how.largest,
        aside: how.is_file,
        longest: how.is_file.then_some(LONGEST),
        ..Ask::of(url)
    };
    let net = Net::shared().map_err(Not::Away)?;
    let said = net.service(&ask).await;
    said.map_err(not)
}

/// Why there is no answer.
fn not(fail: Fail) -> Not {
    match fail {
        Fail::Wait(left) if left.asked => Not::Wait,
        Fail::Error(why) if why == "HTTP 429" => Not::Often,
        fail => Not::Away(fail.to_string()),
    }
}

/// Sends a form, which holds nobody else up. Whatever Themely answers to it.
pub async fn form(path: &str, form: &[(&str, &str)], pace: Pace) -> Result<Said, Not> {
    let ask = Ask {
        headers: &[("Accept", "application/json")],
        sent: Some(Sent::Form(form)),
        pace,
        largest: LARGEST_FORM,
        aside: true,
        longest: Some(accounts::LONGEST),
        ..Ask::of(at(path)?)
    };
    let net = Net::shared().map_err(Not::Away)?;
    let said = net.service(&ask).await;
    said.map_err(not)
}

/// Sends a file with some texts beside it, as a form of several parts does. Whatever Themely answers to it. The token goes along, so this
/// only ever goes to Themely's own host.
pub async fn file(
    path: &str,
    token: &Secret,
    (name, file): (&str, &[u8]),
    texts: &[(&str, &str)],
) -> Result<Said, Not> {
    // Nobody can have written it into what is sent.
    let mark = keys::new().ok_or(Not::Failed)?;
    let mut body = Vec::with_capacity(file.len() + 1024);
    let head = |name: &str, more: &str| {
        format!("--{mark}\r\nContent-Disposition: form-data; name=\"{name}\"{more}\r\n\r\n")
    };
    for (name, text) in texts {
        body.extend_from_slice(head(name, "").as_bytes());
        body.extend_from_slice(text.as_bytes());
        body.extend_from_slice(b"\r\n");
    }
    let more = "; filename=\"package.sidegrid\"\r\nContent-Type: application/zip";
    body.extend_from_slice(head(name, more).as_bytes());
    body.extend_from_slice(file);
    body.extend_from_slice(format!("\r\n--{mark}--\r\n").as_bytes());
    let token = format!("Bearer {}", token.expose());
    let kind = format!("multipart/form-data; boundary={mark}");
    let ask = Ask {
        headers: &[
            ("Accept", "application/json"),
            ("Authorization", token.as_str()),
        ],
        sent: Some(Sent::Bytes(&kind, &body)),
        pace: Pace::Person,
        largest: LARGEST_ANSWER,
        aside: true,
        longest: Some(LONGEST),
        ..Ask::of(at(path)?)
    };
    let net = Net::shared().map_err(Not::Away)?;
    let said = net.service(&ask).await;
    said.map_err(not)
}

/// Whether Themely itself says that a token isn't good any more, or that there has to be one, and not something on the way to it.
pub fn is_no_token(said: &Said) -> bool {
    said.status == 401 && said.json()["error"].is_object()
}

/// Whatever Themely answers. Who asks looks at the status.
pub async fn any(path: &str, how: How<'_>) -> Result<Said, Not> {
    said(at(path)?, how).await
}

/// The same, when only a yes is an answer.
pub async fn get(path: &str, how: How<'_>) -> Result<Said, Not> {
    let said = any(path, how).await?;
    match said.status {
        200 => Ok(said),
        304 if how.known.is_some() => Ok(said),
        status => Err(Not::Away(format!("HTTP {status}"))),
    }
}

/// The bytes of a picture at an address that [`is_picture`].
pub async fn picture(address: &str, largest: usize) -> Result<Vec<u8>, Not> {
    let url = Url::parse(address).map_err(|_| Not::Missing)?;
    let how = How {
        pace: Pace::Waits,
        largest,
        known: None,
        token: None,
        is_file: true,
    };
    match said(url, how).await? {
        said if said.status == 200 => Ok(said.body),
        _ => Err(Not::Missing),
    }
}

/// One of the signed files as it came, with its signature.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Signed {
    pub body: String,
    pub minisig: String,
    pub etag: Option<String>,
}

/// A signed file at `<place>.json`, and what `read` makes of it. `header`: where its number is said. None: what is known is still right.
/// The file and its signature can come from two moments: then the one with that number is asked for, once.
pub async fn signed<T>(
    (what, place, header): (What, &str, &str),
    how: How<'_>,
    read: impl Fn(&[u8], &str) -> Result<T, Wrong>,
) -> Result<Option<(T, Signed)>, Not> {
    let first = get(&format!("{place}.json"), how).await?;
    if first.status == 304 {
        return Ok(None);
    }
    let number = first
        .header(header)
        .and_then(|number| number.parse::<u64>().ok());
    let how = How { known: None, ..how };
    match (with(what, place, first, how, &read).await, number) {
        (Err(Not::Wrong(Wrong::Signature(_))), Some(number)) => {
            let place = format!("{place}/{number}");
            let again = get(&format!("{place}.json"), how).await?;
            // It never changes, so what it is known by there says nothing of the newest.
            let (found, own) = with(what, &place, again, how, &read).await?;
            Ok(Some((found, Signed { etag: None, ..own })))
        }
        (found, _) => found.map(Some),
    }
}

async fn with<T>(
    what: What,
    place: &str,
    said: Said,
    how: How<'_>,
    read: &impl Fn(&[u8], &str) -> Result<T, Wrong>,
) -> Result<(T, Signed), Not> {
    let how = How {
        largest: LARGEST_SIGNATURE,
        ..how
    };
    let etag = said.header("etag").map(str::to_string);
    let minisig = get(&format!("{place}.json.minisig"), how).await?.body;
    let minisig = String::from_utf8(minisig).map_err(|_| Not::Wrong(Wrong::Signature(what)))?;
    let found = read(&said.body, &minisig).map_err(Not::Wrong)?;
    let body = String::from_utf8(said.body).map_err(|_| Not::Wrong(Wrong::Signature(what)))?;
    let own = Signed {
        body,
        minisig,
        etag,
    };
    Ok((found, own))
}

#[test]
fn only_themelys_own_hosts_are_themelys() {
    for good in [
        "https://themely.dev/product/anime",
        "https://storage.themely.dev/a.png?b=1",
    ] {
        assert!(is_picture(good), "{good}");
    }
    assert!(!is_page("https://storage.themely.dev/a"));
    for bad in [
        "http://themely.dev/a.png",
        "https://themely.dev.example.com/a.png",
        "https://themely.dev@example.com/a.png",
        "https://me@themely.dev/a.png",
        "https://themely.dev:8443/a.png",
        "https://other.themely.dev/a.png",
        "https://192.168.1.1/a.png",
        "javascript:alert(1)",
        "/a.png",
        "",
    ] {
        assert!(!is_picture(bad), "{bad}");
    }
}
