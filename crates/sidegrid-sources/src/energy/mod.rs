//! The energy this PC used today, yesterday and this month, and what that cost. It is counted from the power that the sensor program says
//! once a second, also while nobody looks, and asks nobody for anything itself.
mod days;

use crate::host::{Context, Run, Source};
use crate::reading::{Reading, State, Stop};
use crate::sensors::Share;
use days::{Days, GAP, Of, Taken, Used};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::{Duration, Instant};
use time::OffsetDateTime;

const EVERY: Duration = Duration::from_secs(1);
/// So many times that between two that are published, and between two that are written.
const PUBLISH: u32 = 5;
const WRITE: u32 = 5 * 60;
const LAST: Duration = Duration::from_secs(2);

pub struct Energy {
    share: Arc<Share>,
    /// The time here. A test has one of its own.
    clock: Box<dyn Fn() -> OffsetDateTime + Send + Sync>,
}

impl Energy {
    pub fn new(share: Arc<Share>) -> Self {
        let clock = || OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
        Self {
            share,
            clock: Box::new(clock),
        }
    }
}

impl Source for Energy {
    fn id(&self) -> &'static str {
        "energy"
    }

    fn declares(&self) -> &'static [&'static str] {
        &["energy"]
    }

    /// What was counted since it was written last is written then.
    fn last(&self) -> Duration {
        LAST
    }

    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(self.read(context))
    }
}

/// What the user set.
struct Set {
    /// Of one kWh.
    price: Option<f64>,
    currency: Value,
    /// The reading of the whole PC, by its id in `pc.sensors`.
    sensor: Option<String>,
}

impl Set {
    fn of(context: &Context) -> Self {
        let price = context.setting("energy.price").and_then(|v| v.as_f64());
        let text = |path: &str| context.setting(path).filter(|v| v.as_str() != Some(""));
        Self {
            price: price.filter(|price| *price > 0.0),
            currency: text("energy.currency").unwrap_or_default(),
            sensor: text("energy.sensor").and_then(|v| v.as_str().map(str::to_string)),
        }
    }
}

fn readings(days: &Days, set: &Set, today: time::Date) -> Vec<Reading> {
    let (day, before, month) = (
        days.on(Some(today)),
        days.on(today.previous_day()),
        days.month(today),
    );
    let wh = |used: Option<Used>| used.map(|used| used.wh.round());
    let cost = |used: Option<Used>| {
        let cost = used?.wh / 1000.0 * set.price?;
        Some((cost * 100.0).round() / 100.0)
    };
    let time = |used: Option<Used>| used.map(|used| used.seconds().round());
    // What today is measured by, and until something was, what the days before were.
    let of = day.or(month).or(before).map(|used| used.of());
    vec![
        Reading::new("energy.today", json!(wh(day))),
        Reading::new("energy.yesterday", json!(wh(before))),
        Reading::new("energy.month", json!(wh(month))),
        Reading::new("energy.today.cost", json!(cost(day))),
        Reading::new("energy.yesterday.cost", json!(cost(before))),
        Reading::new("energy.month.cost", json!(cost(month))),
        Reading::new("energy.today.time", json!(time(day))),
        Reading::new("energy.yesterday.time", json!(time(before))),
        Reading::new("energy.month.time", json!(time(month))),
        Reading::new("energy.month.of", json!(month.map(|used| used.of()))),
        Reading::new("energy.of", json!(of)),
        Reading::new("energy.currency", set.currency.clone()),
    ]
}

impl Energy {
    /// The power now, of the sensor that was chosen and otherwise of the parts, and when that was so.
    fn taken(&self, set: &Set) -> Option<(Instant, Taken)> {
        let watts = self.share.watts()?;
        let (now, of) = match (&set.sensor, watts.cpu, watts.gpu) {
            // While the one that was chosen says nothing, the parts aren't taken for it.
            (Some(id), ..) => (watts.of(id)?, Of::Whole),
            (None, Some(cpu), Some(gpu)) => (cpu + gpu, Of::Parts),
            (None, Some(cpu), None) => (cpu, Of::Cpu),
            (None, None, gpu) => (gpu?, Of::Gpu),
        };
        let taken = Taken { watts: now, of };
        Some((watts.at, taken))
    }

    async fn read(&self, context: &Context) -> Result<(), Stop> {
        let mut days: Option<Days> = None;
        let mut last: Option<(Instant, Taken)> = None;
        let (mut rounds, mut is_changed) = (0u32, false);
        context.state(State::Ok { note: None });
        loop {
            // Nothing is counted before what was is known, or it would be written over.
            if days.is_none()
                && let Ok(kept) = context.kept().await
            {
                days = Some(Days::read(kept.as_ref()));
            }
            if let Some(days) = &mut days {
                let set = Set::of(context);
                let today = (self.clock)();
                let now = self.taken(&set);
                if let (Some((before, from)), Some((at, to))) = (last, now)
                    && at > before
                {
                    let seconds = (at - before).as_secs_f64();
                    days.count(today.date(), from, to, seconds);
                    is_changed |= seconds <= GAP;
                }
                last = now.or(last);
                if rounds.is_multiple_of(PUBLISH) {
                    context.publish(readings(days, &set, today.date()));
                }
                rounds = rounds.wrapping_add(1);
                if is_changed && rounds.is_multiple_of(WRITE) {
                    is_changed = !context.keep(days.told()).await;
                }
            }
            if !context.pause(EVERY).await {
                if let Some(days) = days.filter(|_| is_changed) {
                    context.keep(days.told()).await;
                }
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::Host;
    use crate::{Recorder, Running, start};
    use std::sync::Mutex;
    use time::{Date, Month, Time};

    /// A sensor program that says what it is told to, once a second, to a source with a clock of its own.
    struct Made {
        share: Arc<Share>,
        host: Arc<Recorder>,
        now: Arc<Mutex<OffsetDateTime>>,
        at: Instant,
    }

    impl Made {
        /// Late in the evening of the last day of a month.
        fn new() -> Self {
            let date = Date::from_calendar_date(2026, Month::September, 30).expect("a day");
            let time = Time::from_hms(22, 0, 0).expect("a time");
            Self {
                share: Arc::default(),
                host: Arc::new(Recorder::new()),
                now: Arc::new(Mutex::new(date.with_time(time).assume_utc())),
                at: Instant::now(),
            }
        }

        fn begin(&self) -> Running {
            let now = Arc::clone(&self.now);
            let source = Energy {
                share: Arc::clone(&self.share),
                clock: Box::new(move || *now.lock().expect("held")),
            };
            start(Arc::new(source), self.host.clone())
        }

        async fn tick(&mut self, times: u32, parts: &Value, whole: &Value) {
            for _ in 0..times {
                self.at += EVERY;
                *self.now.lock().expect("held") += EVERY;
                let rows = json!([{ "id": "psu", "power": whole }, { "id": "cpu", "part": "cpu", "power": 100 }]);
                let all = [
                    Reading::new("power.parts", parts.clone()),
                    Reading::new("pc.sensors", rows),
                ];
                self.share.measured(&all, self.at);
                tokio::time::sleep(EVERY).await;
            }
        }

        fn of(&self, name: &str) -> Value {
            self.host.values()[name].clone()
        }

        fn kept(&self) -> Value {
            let kept = self.host.kept("energy");
            kept.ok().flatten().expect("kept")
        }
    }

    /// The file is written in real time, and made-up time would run out before that.
    async fn stop(running: Running) {
        tokio::time::resume();
        running.stop().await;
        tokio::time::pause();
    }

    fn both() -> Value {
        json!([{ "kind": "cpu", "power": 160 }, { "kind": "gpu", "power": 200 }])
    }

    #[tokio::test(start_paused = true)]
    async fn it_counts_goes_on_after_a_restart_and_names_what_it_counted() {
        let mut made = Made::new();
        made.host.set_setting("energy.price", json!(0.5));
        let running = made.begin();
        tokio::time::sleep(EVERY).await;
        let empty = (made.of("energy.today"), made.of("energy.month.cost"));
        assert_eq!(empty, (Value::Null, Value::Null));
        made.tick(101, &both(), &json!(720)).await;
        stop(running).await;
        // 100 seconds of 360 W are 10 Wh. The time while it was stopped isn't counted.
        let running = made.begin();
        tokio::time::sleep(EVERY).await;
        let used = (made.of("energy.today"), made.of("energy.today.time"));
        assert_eq!(used, (json!(10.0), json!(100.0)));
        let cost = (made.of("energy.today.cost"), made.of("energy.currency"));
        assert_eq!(cost, (json!(0.01), Value::Null));
        assert_eq!(made.of("energy.of"), "parts");
        // The graphics card says nothing more.
        let only = json!([{ "kind": "cpu", "power": 160 }]);
        made.tick(12, &only, &Value::Null).await;
        assert_eq!(made.of("energy.of"), "mixed");
        // The sensor of the whole PC is chosen, and then says nothing.
        made.host.set_setting("energy.sensor", json!("psu"));
        made.tick(52, &both(), &json!(720)).await;
        made.tick(20, &both(), &Value::Null).await;
        // One of a known part is none of the whole PC, whatever the settings say.
        made.host.set_setting("energy.sensor", json!("cpu"));
        made.tick(20, &both(), &json!(720)).await;
        stop(running).await;
        assert_eq!(made.kept()["days"][0][2], json!([11.0, 0.0, 100.0, 51.0]));
    }

    #[tokio::test(start_paused = true)]
    async fn at_midnight_another_day_begins_and_at_the_end_of_a_month_another_month() {
        let mut made = Made::new();
        let running = made.begin();
        made.tick(2 * 3600 - 10, &both(), &Value::Null).await;
        let before = made.of("energy.today").as_f64().expect("counted");
        assert!((before - 720.0).abs() < 3.0, "{before}");
        assert_eq!(
            (made.of("energy.yesterday"), made.of("energy.month")),
            (Value::Null, json!(before))
        );
        made.tick(1010, &both(), &Value::Null).await;
        let whole = made.of("energy.yesterday").as_f64().expect("counted");
        assert!((whole - 720.0).abs() < 1.5, "{whole}");
        let today = made.of("energy.today").as_f64().expect("counted");
        assert!((today - 100.0).abs() < 1.5, "{today}");
        assert_eq!(made.of("energy.month"), json!(today));
        stop(running).await;
        assert_eq!(made.kept()["days"].as_array().map(Vec::len), Some(2));
    }
}
