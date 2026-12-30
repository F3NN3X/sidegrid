//! Which output the sound by pitch is of. An app can play on another output than the one Windows has in use, as with a mixer that gives
//! each group of apps its own, so it is the one that is heard. It stays with that one: outputs that are about as loud never take turns.
use std::time::{Duration, Instant};

/// At this level or below nothing plays, on the scale of the meters.
const SILENT: f64 = 0.01;
/// So much louder another one has to be, and for how long.
const LOUDER: f64 = 0.1;
const FOR: Duration = Duration::from_millis(1500);
/// How long it has to be silent before another one that plays is taken: a pause in the music is shorter.
const QUIET_FOR: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct Follow {
    id: Option<String>,
    /// Since when it is silent while another one plays, and since when another one is louder. Which one that is can change meanwhile.
    silent: Option<Instant>,
    louder: Option<Instant>,
}

impl Follow {
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// Looks at how loud each output is, 0 to 1. While nothing plays anywhere at first, it is the one in use.
    pub fn look(&mut self, outputs: &[(&str, f64)], in_use: Option<&str>, now: Instant) {
        let loudest = outputs.iter().max_by(|a, b| a.1.total_cmp(&b.1));
        let loudest = loudest.filter(|(_, level)| *level > SILENT);
        let own = outputs
            .iter()
            .find(|(id, _)| self.id.as_deref() == Some(*id));
        let Some((_, level)) = own else {
            self.take(loudest.map(|(id, _)| *id).or(in_use));
            return;
        };
        let top = loudest.map_or(0.0, |(_, top)| *top);
        let since = |was: Option<Instant>, holds: bool| holds.then(|| was.unwrap_or(now));
        self.silent = since(self.silent, *level <= SILENT && top > SILENT);
        self.louder = since(self.louder, top >= level + LOUDER);
        let is_over = |since: Option<Instant>, wait| {
            since.is_some_and(|since| now.duration_since(since) >= wait)
        };
        if is_over(self.silent, QUIET_FOR) || is_over(self.louder, FOR) {
            self.take(loudest.map(|(id, _)| *id));
        }
    }

    fn take(&mut self, id: Option<&str>) {
        *self = Self {
            id: id.map(str::to_string),
            ..Self::default()
        };
    }

    /// Nobody asks any more: the next time it begins anew.
    pub fn forget(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
}
