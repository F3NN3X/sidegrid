//! What is asked of Steam with the user's key, and what its answers say. The key is a part of every address, so none is ever in an
//! error. What an answer leaves out is None: the profile may not show it, and that isn't 0.
use crate::accounts::Not;
use crate::accounts::steam::{API, Account, is_id, read};
use crate::connection::Secret;
use crate::net::service::Ask;
use crate::net::{Fail, Net, Pace};
use crate::words::{NAME, TITLE, clean};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;
use tokio::time::Instant;
use url::Url;

/// The least time between two asks, as in 1.x.
const APART: Duration = Duration::from_millis(1100);
/// The largest answer: a library of thousands of games is less.
const LARGEST: usize = 4 * 1024 * 1024;
/// So many friends are asked about at once, and so many in all.
const AT_ONCE: usize = 100;
const MOST_FRIENDS: usize = 500;
const NO_KEY: &str = "Steam rejected the API key. Check it or generate a new one.";
const NOBODY: &str = "Steam profile not found. Check the address.";

pub(super) struct Steam {
    key: Secret,
    by_person: bool,
    last: Mutex<Option<Instant>>,
}

/// What a call can end with besides an answer.
#[derive(Debug, PartialEq)]
pub(super) enum No {
    /// The key isn't taken, or there is no such account: asking again soon changes nothing.
    Stays(&'static str),
    /// The profile doesn't show this.
    Closed,
    Not(Not),
}

impl No {
    /// What to say of it. None: what was said before still holds.
    pub fn say(self) -> Option<String> {
        match self {
            Self::Stays(say) => Some(say.into()),
            Self::Not(Not::Said(say)) => Some(say),
            Self::Closed | Self::Not(_) => None,
        }
    }
}

impl Steam {
    pub fn new(key: Secret, by_person: bool) -> Self {
        Self {
            key,
            by_person,
            last: Mutex::default(),
        }
    }

    /// Waits until another ask may go out.
    async fn turn(&self) {
        let at = {
            let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
            let now = Instant::now();
            let at = last.map_or(now, |last| (last + APART).max(now));
            *last = Some(at);
            at
        };
        tokio::time::sleep_until(at).await;
    }

    async fn call(&self, path: &str, query: &[(&str, &str)]) -> Result<Value, No> {
        self.turn().await;
        let bad = |_| {
            No::Not(Not::Said(
                "Steam data unavailable. Check your connection.".into(),
            ))
        };
        let mut url = Url::parse_with_params(&format!("{API}/{path}/"), query).map_err(bad)?;
        // The news is for everybody, and gets no key.
        if !path.starts_with("ISteamNews/") {
            url.query_pairs_mut().append_pair("key", self.key.expose());
        }
        let ask = Ask {
            headers: &[],
            pace: if self.by_person {
                Pace::Person
            } else {
                Pace::Waits
            },
            largest: LARGEST,
            ..Ask::of(url)
        };
        let net = Net::shared().map_err(|why| No::Not(Not::Said(why)))?;
        let said = net.service(&ask).await;
        let said = said.map_err(|fail| match fail {
            Fail::Error(_) if self.by_person => No::Not(Not::Said(fail.once("Steam"))),
            fail => No::Not(Not::from_net(&fail, "Steam")),
        })?;
        let answer = said.json();
        match said.status {
            200 if answer.is_object() => Ok(answer),
            401 | 403 => Err(No::Closed),
            // Whether a game has achievements is said this way.
            400 if answer.is_object() => Ok(answer),
            status => {
                let say = format!("Steam answers with an error ({status}).");
                Err(No::Not(Not::Said(say)))
            }
        }
    }

    /// The number of the account that was typed.
    pub async fn account(&self, typed: &str) -> Result<String, No> {
        let name = match read(typed) {
            Some(Account::Id(id)) => return Ok(id),
            Some(Account::Name(name)) => name,
            None => return Err(No::Stays("Enter a valid Steam profile URL.")),
        };
        let query = [("vanityurl", name.as_str())];
        let answer = self.call("ISteamUser/ResolveVanityURL/v1", &query).await;
        let answer = answer.map_err(refused)?;
        let id = text(&answer["response"], "steamid").filter(|id| is_id(id));
        id.ok_or(No::Stays(NOBODY))
    }

    pub async fn people(&self, ids: &[String]) -> Result<Vec<Player>, No> {
        let mut all = Vec::new();
        for some in ids[..ids.len().min(MOST_FRIENDS)].chunks(AT_ONCE) {
            let ids = some.join(",");
            let query = [("steamids", ids.as_str())];
            let answer = self.call("ISteamUser/GetPlayerSummaries/v2", &query).await;
            let answer = answer.map_err(refused)?;
            let found = answer["response"]["players"].as_array();
            all.extend(found.into_iter().flatten().filter_map(Player::read));
        }
        Ok(all)
    }

    pub async fn player(&self, id: &str) -> Result<Player, No> {
        let mut all = self.people(&[id.to_string()]).await?;
        let own = all.iter().position(|player| player.id == id);
        let own = own.map(|i| all.swap_remove(i));
        own.ok_or(No::Stays(NOBODY))
    }

    pub async fn level(&self, id: &str) -> Result<Option<u64>, No> {
        let query = [("steamid", id)];
        let answer = self.call("IPlayerService/GetSteamLevel/v1", &query).await?;
        Ok(answer["response"]["player_level"].as_u64())
    }

    pub async fn friends(&self, id: &str) -> Result<Vec<String>, No> {
        let query = [("steamid", id), ("relationship", "friend")];
        let answer = self.call("ISteamUser/GetFriendList/v1", &query).await?;
        let all = answer["friendslist"]["friends"].as_array();
        let all = all.ok_or(No::Closed)?.iter();
        Ok(all
            .filter_map(|f| text(f, "steamid").filter(|id| is_id(id)))
            .collect())
    }

    /// All games the user has.
    pub async fn owned(&self, id: &str) -> Result<Vec<Game>, No> {
        let query = [
            ("steamid", id),
            ("include_appinfo", "1"),
            ("include_played_free_games", "1"),
        ];
        let answer = self.call("IPlayerService/GetOwnedGames/v1", &query).await?;
        let answer = &answer["response"];
        games(answer, answer["game_count"] == 0)
    }

    /// Those of the last two weeks.
    pub async fn recent(&self, id: &str) -> Result<Vec<Game>, No> {
        let query = [("steamid", id)];
        let path = "IPlayerService/GetRecentlyPlayedGames/v1";
        let answer = self.call(path, &query).await?;
        let answer = &answer["response"];
        games(answer, answer["total_count"] == 0)
    }

    /// What the user reached in a game. None: it has nothing to reach.
    pub async fn reached(&self, id: &str, app: u32) -> Result<Option<Reached>, No> {
        let game = app.to_string();
        let query = [("steamid", id), ("appid", game.as_str()), ("l", "english")];
        let path = "ISteamUserStats/GetPlayerAchievements/v1";
        let answer = self.call(path, &query).await?;
        let stats = &answer["playerstats"];
        if stats["success"] == false {
            let why = text(stats, "error").unwrap_or_default().to_lowercase();
            let is_closed = why.contains("not public") || why.contains("private");
            return if is_closed { Err(No::Closed) } else { Ok(None) };
        }
        let all = stats["achievements"].as_array().filter(|a| !a.is_empty());
        Ok(all.map(|all| Reached::read(all)))
    }

    /// The pictures of what can be reached in a game, by their names in small letters.
    pub async fn pictures(&self, app: u32) -> Result<HashMap<String, String>, No> {
        let game = app.to_string();
        let path = "ISteamUserStats/GetSchemaForGame/v2";
        let answer = self.call(path, &[("appid", game.as_str())]).await?;
        let all = answer["game"]["availableGameStats"]["achievements"].as_array();
        let one = |a: &Value| Some((text(a, "name")?.to_lowercase(), text(a, "icon")?));
        Ok(all.into_iter().flatten().filter_map(one).collect())
    }

    /// The newest there is to read about a game: its title, and when in seconds since 1970.
    pub async fn news(&self, app: u32) -> Result<Option<(String, i64)>, No> {
        let game = app.to_string();
        let query = [("appid", game.as_str()), ("count", "1"), ("maxlength", "1")];
        let answer = self.call("ISteamNews/GetNewsForApp/v2", &query).await?;
        let newest = &answer["appnews"]["newsitems"][0];
        Ok(words(newest, "title", TITLE).zip(newest["date"].as_i64()))
    }
}

/// For a call that every profile answers: when it isn't, it is the key.
fn refused(no: No) -> No {
    match no {
        No::Closed => No::Stays(NO_KEY),
        other => other,
    }
}

/// A text that is to be shown.
fn words(of: &Value, name: &str, longest: usize) -> Option<String> {
    clean(of[name].as_str()?, longest)
}

/// One that isn't: an id or an address. None when nothing is left.
fn text(of: &Value, name: &str) -> Option<String> {
    let text = of[name].as_str()?;
    let text: String = text.chars().filter(|c| !c.is_control()).collect();
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}

fn whole(of: &Value, name: &str) -> Option<i64> {
    let value = &of[name];
    value.as_i64().or_else(|| value.as_str()?.parse().ok())
}

fn app(of: &Value, name: &str) -> Option<u32> {
    whole(of, name)
        .and_then(|app| u32::try_from(app).ok())
        .filter(|app| *app > 0)
}

#[derive(Debug, Clone, Default)]
pub(super) struct Player {
    pub id: String,
    pub name: Option<String>,
    /// The word for how they are. None: the profile doesn't show it.
    pub state: Option<&'static str>,
    pub picture: Option<String>,
    /// What they play now, and what it is called.
    pub game: Option<(u32, Option<String>)>,
    /// Everybody can see the profile.
    pub is_open: bool,
    /// When they were there last, in seconds since 1970.
    pub seen: Option<i64>,
}

impl Player {
    fn read(of: &Value) -> Option<Self> {
        let game = app(of, "gameid").map(|app| (app, words(of, "gameextrainfo", NAME)));
        let is_open = of["communityvisibilitystate"] == 3;
        let state = match of["personastate"].as_u64() {
            _ if game.is_some() => Some("In game"),
            // Steam says 0 of a closed profile whatever they do.
            Some(0) => is_open.then_some("Offline"),
            // Looking to trade (5) and to play (6) is being there too.
            Some(1 | 5 | 6) => Some("Online"),
            Some(2) => Some("Busy"),
            Some(3) => Some("Away"),
            Some(4) => Some("Snooze"),
            _ => None,
        };
        Some(Self {
            id: text(of, "steamid")?,
            name: words(of, "personaname", NAME),
            state,
            picture: text(of, "avatarfull"),
            game,
            is_open,
            seen: whole(of, "lastlogoff").filter(|at| *at > 0),
        })
    }

    pub fn is_there(&self) -> bool {
        self.state.is_some_and(|state| state != "Offline")
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Game {
    pub app: u32,
    pub name: String,
    /// Minutes, in all and in the last two weeks.
    pub all: i64,
    pub two: i64,
    /// What its small picture is called.
    pub icon: Option<String>,
}

/// The games in an answer. One without a list is of a profile that doesn't show them, unless it says that there are none.
fn games(answer: &Value, is_none: bool) -> Result<Vec<Game>, No> {
    let Some(all) = answer["games"].as_array() else {
        return if is_none {
            Ok(Vec::new())
        } else {
            Err(No::Closed)
        };
    };
    let minutes = |of: &Value, name: &str| whole(of, name).unwrap_or(0).max(0);
    let one = |of: &Value| {
        let app = app(of, "appid")?;
        Some(Game {
            app,
            name: words(of, "name", NAME).unwrap_or_else(|| format!("Game {app}")),
            all: minutes(of, "playtime_forever"),
            two: minutes(of, "playtime_2weeks"),
            icon: text(of, "img_icon_url"),
        })
    };
    Ok(all.iter().filter_map(one).collect())
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Reached {
    pub done: usize,
    pub all: usize,
    /// The last one: how the game calls it, and how people do.
    pub latest: Option<(String, String)>,
}

impl Reached {
    fn read(all: &[Value]) -> Self {
        let done = || all.iter().filter(|a| a["achieved"] == 1);
        let latest = done().max_by_key(|a| whole(a, "unlocktime"));
        let latest = latest.and_then(|a| {
            let own = text(a, "apiname")?;
            let name = words(a, "name", TITLE).or_else(|| clean(&own, TITLE))?;
            Some((own, name))
        });
        Self {
            done: done().count(),
            all: all.len(),
            latest,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn what_a_closed_profile_leaves_out_is_not_zero() {
        let closed = json!({ "steamid": "7", "personaname": "A\n", "personastate": 0, "communityvisibilitystate": 1 });
        let player = Player::read(&closed).expect("one");
        assert_eq!((player.name.as_deref(), player.state), (Some("A"), None));
        assert_eq!(games(&json!({}), false), Err(No::Closed));
        assert_eq!(games(&json!({ "total_count": 0 }), true), Ok(Vec::new()));
        let open = json!({ "steamid": "7", "personastate": 0, "communityvisibilitystate": 3 });
        assert_eq!(Player::read(&open).expect("one").state, Some("Offline"));
        let plays = json!({ "steamid": "7", "personastate": 1, "gameid": "570", "gameextrainfo": "Dota 2" });
        let plays = Player::read(&plays).expect("one");
        assert_eq!(plays.state, Some("In game"));
        assert_eq!(plays.game, Some((570, Some("Dota 2".into()))));
    }

    #[test]
    fn the_last_one_that_was_reached_is_named() {
        let all = [
            json!({ "apiname": "A", "achieved": 1, "unlocktime": 10, "name": "First" }),
            json!({ "apiname": "B", "achieved": 1, "unlocktime": 30 }),
            json!({ "apiname": "C", "achieved": 0, "unlocktime": 0 }),
        ];
        let reached = Reached::read(&all);
        assert_eq!((reached.done, reached.all), (2, 3));
        assert_eq!(reached.latest, Some(("B".into(), "B".into())));
    }
}
