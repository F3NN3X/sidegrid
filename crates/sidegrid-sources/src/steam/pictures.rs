//! Steam's pictures: fetched here and handed to the server, so that a display asks nobody but Sidegrid. Each is fetched once, and only
//! while a page shows it.
use super::api::Player;
use crate::host::{Context, PICTURE_LARGEST};
use crate::net::{Answer, Fail, Net, Reach, is_no_host};
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, RandomState};
use std::sync::LazyLock;
use std::time::Duration;
use tokio::time::Instant;
use url::Url;

/// Where Steam keeps them. An address in an answer that leads elsewhere isn't followed.
const HOSTS: [&str; 3] = ["steamstatic.com", "steampowered.com", "steamcommunity.com"];
const GAMES: &str = "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps";
const ICONS: &str = "https://media.steampowered.com/steamcommunity/public/images/apps";
/// Not every game has every picture: one that isn't there is asked for again this much later.
const AGAIN: Duration = Duration::from_secs(3600);

/// The pictures of a game, by the value that shows each.
pub(super) fn of_game(app: u32) -> [(&'static str, String); 3] {
    [
        ("steam.banner", format!("{GAMES}/{app}/library_hero.jpg")),
        ("steam.logo", format!("{GAMES}/{app}/logo.png")),
        (
            "steam.poster",
            format!("{GAMES}/{app}/library_600x900_2x.jpg"),
        ),
    ]
}

pub(super) fn icon(app: u32, name: &str) -> Option<String> {
    let is_one = !name.is_empty() && name.bytes().all(|b| b.is_ascii_hexdigit());
    is_one.then(|| format!("{ICONS}/{app}/{name}.jpg"))
}

struct Held {
    from: String,
    /// What the server calls it. None: it isn't there.
    shown: Option<String>,
    fetched: Instant,
}

/// The value with the pictures of friends. It is another one than theirs, so that a list of names alone fetches none.
const FACES: &str = "steam.faces";
/// A friend's picture has 184 px a side.
const FRIEND_LARGEST: usize = 512 * 1024;
/// Those of friends are shown some at a time: each time the whole list goes out. Nothing else is asked for longer than this.
const AT_ONCE: usize = 10;
const LONGEST: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(super) struct Pictures {
    /// By the value that shows each.
    own: HashMap<&'static str, Held>,
    /// By the number of the friend.
    friends: HashMap<String, Held>,
}

impl Held {
    /// Whether this one has to be fetched: another one is there, or none, and it is time to look again.
    fn lacks(held: Option<&Self>, from: &str) -> bool {
        let held = held.filter(|held| held.from == from);
        held.is_none_or(|held| held.shown.is_none() && held.fetched.elapsed() >= AGAIN)
    }

    /// None: nobody could say now whether there is one, and nothing else of Steam's goes better.
    async fn fetch(context: &Context, name: &str, from: &str, largest: usize) -> Option<Self> {
        Some(Self {
            from: from.to_string(),
            shown: get(context, name, from, largest).await.ok()?,
            fetched: Instant::now(),
        })
    }
}

fn is_steams(url: &Url) -> bool {
    let host = url.host_str().unwrap_or_default();
    let mut all = HOSTS.iter();
    url.scheme() == "https"
        && all.any(|own| {
            host.strip_suffix(own)
                .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
        })
}

impl Pictures {
    /// What to show for a value whose picture is this one now.
    pub fn shown(&self, name: &str, from: Option<&String>) -> Option<String> {
        let held = self.own.get(name)?;
        (Some(&held.from) == from).then(|| held.shown.clone())?
    }

    /// Fetches the first of these that isn't here yet and that a page shows. False when there is none.
    pub async fn fetch(&mut self, context: &Context, all: &[(&'static str, String)]) -> bool {
        let is_missing = |(name, from): &&(&'static str, String)| {
            Held::lacks(self.own.get(name), from) && context.wanted(name)
        };
        let mut missing: Vec<_> = all.iter().filter(is_missing).collect();
        while let Some((name, from)) = missing.first().copied() {
            if let Some(held) = Held::fetch(context, name, from, PICTURE_LARGEST).await {
                self.own.insert(*name, held);
                return true;
            }
            missing = elsewhere(missing, from);
        }
        false
    }

    /// The picture of a friend. The one before it stays while a new one is fetched.
    pub fn of_friend(&self, friend: &Player) -> Option<String> {
        let held = self.friends.get(&friend.id)?;
        friend.picture.as_ref().and(held.shown.clone())
    }

    /// Lets go of all of friends: of another account they are others.
    pub fn leave_friends(context: &Context) {
        context.leave_pictures(FACES, &HashSet::new());
    }

    /// Fetches some of those that aren't here yet, those of who is there first. False when there is none, or none comes now.
    pub async fn fetch_friends(&mut self, context: &Context, all: &[Player]) -> bool {
        if !context.wanted(FACES) {
            return false;
        }
        let known: HashSet<&str> = all.iter().map(|friend| friend.id.as_str()).collect();
        let before = self.friends.len();
        self.friends.retain(|id, _| known.contains(id.as_str()));
        if self.friends.len() < before {
            let kept = self.friends.keys().map(|id| name_of(id)).collect();
            context.leave_pictures(FACES, &kept);
        }
        let mut missing: Vec<_> = all
            .iter()
            .filter_map(|friend| Some((friend, friend.picture.as_ref()?)))
            .filter(|(friend, from)| Held::lacks(self.friends.get(&friend.id), from))
            .collect();
        missing.sort_by_key(|(friend, _)| (friend.game.is_none(), !friend.is_there()));
        let (mut is_any, began) = (false, Instant::now());
        for (friend, from) in missing.into_iter().take(AT_ONCE) {
            let name = name_of(&friend.id);
            let Some(held) = Held::fetch(context, &name, from, FRIEND_LARGEST).await else {
                break;
            };
            is_any = true;
            self.friends.insert(friend.id.clone(), held);
            if began.elapsed() >= LONGEST {
                break;
            }
        }
        is_any
    }
}

/// Those of another host than this one, which can't say anything now.
fn elsewhere<'a>(
    all: Vec<&'a (&'static str, String)>,
    from: &str,
) -> Vec<&'a (&'static str, String)> {
    let host = |from: &str| Some(Url::parse(from).ok()?.host_str()?.to_string());
    let away = host(from);
    all.into_iter()
        .filter(|(_, own)| own != from && host(own) != away)
        .collect()
}

/// What a friend is called in the lists: the same until Sidegrid ends. Account numbers are few enough to try them all, so without a key that
/// nobody knows, it would tell the account.
pub(super) fn face_of(id: &str) -> String {
    static KEY: LazyLock<RandomState> = LazyLock::new(RandomState::new);
    format!("f{:016x}", KEY.hash_one(id))
}

/// What the server knows the picture of a friend by.
fn name_of(id: &str) -> String {
    format!("{FACES}.{}.picture", face_of(id))
}

/// Whether this says nothing of the picture: the host wants to be left alone, or can't be reached.
fn is_for_later(fail: &Fail) -> bool {
    match fail {
        Fail::Wait(_) => true,
        Fail::Error(why) => is_no_host(why) || ["HTTP 429", "HTTP 503"].contains(&why.as_str()),
        Fail::Refused(_) | Fail::Certificate(_) => false,
    }
}

/// None: there is no such picture. An error: it isn't known now.
async fn get(
    context: &Context,
    name: &str,
    from: &str,
    largest: usize,
) -> Result<Option<String>, Fail> {
    let url = Url::parse(from).ok().filter(is_steams);
    let Some((url, net)) = url.zip(Net::shared().ok()) else {
        return Ok(None);
    };
    let got = net.get(&url, Reach::Public, "image/*", None, largest);
    match got.await {
        Ok(Answer::New(got)) => Ok(context.picture(name, got.body)),
        Err(fail) if is_for_later(&fail) => Err(fail),
        Ok(Answer::Same { .. }) | Err(_) => Ok(None),
    }
}

#[test]
fn a_host_that_is_away_says_nothing_of_a_picture() {
    let later = |why: &str| is_for_later(&Fail::Error(why.into()));
    assert!(later("HTTP 429") && later("HTTP 503") && later("it could not be reached"));
    assert!(!later("HTTP 404"));
}

#[test]
fn a_host_that_waits_holds_up_no_other() {
    let mut all = of_game(570).to_vec();
    all.push(("steam.icon", icon(570, "0bbb").expect("one")));
    let left = elsewhere(all.iter().collect(), &all[0].1);
    assert_eq!(left, [&all[3]]);
    assert!(elsewhere(left, &all[3].1).is_empty());
}

#[test]
fn only_steams_own_addresses_are_followed() {
    let is_own = |url: &str| is_steams(&Url::parse(url).expect("an address"));
    assert!(is_own("https://avatars.steamstatic.com/a.jpg"));
    assert!(is_own(&of_game(570)[0].1) && is_own(&icon(570, "0bbb").expect("one")));
    for other in [
        "http://avatars.steamstatic.com/a.jpg",
        "https://evilsteamstatic.com/a.jpg",
        "https://steamstatic.com.evil.example/a.jpg",
    ] {
        assert!(!is_own(other), "{other}");
    }
    assert_eq!(icon(570, "../x"), None);
}
