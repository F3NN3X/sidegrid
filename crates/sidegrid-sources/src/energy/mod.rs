//! The energy this PC used today, yesterday and this month, and what that cost. It is counted from the power that the sensor program says
//! once a second, also while nobody looks, and asks nobody for anything itself.
mod days;

use crate::host::{Context, Run, Source};
use crate::reading::{Reading, State, Stop};
use crate::sensors::Share;
use days::{Days, GAP, Taken, Used};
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
}

impl Energy {
    pub fn new(share: Arc<Share>) -> Self {
        Self { share }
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
    let time = |used: Option<Used>| used.map(|used| used.seconds.round());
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
        let (watts_now, is_whole) = match &set.sensor {
            // While the one that was chosen says nothing, the parts aren't taken for it.
            Some(id) => (watts.of(id)?, true),
            None => (watts.parts?, false),
        };
        let taken = Taken {
            watts: watts_now,
            is_whole,
        };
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
                let today =
                    OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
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
    use crate::{Recorder, start};

    #[tokio::test(start_paused = true)]
    async fn it_counts_goes_on_after_a_restart_and_takes_no_part_for_the_whole() {
        let share = Arc::new(Share::default());
        let host = Arc::new(Recorder::new());
        host.set_setting("energy.price", json!(0.5));
        let mut at = Instant::now();
        let mut say = |power: Value| {
            at += Duration::from_secs(1);
            let rows = json!([{ "id": "psu", "power": power }]);
            let all = [
                Reading::new("power.total", 360.0),
                Reading::new("pc.sensors", rows),
            ];
            share.measured(&all, at);
        };
        let begin = || start(Arc::new(Energy::new(Arc::clone(&share))), host.clone());
        let wait = async || tokio::time::sleep(EVERY).await;
        let of = |name: &str| host.values()[name].clone();
        let running = begin();
        wait().await;
        assert_eq!(
            (of("energy.today"), of("energy.month.cost")),
            (Value::Null, Value::Null)
        );
        for _ in 0..101 {
            say(json!(720.0));
            wait().await;
        }
        // The file is written in real time, and made-up time would run out before that.
        tokio::time::resume();
        running.stop().await;
        tokio::time::pause();
        // 100 seconds of 360 W are 10 Wh. The time while it was stopped isn't counted.
        let running = begin();
        wait().await;
        assert_eq!(
            (of("energy.today"), of("energy.today.time")),
            (json!(10.0), json!(100.0))
        );
        assert_eq!(
            (of("energy.today.cost"), of("energy.of")),
            (json!(0.01), json!("parts"))
        );
        // The sensor of the whole PC is chosen, and then says nothing.
        host.set_setting("energy.sensor", json!("psu"));
        for _ in 0..52 {
            say(json!(720.0));
            wait().await;
        }
        for _ in 0..20 {
            say(Value::Null);
            wait().await;
        }
        // The file is written in real time, and made-up time would run out before that.
        tokio::time::resume();
        running.stop().await;
        tokio::time::pause();
        let kept = host.kept("energy").ok().flatten().expect("kept");
        assert_eq!(kept["days"][0][3], json!(51.0), "{kept}");
        assert_eq!(kept["days"][0][2], json!(151.0), "{kept}");
    }
}
