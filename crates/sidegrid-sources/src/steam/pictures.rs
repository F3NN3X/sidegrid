//! Steam's pictures: fetched here and handed to the server, so that a display asks nobody but Sidegrid. Each is fetched once, and only
//! while a page shows it.
use crate::host::{Context, PICTURE_LARGEST};
use crate::net::{Answer, Net, Reach};
use std::collections::HashMap;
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

#[derive(Default)]
pub(super) struct Pictures(HashMap<&'static str, Held>);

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
        let held = self.0.get(name)?;
        (Some(&held.from) == from).then(|| held.shown.clone())?
    }

    /// Fetches the first of these that isn't here yet and that a page shows. False when there is none.
    pub async fn fetch(&mut self, context: &Context, all: &[(&'static str, String)]) -> bool {
        let is_missing = |(name, from): &&(&'static str, String)| {
            let held = self.0.get(name).filter(|held| held.from == *from);
            held.is_none_or(|held| held.shown.is_none() && held.fetched.elapsed() >= AGAIN)
                && context.wanted(name)
        };
        let Some((name, from)) = all.iter().find(is_missing) else {
            return false;
        };
        let held = Held {
            from: from.clone(),
            shown: get(context, name, from).await,
            fetched: Instant::now(),
        };
        self.0.insert(name, held);
        true
    }
}

async fn get(context: &Context, name: &str, from: &str) -> Option<String> {
    let url = Url::parse(from).ok().filter(is_steams)?;
    let net = Net::shared().ok()?;
    let got = net.get(&url, Reach::Public, "image/*", None, PICTURE_LARGEST);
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
