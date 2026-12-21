//! How Steam does, of all that is asked of it: what it says of a source that has several things to ask.
use super::api::No;
use super::groups::{GROUPS, Group};
use crate::accounts::Not;

#[derive(Default)]
pub(super) struct Health {
    /// The profile doesn't show the games, or the friends.
    is_closed: [bool; GROUPS.len()],
    /// How often in a row each group wasn't answered.
    failed: [u8; GROUPS.len()],
    /// What was said of the last one.
    pub said: String,
}

impl Health {
    pub fn answered(&mut self, group: Group) {
        (self.is_closed[group as usize], self.failed[group as usize]) = (false, 0);
    }

    /// The profile doesn't show this. Whether that is new.
    pub fn closed(&mut self, group: Group) -> bool {
        self.failed[group as usize] = 0;
        !std::mem::replace(&mut self.is_closed[group as usize], true)
    }

    /// A group wasn't answered. That a wait is on is no other failure.
    pub fn failed(&mut self, group: Group, no: No) -> No {
        if let No::Not(Not::Said(say)) = &no {
            let failed = &mut self.failed[group as usize];
            *failed = failed.saturating_add(1);
            self.said.clone_from(say);
        }
        no
    }

    /// Whether Steam doesn't answer. Once isn't enough to say so, unless nothing is known yet.
    pub fn is_down(&self, is_known: bool) -> bool {
        self.failed[Group::Player as usize] > u8::from(is_known)
    }

    /// What isn't as it should be though Steam answers.
    pub fn note(&self) -> Option<String> {
        let is_closed = |group: Group| self.is_closed[group as usize];
        let what = match (
            is_closed(Group::Library) || is_closed(Group::Owned),
            is_closed(Group::Friends),
        ) {
            (true, true) => "your games and your friends",
            (true, false) => "your games",
            (false, true) => "your friends",
            (false, false) => {
                let is_failing = self.failed.iter().any(|times| *times > 1);
                return is_failing.then(|| self.said.clone());
            }
        };
        Some(format!(
            "Your Steam profile doesn't show {what}. Its privacy settings say who sees them."
        ))
    }
}

#[test]
fn one_failure_is_not_the_end_and_a_wait_is_none() {
    let no = |say: &str| No::Not(Not::Said(say.into()));
    let mut health = Health::default();
    health.failed(Group::Player, no("Steam is away."));
    assert!(health.is_down(false) && !health.is_down(true));
    health.failed(Group::Player, No::Not(Not::Waiting));
    assert!(!health.is_down(true) && health.note().is_none());
    health.failed(Group::Player, no("Steam is away."));
    assert!(health.is_down(true));
    health.answered(Group::Player);
    assert!(!health.is_down(true) && health.note().is_none());
}
