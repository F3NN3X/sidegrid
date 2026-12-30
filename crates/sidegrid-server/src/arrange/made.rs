//! Monitors that are only in a file, for debug builds: tests see there what would have come to Windows.
use super::{Found, One, Screens};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;

pub struct Made(pub PathBuf);

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Room {
    pub on: Vec<One>,
    pub there: Vec<String>,
    pub is_remote: bool,
    /// What Windows itself remembers.
    pub saved: Vec<One>,
    /// Everything that was shown, by the paths, and whether it was saved.
    pub shown: Vec<(Vec<String>, bool)>,
}

impl Made {
    /// As long as this file is there Windows lets nobody arrange them, as while the session is locked. Each time somebody tries it is longer.
    pub fn stuck(&self) -> PathBuf {
        self.0.with_extension("stuck")
    }

    fn is_stuck(&self) -> bool {
        let file = std::fs::OpenOptions::new().append(true).open(self.stuck());
        file.is_ok_and(|mut file| file.write_all(b".").is_ok())
    }

    pub fn read(&self) -> Result<Room, String> {
        let text = std::fs::read(&self.0).map_err(|e| e.to_string())?;
        serde_json::from_slice(&text).map_err(|e| e.to_string())
    }

    pub fn change(&self, change: impl FnOnce(&mut Room)) -> Result<(), String> {
        let mut room = self.read()?;
        change(&mut room);
        // Two processes can look at it.
        let new = self.0.with_extension(std::process::id().to_string());
        let text = serde_json::to_vec(&room).expect("plain numbers");
        std::fs::write(&new, text).map_err(|e| e.to_string())?;
        // Whoever looks at it holds it for a moment.
        let mut done = std::fs::rename(&new, &self.0);
        for _ in 0..200 {
            if done.is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
            done = std::fs::rename(&new, &self.0);
        }
        done.map_err(|e| e.to_string())
    }
}

impl Screens for Made {
    fn find(&self) -> Result<Found, String> {
        let room = self.read()?;
        Ok(Found {
            on: room.on,
            there: room.there,
            is_remote: room.is_remote,
        })
    }

    fn test(&self, all: &[One]) -> Result<(), String> {
        let room = self.read()?;
        let is_there = |one: &One| room.there.contains(&one.path);
        match all.iter().all(is_there) {
            true => Ok(()),
            false => Err("Windows can't arrange the monitors like this.".into()),
        }
    }

    fn show(&self, all: &[One], saves: bool) -> Result<(), String> {
        self.test(all)?;
        if self.is_stuck() {
            return Err("Windows can't arrange the monitors like this.".into());
        }
        self.change(|room| {
            room.on = all.to_vec();
            if saves {
                room.saved = all.to_vec();
            }
            let paths = all.iter().map(|one| one.path.clone()).collect();
            room.shown.push((paths, saves));
        })
    }

    fn last(&self) -> Result<(), String> {
        if self.is_stuck() {
            return Err("Windows lets nobody arrange them.".into());
        }
        self.change(|room| room.on = room.saved.clone())
    }
}
