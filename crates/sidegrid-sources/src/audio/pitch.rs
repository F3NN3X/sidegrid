//! The outputs whose sound by pitch a page chose, as `audio.pitch.<device>`. A microphone is never one of them: to hear its pitch it
//! would have to be opened.
use super::{Channel, Kind, linger};
use tokio::time::Instant;

/// So many are heard at once, beside the one in use. Each is a device that is open and 20 spectra a second, and nobody follows more.
pub const MOST: usize = 4;

/// The value of a device: its id as the page writes one into a name, in small letters and digits with a dash for all else.
pub fn name_of(id: &str) -> String {
    let id = id.to_lowercase();
    let words: Vec<&str> = id
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    format!("audio.pitch.{}", words.join("-"))
}

/// Those that are heard now, by their channel ids, each with since when nobody wants it.
#[derive(Default)]
pub struct Chosen {
    on: Vec<(String, Option<Instant>)>,
    /// More were wanted than are heard.
    pub is_over: bool,
}

impl Chosen {
    pub fn ids(&self) -> Vec<String> {
        self.on.iter().map(|(id, _)| id.clone()).collect()
    }

    /// Looks at what is wanted and what is there. Gives the ids of those that are heard no more.
    pub fn look(&mut self, channels: &[Channel], wanted: impl Fn(&str) -> bool) -> Vec<String> {
        let outputs = || channels.iter().filter(|c| c.kind == Kind::Output);
        let mut gone = Vec::new();
        self.on.retain_mut(|(id, since)| {
            let mut stays = outputs().any(|c| c.id == *id);
            if stays {
                linger(&mut stays, since, wanted(&name_of(id)));
            }
            if !stays {
                gone.push(id.clone());
            }
            stays
        });
        self.is_over = false;
        for c in outputs() {
            if self.on.iter().any(|(id, _)| *id == c.id) || !wanted(&name_of(&c.id)) {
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
