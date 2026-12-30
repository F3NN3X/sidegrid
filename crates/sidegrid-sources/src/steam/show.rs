//! From what is known of Steam to the values. What the profile doesn't show is empty.
use super::api::{Game, Player, Reached};
use super::pictures::{self, Pictures};
use super::sessions::Played;
use crate::just::Just;
use crate::reading::{Reading, finite};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde_json::{Value, json};
use std::collections::HashSet;

/// Everything that was read. None: it isn't known, or not shown.
#[derive(Default)]
pub(super) struct Known {
    pub player: Option<Player>,
    pub level: Option<u64>,
    pub friends: Option<Vec<Player>>,
    /// The friend who just came online, or began a game: the name of that then.
    pub news: Just<(String, Option<String>)>,
    pub owned: Option<Vec<Game>>,
    pub recent: Option<Vec<Game>>,
    /// Of which game, and None in it when that has nothing to reach.
    pub reached: Option<(u32, Option<Reached>)>,
    /// The picture of the last one that was reached, by the game and how that calls it: `570 first_win`.
    pub latest: Option<(String, String)>,
    /// The game, the title and when, the newest first.
    pub papers: Option<Vec<(String, String, i64)>>,
    pub played: Option<Played>,
}

impl Known {
    /// Who was there before and isn't in a new game has no news. The first time nobody has.
    pub fn meet(&mut self, all: Vec<Player>) {
        for friend in &all {
            let mut before = self.friends.iter().flatten();
            let before = before.find(|known| known.id == friend.id);
            let (Some(before), Some(name)) = (before, &friend.name) else {
                continue;
            };
            let app = |p: &Player| p.game.as_ref().map(|(app, _)| *app);
            let game = friend.game.as_ref();
            let game = game.filter(|_| app(friend) != app(before));
            if game.is_some() || (friend.is_there() && !before.is_there()) {
                let game = game.map(|(_, name)| name.as_deref().unwrap_or("A game").to_string());
                self.news.add((name.clone(), game));
            }
        }
        self.friends = Some(all);
    }

    /// The game that is shown: what is played now, or what was played last. True: it is played now.
    pub fn game(&self) -> Option<(u32, Option<String>, bool)> {
        let now = self.player.as_ref().and_then(|p| p.game.clone());
        if let Some((app, name)) = now {
            return Some((app, name, true));
        }
        let last = self.played.as_ref().and_then(|p| p.last.clone());
        let recent = || {
            let game = self.recent.as_ref()?.first()?;
            Some((game.app, game.name.clone()))
        };
        let (app, name) = last.or_else(recent)?;
        Some((app, Some(name), false))
    }

    fn library(&self, app: u32) -> Option<&Game> {
        let both = [&self.owned, &self.recent].into_iter().flatten().flatten();
        both.into_iter().find(|game| game.app == app)
    }

    /// The pictures there can be now, by the value that shows each.
    pub fn pictures(&self) -> Vec<(&'static str, String)> {
        let mut all = Vec::new();
        let own = self.player.as_ref().and_then(|p| p.picture.clone());
        all.extend(own.map(|from| ("steam.picture", from)));
        if let Some((app, ..)) = self.game() {
            all.extend(pictures::of_game(app));
            let icon = self.library(app).and_then(|game| game.icon.as_ref());
            let icon = icon.and_then(|name| pictures::icon(app, name));
            all.extend(icon.map(|from| ("steam.icon", from)));
            // Not of the game before it, while nothing is known of this one yet.
            let latest = self.latest.as_ref();
            let latest = latest.filter(|(own, _)| own.starts_with(&format!("{app} ")));
            all.extend(latest.map(|(_, from)| ("steam.latest.picture", from.clone())));
        }
        all
    }
}

/// Hours and minutes, as 1.x writes how long a session was.
fn clock(seconds: i64) -> String {
    let minutes = seconds.max(0) / 60;
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// How long ago it was, in the largest unit that fits.
fn ago(at: i64, now: i64) -> String {
    let minutes = (now - at).max(0) / 60;
    for (size, unit) in [
        (30 * 24 * 60, "month"),
        (7 * 24 * 60, "week"),
        (24 * 60, "day"),
        (60, "hour"),
        (1, "minute"),
    ] {
        match minutes / size {
            0 => {}
            1 => return format!("1 {unit} ago"),
            many => return format!("{many} {unit}s ago"),
        }
    }
    "Just now".into()
}

/// The rows, each with a name of its own: two friends can be called the same, and a list needs to tell them apart.
fn named(rows: Vec<Value>, key: &str) -> Value {
    let mut seen: Vec<String> = Vec::new();
    let one = |mut row: Value| {
        let name = row[key].as_str().unwrap_or_default().to_string();
        let mut own = name.clone();
        let mut number = 1;
        while seen.contains(&own) {
            number += 1;
            own = format!("{name} ({number})");
        }
        seen.push(own.clone());
        row[key] = own.into();
        row
    };
    rows.into_iter().map(one).collect()
}

fn friends(all: &[Player], now: i64) -> Value {
    let mut all: Vec<_> = all.iter().filter(|f| f.name.is_some()).collect();
    // Who plays first, then who is there, then who was there last.
    all.sort_by_key(|f| {
        let is_there = f.is_there();
        let seen = f.seen.filter(|_| !is_there).unwrap_or_default();
        let name = f.name.as_deref().map(str::to_lowercase);
        (f.game.is_none(), !is_there, -seen, name)
    });
    let row = |f: &&Player| {
        let seen = f.seen.filter(|_| !f.is_there()).map(|at| ago(at, now));
        json!({ "id": pictures::face_of(&f.id), "name": f.name, "state": f.state, "game": f.game.as_ref().and_then(|g| g.1.clone()), "seen": seen })
    };
    named(all.iter().map(row).collect(), "name")
}

/// Their pictures, by the ids that are in the list of friends.
fn faces(all: &[Player], pictures: &Pictures) -> Value {
    let row =
        |f: &Player| json!({ "id": pictures::face_of(&f.id), "picture": pictures.of_friend(f) });
    // Each once: a list with the same id twice would be no list.
    let mut seen = HashSet::new();
    let all = all.iter().filter(|f| seen.insert(&f.id));
    all.map(row).collect()
}

fn games(all: &[Game]) -> Value {
    let row = |g: &Game| json!({ "name": g.name, "two": g.two * 60, "all": g.all * 60 });
    named(all.iter().map(row).collect(), "name")
}

fn news(all: &[(String, String, i64)]) -> Value {
    let day = |at: i64| {
        let at = Timestamp::from_second(at).unwrap_or_default();
        at.to_zoned(TimeZone::system())
            .strftime("%b %-d")
            .to_string()
    };
    let row = |(game, title, at): &(String, String, i64)| json!({ "game": game, "title": title, "date": day(*at) });
    named(all.iter().map(row).collect(), "title")
}

/// Every value there is, at `now` in seconds since 1970.
pub(super) fn readings(known: &Known, pictures: &Pictures, now: i64) -> Vec<Reading> {
    let mut all = Vec::new();
    let mut put = |name: &str, value: Value| all.push(Reading::new(name, value));
    let player = known.player.as_ref();
    let game = known.game();
    let app = game.as_ref().map(|(app, ..)| *app);
    let is_playing = game.as_ref().is_some_and(|(_, _, now)| *now);

    put("steam.name", json!(player.and_then(|p| p.name.clone())));
    put("steam.level", json!(known.level));
    put("steam.state", json!(player.and_then(|p| p.state)));
    let name = game.as_ref().and_then(|(_, name, _)| name.clone());
    put("steam.game", json!(name));
    let status = game.as_ref().map(|_| match is_playing {
        true => "Playing now",
        false => "Last played",
    });
    put("steam.status", json!(status));

    let friends_ = known.friends.as_ref();
    let count = |is: fn(&Player) -> bool| friends_.map(|f| f.iter().filter(|f| is(f)).count());
    put("steam.friends", json!(friends_.map(|f| friends(f, now))));
    let faces = friends_.map(|f| faces(f, pictures));
    put("steam.faces", json!(faces));
    put("steam.online", json!(count(Player::is_there)));
    put("steam.playing", json!(count(|f| f.game.is_some())));
    put("steam.total", json!(friends_.map(Vec::len)));
    let just = known.news.now();
    put("steam.friend", json!(just.map(|(name, _)| name)));
    put(
        "steam.friend.game",
        json!(just.and_then(|(_, game)| game.as_ref())),
    );

    let played = known.played.as_ref();
    let session = played.and_then(|p| p.session).map(clock);
    put("steam.session", json!(session));
    put("steam.started", json!(played.and_then(|p| p.started)));
    let average = played.and_then(|p| p.average).map(clock);
    put("steam.average", json!(average));
    put("steam.today", json!(played.map(|p| p.today)));
    let sessions = played.map(|p| p.count);
    put("steam.recent.sessions", json!(sessions));
    let own = app.and_then(|app| known.library(app));
    put("steam.played", json!(own.map(|game| game.all * 60)));

    // Of the game that is shown, not of the one before it.
    let reached = known.reached.as_ref();
    let reached = reached.filter(|(of, _)| Some(*of) == app);
    let reached = reached.and_then(|(_, reached)| reached.as_ref());
    put("steam.unlocked", json!(reached.map(|r| r.done)));
    put("steam.all", json!(reached.map(|r| r.all)));
    let percent = reached.map(|r| finite(100.0 * r.done as f64 / r.all.max(1) as f64));
    put("steam.achievements", json!(percent));
    let latest = reached.and_then(|r| r.latest.as_ref());
    put("steam.latest", json!(latest.map(|(_, name)| name)));

    let owned = known.owned.as_ref();
    put("steam.games", json!(owned.map(Vec::len)));
    let lifetime = owned.map(|all| all.iter().map(|g| g.all * 60).sum::<i64>());
    put("steam.lifetime", json!(lifetime));
    let recent = known.recent.as_ref();
    put("steam.recent", json!(recent.map(|all| games(all))));
    let two = recent.map(|all| all.iter().map(|g| g.two * 60).sum::<i64>());
    put("steam.recent.time", json!(two));
    let most = recent.and_then(|all| all.iter().max_by_key(|g| g.two));
    put("steam.most", json!(most.map(|game| &game.name)));
    put(
        "steam.news",
        json!(known.papers.as_ref().map(|all| news(all))),
    );

    let now = known.pictures();
    for name in [
        "steam.picture",
        "steam.banner",
        "steam.logo",
        "steam.poster",
        "steam.icon",
        "steam.latest.picture",
    ] {
        let from = now.iter().find(|(n, _)| *n == name).map(|(_, from)| from);
        put(name, json!(pictures.shown(name, from)));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::declared::Declared;
    use std::time::Duration;

    /// One after the other, each for its time, and nobody who was there already.
    #[tokio::test(start_paused = true)]
    async fn a_friend_who_comes_or_begins_a_game_is_told_once() {
        let friend = |id: &str, state, game: Option<u32>| Player {
            id: id.into(),
            name: Some(id.to_uppercase()),
            state: Some(state),
            game: game.map(|app| (app, Some(format!("Game {app}")))),
            ..Player::default()
        };
        let mut known = Known::default();
        let mut told = Vec::new();
        for all in [
            [
                friend("a", "Offline", None),
                friend("b", "In game", Some(1)),
            ],
            [friend("a", "Online", None), friend("b", "In game", Some(2))],
            [friend("a", "Away", None), friend("b", "Online", None)],
        ] {
            known.meet(all.into());
            for _ in 0..15 {
                if known.news.look() {
                    told.push(known.news.now().cloned());
                }
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }
        let b = ("B".into(), Some("Game 2".into()));
        // Empty in between: a condition that waits for a friend hears of the second one too.
        assert_eq!(told, [Some(("A".into(), None)), None, Some(b), None]);
    }

    #[test]
    fn every_value_is_told_and_two_of_one_name_are_two_rows() {
        let friend = |state| Player {
            name: Some("Sam".into()),
            state: Some(state),
            seen: Some(1000),
            ..Player::default()
        };
        let known = Known {
            friends: Some(vec![friend("Offline"), friend("Online")]),
            recent: Some(Vec::new()),
            ..Known::default()
        };
        let all = readings(&known, &Pictures::default(), 1000 + 3 * 3600);
        let declared = Declared::builtin(&["steam"]);
        let mut told: Vec<_> = all.iter().map(|r| r.name.as_str()).collect();
        told.sort_unstable();
        assert_eq!(told, declared.names().collect::<Vec<_>>());
        for reading in &all {
            let good = declared.check(&reading.name, &reading.value, None);
            assert_eq!(good, Ok(()), "{}", reading.name);
        }
        let value = |name: &str| &all.iter().find(|r| r.name == name).expect("one").value;
        let friends = value("steam.friends");
        assert_eq!(
            (&friends[0]["name"], &friends[0]["seen"]),
            (&json!("Sam"), &Value::Null)
        );
        assert_eq!(friends[1]["name"], "Sam (2)");
        assert_eq!(friends[1]["seen"], "3 hours ago");
        assert_eq!(
            (value("steam.online"), value("steam.recent.time")),
            (&json!(1), &json!(0))
        );
        assert!(value("steam.games").is_null() && value("steam.today").is_null());
    }

    #[test]
    fn the_picture_of_the_last_one_reached_is_of_the_game_that_is_shown() {
        let playing = |app: u32| Player {
            game: Some((app, None)),
            ..Player::default()
        };
        let mut known = Known {
            player: Some(playing(10)),
            latest: Some(("10 first".into(), "https://a/first.jpg".into())),
            ..Known::default()
        };
        let has = |known: &Known| {
            let all = known.pictures();
            all.iter().any(|(name, _)| *name == "steam.latest.picture")
        };
        assert!(has(&known));
        // What was reached in the new one isn't known yet.
        known.player = Some(playing(1));
        assert!(!has(&known));
    }
}
