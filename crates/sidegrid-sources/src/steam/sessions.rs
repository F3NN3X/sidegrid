//! What was played when, worked out as 1.x does: Steam only says what is played now. A session begins when a game is there for the first
//! time and ends when it is another one or none. A gap in what was seen (Steam away, this PC asleep, Sidegrid started again) isn't the
//! game's: the same game within half an hour goes on, and after longer it ended when it was last seen. A clock that was set back moves
//! nothing back. They are kept for two weeks, with the account they are of.
use serde_json::{Value, json};

const MINUTE: i64 = 60 * 1000;
const DAY: i64 = 24 * 60 * MINUTE;
/// Not seen for this long, it doesn't run any more.
const GAP: i64 = 2 * MINUTE;
/// The same game within this is the same session.
const RESUME: i64 = 30 * MINUTE;
/// A shorter one doesn't count.
const SHORTEST: i64 = MINUTE / 2;
const KEPT: i64 = 14 * DAY;
/// How often one that runs is written, so that a stop loses no more.
const WRITE: i64 = MINUTE;

#[derive(Debug, Clone, PartialEq)]
struct Session {
    account: String,
    app: u32,
    name: String,
    /// All in milliseconds since 1970.
    start: i64,
    seen: i64,
    is_over: bool,
}

impl Session {
    fn read(of: &Value) -> Option<Self> {
        Some(Self {
            account: of["account"].as_str()?.to_string(),
            app: u32::try_from(of["app"].as_u64()?).ok()?,
            name: of["name"].as_str()?.to_string(),
            start: of["start"].as_i64()?,
            seen: of["seen"].as_i64()?.max(of["start"].as_i64()?),
            is_over: of["over"] == true,
        })
    }

    fn lasted(&self) -> i64 {
        self.seen - self.start
    }
}

/// What is shown of them. Times are in seconds.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Played {
    /// The one that runs, or the last one.
    pub session: Option<i64>,
    /// When the one that runs began, in milliseconds since 1970.
    pub started: Option<i64>,
    /// Of a week.
    pub average: Option<i64>,
    pub today: i64,
    /// In two weeks.
    pub count: usize,
    /// The game that was played last.
    pub last: Option<(u32, String)>,
}

#[derive(Default)]
pub(super) struct Sessions {
    all: Vec<Session>,
    written: i64,
    /// It is to be written.
    pub is_changed: bool,
}

impl Sessions {
    pub fn read(kept: Option<&Value>) -> Self {
        let all = kept.and_then(|kept| kept["sessions"].as_array());
        Self {
            all: all
                .into_iter()
                .flatten()
                .filter_map(Session::read)
                .collect(),
            ..Self::default()
        }
    }

    pub fn told(&self) -> Value {
        let one = |s: &Session| json!({ "account": s.account, "app": s.app, "name": s.name, "start": s.start, "seen": s.seen, "over": s.is_over });
        json!({ "format": 1, "sessions": self.all.iter().map(one).collect::<Vec<_>>() })
    }

    /// What the account plays at `now`, or nothing.
    pub fn see(&mut self, account: &str, playing: Option<(u32, &str)>, now: i64) {
        let open = |s: &&mut Session| s.account == account && !s.is_over;
        if let Some(open) = self.all.iter_mut().find(open) {
            // Set back it is no gap.
            let (gap, at) = ((now - open.seen).max(0), now.max(open.seen));
            let is_same = playing.is_some_and(|(app, _)| app == open.app);
            if is_same && gap <= RESUME {
                open.seen = at;
                if gap > GAP || (at - self.written).abs() >= WRITE {
                    (self.written, self.is_changed) = (at, true);
                }
                return;
            }
            if gap <= GAP {
                open.seen = at;
            }
            open.is_over = true;
            self.is_changed = true;
        }
        self.all.retain(|s| !s.is_over || s.lasted() >= SHORTEST);
        if let Some((app, name)) = playing {
            self.all.push(Session {
                account: account.to_string(),
                app,
                name: name.to_string(),
                start: now,
                seen: now,
                is_over: false,
            });
            (self.written, self.is_changed) = (now, true);
        }
        // The last one stays however old it is: it names the game.
        let of_it = self.all.iter().filter(|s| s.account == account);
        let last = of_it.map(|s| s.start).max();
        let is_last = |s: &Session| s.account == account && Some(s.start) == last;
        self.all.retain(|s| is_last(s) || now - s.seen <= KEPT);
    }

    /// What is known of an account at `now`. `midnight` is when today began here.
    pub fn played(&self, account: &str, now: i64, midnight: i64) -> Played {
        let own = || self.all.iter().filter(|s| s.account == account);
        let last = own().max_by_key(|s| s.start);
        let over = |days: i64| own().filter(move |s| s.is_over && now - s.start <= days * DAY);
        let week: Vec<_> = over(7).map(Session::lasted).collect();
        let today = own().map(|s| (s.seen.min(now) - s.start.max(midnight)).max(0));
        Played {
            session: last.map(|s| s.lasted() / 1000),
            started: last.filter(|s| !s.is_over).map(|s| s.start),
            average: week
                .iter()
                .sum::<i64>()
                .checked_div(week.len() as i64 * 1000),
            today: today.sum::<i64>() / 1000,
            count: over(14).count(),
            last: last.map(|s| (s.app, s.name.clone())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_784_116_800_000;

    #[test]
    fn a_session_outlives_a_gap_a_restart_and_a_clock_that_jumps() {
        let mut all = Sessions::default();
        let dota = Some((570, "Dota 2"));
        let at = |minutes: i64| NOW + minutes * MINUTE;
        all.see("me", dota, at(0));
        all.see("me", dota, at(1));
        // Started again, and twenty minutes later.
        let mut all = Sessions::read(Some(&all.told()));
        all.see("me", dota, at(21));
        // Set back an hour: nothing gets shorter.
        all.see("me", dota, at(-39));
        let played = all.played("me", at(21), at(0));
        assert_eq!((played.session, played.today), (Some(21 * 60), 21 * 60));
        assert_eq!(played.started, Some(NOW));
        // Asleep for two hours: it ended when it was last seen, and a new one begins.
        all.see("me", dota, at(141));
        all.see("me", dota, at(151));
        all.see("me", None, at(152));
        let played = all.played("me", at(152), at(0));
        assert_eq!((played.session, played.count), (Some(11 * 60), 2));
        assert_eq!(played.started, None);
        assert_eq!((played.average, played.today), (Some(16 * 60), 32 * 60));
        assert_eq!(played.last, Some((570, "Dota 2".into())));
        // Too short to count, and another account's are its own.
        all.see("me", Some((10, "Other")), at(200));
        all.see("me", None, at(200) + 10_000);
        assert_eq!(all.played("me", at(201), at(0)).count, 2);
        assert_eq!(all.played("you", at(201), at(0)), Played::default());
        // Weeks later only the last one is left.
        all.see("me", None, at(0) + 30 * DAY);
        assert_eq!(all.all.len(), 1);
    }
}
