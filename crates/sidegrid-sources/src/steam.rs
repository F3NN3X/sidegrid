//! Steam: the user's profile, friends, games and what they play now, with their own key. What a page shows is asked as often as in 1.x, and
//! the rest not at all, but for what is played now: that is asked each half minute, because the sessions are worked out from it.
mod api;
mod groups;
mod health;
mod pictures;
mod sessions;
mod show;

use crate::accounts::steam::{ACCOUNT, KEY};
use crate::accounts::while_same;
use crate::connection::Connection;
use crate::host::{Context, Run, Source};
use crate::just::Just;
use crate::reading::{State, Stop};
use api::{No, Steam as Api};
use groups::{GROUPS, Group};
use health::Health;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use pictures::Pictures;
use sessions::Sessions;
use show::Known;
use std::time::Duration;
use tokio::time::Instant;

pub struct Steam;

impl Source for Steam {
    fn id(&self) -> &'static str {
        "steam"
    }
    fn declares(&self) -> &'static [&'static str] {
        &["steam"]
    }
    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(serve(context))
    }
}

const SECOND: Duration = Duration::from_secs(1);
const MINUTE: Duration = Duration::from_secs(60);
/// How often it is asked what is played now while no page shows Steam.
const UNSEEN: Duration = Duration::from_secs(30);
/// The wait after the key or the account isn't taken. Saved again it is asked at once.
const STAYS: Duration = Duration::from_secs(900);
/// How long nobody shows it before it is asked again whether it does.
const CLOSED: Duration = Duration::from_secs(600);
const NEWS_OF: usize = 5;
/// What Steam said is shown for as long as source.json has it (`keep`), and the seldom asked for longer.
const KEEP: Duration = Duration::from_secs(300);

async fn serve(context: &Context) -> Result<(), Stop> {
    loop {
        // None until what was kept could be read: nothing is written over it before. Read again each time, because it goes with its
        // connection.
        let mut sessions = None;
        let saved = [context.connections().into_iter().next()];
        let work = run(context, saved[0].as_ref(), &mut sessions);
        while_same(context, &["steam"], &saved, work).await;
        if context.stopping() {
            return Ok(());
        }
    }
}

fn now() -> i64 {
    Timestamp::now().as_millisecond()
}

fn midnight() -> i64 {
    let today = Timestamp::now().to_zoned(TimeZone::system()).start_of_day();
    today.map_or(0, |at| at.timestamp().as_millisecond())
}

/// Asks once whether the key is taken, and whether there is this account.
pub(crate) async fn attempt(connection: &Connection) -> Result<(), String> {
    let done = async {
        let (steam, typed) = api_of(connection, true)?;
        let id = steam.account(&typed).await?;
        steam.player(&id).await
    };
    let say = |no: No| no.say().unwrap_or_else(|| "Try again in a moment.".into());
    done.await.map(|_| ()).map_err(say)
}

fn api_of(connection: &Connection, by_person: bool) -> Result<(Api, String), No> {
    let key = connection.secrets.get(KEY).cloned();
    let key = key.ok_or(No::Stays("Enter the key."))?;
    let typed = connection.text(ACCOUNT).unwrap_or_default().to_string();
    if typed.is_empty() {
        return Err(No::Stays(
            "Enter your Steam profile address or sign in to Steam.",
        ));
    }
    Ok((Api::new(key, by_person), typed))
}

/// What is read for one connection.
struct Reader<'a> {
    context: &'a Context,
    steam: Api,
    typed: String,
    account: Option<String>,
    known: Known,
    pictures: Pictures,
    /// When each group is asked again, and when it was answered last.
    due: [Instant; GROUPS.len()],
    answered: [Option<Instant>; GROUPS.len()],
    health: Health,
    /// The game that the achievements and the news are of.
    of: Option<u32>,
    /// Something was read since it was shown.
    is_new: bool,
    /// Something isn't shown any more. That can be the key too, which only the profile tells.
    is_doubted: bool,
}

async fn run(context: &Context, saved: Option<&Connection>, sessions: &mut Option<Sessions>) {
    Pictures::leave_friends(context);
    let nothing = show::readings(&Known::default(), &Pictures::default(), 0);
    context.publish(nothing);
    context.state(State::Ok { note: None });
    let Some(saved) = saved else {
        return std::future::pending().await;
    };
    let tell = |state: State| {
        context.state(state.clone());
        context.connection(&saved.id, state);
    };
    let stopped = |say: String| State::Stopped {
        code: "service".into(),
        say,
    };
    let (steam, typed) = match api_of(saved, false) {
        Ok(both) => both,
        Err(no) => {
            tell(stopped(no.say().unwrap_or_default()));
            return std::future::pending().await;
        }
    };
    let mut reader = Reader {
        context,
        steam,
        typed,
        account: None,
        known: Known::default(),
        pictures: Pictures::default(),
        due: [Instant::now(); GROUPS.len()],
        answered: [None; GROUPS.len()],
        health: Health::default(),
        of: None,
        is_new: false,
        is_doubted: false,
    };
    loop {
        if sessions.is_none()
            && let Ok(kept) = context.kept().await
        {
            *sessions = Some(Sessions::read(kept.as_ref()));
        }
        let wait = match reader.step(sessions).await {
            Ok(Some(wait)) => wait,
            Ok(None) => Duration::ZERO,
            Err(No::Stays(say)) => {
                // Nothing that was read before is shown any more.
                (reader.known, reader.answered) = (Known::default(), [None; GROUPS.len()]);
                (reader.health, reader.is_new) = (Health::default(), true);
                reader.pictures = Pictures::default();
                Pictures::leave_friends(context);
                tell(stopped(say.into()));
                reader.show(sessions);
                tokio::time::sleep(STAYS).await;
                continue;
            }
            Err(_) => SECOND,
        };
        let is_known = reader.answered[0].is_some();
        if reader.health.is_down(is_known) {
            tell(stopped(reader.health.said.clone()));
        } else if is_known {
            let note = reader.health.note();
            tell(State::Ok { note });
        }
        reader.show(sessions);
        if let Some(all) = sessions.as_mut().filter(|all| all.is_changed) {
            // When it can't be written it is again the next time.
            all.is_changed = !context.keep(all.told()).await;
        }
        tokio::time::sleep(wait).await;
    }
}

impl Reader<'_> {
    /// Asks what is due, one thing at a time. None: something was asked. Otherwise how long there is nothing to do.
    async fn step(&mut self, sessions: &mut Option<Sessions>) -> Result<Option<Duration>, No> {
        let is_shown = Group::Player.is_shown(self.context);
        let now = Instant::now();
        let player = &mut self.due[Group::Player as usize];
        if is_shown {
            // Somebody looks again, so it isn't waited for as long as when nobody does.
            *player = (*player).min(now + Group::Player.every());
        }
        let all = GROUPS.into_iter();
        let all = all.filter(|g| *g == Group::Player || g.is_shown(self.context));
        let group = if std::mem::take(&mut self.is_doubted) {
            self.due[Group::Player as usize] = now;
            Some(Group::Player)
        } else {
            all.min_by_key(|g| self.due[*g as usize])
        };
        let Some(group) = group else {
            return Ok(Some(SECOND));
        };
        let due = self.due[group as usize];
        if due > now {
            let all = self.known.pictures();
            let friends = self.known.friends.as_deref().unwrap_or_default();
            if self.pictures.fetch(self.context, &all).await
                || self.pictures.fetch_friends(self.context, friends).await
            {
                self.is_new = true;
                return Ok(None);
            }
            return Ok(Some((due - now).min(SECOND)));
        }
        let every = if group == Group::Player && !is_shown {
            UNSEEN
        } else {
            group.every()
        };
        self.due[group as usize] = now + every;
        let id = match &self.account {
            Some(id) => id.clone(),
            None => {
                let id = self.steam.account(&self.typed).await;
                // The profile is what everything else hangs on.
                let id = id.map_err(|no| self.health.failed(Group::Player, no))?;
                self.account.insert(id).clone()
            }
        };
        match self.ask(group, &id, sessions).await {
            Ok(()) => self.health.answered(group),
            Err(No::Closed) => {
                self.is_doubted = self.health.closed(group);
                self.forget(group);
                self.due[group as usize] = now + every.max(CLOSED);
            }
            Err(no) => {
                // What is asked seldom isn't left out for as long because it failed once.
                self.due[group as usize] = now + every.min(MINUTE);
                return Err(self.health.failed(group, no));
            }
        }
        if group == Group::News && self.known.papers.is_none() {
            // The games aren't known yet, and the news is about them.
            self.due[group as usize] = now + MINUTE;
        }
        self.answered[group as usize] = Some(Instant::now());
        self.is_new = true;
        Ok(None)
    }

    async fn ask(
        &mut self,
        group: Group,
        id: &str,
        sessions: &mut Option<Sessions>,
    ) -> Result<(), No> {
        let known = &mut self.known;
        match group {
            Group::Player => {
                let player = self.steam.player(id).await?;
                let game = player.game.as_ref();
                let game = game.map(|(app, name)| (*app, name.as_deref().unwrap_or("A game")));
                if let Some(sessions) = sessions {
                    sessions.see(id, game, now());
                }
                known.player = Some(player);
            }
            Group::Level => known.level = self.steam.level(id).await?,
            Group::Friends => {
                let all = self.steam.friends(id).await?;
                known.meet(self.steam.people(&all).await?);
            }
            Group::Library => known.recent = Some(self.steam.recent(id).await?),
            Group::Owned => known.owned = Some(self.steam.owned(id).await?),
            Group::Reached => {
                let Some((app, ..)) = known.game() else {
                    return Ok(());
                };
                let reached = self.steam.reached(id, app).await?;
                let latest = reached.as_ref().and_then(|r| r.latest.clone());
                known.reached = Some((app, reached));
                let latest = latest.map(|(own, _)| format!("{app} {}", own.to_lowercase()));
                if known.latest.as_ref().map(|(own, _)| own) == latest.as_ref() {
                    return Ok(());
                }
                known.latest = None;
                if let Some(own) = latest.filter(|_| self.context.wanted("steam.latest.picture")) {
                    let all = self.steam.pictures(app).await?;
                    let from = own.split_once(' ').and_then(|(_, name)| all.get(name));
                    known.latest = from.map(|from| (own.clone(), from.clone()));
                }
            }
            Group::News => {
                let mut games = known.recent.clone().unwrap_or_default();
                games.sort_by_key(|game| std::cmp::Reverse(game.two));
                let mut all = Vec::new();
                for game in games.into_iter().take(NEWS_OF) {
                    let newest = self.steam.news(game.app).await?;
                    all.extend(newest.map(|(title, at)| (game.name, title, at)));
                }
                all.sort_by_key(|(_, _, at)| std::cmp::Reverse(*at));
                known.papers = known.recent.is_some().then_some(all);
            }
        }
        Ok(())
    }

    fn forget(&mut self, group: Group) {
        let known = &mut self.known;
        match group {
            Group::Player => known.player = None,
            Group::Level => known.level = None,
            Group::Friends => (known.friends, known.news) = (None, Just::default()),
            Group::Library => known.recent = None,
            Group::Owned => known.owned = None,
            Group::Reached => (known.reached, known.latest) = (None, None),
            Group::News => known.papers = None,
        }
    }

    /// Whether the sessions are all that was played. A profile that hides its games hides what is played now too, and then no session
    /// is no reason to say 0.
    fn sees_games(&self) -> bool {
        let player = self.known.player.as_ref();
        player.is_some_and(|p| p.game.is_some() || (p.is_open && self.known.recent.is_some()))
    }

    fn show(&mut self, sessions: &Option<Sessions>) {
        for group in GROUPS {
            // Also when a page shows it again after hours: what is that old isn't how it is.
            let longest = KEEP.max(group.every() * 3);
            let at = self.answered[group as usize];
            if at.is_some_and(|at| at.elapsed() > longest) {
                self.forget(group);
                self.answered[group as usize] = None;
                self.is_new = true;
            }
        }
        let account = self.account.as_deref().filter(|_| self.sees_games());
        let played = account.zip(sessions.as_ref());
        self.known.played = played.map(|(id, all)| all.played(id, now(), midnight()));
        let game = self.known.game().map(|(app, ..)| app);
        if game != self.of {
            // Another game: what is known of the last one says nothing of it.
            self.of = game;
            self.due[Group::Reached as usize] = Instant::now();
        }
        self.is_new |= self.known.news.look();
        // Only what is new: told again and again, what Steam said long ago would never get old.
        if std::mem::take(&mut self.is_new) {
            let all = show::readings(&self.known, &self.pictures, now() / 1000);
            self.context.publish(all);
        }
    }
}
