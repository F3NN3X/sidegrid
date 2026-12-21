//! How a source is run: held to its declaration, started again after a crash, and stopped.
use serde_json::json;
use sidegrid_sources::{Clock, Context, Reading, Recorder, Run, Source, State, start};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// Crashes the first time it runs, and publishes a value that is not declared besides one that is.
struct Crashes(AtomicUsize);

impl Source for Crashes {
    fn id(&self) -> &'static str {
        "crashes"
    }

    fn declares(&self) -> &'static [&'static str] {
        &["clock"]
    }

    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(async move {
            if self.0.fetch_add(1, Ordering::SeqCst) == 0 {
                panic!("on purpose");
            }
            for _ in 0..2 {
                context.publish(vec![
                    Reading::number("clock.day", 50.0),
                    Reading::number("clock.nothing", 1.0),
                ]);
                context.publish(vec![Reading::new("clock.week", "not a number")]);
            }
            context.state(State::Ok { note: None });
            context.pause(Duration::from_secs(3600)).await;
            Ok(())
        })
    }
}

#[tokio::test(start_paused = true)]
async fn a_crash_is_stopped_and_started_again_and_what_is_not_declared_is_dropped_once() {
    let host = Arc::new(Recorder::new());
    let running = start(Arc::new(Crashes(AtomicUsize::new(0))), host.clone());
    tokio::time::sleep(Duration::from_secs(2)).await;
    running.stop().await;

    let states: Vec<String> = host
        .states()
        .iter()
        .map(|(_, s)| match s {
            State::Waiting => "waiting".to_string(),
            State::Ok { .. } => "ok".to_string(),
            State::Stopped { code, .. } => code.clone(),
        })
        .collect();
    assert_eq!(states, ["waiting", "crashed", "waiting", "ok"]);
    assert_eq!(host.values()["clock.day"], json!(50));
    assert!(!host.values().contains_key("clock.nothing"));
    // Two names were wrong, each twice, and each was said once.
    assert_eq!(
        host.log()
            .iter()
            .filter(|l| l.contains("is dropped"))
            .count(),
        2
    );
    // The lines say what kind it was, never the value, and not the name that came.
    let log = host.log().join("\n");
    assert!(!log.contains("not a number") && !log.contains("clock.nothing"));
    assert!(log.contains("clock.week is dropped: it is declared as number, and this is text"));
}

#[tokio::test(start_paused = true)]
async fn the_clock_publishes_what_it_declares() {
    let host = Arc::new(Recorder::new());
    let running = start(Arc::new(Clock), host.clone());
    tokio::time::sleep(Duration::from_millis(2500)).await;
    running.stop().await;

    assert_eq!(host.log(), Vec::<String>::new());
    let v = host.values();
    assert!(v["now"].as_i64().is_some_and(|ms| ms > 1_700_000_000_000));
    assert!(
        v["calendar.days"]
            .as_array()
            .is_some_and(|days| days.len() >= 28)
    );
    assert_eq!(v["calendar.weekdays"].as_array().map(Vec::len), Some(7));
}

/// Runs 70 seconds the first time, and then ends at once, every time. It notes when each run began.
struct Ends(std::sync::Mutex<Vec<tokio::time::Instant>>);

impl Source for Ends {
    fn id(&self) -> &'static str {
        "ends"
    }

    fn declares(&self) -> &'static [&'static str] {
        &["clock"]
    }

    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(async move {
            let first = {
                let mut starts = self.0.lock().expect("lock");
                starts.push(tokio::time::Instant::now());
                starts.len() == 1
            };
            if first {
                context.pause(Duration::from_secs(70)).await;
            }
            Err(sidegrid_sources::Stop::new("ended", "on purpose"))
        })
    }
}

#[tokio::test(start_paused = true)]
async fn a_run_that_went_well_starts_again_after_one_second() {
    let source = Arc::new(Ends(std::sync::Mutex::new(Vec::new())));
    let running = start(source.clone(), Arc::new(Recorder::new()));
    tokio::time::sleep(Duration::from_secs(150)).await;
    running.stop().await;
    let starts = source.0.lock().expect("lock").clone();
    let gaps: Vec<u64> = starts.windows(2).map(|w| (w[1] - w[0]).as_secs()).collect();
    // 70 s and 1 s of waiting; the short run that follows waits 5 s, then 30.
    assert_eq!(gaps[..3], [71, 5, 30]);
}
