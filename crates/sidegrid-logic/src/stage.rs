//! The stage of one display, beside the machine for all alerts. It is given the open alerts and says what this display shows: one card,
//! banner or full alert at a time, and the alerts for its island. The most serious comes first; of the same severity one with `seconds`
//! goes before one that waits to be seen, then the oldest. A more serious one goes in front, and the other comes back after it with the
//! time it had left: `seconds` count only while an alert is shown on this display. After its seconds the sign goes, but the alert stays
//! in the machine's list, with its highlight, until it is over. Seen on one display is seen on all: that is the machine's, and the
//! alert is gone from what the stage is given.
//!
//! What the caller has to do: call `update` with `Machine::showing()` and `Machine::open()` (the ids of what the machine has, also the
//! alerts that are quiet), when a look, a saved file or a mute made the machine say something, and at `next`; and, before each look of
//! the machine, hand it what the stages have not finished: `Machine::waiting` with `Stage::waiting()` of every display, so a one-off that
//! is waiting its turn isn't dropped from the list (for 10 minutes at most, whatever a stage says).
use crate::alerts::Shown;
use serde::Serialize;
use sidegrid_formats::types::Severity;
use std::cmp::Reverse;
use std::collections::BTreeMap;

fn rank(severity: Severity) -> u8 {
    match severity.to_string().as_str() {
        "info" => 0,
        "warning" => 1,
        _ => 2,
    }
}

fn ms(seconds: f64) -> Option<u64> {
    (seconds > 0.0).then_some((seconds * 1000.0) as u64)
}

/// What the stage knows of an alert, for as long as the machine has it: also when it is not for this display for a while (another
/// screen, no island, muted).
#[derive(Debug, Clone)]
struct Know {
    /// The seconds `left` is made from.
    seconds: f64,
    /// Milliseconds it has still to be shown here. None: until somebody has seen it.
    left: Option<u64>,
    /// Its seconds were shown here: the sign is gone.
    done: bool,
}

/// The alert a display shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Staged {
    pub alert: Shown,
    /// So many others wait behind it, on the page and not on the island. Another number alone is no change.
    pub waiting: usize,
    /// Milliseconds it is shown still. None: until somebody has seen it.
    pub left: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Out {
    pub card: Option<Staged>,
    /// The alerts for the island, in the order it takes them: the first is the one it shows.
    pub island: Vec<Shown>,
    /// The card is another, or an edited alert, or the island's list is another or in another order.
    pub changed: bool,
    /// When to be asked again, in milliseconds: when the sign that is shown has had its seconds.
    pub next: Option<u64>,
}

pub struct Stage {
    screen: String,
    island: bool,
    known: BTreeMap<String, Know>,
    /// The ids shown at the last look, on the card and on the island, and when that was.
    shown: (Option<String>, Option<String>),
    last: u64,
    before: (Option<Shown>, Vec<Shown>),
    waiting: Vec<String>,
}

impl Stage {
    /// `screen` is the name of the screen this display shows, for `screens` of an alert; `island` is whether it has an island.
    pub fn new(screen: &str, island: bool) -> Self {
        Self {
            screen: screen.to_string(),
            island,
            known: BTreeMap::new(),
            shown: (None, None),
            last: 0,
            before: (None, Vec::new()),
            waiting: Vec::new(),
        }
    }

    /// The display shows another screen, or its screen got an island, or lost it.
    pub fn set(&mut self, screen: &str, island: bool) {
        self.screen = screen.to_string();
        self.island = island;
    }

    /// The alerts this stage has not finished: those it shows or has still to show. The caller hands them, with those of the other
    /// displays, to `Machine::waiting` before the machine looks.
    pub fn waiting(&self) -> &[String] {
        &self.waiting
    }

    /// The most serious first; of the same severity one with seconds before one that waits to be seen; then the oldest.
    fn order<'a>(&self, mut alerts: Vec<&'a Shown>) -> Vec<&'a Shown> {
        alerts.retain(|alert| self.known.get(&alert.id).is_some_and(|know| !know.done));
        alerts.sort_by_key(|alert| {
            let waits = self
                .known
                .get(&alert.id)
                .is_some_and(|know| know.left.is_none());
            (
                Reverse(rank(alert.severity)),
                waits,
                alert.started,
                alert.id.clone(),
            )
        });
        alerts
    }

    /// One look at the alerts that are open now (`Machine::showing`), with the ids the machine has (`Machine::open`). `auto`, and
    /// `island` on a display that has none, are a card.
    pub fn update(&mut self, now: u64, alerts: &[Shown], open: &[String]) -> Out {
        // Time goes by for what was shown, and only for it.
        let passed = now.saturating_sub(self.last);
        self.last = now;
        for id in [&self.shown.0, &self.shown.1].into_iter().flatten() {
            if let Some(know) = self.known.get_mut(id)
                && let Some(left) = &mut know.left
            {
                *left = left.saturating_sub(passed);
                know.done |= *left == 0;
            }
        }
        self.known.retain(|id, _| open.contains(id));

        let mine =
            |alert: &&Shown| alert.screens.is_empty() || alert.screens.contains(&self.screen);
        let on_island =
            |alert: &Shown| self.island && matches!(alert.look.style.as_str(), "auto" | "island");
        let mine: Vec<&Shown> = alerts.iter().filter(mine).collect();
        for alert in &mine {
            let know = self.known.entry(alert.id.clone()).or_insert_with(|| Know {
                seconds: alert.look.seconds,
                left: ms(alert.look.seconds),
                done: false,
            });
            if know.seconds != alert.look.seconds {
                // Edited: the new seconds, less what was shown of the old.
                let shown = ms(know.seconds)
                    .zip(know.left)
                    .map_or(0, |(all, left)| all - left);
                know.left = ms(alert.look.seconds).map(|all| all.saturating_sub(shown));
                know.seconds = alert.look.seconds;
                know.done = know.left == Some(0);
            }
        }
        let cards = self.order(mine.iter().copied().filter(|a| !on_island(a)).collect());
        let islands = self.order(mine.iter().copied().filter(|a| on_island(a)).collect());

        let card = cards.first().map(|alert| Staged {
            alert: (*alert).clone(),
            waiting: cards.len() - 1,
            left: self.known[&alert.id].left,
        });
        let island: Vec<Shown> = islands.iter().map(|alert| (*alert).clone()).collect();
        self.shown = (
            card.as_ref().map(|staged| staged.alert.id.clone()),
            island.first().map(|alert| alert.id.clone()),
        );
        self.waiting = cards
            .iter()
            .chain(&islands)
            .map(|alert| alert.id.clone())
            .collect();
        let before = (
            card.as_ref().map(|staged| staged.alert.clone()),
            island.clone(),
        );
        let changed = before != self.before;
        self.before = before;
        let next = [&self.shown.0, &self.shown.1]
            .into_iter()
            .flatten()
            .filter_map(|id| self.known[id].left)
            .map(|left| now + left)
            .min();
        Out {
            card,
            island,
            changed,
            next,
        }
    }
}
