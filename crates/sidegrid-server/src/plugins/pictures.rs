//! The pictures, clips and streams a plugin names. A page never goes to a server for one: it asks here, and what is fetched is only what
//! plugin.json lists. A path of the connection's own gets the sign-in, and an address of somebody else never does. A picture of somebody
//! else's is kept in memory for as long as its server says.
use super::door::{Door, LONGEST, No};
use super::one::lock;
use super::waits::Waits;
use crate::store::disk;
use axum::body::Bytes;
use serde_json::Value;
use sha2::{Digest, Sha256};
use sidegrid_sources::asking::{Fail, PICTURE_LARGEST, Stream, Wanted, media_type};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tokio::time::timeout;
use url::Url;

/// So many a connection can have at once. The ones that weren't named for the longest time go first.
const MOST: usize = 500;
/// So many values can name them, counted once for each picture.
const MOST_NAMED: usize = 5000;
/// All of a picture has to be here in this time.
const WHOLE: Duration = Duration::from_secs(60);
/// So many bytes of pictures a connection keeps, and no picture above the second.
const MOST_KEPT: usize = 8 << 20;
const LARGEST_KEPT: usize = 2 << 20;
/// A clip is never larger. A stream has no end.
pub const LARGEST_CLIP: u64 = 256 * 1024 * 1024;
/// How long a server may say nothing.
pub const SILENT: Duration = Duration::from_secs(30);
const CLIPS: [&str; 2] = ["video/mp4", "video/webm"];
const LIVE: &str = "multipart/x-mixed-replace";

#[derive(Clone)]
struct Link {
    url: Url,
    /// It is the connection's own.
    own: bool,
    /// The values it was named in.
    names: BTreeSet<String>,
    seen: Instant,
    kept: Option<Kept>,
}

/// A picture that isn't asked for again before its time is over.
#[derive(Clone)]
struct Kept {
    kind: &'static str,
    bytes: Bytes,
    since: Instant,
    until: Instant,
}

/// By what a page asks with.
#[derive(Default)]
pub struct Links(Mutex<HashMap<String, Link>>);

/// What a value names, when that is listed.
pub struct Found {
    name: String,
    key: String,
    url: Url,
    own: bool,
}

impl Found {
    /// `name` is the value that names it.
    pub fn new(source: &str, plugin: &Value, door: &Door, name: &str, named: &str) -> Option<Self> {
        let (url, own) = listed(plugin, door, named)?;
        let sum = Sha256::digest(format!("{source}\n{own}\n{url}").as_bytes());
        Some(Self {
            name: format!("{source}.{name}"),
            key: disk::hex(&sum)[..32].to_string(),
            url,
            own,
        })
    }

    /// The address a page asks here.
    pub fn address(&self) -> String {
        format!("/api/plugin-picture/{}", self.key)
    }
}

/// What a page gets.
pub enum Media {
    Picture(&'static str, Bytes),
    /// What the server says it is, and what comes, without an end.
    Stream(String, Stream),
    /// The same of a clip, which is the whole or a part of it.
    Clip(String, Stream),
    /// The clip has no such part, as its server says.
    Beyond,
}

fn is_listed(plugin: &Value, key: &str, fits: impl Fn(&str) -> bool) -> bool {
    let all = plugin[key].as_array().into_iter().flatten();
    all.filter_map(Value::as_str).any(fits)
}

/// Where this leads, when plugin.json lists it, and whether that is the connection's own.
fn listed(plugin: &Value, door: &Door, named: &str) -> Option<(Url, bool)> {
    if named.len() > LONGEST {
        return None;
    }
    if let Some(url) = Url::parse(named).ok().filter(|u| u.scheme() == "https") {
        let is_plain = url.username().is_empty() && url.password().is_none();
        let host = url.origin();
        let is_host = |other: &str| Url::parse(other).is_ok_and(|u| u.origin() == host);
        let is_one = is_plain && is_listed(plugin, "hosts", is_host);
        return is_one.then_some((url, false));
    }
    let asked = door
        .url(&named.replace(['{', '}'], ""), &door.fields)
        .ok()?;
    let is_own = is_listed(plugin, "pictures", |path| door.stands_for(path, &asked));
    is_own.then_some((asked, true))
}

impl Links {
    /// These values have come, and this is what they name now. What they named before they name no more.
    pub fn come(&self, values: &HashSet<String>, found: Vec<Found>) {
        let now = Instant::now();
        let mut links = lock(&self.0);
        for link in links.values_mut() {
            link.names.retain(|name| !values.contains(name));
            link.kept.take_if(|kept| kept.until <= now);
        }
        let found = found.into_iter().filter(|one| values.contains(&one.name));
        let mut keys = HashSet::new();
        for one in found.take(MOST_NAMED) {
            if !keys.contains(&one.key) && keys.len() >= MOST {
                continue;
            }
            keys.insert(one.key.clone());
            let link = links.entry(one.key).or_insert_with(|| Link {
                url: one.url,
                own: one.own,
                names: BTreeSet::new(),
                seen: now,
                kept: None,
            });
            link.names.insert(one.name);
            link.seen = now;
        }
        links.retain(|_, link| !link.names.is_empty());
        let named = |links: &HashMap<String, Link>| {
            links.values().map(|link| link.names.len()).sum::<usize>()
        };
        while links.len() > MOST || (links.len() > 1 && named(&links) > MOST_NAMED) {
            let oldest = links.iter().min_by_key(|(_, link)| link.seen);
            let oldest = oldest.map(|(key, _)| key.clone()).unwrap_or_default();
            links.remove(&oldest);
        }
    }

    fn find(&self, key: &str, may: impl Fn(&str) -> bool) -> Option<Link> {
        let links = lock(&self.0);
        let link = links.get(key)?;
        link.names
            .iter()
            .any(|name| may(name))
            .then(|| link.clone())
    }

    /// Keeps a picture, when the link is still there. The ones kept the longest go first when it is too much.
    fn keep(&self, key: &str, kind: &'static str, bytes: Bytes, until: Instant) {
        if bytes.len() > LARGEST_KEPT {
            return;
        }
        let since = Instant::now();
        let mut links = lock(&self.0);
        let Some(link) = links.get_mut(key) else {
            return;
        };
        link.kept = Some(Kept {
            kind,
            bytes,
            since,
            until,
        });
        for link in links.values_mut() {
            link.kept.take_if(|kept| kept.until <= since);
        }
        let size = |link: &Link| link.kept.as_ref().map_or(0, |kept| kept.bytes.len());
        while links.values().map(size).sum::<usize>() > MOST_KEPT {
            let all = links.values_mut().filter(|link| link.kept.is_some());
            let oldest = all.min_by_key(|link| link.kept.as_ref().map(|kept| kept.since));
            oldest.map(|link| link.kept.take());
        }
    }

    /// What is kept of it, while its time isn't over.
    fn kept(&self, key: &str) -> Option<Media> {
        let links = lock(&self.0);
        let kept = links.get(key)?.kept.as_ref()?;
        (kept.until > Instant::now()).then(|| Media::Picture(kept.kind, kept.bytes.clone()))
    }

    pub fn has(&self, key: &str, may: impl Fn(&str) -> bool) -> bool {
        self.find(key, may).is_some()
    }

    /// Fetches it. What it is is told from its first bytes, and only what plays or moves by what the server says of it.
    /// `wanted` is for a clip, and nothing to anything else.
    pub async fn fetch(
        &self,
        key: &str,
        wanted: Option<Wanted>,
        door: &Door,
        waits: &Waits,
    ) -> Result<Media, No> {
        let link = self.find(key, |_| true).ok_or(No::Over)?;
        // It would take the key along.
        if link.own && waits.all_wait() {
            return Err(No::Waits);
        }
        let kept = || wanted.is_none().then(|| self.kept(key)).flatten();
        if let Some(picture) = kept() {
            return Ok(picture);
        }
        // Held until all of a picture is here, and until a stream has begun.
        let _turn = door.turn().await?;
        // It may have come while this waited.
        if let Some(picture) = kept() {
            return Ok(picture);
        }
        let stream = if link.own {
            door.stream(link.url, wanted).await
        } else {
            door.stream_of_others(link.url, wanted).await
        };
        let mut stream = match stream {
            Err(No::Net(Fail::Error(why))) if wanted.is_some() && why == "HTTP 416" => {
                return Ok(Media::Beyond);
            }
            stream => stream?,
        };
        let kind = stream.media_type.to_ascii_lowercase();
        let kind = kind.split(';').next().unwrap_or_default().trim();
        if CLIPS.contains(&kind) || kind == LIVE {
            let is_plain = stream.media_type.len() <= 200 && stream.media_type.is_ascii();
            let says = stream.media_type.clone();
            return match (is_plain, kind == LIVE) {
                (false, _) => Err(No::Form),
                (_, true) => Ok(Media::Stream(says, stream)),
                (_, false) => Ok(Media::Clip(says, stream)),
            };
        }
        if stream.part.is_some() {
            // Half a picture is none.
            return Err(No::Form);
        }
        // The connection's own can be another one each time, and so can a part.
        let keeps = stream.keeps.filter(|_| !link.own && wanted.is_none());
        let until = keeps.map(|keeps| Instant::now() + keeps);
        let late = |_| No::Net(Fail::Error("it did not answer in time".into()));
        let media = timeout(WHOLE, whole(&mut stream)).await.map_err(late)??;
        let until = until.filter(|_| !stream.broke);
        if let (Media::Picture(kind, bytes), Some(until)) = (&media, until) {
            self.keep(key, kind, bytes.clone(), until);
        }
        Ok(media)
    }
}

/// A picture, once all of it is here.
async fn whole(stream: &mut Stream) -> Result<Media, No> {
    let mut bytes = Vec::new();
    while let Some(bit) = stream.next().await {
        bytes.extend(bit);
        let is_wrong = bytes.len() >= 12 && media_type(&bytes).is_none();
        if is_wrong || bytes.len() > PICTURE_LARGEST {
            return Err(No::Form);
        }
    }
    let kind = media_type(&bytes).ok_or(No::Form)?;
    // No larger in memory than it is counted.
    Ok(Media::Picture(kind, bytes.into_boxed_slice().into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use sidegrid_sources::Connection;

    fn door(kind: &Value) -> Door {
        let mut connection = Connection::new("a", "A").with_address("https://cam.example:5000");
        connection.origin = Some("https://cam.example:5000".into());
        Door::new((kind, &Value::Null), &connection, None).expect("a door")
    }

    #[test]
    fn a_value_names_only_what_it_names_now() {
        let plugin = json!({ "hosts": ["https://img.example.com"] });
        let (door, links) = (door(&json!({ "address": "yours" })), Links::default());
        // `n` pictures, all in one value.
        let come = |value: &str, n: usize, from: usize| {
            let values = HashSet::from([format!("s.{value}")]);
            let found = (from..from + n).map(|at| {
                let named = format!("https://img.example.com/{at}.png");
                Found::new("s", &plugin, &door, value, &named).expect("listed")
            });
            let found: Vec<_> = found.collect();
            let key = found.first().map(|one| one.key.clone());
            links.come(&values, found);
            key.unwrap_or_default()
        };
        let first = come("a", 1, 0);
        assert_eq!(come("b", 1, 0), first);
        let second = come("a", 1, 1);
        assert!(links.has(&second, |name| name == "s.a"));
        assert!(!links.has(&first, |name| name == "s.a") && links.has(&first, |n| n == "s.b"));
        // One that nothing names any more is gone, and the first of too many are kept.
        come("b", 0, 0);
        assert!(!links.has(&first, |_| true));
        let many = come("a", MOST + 9, 100);
        assert!(links.has(&many, |_| true));
        assert_eq!(lock(&links.0).len(), MOST);
        let long = format!("https://img.example.com/{}", "a".repeat(LONGEST));
        assert!(Found::new("s", &plugin, &door, "a", &long).is_none());
    }

    #[test]
    fn only_what_is_listed_has_an_address_here() {
        let plugin =
            json!({ "pictures": ["api/{folder}/now.jpg"], "hosts": ["https://img.example.com"] });
        let kind = json!({ "address": "yours", "fields": [{ "type": "text", "id": "folder", "default": "a b" }] });
        let door = door(&kind);
        let find =
            |named: &str| listed(&plugin, &door, named).map(|(url, own)| (url.to_string(), own));
        assert_eq!(
            find("api/a%20b/now.jpg"),
            Some(("https://cam.example:5000/api/a%20b/now.jpg".into(), true))
        );
        assert_eq!(
            find("https://img.example.com/x.png?a=1"),
            Some(("https://img.example.com/x.png?a=1".into(), false))
        );
        for other in [
            "api/a%20b/other.jpg",
            "https://cam.example:5000/api/a%20b/now.jpg",
            "https://img.example.com.evil.test/x.png",
            "http://img.example.com/x.png",
            "https://me:key@img.example.com/x.png",
            "https://img.example.com:444/x.png",
            "//img.example.com/x.png",
            "../now.jpg",
            "data:image/png;base64,AA==",
        ] {
            assert_eq!(find(other), None, "{other}");
        }
    }
}
