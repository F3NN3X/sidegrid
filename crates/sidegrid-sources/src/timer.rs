//! A timer that counts down. It is worked out from the moment it ends, so a late wake-up or a pause never drifts it.
use crate::host::{Context, Run, Source};
use crate::reading::{Command, Reading, State};
use serde_json::Value;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::time::Instant;

/// The longest a timer may be set to, in minutes.
const LONGEST: f64 = 6000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Off,
    /// Ends at this many milliseconds on the clock.
    Running(u64),
    /// With this many milliseconds left.
    Paused(u64),
    Done,
}

/// The timer itself. It is given the time, so a test has a clock of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Timer {
    length: Option<u64>,
    phase: Phase,
}

impl Timer {
    const fn new() -> Self {
        Self {
            length: None,
            phase: Phase::Off,
        }
    }

    /// Milliseconds left at `now`.
    fn left(&self, now: u64) -> Option<u64> {
        match self.phase {
            Phase::Off => self.length,
            Phase::Running(end) => Some(end.saturating_sub(now)),
            Phase::Paused(left) => Some(left),
            Phase::Done => Some(0),
        }
    }

    /// Runs out when it is time; true when it just did.
    fn settle(&mut self, now: u64) -> bool {
        match self.phase {
            Phase::Running(end) if end <= now => {
                self.phase = Phase::Done;
                true
            }
            _ => false,
        }
    }

    fn start(&mut self, now: u64, minutes: f64) {
        let length = ((minutes * 60_000.0).round() as u64).max(1000);
        self.length = Some(length);
        self.phase = Phase::Running(now + length);
    }

    fn pause(&mut self, now: u64) {
        self.phase = match self.phase {
            Phase::Running(end) => Phase::Paused(end.saturating_sub(now)),
            Phase::Paused(left) => Phase::Running(now + left),
            other => other,
        };
    }

    fn stop(&mut self) {
        self.phase = Phase::Off;
    }

    fn readings(&self, now: u64) -> Vec<Reading> {
        let word = match self.phase {
            Phase::Off => "off",
            Phase::Running(_) => "running",
            Phase::Paused(_) => "paused",
            Phase::Done => "done",
        };
        let seconds = |ms: Option<u64>| ms.map_or(Value::Null, |ms| Value::from(ms.div_ceil(1000)));
        vec![
            Reading::new("timer.length", seconds(self.length)),
            Reading::new("timer.left", seconds(self.left(now))),
            Reading::new("timer.state", word),
        ]
    }

    /// How long until `left` shows another second, while it runs.
    fn next_second(&self, now: u64) -> Option<Duration> {
        let Phase::Running(end) = self.phase else {
            return None;
        };
        let left = end.saturating_sub(now);
        let whole = left.div_ceil(1000);
        Some(Duration::from_millis(left - whole.saturating_sub(1) * 1000))
    }
}

/// The timer lives in the source, so it goes on across a run that ended and started again.
pub struct TimerSource {
    timer: Mutex<Timer>,
    origin: Instant,
}

impl Default for TimerSource {
    fn default() -> Self {
        Self {
            timer: Mutex::new(Timer::new()),
            origin: Instant::now(),
        }
    }
}

impl TimerSource {
    fn timer(&self) -> MutexGuard<'_, Timer> {
        self.timer.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn now(&self) -> u64 {
        self.origin.elapsed().as_millis() as u64
    }

    fn command(&self, context: &Context, command: &Command) {
        let now = self.now();
        let mut timer = self.timer();
        // One that ended before this command is done first, so that a pause just after the end does not make a paused 0.
        timer.settle(now);
        match command.name.as_str() {
            "timer.start" => match command.with.get("minutes").and_then(Value::as_f64) {
                Some(m) if m > 0.0 && m <= LONGEST => timer.start(now, m),
                _ => context.log("timer.start needs minutes above 0 and at most 6000"),
            },
            "timer.pause" => timer.pause(now),
            "timer.stop" => timer.stop(),
            other => context.log(&format!("{other} is not a command of the timer")),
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
                let (readings, wait) = {
                    let now = self.now();
                    let mut timer = self.timer();
                    timer.settle(now);
                    (timer.readings(now), timer.next_second(now))
                };
                context.publish(readings);
                context.state(State::Ok { note: None });
                tokio::select! {
                    command = context.command() => match command {
                        Some(command) => self.command(context, &command),
                        None => return Ok(()),
                    },
                    keep_on = context.pause(wait.unwrap_or(Duration::from_secs(3600))) => {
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
    use serde_json::json;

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
    fn it_wakes_when_the_second_changes() {
        let mut timer = Timer::new();
        timer.start(0, 1.0);
        assert_eq!(timer.next_second(0), Some(Duration::from_millis(1000)));
        assert_eq!(timer.next_second(250), Some(Duration::from_millis(750)));
        assert_eq!(timer.next_second(59_999), Some(Duration::from_millis(1)));
        timer.pause(250);
        assert_eq!(timer.next_second(300), None);
    }

    #[tokio::test(start_paused = true)]
    async fn the_source_counts_down_by_commands_and_holds_to_its_declaration() {
        use crate::{Command, Recorder, start};
        use std::sync::Arc;
        let host = Arc::new(Recorder::new());
        let running = start(Arc::new(TimerSource::default()), host.clone());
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
        let source = TimerSource::default();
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
        assert_eq!(source.timer().phase, Phase::Done);
    }
}
