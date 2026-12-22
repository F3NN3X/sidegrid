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

impl Limits {
    /// What was said at this time, in the place of what the same one said before that. What the service says is all there is, so an older
    /// word of the agent's goes: that can be of another account.
    pub fn set(&mut self, agent: Agent, by: By, at: u64, limits: Vec<Limit>) {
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

    /// One set of all that was said: each limit as it was said last. None when nobody said any.
    fn newest(&self, agent: Agent) -> Option<Vec<&Limit>> {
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
        Some(all?.into_iter().map(|(_, limit)| limit).collect())
    }

    fn rows(&self, agent: Agent, now: u64) -> Option<Vec<Value>> {
        let limits = self.newest(agent)?;
        let row = |limit: &Limit| {
            let is_over = limit.resets.is_some_and(|at| at <= now);
            let used = (!is_over).then(|| finite(limit.used.min(100.0)));
            let left = (!is_over).then(|| finite((100.0 - limit.used).clamp(0.0, 100.0)));
            let resets = limit.resets.filter(|_| !is_over);
            json!({ "name": limit.name, "used": used, "left": left, "resets": resets })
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
        json!({ "name": "5 hours", "used": 80, "left": 20, "resets": 100 })
    );
    assert_eq!(
        of(100),
        json!({ "name": "5 hours", "used": null, "left": null, "resets": null })
    );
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
