//! What the island says. An alert whose look is the island comes first, by severity and then by time; after those the island's own rules,
//! the first that holds. It gives what to show, with the same templates and values, never what it looks like.
use crate::alerts::Shown;
use crate::condition::{holds, names_in, reads_changes};
use crate::text::{self, Text};
use crate::values::{Seen, Values};
use serde::Serialize;
use sidegrid_formats::types::{Condition, Island, IslandRule, Severity};
use std::collections::BTreeMap;

/// Seconds a rule with `changes` shows, when it doesn't say.
const CHANGED: f64 = 5.0;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// An alert that is open: `id` is its id of this time.
    Alert,
    /// One of the island's own rules.
    Rule,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Show {
    pub from: Source,
    pub id: String,
    pub severity: Option<Severity>,
    pub text: Text,
    /// Of an alert: the icon of what it is about. A rule has its own.
    pub icon: Option<String>,
    /// Since when it has shown.
    pub since: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Out {
    pub show: Option<Show>,
    pub changed: bool,
    /// When to be asked again, in milliseconds. None: when a value or an alert changes.
    pub next: Option<u64>,
}

/// How a rule that holds stands now.
#[derive(Debug, Clone, PartialEq)]
pub struct Stand {
    pub rule: String,
    /// Since when it holds, and when that is long enough. None for one with `changes`, which has still to be shown.
    pub since: Option<(u64, u64)>,
    /// It was shown for its seconds.
    pub done: bool,
}

#[derive(Debug, Default)]
struct Run {
    /// The condition the times below are for: an edited `when` starts over.
    when: Option<Condition>,
    since: Option<u64>,
    /// When it began to show on the island.
    started: Option<u64>,
    /// Milliseconds it has still to be shown: its `seconds` count only while it is the one that is shown, and what is left stays.
    left: Option<u64>,
    /// A `changes` rule: it changed, and has not shown its seconds yet.
    fired: bool,
    /// It showed for its `seconds`: not again until it was false once.
    spent: bool,
}

pub struct Machine {
    island: Island,
    runs: BTreeMap<String, Run>,
    last: Seen,
    shown: Option<Show>,
    /// The rule whose seconds were counting at the last look, and when that was.
    counting: Option<String>,
    looked: u64,
}

fn rank(severity: Severity) -> u8 {
    match severity.to_string().as_str() {
        "info" => 0,
        "warning" => 1,
        _ => 2,
    }
}

fn ms(seconds: f64) -> u64 {
    (seconds.max(0.0) * 1000.0) as u64
}

/// How long a rule shows. None: as long as it holds.
fn lasts(rule: &IslandRule) -> Option<u64> {
    let changes = reads_changes(&rule.when);
    rule.seconds.or(changes.then_some(CHANGED)).map(ms)
}

impl Run {
    /// It shows for another time from now on: what it was shown counts.
    fn lasts(&mut self, was: Option<u64>, new: Option<u64>) {
        let shown = if self.spent {
            was
        } else {
            was.zip(self.left)
                .map(|(was, left)| was.saturating_sub(left))
        };
        self.left = new.zip(shown).map(|(new, shown)| new.saturating_sub(shown));
        self.spent &= self.left == Some(0);
    }
}

impl Machine {
    pub fn new(island: Island) -> Self {
        Self {
            island,
            runs: BTreeMap::new(),
            last: Seen::default(),
            shown: None,
            counting: None,
            looked: 0,
        }
    }

    /// The screen's island was saved: a rule keeps the time it has held when it is still there.
    pub fn set(&mut self, island: Island) {
        let rules = &island.rules;
        self.runs.retain(|id, run| {
            rules.iter().any(|rule| {
                rule.off != Some(true)
                    && rule.id.as_str() == id
                    && run.when.as_ref() == Some(&rule.when)
            })
        });
        for rule in rules {
            let mut old = self.island.rules.iter();
            let old = old.find(|old| old.id == rule.id).map(lasts);
            if let (Some(old), Some(run)) = (old, self.runs.get_mut(rule.id.as_str()))
                && old != lasts(rule)
            {
                run.lasts(old, lasts(rule));
            }
        }
        self.island = island;
    }

    fn rules(&self) -> impl Iterator<Item = &IslandRule> {
        self.island
            .rules
            .iter()
            .filter(|rule| rule.off != Some(true))
    }

    /// The names the rules read.
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for name in self.rules().flat_map(|rule| names_in(&rule.when)) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    /// The rules that hold, or have still to be shown, in their order.
    pub fn stands(&self) -> Vec<Stand> {
        let one = |rule: &IslandRule| {
            let run = self.runs.get(rule.id.as_str())?;
            let long = ms(rule.for_.unwrap_or(0.0));
            (run.since.is_some() || run.fired).then(|| Stand {
                rule: rule.id.to_string(),
                since: run.since.map(|since| (since, since + long)),
                done: run.spent,
            })
        };
        self.rules().filter_map(one).collect()
    }

    /// One look. `alerts` are the alerts that are open now: those whose look is the island (or `auto`, which takes it where there is
    /// one) come first.
    pub fn look(&mut self, now: u64, values: &dyn Values, alerts: &[Shown]) -> Out {
        let off = self.island.off == Some(true);
        let mut soonest: Option<u64> = None;
        let mut soon = |at: u64| {
            if at > now {
                soonest = Some(soonest.map_or(at, |known| known.min(at)));
            }
        };

        let mut first: Option<Show> = None;
        let mut mine: Vec<&Shown> = alerts
            .iter()
            .filter(|alert| alert.look.style == "island" || alert.look.style == "auto")
            .collect();
        mine.sort_by_key(|alert| {
            (
                std::cmp::Reverse(rank(alert.severity)),
                alert.look.seconds <= 0.0,
                alert.started,
            )
        });
        if let (false, Some(alert)) = (off, mine.first()) {
            first = Some(Show {
                from: Source::Alert,
                id: alert.id.clone(),
                severity: Some(alert.severity),
                text: alert.brief.clone(),
                icon: alert.icon.clone(),
                since: alert.started,
            });
        }

        // Time goes by for the rule that was shown, and only for it: not while an alert was in front, nor another rule.
        let passed = now.saturating_sub(self.looked);
        self.looked = now;
        if let Some(run) = self.counting.take().and_then(|id| self.runs.get_mut(&id))
            && let Some(left) = &mut run.left
        {
            *left = left.saturating_sub(passed);
        }
        let in_front = off || first.is_some();

        let mut eligible: Option<Show> = None;
        let mut counting = None;
        let rules: Vec<IslandRule> = self.rules().cloned().collect();
        for rule in &rules {
            let id = rule.id.to_string();
            let run = self.runs.entry(id.clone()).or_default();
            if run.when.as_ref() != Some(&rule.when) {
                *run = Run {
                    when: Some(rule.when.clone()),
                    ..Run::default()
                };
            }
            let on = holds(&rule.when, values, Some(&self.last as &dyn Values));
            let changes = reads_changes(&rule.when);
            let seconds = lasts(rule);
            let ready = if changes {
                if on {
                    run.fired = true;
                    run.started = None;
                    run.left = seconds;
                }
                run.fired
            } else {
                if on {
                    run.since.get_or_insert(now);
                } else {
                    *run = Run {
                        when: run.when.take(),
                        ..Run::default()
                    };
                }
                match run.since.map(|since| since + ms(rule.for_.unwrap_or(0.0))) {
                    Some(at) if now >= at => {
                        if run.left.is_none() && !run.spent {
                            run.left = seconds;
                        }
                        !run.spent
                    }
                    Some(at) => {
                        soon(at);
                        false
                    }
                    None => false,
                }
            };
            if !ready || eligible.is_some() {
                continue;
            }
            if seconds.is_some() && run.left == Some(0) {
                if changes {
                    run.fired = false;
                    run.started = None;
                } else {
                    run.spent = true;
                }
                continue;
            }
            // The one in front is the one that is shown, and only while it is shown do its seconds count.
            if !in_front {
                counting = Some(id.clone());
                if let (Some(left), true) = (run.left, seconds.is_some()) {
                    soon(now + left);
                }
            }
            let began = if in_front {
                run.started.unwrap_or(now)
            } else {
                *run.started.get_or_insert(now)
            };
            eligible = Some(Show {
                from: Source::Rule,
                id,
                severity: None,
                text: text::text(&rule.show, values),
                icon: None,
                since: began,
            });
        }
        self.counting = counting;
        self.last = Seen::of(&self.names(), values);

        let show = if off { None } else { first.or(eligible) };
        let changed = show != self.shown;
        self.shown = show.clone();
        Out {
            show,
            changed,
            next: soonest,
        }
    }
}
