//! Steam's pictures: fetched here and handed to the server, so that a display asks nobody but Sidegrid. Each is fetched once, and only
//! while a page shows it.
use super::api::Player;
use crate::host::{Context, PICTURE_LARGEST};
use crate::net::{Answer, Net, Reach};
use std::collections::{HashMap, HashSet};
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

/// The value that has the friends, each with a picture.
const FRIENDS: &str = "steam.friends";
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

    async fn fetch(context: &Context, name: &str, from: &str, largest: usize) -> Self {
        Self {
            from: from.to_string(),
            shown: get(context, name, from, largest).await,
            fetched: Instant::now(),
        }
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
        let Some((name, from)) = all.iter().find(is_missing) else {
            return false;
        };
        let held = Held::fetch(context, name, from, PICTURE_LARGEST).await;
        self.own.insert(name, held);
        true
    }

    /// The picture of a friend. The one before it stays while a new one is fetched.
    pub fn of_friend(&self, friend: &Player) -> Option<String> {
        let held = self.friends.get(&friend.id)?;
        friend.picture.as_ref().and(held.shown.clone())
    }

    /// Fetches some of those that aren't here yet, those of who is there first. False when there is none.
    pub async fn fetch_friends(&mut self, context: &Context, all: &[Player]) -> bool {
        if !context.wanted(FRIENDS) {
            return false;
        }
        let known: HashSet<&str> = all.iter().map(|friend| friend.id.as_str()).collect();
        self.friends.retain(|id, _| known.contains(id.as_str()));
        let mut missing: Vec<_> = all
            .iter()
            .filter_map(|friend| Some((friend, friend.picture.as_ref()?)))
            .filter(|(friend, from)| Held::lacks(self.friends.get(&friend.id), from))
            .collect();
        missing.sort_by_key(|(friend, _)| (friend.game.is_none(), !friend.is_there()));
        let (is_any, began) = (!missing.is_empty(), Instant::now());
        for (friend, from) in missing.into_iter().take(AT_ONCE) {
            let name = format!("{FRIENDS}.{}.picture", friend.id);
            let held = Held::fetch(context, &name, from, FRIEND_LARGEST).await;
            self.friends.insert(friend.id.clone(), held);
            if began.elapsed() >= LONGEST {
                break;
            }
        }
        is_any
    }
}

async fn get(context: &Context, name: &str, from: &str, largest: usize) -> Option<String> {
    let url = Url::parse(from).ok().filter(is_steams)?;
    let net = Net::shared().ok()?;
    let got = net.get(&url, Reach::Public, "image/*", None, largest);
    match got.await.ok()? {
        Answer::New(got) => context.picture(name, got.body),
        Answer::Same { .. } => None,
    }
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
