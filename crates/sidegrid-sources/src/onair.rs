//! OBS and Meld Studio in one, for a card that shows whichever is on air. Every value is there three times: `onair.obs.*` and
//! `onair.meld.*` are those of the one program, and `onair.auto.*` those of the one that is followed. A command says which program the card
//! showed, and goes to that one or to none.
pub(crate) mod link;
#[cfg(test)]
mod tests;

use crate::host::{Context, Run, Source};
use crate::reading::{Asked, Command, Reading, State};
use crate::ticker::every;
use serde_json::Value;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::sync::{Notify, mpsc, watch};

/// So many scenes of a program are told. Nobody has as many.
pub(crate) const MOST_SCENES: usize = 200;
/// What there is of each program, as both call it. What one of them can't say is empty.
const SHOWN: [&str; 14] = [
    "connected",
    "streaming",
    "recording",
    "state",
    "since",
    "recording-since",
    "scenes",
    "muted",
    "paused",
    "buffer",
    "level",
    "bitrate",
    "fps",
    "dropped",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Which {
    Obs,
    Meld,
}

impl Which {
    /// In the order they are followed when both do the same.
    const ALL: [Self; 2] = [Self::Obs, Self::Meld];

    pub fn id(self) -> &'static str {
        match self {
            Self::Obs => "obs",
            Self::Meld => "meld",
        }
    }

    fn address(self) -> &'static str {
        match self {
            Self::Obs => "ws://127.0.0.1:4455",
            Self::Meld => "ws://127.0.0.1:13376",
        }
    }

    fn away(self) -> &'static str {
        match self {
            Self::Obs => "Start OBS and enable its WebSocket server.",
            Self::Meld => "Meld Studio isn't responding. Check that it's running.",
        }
    }

    fn wrong_address(self) -> &'static str {
        match self {
            Self::Obs => "Check the OBS websocket address.",
            Self::Meld => "Check the address of Meld Studio.",
        }
    }

    fn no_tls(self) -> &'static str {
        match self {
            Self::Obs => "OBS needs an http:// or ws:// address.",
            Self::Meld => "Meld Studio needs an http:// or ws:// address.",
        }
    }

    pub(crate) fn not_connected(self) -> &'static str {
        match self {
            Self::Obs => "OBS isn't connected now.",
            Self::Meld => "Meld Studio isn't connected now.",
        }
    }

    /// Whether it means the same as the value of this name of the other one. Meld Studio's level is how far its fader is up, and not
    /// how loud it is.
    fn says(self, what: &str) -> bool {
        self == Self::Obs || what != "level"
    }

    fn can(self, what: &str) -> bool {
        match what {
            "scene" | "mic" | "record" | "stream" => true,
            "pause" | "replay" => self == Self::Obs,
            _ => false,
        }
    }
}

#[derive(Default)]
struct Side {
    values: Vec<Reading>,
    /// The way to its session, as long as there is one.
    asks: Option<mpsc::Sender<Asked>>,
    /// Whether it recorded or streamed when it was last heard. A line that is cut says nothing of that.
    is_on: bool,
    /// Whether it said so, or there is none. Until then it can be on.
    is_known: bool,
}

impl Side {
    fn get(&self, which: Which, what: &str) -> Value {
        let is_it = |name: &str| {
            let name = name.strip_prefix(which.id());
            name.and_then(|name| name.strip_prefix('.')) == Some(what)
        };
        let found = self.values.iter().find(|one| is_it(&one.name));
        found
            .filter(|_| which.says(what))
            .map_or(Value::Null, |one| one.value.clone())
    }

    fn rank(&self, which: Which) -> usize {
        let is = |what| self.get(which, what) == true;
        match () {
            () if is("streaming") => 3,
            () if is("recording") => 2,
            () if is("connected") => 1,
            () => 0,
        }
    }
}

/// What the two programs say now, and the way to each.
pub(crate) struct Air {
    sides: Mutex<[Side; 2]>,
    is_new: Notify,
    /// What [`Self::watch`] says.
    is_on: watch::Sender<bool>,
}

impl Default for Air {
    fn default() -> Self {
        Self {
            sides: Mutex::default(),
            is_new: Notify::new(),
            is_on: watch::Sender::new(true),
        }
    }
}

/// Whether one of them is on, or could be.
fn can_be_on(sides: &[Side; 2]) -> bool {
    sides.iter().any(|side| side.is_on || !side.is_known)
}

impl Air {
    fn sides(&self) -> MutexGuard<'_, [Side; 2]> {
        self.sides.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn tell(&self, which: Which, values: &[Reading]) {
        let is_on = {
            let mut sides = self.sides();
            let side = &mut sides[which as usize];
            side.values = values.to_vec();
            let now = ["streaming", "recording"].map(|what| side.get(which, what).as_bool());
            if now.contains(&Some(true)) {
                (side.is_on, side.is_known) = (true, true);
            } else if now == [Some(false); 2] {
                (side.is_on, side.is_known) = (false, true);
            }
            can_be_on(&sides)
        };
        self.say(is_on);
        self.is_new.notify_one();
    }

    fn say(&self, is_on: bool) {
        self.is_on
            .send_if_modified(|was| std::mem::replace(was, is_on) != is_on);
    }

    fn note(&self, which: Which, change: impl FnOnce(&mut Side)) {
        let is_on = {
            let mut sides = self.sides();
            change(&mut sides[which as usize]);
            can_be_on(&sides)
        };
        self.say(is_on);
    }

    /// There is no connection to this program, so nobody will hear of it.
    fn forget(&self, which: Which) {
        self.note(which, |side| {
            (side.is_on, side.is_known) = (false, true);
        });
    }

    /// There is a connection to it now that says nothing yet.
    fn expect(&self, which: Which) {
        self.note(which, |side| side.is_known = false);
    }

    /// Nobody listens where it would. What it was doing when it was last heard isn't over because of that.
    fn not_running(&self, which: Which) {
        self.note(which, |side| side.is_known = true);
    }

    /// Whether anything is recorded or streamed, or could be: a program that is connected and hasn't answered yet can be recording. When the
    /// line to one is cut while it records, it stays so until that one says it is over.
    pub(crate) fn watch(&self) -> watch::Receiver<bool> {
        self.is_on.subscribe()
    }

    fn open(&self, which: Which, asks: mpsc::Sender<Asked>) {
        self.sides()[which as usize].asks = Some(asks);
    }

    fn followed(&self) -> Which {
        followed(&self.sides())
    }

    fn readings(&self) -> Vec<Reading> {
        let sides = self.sides();
        let followed = followed(&sides);
        let all = [
            ("auto", followed),
            ("obs", Which::Obs),
            ("meld", Which::Meld),
        ];
        let of = |(name, which): (&str, Which)| {
            let side = &sides[which as usize];
            let value =
                |what: &str| Reading::new(format!("onair.{name}.{what}"), side.get(which, what));
            let mut readings: Vec<_> = SHOWN.into_iter().map(value).collect();
            readings.push(Reading::new(format!("onair.{name}.program"), which.id()));
            readings
        };
        all.into_iter().flat_map(of).collect()
    }

    /// Hands a command to the program it names, now or never. That one says how it went.
    fn hand(&self, asked: Asked) {
        match Self::meant(&asked.command) {
            Ok((which, command)) => {
                let asked = asked.with_command(command);
                let left = match &self.sides()[which as usize].asks {
                    Some(asks) => asks.try_send(asked).err().map(|e| e.into_inner()),
                    None => Some(asked),
                };
                if let Some(asked) = left {
                    asked.answer(Err(which.not_connected().into()));
                }
            }
            Err(why) => asked.answer(Err(why)),
        }
    }

    /// The program it names, and the command as that one has it.
    fn meant(command: &Command) -> Result<(Which, Command), String> {
        let which = Which::ALL
            .into_iter()
            .find(|which| command.with["program"] == which.id());
        let what = command.name.strip_prefix("onair.").unwrap_or_default();
        let which = which.filter(|which| which.can(what));
        let which = which.ok_or("The selected app doesn't support this action.")?;
        let mut with = command.with.clone();
        if let Some(with) = with.as_object_mut() {
            with.remove("program");
        }
        let name = format!("{}.{what}", which.id());
        Ok((which, Command { name, with }))
    }
}

/// The one that is on air, else the one that records, else the one that is connected. OBS when that is both, or neither.
fn followed(sides: &[Side; 2]) -> Which {
    let rank = |which: Which| sides[which as usize].rank(which);
    let [first, other] = Which::ALL;
    if rank(other) > rank(first) {
        other
    } else {
        first
    }
}

pub struct OnAir(Arc<Air>);

impl OnAir {
    pub(crate) fn new(air: Arc<Air>) -> Self {
        Self(air)
    }
}

impl Source for OnAir {
    fn id(&self) -> &'static str {
        "onair"
    }
    fn declares(&self) -> &'static [&'static str] {
        &["onair"]
    }
    fn answers(&self) -> bool {
        true
    }
    fn run<'a>(&'a self, ctx: &'a Context) -> Run<'a> {
        Box::pin(async move {
            ctx.state(State::Ok { note: None });
            let mut beat = every(Duration::from_secs(5));
            loop {
                ctx.publish(self.0.readings());
                tokio::select! {
                    biased;
                    () = ctx.stopped() => return Ok(()),
                    Some(asked) = ctx.asked() => self.0.hand(asked),
                    () = self.0.is_new.notified() => {}
                    _ = beat.tick() => {}
                }
            }
        })
    }
}
