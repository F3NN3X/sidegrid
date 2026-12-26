//! The devices whose sound by pitch a page chose: an output as `audio.pitch.<device>`, which is heard again as it plays, and a microphone as
//! `audio.microphone.<device>`. That has to be opened, so it is one of them only while a page that is looked at names that very one, and not
//! a moment longer.
use super::{Channel, Kind, linger};
use tokio::time::Instant;

/// So many are heard at once, beside the one in use. Each is a device that is open and 20 spectra a second, and nobody follows more.
pub const MOST: usize = 4;

/// What the channel id of a microphone begins with.
const INPUT: &str = "input:";

/// The value of a device, by which kind it is: its id as the page writes one into a name, in small letters and digits with a dash for all else.
pub fn name_of(id: &str) -> String {
    let id = id.to_lowercase();
    let words: Vec<&str> = id
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let kind = if id.starts_with(INPUT) {
        "microphone"
    } else {
        "pitch"
    };
    format!("audio.{kind}.{}", words.join("-"))
}

/// Those that are heard now, by their channel ids, each with since when nobody wants it.
#[derive(Default)]
pub struct Chosen {
    on: Vec<(String, Option<Instant>)>,
    /// The microphones that are looked at and muted in Windows. They aren't opened.
    muted: Vec<String>,
    pub newly_muted: Vec<String>,
    /// More were wanted than are heard.
    pub is_over: bool,
}

impl Chosen {
    pub fn ids(&self) -> Vec<String> {
        self.on.iter().map(|(id, _)| id.clone()).collect()
    }

    pub fn has_input(&self, channels: &[Channel]) -> bool {
        let is_input = |id: &str| channels.iter().any(|c| c.id == id && c.kind == Kind::Input);
        self.on.iter().any(|(id, _)| is_input(id))
    }

    /// Looks at what is wanted and what is there. Gives the ids of those that are heard no more. `seen` says whether a page that shows
    /// something names a value itself: nothing else opens a microphone.
    pub fn look(
        &mut self,
        channels: &[Channel],
        wanted: impl Fn(&str) -> bool,
        seen: impl Fn(&str) -> bool,
    ) -> Vec<String> {
        let is_on = |c: &Channel| match c.kind {
            Kind::Output => wanted(&name_of(&c.id)),
            Kind::Input => seen(&name_of(&c.id)),
            Kind::App => false,
        };
        let mut gone = Vec::new();
        self.on.retain_mut(|(id, since)| {
            let stays = channels.iter().find(|c| c.id == *id).is_some_and(|c| {
                let mut stays = c.kind != Kind::Input || (!c.muted && is_on(c));
                if c.kind == Kind::Output {
                    linger(&mut stays, since, is_on(c));
                }
                stays
            });
            if !stays {
                gone.push(id.clone());
            }
            stays
        });
        let muted = channels.iter().filter(|c| c.kind == Kind::Input && c.muted);
        let muted: Vec<String> = muted.filter(|c| is_on(c)).map(|c| c.id.clone()).collect();
        let was = std::mem::replace(&mut self.muted, muted);
        let is_new = |id: &&String| !was.contains(id);
        self.newly_muted = self.muted.iter().filter(is_new).cloned().collect();
        gone.extend(was.into_iter().filter(|id| !self.muted.contains(id)));
        self.is_over = false;
        for c in channels {
            let is_silent = c.kind == Kind::Input && c.muted;
            if is_silent || self.on.iter().any(|(id, _)| *id == c.id) || !is_on(c) {
                continue;
            }
            if self.on.len() == MOST {
                self.is_over = true;
                break;
            }
            self.on.push((c.id.clone(), None));
        }
        gone
    }
}
