//! What each session does now, from what the program told and what Claude Code writes of its own sessions.
use super::live::Live;
use crate::just::Just;
use crate::reading::finite;
use serde_json::{Value, json};
use sidegrid_agent::Agent;
use sidegrid_agent::event::{Event, Now};
use sidegrid_agent::numbers::Numbers;
use std::collections::HashMap;

const MINUTE: u64 = 60_000;
/// How long a session is shown that says nothing: one that was at work, and one that was done.
const AT_WORK: u64 = 30 * MINUTE;
const DONE: u64 = 15 * MINUTE;
const MOST: usize = 12;
/// How long it is known that a session is over. What it said before that can still arrive.
const OVER: u64 = MINUTE;

struct Session {
    agent: Agent,
    project: Option<String>,
    model: Option<String>,
    tool: Option<String>,
    now: Now,
    since: u64,
    /// When it last said something.
    heard: u64,
    /// Claude Code has a file for it, and still runs.
    is_live: bool,
    context: Option<f64>,
    cost: Option<f64>,
}

#[derive(Default)]
pub struct Sessions {
    all: HashMap<String, Session>,
    over: HashMap<String, u64>,
    /// The one that is just done: its id, and its project or else its agent.
    pub done: Just<(String, String)>,
}

impl Session {
    fn new(agent: Agent, at: u64) -> Self {
        Self {
            agent,
            project: None,
            model: None,
            tool: None,
            now: Now::Idle,
            since: at,
            heard: at,
            is_live: false,
            context: None,
            cost: None,
        }
    }

    fn turn(&mut self, now: Now, at: u64) {
        if self.now != now {
            self.now = now;
            self.since = at;
        }
    }

    fn is_at_work(&self) -> bool {
        matches!(self.now, Now::Working | Now::Waiting)
    }
}

impl Sessions {
    pub fn event(&mut self, event: Event) {
        if self
            .over
            .get(&event.session)
            .is_some_and(|at| event.at <= *at)
        {
            return;
        }
        if event.now == Now::Gone {
            self.over.insert(event.session.clone(), event.at);
            self.all.remove(&event.session);
            return;
        }
        let new = || Session::new(event.agent, event.at);
        let session = self.all.entry(event.session.clone()).or_insert_with(new);
        // The first folder is the project: an agent goes into others while it works.
        session.project = session.project.take().or(event.project);
        session.model = event.model.or(session.model.take());
        if event.at < session.heard {
            return;
        }
        session.heard = event.at;
        // One that the agent started itself goes on after it is done, and that is no news of the session.
        let counts = !event.below || event.now == Now::Waiting || session.now == Now::Waiting;
        if counts {
            if event.now == Now::Done && session.now != Now::Done {
                let name = session.project.as_deref();
                let name = name.unwrap_or(session.agent.title()).to_string();
                self.done.add((event.session.clone(), name));
            } else if matches!(event.now, Now::Working | Now::Waiting) {
                // It goes on, so that is no news any more.
                self.done.forget(|(id, _)| *id == event.session);
            }
            session.turn(event.now, event.at);
            session.tool = event.tool.filter(|_| session.is_at_work());
        }
    }

    pub fn numbers(&mut self, numbers: Numbers) {
        // It is no sign of work: the line is made again also when nothing goes on.
        if let Some(session) = self.all.get_mut(&numbers.session) {
            session.model = numbers.model.or(session.model.take());
            session.context = numbers.context.or(session.context);
            session.cost = numbers.cost.or(session.cost);
        }
    }

    /// What Claude Code says of its sessions. One whose program has ended is gone, also when nobody said so.
    pub fn live(&mut self, live: Vec<Live>, now: u64) {
        let ended = |id: &String, s: &Session| s.is_live && !live.iter().any(|l| l.session == *id);
        self.all.retain(|id, session| !ended(id, session));
        for one in live {
            let new = || Session::new(Agent::Claude, one.at.unwrap_or(now));
            let is_new = !self.all.contains_key(&one.session);
            let session = self.all.entry(one.session).or_insert_with(new);
            session.is_live = true;
            session.project = session.project.take().or(one.project);
            // An agent that is stopped by hand tells nobody. Its file does.
            let is_later = one.at.is_some_and(|at| at > session.heard);
            let is_stopped = one.now == Now::Idle && session.is_at_work();
            if is_new || (is_later && (one.now != Now::Idle || is_stopped)) {
                let at = one.at.unwrap_or(now);
                session.turn(one.now, at);
                session.heard = session.heard.max(at);
                session.tool = None;
            }
        }
    }

    /// Forgets those that said nothing for long.
    pub fn sweep(&mut self, now: u64) {
        self.over.retain(|_, at| now.saturating_sub(*at) < OVER);
        self.all.retain(|_, session| {
            let longest = if session.is_at_work() { AT_WORK } else { DONE };
            session.is_live || now.saturating_sub(session.heard) < longest
        });
    }

    pub fn waiting(&self) -> usize {
        let is_waiting = |s: &&Session| s.now == Now::Waiting;
        self.all.values().filter(is_waiting).count()
    }

    pub fn rows(&self) -> Value {
        let first = |now: Now| match now {
            Now::Waiting => 0,
            Now::Working => 1,
            Now::Error => 2,
            Now::Done => 3,
            Now::Idle | Now::Gone => 4,
        };
        let mut all: Vec<_> = self.all.iter().collect();
        all.sort_by_key(|(id, s)| (first(s.now), std::cmp::Reverse(s.since), (*id).clone()));
        let row = |(id, s): (&String, &Session)| {
            json!({
                "id": id, "name": s.project, "agent": s.agent.title(), "model": s.model,
                "state": s.now, "tool": s.tool, "since": s.since,
                "context": s.context.map(finite), "cost": s.cost.map(finite),
            })
        };
        all.into_iter().take(MOST).map(row).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(now: Now, at: u64) -> Event {
        Event {
            agent: Agent::Claude,
            session: "a".into(),
            now,
            at,
            below: false,
            project: Some("garden".into()),
            tool: Some("Bash".into()),
            model: None,
        }
    }

    fn state(sessions: &Sessions) -> Value {
        sessions.rows()[0]["state"].clone()
    }

    #[test]
    fn what_arrives_late_changes_nothing() {
        let mut all = Sessions::default();
        all.event(event(Now::Working, 10));
        all.event(event(Now::Done, 30));
        all.event(event(Now::Working, 20));
        assert_eq!(state(&all), "done");
        all.event(event(Now::Gone, 40));
        all.event(event(Now::Working, 35));
        assert_eq!(all.rows(), json!([]), "it is over");
        all.event(event(Now::Working, 50));
        assert_eq!(state(&all), "working", "and taken up again");
    }

    #[test]
    fn one_that_waits_is_counted_until_it_goes_on_or_is_stopped() {
        let mut all = Sessions::default();
        all.event(event(Now::Waiting, 10));
        assert_eq!((all.waiting(), state(&all)), (1, "waiting".into()));
        let below = |now, at| Event {
            below: true,
            ..event(now, at)
        };
        all.event(below(Now::Working, 20));
        assert_eq!((all.waiting(), state(&all)), (0, "working".into()));
        all.event(event(Now::Done, 30));
        all.event(below(Now::Working, 40));
        assert_eq!(state(&all), "done", "what it left running is no news");
        all.event(event(Now::Working, 50));
        let live = |now, at| Live {
            session: "a".into(),
            project: None,
            now,
            at: Some(at),
        };
        all.live(vec![live(Now::Idle, 45)], 60);
        assert_eq!(state(&all), "working", "older than what it said itself");
        all.live(vec![live(Now::Idle, 55)], 60);
        assert_eq!(state(&all), "idle");
        all.live(Vec::new(), 70);
        assert_eq!(all.rows(), json!([]), "its program has ended");
    }

    #[test]
    fn one_that_says_nothing_any_more_goes() {
        let mut all = Sessions::default();
        all.event(event(Now::Working, 0));
        all.sweep(AT_WORK - 1);
        assert_eq!(state(&all), "working");
        all.sweep(AT_WORK);
        assert_eq!(all.rows(), json!([]));
    }
}
