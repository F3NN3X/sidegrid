//! Backups on a schedule: each day or each Monday at noon. However many of those times passed while the PC was off or asleep, one backup
//! makes up for them.
use super::{Made, Refused, Store, Why, backup, lock};
use crate::{clock, log};
use serde::{Deserialize, Serialize};
use sidegrid_formats::types::{BackupSettings, BackupSettingsEvery as Every};
use std::time::Duration;

/// What the note is about that says why there is none.
pub const BACKUP: &str = "backup";
const FILE: &str = "backup-times.json";
/// So many stay when the settings don't say.
const KEPT: usize = 7;
const AGAIN: u64 = 3600;
const DAY: u64 = 86_400;

#[derive(Default)]
pub struct Schedule {
    is_read: bool,
    times: Option<Times>,
    /// When it couldn't be made last, until it can.
    failed: Option<u64>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Times {
    /// Another choice begins to count anew.
    is_weekly: bool,
    /// A time before this one is no reason for a backup: there was one, or nobody wanted any.
    since: u64,
}

impl Store {
    /// Makes a backup when it is time for one, and takes away the oldest of its kind. `words` says why it can't be.
    pub fn keep_schedule(&self, now: u64, words: impl FnOnce(Refused) -> String) {
        let (settings, in_use) = self.settings(Duration::ZERO);
        if in_use {
            return;
        }
        let BackupSettings { every, keep } = settings.backups.unwrap_or_default();
        let is_weekly = match every {
            Some(Every::Day) => Some(false),
            Some(Every::Week) => Some(true),
            Some(Every::Off) | None => None,
        };
        let mut schedule = lock(&self.schedule);
        if !schedule.is_read {
            let Ok(found) = self.own_file(FILE) else {
                return;
            };
            schedule.times = found.and_then(|json| serde_json::from_slice(&json).ok());
            schedule.is_read = true;
        }
        let Some(is_weekly) = is_weekly else {
            if schedule.times.take().is_some() {
                self.keep_times(None);
            }
            schedule.failed = None;
            self.note(BACKUP, None);
            return;
        };
        let begins = Times {
            is_weekly,
            since: now,
        };
        // A last time that is still to come is of a clock that was wrong.
        let counts = |t: &Times| t.is_weekly == is_weekly && t.since <= now + DAY;
        let Some(times) = schedule.times.clone().filter(counts) else {
            self.keep_times(Some(&begins));
            schedule.times = Some(begins);
            return;
        };
        let waits = schedule.failed.is_some_and(|at| at.abs_diff(now) < AGAIN);
        if waits || clock::last_noon(now, is_weekly) <= times.since {
            return;
        }
        let kept = keep.and_then(|keep| usize::try_from(keep.get()).ok());
        match self.back_up_on_schedule(kept.unwrap_or(KEPT)) {
            Ok(made) => {
                log::say(&format!("the backup {} was made on schedule", made.name));
                self.keep_times(Some(&begins));
                schedule.times = Some(begins);
                schedule.failed = None;
                self.note(BACKUP, None);
            }
            // That is said already, and goes on by itself.
            Err(Refused::Halfway) => {}
            Err(why) => {
                log::say(&format!("no backup on schedule: {why:?}"));
                schedule.failed = Some(now);
                self.note(BACKUP, Some(&words(why)));
            }
        }
    }

    fn back_up_on_schedule(&self, kept: usize) -> Result<Made, Refused> {
        let _one = lock(&self.making);
        self.can_change()?;
        let made = self.change(|| self.make_backup(Why::Schedule, None, || {}))?;
        backup::prune_scheduled(&self.root, kept);
        Ok(made)
    }

    fn keep_times(&self, times: Option<&Times>) {
        let kept = match times {
            Some(times) => serde_json::to_vec(times)
                .map_err(|e| Refused::Failed(e.to_string()))
                .and_then(|json| self.write_own_file(FILE, &json)),
            None => self.remove_own_file(FILE),
        };
        if let Err(why) = kept {
            log::say(&format!(
                "the time of the next backup can't be written down: {why:?}"
            ));
        }
    }
}
