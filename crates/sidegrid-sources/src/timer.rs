//! A timer that counts down, and focus rounds: a length to work and one to rest, in turn until somebody stops them. It is worked out from
//! the moment it ends, on the clock of this PC, so a late wake-up, a pause, a PC that slept or a restart never drifts it.
use crate::host::{Context, Run, Source};
use crate::reading::{Command, Reading, State};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The longest a timer may be set to, in minutes.
const LONGEST: f64 = 6000.0;
/// How late the end of a round may be noticed for the next one to follow, in milliseconds. Later than that nobody was there: the PC slept.
const LATE: u64 = 10_000;
/// How long it says that the time is up, in milliseconds.
const SHOWN: u64 = 600_000;

/// The moments are milliseconds since 1970.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Phase {
    Off,
    /// Ends at this moment.
    Running(u64),
    /// With this many milliseconds left.
    Paused(u64),
    /// Until this moment.
    Done(u64),
}

/// Rounds that follow each other, with how long each lasts in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct Focus {
    work: u64,
    rest: u64,
    /// From 1. A break has the number of the round before it.
    round: u32,
    is_break: bool,
}

impl Focus {
    fn length(&self) -> u64 {
        if self.is_break { self.rest } else { self.work }
    }

    fn next(self) -> Self {
        Self {
            round: self.round.saturating_add(u32::from(self.is_break)),
            is_break: !self.is_break,
            ..self
        }
    }
}

/// The timer itself. It is given the time, so a test has a clock of its own.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct Timer {
    length: Option<u64>,
    phase: Phase,
    focus: Option<Focus>,
}

impl Timer {
    const fn new() -> Self {
        Self {
            length: None,
            phase: Phase::Off,
            focus: None,
        }
    }

    /// What was kept, at `now`. One that ended meanwhile is done, and no round follows it.
    fn read(kept: &Value, now: u64) -> Option<Self> {
        let mut timer = Self::deserialize(&kept["timer"]).ok()?;
        let fits = |length: u64| (1..=lasting(LONGEST)).contains(&length);
        let paused = match timer.phase {
            Phase::Paused(left) => Some(left),
            _ => None,
        };
        let lengths = [
            paused,
            timer.length,
            timer.focus.map(|f| f.work),
            timer.focus.map(|f| f.rest),
        ];
        let is_whole = timer.length.is_some() || timer.phase == Phase::Off;
        if !is_whole || !lengths.into_iter().flatten().all(fits) {
            return None;
        }
        if let Phase::Running(end) = timer.phase
            && end <= now
        {
            timer.phase = Phase::Done(now + SHOWN);
        }
        Some(timer)
    }

    fn told(&self) -> Value {
        json!({ "format": 1, "timer": self })
    }

    /// Milliseconds left at `now`.
    fn left(&self, now: u64) -> Option<u64> {
        match self.phase {
            Phase::Off => self.length,
            Phase::Running(end) => Some(end.saturating_sub(now)),
            Phase::Paused(left) => Some(left),
            Phase::Done(_) => Some(0),
        }
    }

    /// Goes on to what comes next when it is time; true when it just did.
    fn settle(&mut self, now: u64) -> bool {
        // Somebody set the clock of the PC back: it never lasts longer than it was set to.
        match &mut self.phase {
            Phase::Running(end) => *end = (*end).min(now + self.length.unwrap_or(0)),
            Phase::Done(until) => *until = (*until).min(now + SHOWN),
            _ => {}
        }
        match self.phase {
            Phase::Running(end) if end <= now => {
                match self.focus {
                    Some(focus) if now - end <= LATE => self.turn(focus.next(), end, now),
                    _ => self.phase = Phase::Done(now + SHOWN),
                }
                true
            }
            Phase::Done(until) if until <= now => {
                self.stop();
                true
            }
            _ => false,
        }
    }

    /// Begins a round where the one before it ended, so they don't drift.
    fn turn(&mut self, focus: Focus, end: u64, now: u64) {
        let length = focus.length();
        let from = if end + length > now { end } else { now };
        self.focus = Some(focus);
        self.length = Some(length);
        self.phase = Phase::Running(from + length);
    }

    fn start(&mut self, now: u64, minutes: f64) {
        let length = lasting(minutes);
        self.focus = None;
        self.length = Some(length);
        self.phase = Phase::Running(now + length);
    }

    fn focus(&mut self, now: u64, work: f64, rest: f64) {
        let focus = Focus {
            work: lasting(work),
            rest: lasting(rest),
            round: 1,
            is_break: false,
        };
        self.turn(focus, now, now);
    }

    fn pause(&mut self, now: u64) {
        self.phase = match self.phase {
            Phase::Running(end) => Phase::Paused(end.saturating_sub(now)),
            Phase::Paused(left) => Phase::Running(now + left),
            other => other,
        };
    }

    fn stop(&mut self) {
        if let Some(focus) = self.focus.take() {
            self.length = Some(focus.work);
        }
        self.phase = Phase::Off;
    }

    fn readings(&self, now: u64) -> Vec<Reading> {
        let word = match self.phase {
            Phase::Off => "off",
            Phase::Running(_) => "running",
            Phase::Paused(_) => "paused",
            Phase::Done(_) => "done",
        };
        let seconds = |ms: Option<u64>| ms.map_or(Value::Null, |ms| Value::from(ms.div_ceil(1000)));
        // A pause ends whenever somebody ends it.
        let ends = match self.phase {
            Phase::Running(end) => Some(end),
            _ => None,
        };
        let kind = |f: Focus| if f.is_break { "break" } else { "focus" };
        vec![
            Reading::new("timer.length", seconds(self.length)),
            Reading::new("timer.left", seconds(self.left(now))),
            Reading::new("timer.state", word),
            Reading::new("timer.ends", ends),
            Reading::new("timer.round", json!(self.focus.map(|f| f.round))),
            Reading::new("timer.round.kind", json!(self.focus.map(kind))),
        ]
    }

    /// How long until something of it is another: the second that `left` shows, or that the time is up.
    fn next_change(&self, now: u64) -> Option<Duration> {
        let wait = match self.phase {
            Phase::Running(end) => {
                let left = end.saturating_sub(now);
                left - left.div_ceil(1000).saturating_sub(1) * 1000
            }
            Phase::Done(until) => until.saturating_sub(now),
            _ => return None,
        };
        Some(Duration::from_millis(wait))
    }
}

/// So many minutes in milliseconds, and never nothing.
fn lasting(minutes: f64) -> u64 {
    ((minutes * 60_000.0).round() as u64).max(1000)
}

/// The timer lives in the source, so it goes on across a run that ended and started again.
pub struct TimerSource {
    timer: Mutex<Timer>,
    /// What is on the disk. None as long as nobody has read it.
    kept: Mutex<Option<Timer>>,
    clock: Box<dyn Fn() -> u64 + Send + Sync>,
}

impl Default for TimerSource {
    fn default() -> Self {
        Self::with_clock(|| {
            let now = SystemTime::now().duration_since(UNIX_EPOCH);
            now.map_or(0, |now| now.as_millis() as u64)
        })
    }
}

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl TimerSource {
    fn with_clock(clock: impl Fn() -> u64 + Send + Sync + 'static) -> Self {
        Self {
            timer: Mutex::new(Timer::new()),
            kept: Mutex::new(None),
            clock: Box::new(clock),
        }
    }

    fn timer(&self) -> MutexGuard<'_, Timer> {
        lock(&self.timer)
    }

    fn now(&self) -> u64 {
        (self.clock)()
    }

    /// Goes on with what was there before the server started, once.
    async fn recall(&self, context: &Context) {
        if lock(&self.kept).is_some() {
            return;
        }
        // It can't be read right now: the next time round.
        let Ok(kept) = context.kept().await else {
            return;
        };
        let timer = kept.and_then(|kept| Timer::read(&kept, self.now()));
        let timer = timer.unwrap_or(Timer::new());
        *self.timer() = timer;
        *lock(&self.kept) = Some(timer);
    }

    /// Keeps it on the disk when it is another one than there. Counting down changes nothing of it.
    async fn keep(&self, context: &Context) {
        let timer = *self.timer();
        let is_other = lock(&self.kept).is_some_and(|kept| kept != timer);
        if is_other && context.keep(timer.told()).await {
            *lock(&self.kept) = Some(timer);
        }
    }

    fn command(&self, context: &Context, command: &Command) {
        let now = self.now();
        // What somebody does now counts more than what couldn't be read.
        lock(&self.kept).get_or_insert(Timer::new());
        let mut timer = self.timer();
        // One that ended before this command is done first, so that a pause just after the end does not make a paused 0.
        timer.settle(now);
        let minutes = |name: &str| {
            let given = command.with.get(name).and_then(Value::as_f64);
            given.filter(|m| *m > 0.0 && *m <= LONGEST)
        };
        match command.name.as_str() {
            "timer.start" => match minutes("minutes") {
                Some(m) => timer.start(now, m),
                _ => context.log("timer.start needs minutes above 0 and at most 6000"),
            },
            "timer.focus" => match (minutes("focus"), minutes("break")) {
                (Some(work), Some(rest)) => timer.focus(now, work, rest),
                _ => {
                    context.log("timer.focus needs focus and break, each above 0 and at most 6000")
                }
            },
            "timer.pause" => timer.pause(now),
            "timer.stop" => timer.stop(),
            _ => context.log("that is not a command of the timer"),
        }
    }
}

impl Source for TimerSource {
    fn id(&self) -> &'static str {
        "timer"
    }

    fn declares(&self) -> &'static [&'static str] {
        &["timer"]
    }

    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(async move {
            loop {
                self.recall(context).await;
                let (readings, wait) = {
                    let now = self.now();
                    let mut timer = self.timer();
                    timer.settle(now);
                    (timer.readings(now), timer.next_change(now))
                };
                context.publish(readings);
                self.keep(context).await;
                let is_read = lock(&self.kept).is_some();
                let longest = Duration::from_secs(if is_read { 3600 } else { 5 });
                context.state(State::Ok { note: None });
                tokio::select! {
                    command = context.command() => match command {
                        Some(command) => self.command(context, &command),
                        None => return Ok(()),
                    },
                    keep_on = context.pause(wait.unwrap_or(longest)) => {
                        if !keep_on {
                            return Ok(());
                        }
                    }
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A clock that goes with tokio's, from the day this was written.
    fn ticking() -> impl Fn() -> u64 + Send + Sync {
        let start = tokio::time::Instant::now();
        move || 1_800_000_000_000 + start.elapsed().as_millis() as u64
    }

    fn left(timer: &Timer, now: u64) -> Value {
        timer.readings(now)[1].value.clone()
    }

    #[test]
    fn it_counts_from_a_moment_and_pauses_and_runs_out() {
        let mut timer = Timer::new();
        assert_eq!(left(&timer, 0), Value::Null);
        timer.start(1_000, 1.0);
        assert_eq!(left(&timer, 1_000), json!(60));
        assert_eq!(left(&timer, 31_500), json!(30));
        timer.pause(31_500);
        // Time goes by while it is paused, and none of it is counted.
        assert_eq!(left(&timer, 500_000), json!(30));
        timer.pause(500_000);
        assert_eq!(left(&timer, 510_000), json!(20));
        assert!(!timer.settle(510_000));
        assert!(timer.settle(530_000));
        assert_eq!(timer.readings(530_000)[2].value, json!("done"));
        assert_eq!(left(&timer, 600_000), json!(0));
        timer.stop();
        assert_eq!(left(&timer, 600_000), json!(60));
        assert_eq!(timer.readings(600_000)[2].value, json!("off"));
    }

    #[test]
    fn a_kept_time_that_no_timer_can_have_is_not_read() {
        let kept = |left: u64| {
            let mut timer = Timer::new();
            timer.start(0, 1.0);
            timer.phase = Phase::Paused(left);
            Timer::read(&timer.told(), 0).is_some()
        };
        assert_eq!(
            [kept(30_000), kept(0), kept(u64::MAX)],
            [true, false, false]
        );
    }

    #[test]
    fn it_wakes_when_the_second_changes() {
        let mut timer = Timer::new();
        timer.start(0, 1.0);
        assert_eq!(timer.next_change(0), Some(Duration::from_millis(1000)));
        assert_eq!(timer.next_change(250), Some(Duration::from_millis(750)));
        assert_eq!(timer.next_change(59_999), Some(Duration::from_millis(1)));
        timer.pause(250);
        assert_eq!(timer.next_change(300), None);
    }

    #[tokio::test(start_paused = true)]
    async fn the_source_counts_down_by_commands_and_holds_to_its_declaration() {
        use crate::{Command, Recorder, start};
        use std::sync::Arc;
        let host = Arc::new(Recorder::new());
        let running = start(Arc::new(TimerSource::with_clock(ticking())), host.clone());
        let ask = |name: &str, with: Value| {
            running.command(Command {
                name: name.into(),
                with,
            });
        };
        tokio::time::sleep(Duration::from_millis(10)).await;
        assert_eq!(host.values()["timer.state"], json!("off"));
        ask("timer.start", json!({ "minutes": "soon" }));
        ask("timer.start", json!({ "minutes": 0.5 }));
        tokio::time::sleep(Duration::from_millis(10_500)).await;
        let values = host.values();
        assert_eq!(
            (&values["timer.length"], &values["timer.left"]),
            (&json!(30), &json!(20))
        );
        ask("timer.pause", json!({}));
        tokio::time::sleep(Duration::from_secs(60)).await;
        assert_eq!(host.values()["timer.left"], json!(20));
        ask("timer.pause", json!({}));
        tokio::time::sleep(Duration::from_secs(20)).await;
        assert_eq!(host.values()["timer.state"], json!("done"));
        assert_eq!(host.values()["timer.left"], json!(0));
        assert!(
            host.log()
                .iter()
                .any(|l| l.contains("timer.start needs minutes"))
        );
        running.stop().await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_pause_just_after_the_end_does_not_make_a_paused_zero() {
        use crate::Recorder;
        use std::sync::Arc;
        use tokio::sync::{mpsc, watch};
        let source = TimerSource::with_clock(ticking());
        let now = source.now();
        source.timer().start(now, 0.02);
        tokio::time::sleep(Duration::from_secs(2)).await;
        let (_stop, stopped) = watch::channel(false);
        let (_commands, asked) = mpsc::channel(1);
        let context = Context::new(&source, Arc::new(Recorder::new()), stopped, asked);
        let pause = Command {
            name: "timer.pause".into(),
            with: json!({}),
        };
        source.command(&context, &pause);
        assert!(matches!(source.timer().phase, Phase::Done(_)));
    }

    /// Round, kind, state and seconds left.
    fn said(host: &crate::Recorder) -> (Value, Value, Value, Value) {
        let mut all = host.values();
        let mut take = |name: &str| all.remove(name).unwrap_or_default();
        (
            take("timer.round"),
            take("timer.round.kind"),
            take("timer.state"),
            take("timer.left"),
        )
    }

    #[tokio::test(start_paused = true)]
    async fn focus_and_break_follow_each_other_over_a_restart_and_a_sleep() {
        use crate::{Recorder, start};
        use std::sync::Arc;
        use std::sync::atomic::{AtomicU64, Ordering};
        const MINUTE: u64 = 60_000;
        let host = Arc::new(Recorder::new());
        // What the clock of the PC went on by while nothing here ran.
        let gone = Arc::new(AtomicU64::new(0));
        let (clock, away) = (Arc::new(ticking()), Arc::clone(&gone));
        let begin = || {
            let (clock, away) = (Arc::clone(&clock), Arc::clone(&away));
            let source = TimerSource::with_clock(move || clock() + away.load(Ordering::SeqCst));
            start(Arc::new(source), host.clone())
        };
        let minutes = |n: u64| tokio::time::sleep(Duration::from_millis(n * MINUTE + 100));
        let ask = |running: &crate::Running, name: &str, with: Value| {
            running.command(Command {
                name: name.into(),
                with,
            });
        };
        let running = begin();
        tokio::time::sleep(Duration::from_millis(100)).await;
        let lengths = json!({ "focus": 25, "break": 5 });
        ask(&running, "timer.focus", lengths.clone());
        minutes(26).await;
        let four = json!(4 * 60);
        assert_eq!(
            said(&host),
            (json!(1), json!("break"), json!("running"), four)
        );
        minutes(4).await;
        assert_eq!(said(&host).1, json!("focus"));
        assert_eq!(said(&host).0, json!(2));
        // A pause holds the round, also over a restart.
        ask(&running, "timer.pause", json!({}));
        minutes(1).await;
        let held = said(&host);
        running.stop().await;
        gone.fetch_add(90 * MINUTE, Ordering::SeqCst);
        let running = begin();
        minutes(1).await;
        assert_eq!(said(&host), held);
        assert_eq!(held.2, json!("paused"));
        // Restarted within a round it goes on, with the time that went by taken off.
        ask(&running, "timer.pause", json!({}));
        minutes(1).await;
        running.stop().await;
        gone.fetch_add(10 * MINUTE, Ordering::SeqCst);
        let running = begin();
        minutes(1).await;
        let (round, kind, state, left) = said(&host);
        assert_eq!(
            (round, kind, state),
            (json!(2), json!("focus"), json!("running"))
        );
        assert!(
            (12 * 60..=13 * 60).contains(&left.as_u64().unwrap()),
            "{left}"
        );
        // The PC sleeps for three rounds: it is done, and no round was begun for any of them.
        gone.fetch_add(80 * MINUTE, Ordering::SeqCst);
        tokio::time::sleep(Duration::from_secs(2)).await;
        let done = (json!(2), json!("focus"), json!("done"), json!(0));
        assert_eq!(said(&host), done);
        minutes(10).await;
        assert_eq!(said(&host).2, json!("off"));
        // One that ended while the server was away is done as well, however short that was.
        ask(&running, "timer.focus", lengths);
        minutes(24).await;
        running.stop().await;
        gone.fetch_add(MINUTE, Ordering::SeqCst);
        let running = begin();
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(said(&host).2, json!("done"));
        running.stop().await;
    }
}
