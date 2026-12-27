//! How much of each plan is used. A limit whose time is over isn't known until the agent says it again: it is never shown as nothing used.
use crate::reading::finite;
use serde_json::{Value, json};
use sidegrid_agent::Agent;
use sidegrid_agent::numbers::Limit;
use std::collections::BTreeMap;

/// Who said it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum By {
    /// The service, which was asked.
    Service,
    Agent,
}

/// What was said last, when, and by whom.
#[derive(Default)]
pub struct Limits(BTreeMap<(Agent, By), (u64, Vec<Limit>)>);

const MINUTE: u64 = 60_000;
const HOUR: u64 = 60 * MINUTE;
/// A number that is older than this says how old it is. The service is asked more often than that.
const FRESH: u64 = 15 * MINUTE;

/// When it is used up if it goes on as it did since it began, as it was at `at`. None when it begins again before that, when it is too early
/// to tell, and when nobody knows how long such a limit lasts.
fn runs_out(limit: &Limit, at: u64) -> Option<u64> {
    let (lasts, least) = match &limit.name {
        name if name.starts_with("5 hours") => (5 * HOUR, 15 * MINUTE),
        name if name.starts_with("Week") => (7 * 24 * HOUR, 6 * HOUR),
        _ => return None,
    };
    let (resets, used) = (limit.resets?, limit.used);
    let went = at.checked_sub(resets.checked_sub(lasts)?)?;
    if !(5.0..100.0).contains(&used) || went < least {
        return None;
    }
    let full = at.saturating_add((went as f64 * (100.0 - used) / used) as u64);
    (full < resets).then_some(full)
}

impl Limits {
    /// What was said at this time, in the place of what the same one said before that. What the service says is all there is, so an older
    /// word of the agent's goes, and doesn't come back: that can be of another account.
    pub fn set(&mut self, agent: Agent, by: By, at: u64, limits: Vec<Limit>) {
        let service = self.0.get(&(agent, By::Service));
        if by == By::Agent && service.is_some_and(|(said, _)| at < *said) {
            return;
        }
        let before = self.0.get(&(agent, by));
        if before.is_none_or(|(before, _)| *before <= at) {
            self.0.insert((agent, by), (at, limits));
        }
        let own = (agent, By::Agent);
        if by == By::Service && self.0.get(&own).is_some_and(|(said, _)| *said < at) {
            self.0.remove(&own);
        }
    }

    /// Whether there was anything to forget.
    pub fn forget(&mut self, agent: Agent, by: By) -> bool {
        self.0.remove(&(agent, by)).is_some()
    }

    /// One set of all that was said: each limit as it was said last, and when. None when nobody said any.
    fn newest(&self, agent: Agent) -> Option<Vec<(u64, &Limit)>> {
        let said = self.0.iter().filter(|((of, _), _)| *of == agent);
        let mut all: Option<Vec<(u64, &Limit)>> = None;
        for (_, (at, limits)) in said {
            let all = all.get_or_insert_default();
            for limit in limits {
                match all.iter_mut().find(|(_, l)| l.name == limit.name) {
                    Some(known) if known.0 >= *at => {}
                    Some(known) => *known = (*at, limit),
                    None => all.push((*at, limit)),
                }
            }
        }
        all
    }

    fn rows(&self, agent: Agent, now: u64) -> Option<Vec<Value>> {
        let limits = self.newest(agent)?;
        let row = |(at, limit): (u64, &Limit)| {
            let is_over = limit.resets.is_some_and(|at| at <= now);
            let used = (!is_over).then(|| finite(limit.used.min(100.0)));
            let left = (!is_over).then(|| finite((100.0 - limit.used).clamp(0.0, 100.0)));
            let resets = limit.resets.filter(|_| !is_over);
            let full = runs_out(limit, at).filter(|full| *full > now);
            let of = Some(at).filter(|at| !is_over && now.saturating_sub(*at) > FRESH);
            json!({ "name": limit.name, "used": used, "left": left, "resets": resets, "runs-out": full, "as-of": of })
        };
        Some(limits.into_iter().map(row).collect())
    }

    /// Those of one agent. Null when it never said any.
    pub fn of(&self, agent: Agent, now: u64) -> Value {
        self.rows(agent, now).into()
    }

    /// Those of all, in one list.
    pub fn all(&self, now: u64) -> Value {
        let of = |agent: Agent| {
            let rows = self.rows(agent, now).unwrap_or_default();
            rows.into_iter().map(move |mut row| {
                let name = row["name"].as_str().unwrap_or_default();
                row["id"] = format!("{} {name}", agent.id()).into();
                row["agent"] = agent.title().into();
                row
            })
        };
        Agent::ALL.into_iter().flat_map(of).collect()
    }
}

#[test]
fn a_limit_whose_time_is_over_is_not_known() {
    let mut limits = Limits::default();
    assert_eq!(limits.of(Agent::Claude, 0), Value::Null);
    let limit = Limit {
        name: "5 hours".into(),
        used: 80.0,
        resets: Some(100),
    };
    limits.set(Agent::Claude, By::Agent, 50, vec![limit]);
    limits.set(Agent::Claude, By::Agent, 40, Vec::new());
    let of = |now| limits.of(Agent::Claude, now)[0].clone();
    assert_eq!(
        of(99),
        json!({ "name": "5 hours", "used": 80, "left": 20, "resets": 100, "runs-out": null, "as-of": null })
    );
    assert_eq!(
        of(100),
        json!({ "name": "5 hours", "used": null, "left": null, "resets": null, "runs-out": null, "as-of": null })
    );
}

#[test]
fn a_limit_says_when_it_is_full_only_before_it_begins_again() {
    let of = |name: &str, used: f64, went: u64| {
        let resets = Some(1000 * HOUR);
        let name = name.into();
        let limit = Limit { name, used, resets };
        runs_out(&limit, 995 * HOUR + went)
    };
    // Half of it in one hour of the five.
    assert_eq!(of("5 hours", 50.0, HOUR), Some(997 * HOUR));
    for (name, used, went) in [
        ("5 hours", 20.0, HOUR),
        ("5 hours", 50.0, 10 * MINUTE),
        ("5 hours", 100.0, HOUR),
        ("Month", 50.0, HOUR),
    ] {
        assert_eq!(of(name, used, went), None, "{name} {used} {went}");
    }
}

#[test]
fn of_what_two_say_the_newest_counts() {
    let mut limits = Limits::default();
    let limit = |name: &str, used: f64| Limit {
        name: name.into(),
        used,
        resets: None,
    };
    let all = vec![limit("5 hours", 10.0), limit("Week, opus", 20.0)];
    limits.set(Agent::Claude, By::Agent, 30, vec![limit("Of another", 1.0)]);
    limits.set(Agent::Claude, By::Service, 50, all);
    let used = |limits: &Limits| {
        let rows = limits.rows(Agent::Claude, 0).expect("said");
        let used = rows.iter().map(|row| row["used"].as_u64());
        used.collect::<Option<Vec<_>>>().expect("numbers")
    };
    limits.set(Agent::Claude, By::Agent, 40, vec![limit("5 hours", 5.0)]);
    assert_eq!(used(&limits), [10, 20]);
    limits.set(Agent::Claude, By::Agent, 60, vec![limit("5 hours", 15.0)]);
    assert_eq!(used(&limits), [15, 20]);
    limits.set(Agent::Claude, By::Agent, 70, vec![limit("5 hours", 104.0)]);
    assert_eq!(limits.of(Agent::Claude, 0)[0]["left"], 0);
    limits.set(Agent::Claude, By::Agent, 80, vec![limit("5 hours", 15.0)]);
    assert!(limits.forget(Agent::Claude, By::Service));
    assert_eq!(used(&limits), [15]);
}

#[test]
fn an_old_number_says_how_old_it_is() {
    let mut limits = Limits::default();
    let limit = |used| Limit {
        name: "Week".into(),
        used,
        resets: None,
    };
    limits.set(Agent::Codex, By::Agent, HOUR, vec![limit(80.0)]);
    let of = |limits: &Limits, now| {
        let row = limits.of(Agent::Codex, now)[0].clone();
        (row["used"].as_u64(), row["as-of"].as_u64())
    };
    assert_eq!(of(&limits, HOUR + MINUTE), (Some(80), None));
    assert_eq!(of(&limits, 3 * HOUR), (Some(80), Some(HOUR)));
    // The records are read again and again, also after the service was asked.
    limits.set(Agent::Codex, By::Service, 3 * HOUR, vec![limit(10.0)]);
    limits.set(Agent::Codex, By::Agent, HOUR, vec![limit(80.0)]);
    assert_eq!(of(&limits, 3 * HOUR), (Some(10), None));
    assert!(limits.forget(Agent::Codex, By::Service));
    limits.set(Agent::Codex, By::Agent, HOUR, vec![limit(80.0)]);
    assert_eq!(of(&limits, 3 * HOUR), (Some(80), Some(HOUR)));
}
