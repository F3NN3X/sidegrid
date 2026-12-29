//! Backups on a schedule: each day or each Monday at noon. However many of those times passed while the PC was off or asleep, one backup
//! makes up for them.
use super::backup::{Lack, LackWhy};
use super::{Made, Refused, Store, Why, backup, lock};
use crate::pc::file::free;
use crate::{clock, log};
use serde::{Deserialize, Serialize};
use sidegrid_formats::types::{BackupSettings, BackupSettingsEvery as Every};
use std::io;
use std::path::Path;
use std::time::Duration;

const FILE: &str = "backup-times.json";
/// So many stay when the settings don't say.
const KEPT: usize = 7;
const AGAIN: u64 = 3600;
/// So much of the disk stays free: it is most often the one that Windows is on.
const SPARE: u64 = 256 * MB;
const MB: u64 = 1024 * 1024;
/// So many names are said of what a backup lacks, for each reason.
const SAID: usize = 3;

pub struct Schedule {
    is_read: bool,
    times: Option<Times>,
    /// When it couldn't be made last, until it can.
    failed: Option<u64>,
    /// How much room there is on the disk of a folder.
    pub(super) free: fn(&Path) -> io::Result<u64>,
}

impl Default for Schedule {
    fn default() -> Self {
        Self {
            is_read: false,
            times: None,
            failed: None,
            free,
        }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Times {
    /// Another choice begins to count anew.
    is_weekly: bool,
    /// The day of the last noon that is no reason for a backup: there was one, or nobody wanted any.
    day: u64,
    /// What the last one lacks. It is still so after a restart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lacks: Option<Trouble>,
}

/// What is wrong with the backups on a schedule.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Trouble {
    /// When it began: it is another one after a good backup.
    pub since: u64,
    pub say: String,
    /// There is a backup, and it lacks something.
    is_made: bool,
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
            self.trouble_is(schedule.times.as_ref().and_then(|t| t.lacks.clone()));
        }
        let Some(is_weekly) = is_weekly else {
            if schedule.times.take().is_some() {
                self.keep_times(None);
            }
            schedule.failed = None;
            self.trouble_is(None);
            return;
        };
        let day = clock::day_of_noon(now, is_weekly);
        let mut begins = Times {
            is_weekly,
            day,
            lacks: None,
        };
        // On a trip to the west the last one can be the next one here. One that is later than that is of a clock that was wrong.
        let next = day + if is_weekly { 7 } else { 1 };
        let counts = |t: &Times| t.is_weekly == is_weekly && t.day <= next;
        let Some(times) = schedule.times.clone().filter(counts) else {
            self.keep_times(Some(&begins));
            schedule.times = Some(begins);
            schedule.failed = None;
            self.trouble_is(None);
            return;
        };
        if day <= times.day {
            // The clock was set back, and the one that failed isn't due any more.
            if schedule.failed.take().is_some() {
                self.trouble_is(times.lacks);
            }
            return;
        }
        if schedule.failed.is_some_and(|at| at.abs_diff(now) < AGAIN) {
            return;
        }
        let kept = keep.and_then(|keep| usize::try_from(keep).ok());
        match self.back_up_on_schedule(kept.unwrap_or(KEPT), schedule.free) {
            Ok(made) => {
                log::say(&format!("the backup {} was made on schedule", made.name));
                schedule.failed = None;
                let lacks = said(&made.lacks).map(|lacks| Trouble {
                    since: now,
                    say: format!("The last scheduled backup is incomplete. {lacks} No older backup is deleted until one is complete."),
                    is_made: true,
                });
                self.trouble_is(lacks);
                begins.lacks = self.trouble();
                self.keep_times(Some(&begins));
                schedule.times = Some(begins);
            }
            // That is said already, and goes on by itself.
            Err(Refused::Halfway) => {}
            Err(why) => {
                log::say(&format!("no backup on schedule: {why:?}"));
                schedule.failed = Some(now);
                let why = words(why);
                self.trouble_is(Some(Trouble {
                    since: now,
                    say: format!("Scheduled backup failed. {why} Sidegrid tries again every hour."),
                    is_made: false,
                }));
            }
        }
    }

    /// What is wrong with the backups on a schedule, if anything is.
    pub fn trouble(&self) -> Option<Trouble> {
        lock(&self.trouble).clone()
    }

    fn trouble_is(&self, new: Option<Trouble>) {
        let mut own = lock(&self.trouble);
        let since = own.as_ref().map(|own| (own.is_made, own.since));
        // The same one goes on.
        let since = |new: &Trouble| since.filter(|(is_made, _)| *is_made == new.is_made);
        *own = new.map(|new| Trouble {
            since: since(&new).map_or(new.since, |(_, since)| since),
            ..new
        });
    }

    fn back_up_on_schedule(
        &self,
        kept: usize,
        free: fn(&Path) -> io::Result<u64>,
    ) -> Result<Made, Refused> {
        let _one = lock(&self.making);
        self.can_change()?;
        let most = backup::most(&self.root)?;
        // When that can't be told, writing it says so.
        if let Ok(free) = free(&self.root)
            && free < most + SPARE
        {
            let (needs, free) = ((most + SPARE).div_ceil(MB), free / MB);
            let why = format!(
                "Not enough disk space: it needs {needs} MB, and {free} MB is free. Free up space."
            );
            return Err(Refused::Failed(why));
        }
        let made = self.change(|| self.make_backup(Why::Schedule, None, || {}))?;
        // The older ones can have what this one lacks.
        if made.lacks.is_empty() {
            backup::prune_scheduled(&self.root, kept);
        }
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

/// What is lacking, with the reason in front: the first names of each, and how many more there are. None: nothing is.
fn said(lacks: &[Lack]) -> Option<String> {
    let whys = [
        (LackWhy::Link, "Linked"),
        (LackWhy::Name, "Name too long or not allowed"),
        (LackWhy::Unreadable, "Damaged or unreadable"),
    ];
    let one = |(why, word): (LackWhy, &str)| {
        let names = lacks.iter().filter(|(one, _)| *one == why);
        let names: Vec<_> = names.map(|(_, name)| name.as_str()).collect();
        let mut said = names
            .iter()
            .take(SAID)
            .copied()
            .collect::<Vec<_>>()
            .join(", ");
        if names.len() > SAID {
            said += &format!(", {} more", names.len() - SAID);
        }
        (!names.is_empty()).then(|| format!("{word}: {said}."))
    };
    let all: Vec<_> = whys.into_iter().filter_map(one).collect();
    (!all.is_empty()).then(|| all.join(" "))
}
