//! What one live connection says, and when: changes at most four times a second, meters at most twenty times, and otherwise that it is
//! still there. The next message is only made when the last one is on its way.
use super::{Ended, Hearing};
use crate::http::Writing;
use crate::stop::Stop;
use crate::values::Values;
use crate::values::message::{Listener, News};
use serde_json::{Value, json};
use sidegrid_sources::Host;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Notify, watch};
use tokio::time::{Instant, sleep_until};

/// The version of what is said.
const VERSION: u32 = 1;
const SLOW: Duration = Duration::from_millis(250);
const FAST: Duration = Duration::from_millis(50);
/// It says something at least this often.
const EVERY: Duration = Duration::from_secs(10);

pub struct Feed {
    values: Arc<Values>,
    id: String,
    listener: Listener,
    /// Told when it listens to something else, or has to end.
    new_names: Arc<Notify>,
    /// What the display it is for is told beside the values.
    display: Option<Hearing>,
    slow: watch::Receiver<()>,
    fast: watch::Receiver<()>,
    writing: Arc<Writing>,
    stop: Stop,
    opened: bool,
    /// It has said its last.
    over: bool,
    /// Whether there is something to say on each lane, and when each last spoke.
    has_slow: bool,
    has_fast: bool,
    said_slow: Instant,
    said_fast: Instant,
    /// When it last said anything at all.
    spoke: Instant,
}

pub(super) fn event(to: &mut Vec<u8>, name: &str, data: &Value) {
    to.extend_from_slice(format!("event: {name}\ndata: ").as_bytes());
    let _ = serde_json::to_writer(&mut *to, data);
    to.extend_from_slice(b"\n\n");
}

fn events(to: &mut Vec<u8>, news: &mut News) {
    for (name, data) in [("values", news.values()), ("sources", news.states())] {
        data.iter().for_each(|data| event(to, name, data));
    }
}

impl Feed {
    pub(super) fn new(
        values: Arc<Values>,
        id: String,
        new_names: Arc<Notify>,
        display: Option<Hearing>,
        writing: Arc<Writing>,
        stop: Stop,
    ) -> Self {
        let now = Instant::now();
        Self {
            slow: values.slow.subscribe(),
            fast: values.fast.subscribe(),
            values,
            id,
            listener: Listener::default(),
            new_names,
            display,
            writing,
            stop,
            opened: false,
            over: false,
            has_slow: false,
            has_fast: false,
            said_slow: now,
            said_fast: now,
            spoke: now,
        }
    }

    /// The next thing to send, when there is one. None when the server is to stop, or the connection has to end.
    pub async fn next(&mut self) -> Option<Vec<u8>> {
        if !self.opened {
            self.opened = true;
            return Some(self.open());
        }
        loop {
            if self.over {
                return None;
            }
            if let Some(ended) = self.values.connections.ended(&self.id) {
                self.over = true;
                if ended == Ended::Replaced || self.writing.is_stuck() {
                    return None;
                }
                let mut said = Vec::new();
                event(&mut said, "pair", &json!({}));
                return Some(said);
            }
            let heartbeat = self.spoke + EVERY;
            let mut due = heartbeat;
            if self.display.as_ref().is_some_and(|d| d.has_news) {
                due = Instant::now();
            }
            if self.has_slow {
                due = due.min(self.said_slow + SLOW);
            }
            if self.has_fast {
                due = due.min(self.said_fast + FAST);
            }
            let (stop, is_fast) = (self.stop.clone(), self.listener.is_fast());
            // The sender of the two is held by the values, so neither ends.
            let display = async {
                match &mut self.display {
                    Some(display) => display.news().await,
                    None => std::future::pending().await,
                }
            };
            tokio::select! {
                biased;
                () = stop.wait() => return None,
                () = self.new_names.notified() => {
                    let asked = self.values.connections.asked_by(&self.id);
                    let listener = &mut self.listener;
                    self.values.look(|held, _, _| listener.ask(held, asked));
                    self.has_slow = true;
                    continue;
                }
                () = display => continue,
                _ = self.slow.changed(), if !self.has_slow => {
                    self.has_slow = true;
                    continue;
                }
                _ = self.fast.changed(), if !self.has_slow || (is_fast && !self.has_fast) => {
                    // Who asks for all there are hears of the meters too, as often as of the rest.
                    self.has_slow = true;
                    self.has_fast = is_fast;
                    continue;
                }
                () = sleep_until(due) => {}
            }
            // What changes meanwhile goes into the same message.
            tokio::select! {
                () = stop.wait() => return None,
                () = self.writing.done() => {}
                () = self.new_names.notified() => {
                    self.new_names.notify_one();
                    if self.values.connections.ended(&self.id).is_some() {
                        continue;
                    }
                    self.writing.done().await;
                }
            }
            let now = Instant::now();
            let slow = self.has_slow && now >= self.said_slow + SLOW;
            let message = self.message(slow, now >= heartbeat);
            self.said_fast = now;
            self.has_fast = false;
            if slow {
                self.said_slow = now;
                self.has_slow = false;
            }
            if message.is_some() {
                self.spoke = now;
                return message;
            }
        }
    }

    fn open(&mut self) -> Vec<u8> {
        let open =
            json!({ "connection": self.id, "version": VERSION, "every": EVERY.as_millis() as u64 });
        let asked = self.values.connections.asked_by(&self.id);
        let listener = &mut self.listener;
        let may = self.display.as_mut().and_then(Hearing::may);
        let mut news = self.values.look(|held, at, now| {
            listener.ask(held, asked);
            if let Some(may) = may {
                listener.only(held, may);
            }
            listener.all(held, at, now)
        });
        let is_on = self.values.setting("safety.agents") == Some(Value::Bool(true));
        let mut said = Vec::new();
        event(&mut said, "open", &open);
        if let Some(display) = &mut self.display {
            display.events(&mut said, is_on);
            display.own(&mut news, &self.listener);
        }
        events(&mut said, &mut news);
        said
    }

    fn message(&mut self, slow: bool, heartbeat: bool) -> Option<Vec<u8>> {
        let (values, listener) = (&self.values, &mut self.listener);
        let may = self.display.as_mut().and_then(Hearing::may);
        let mut news = values.look(|held, at, now| {
            if let Some(may) = may {
                listener.only(held, may);
            }
            listener.next(held, !slow, at, now)
        });
        let is_on = self.values.setting("safety.agents") == Some(Value::Bool(true));
        let mut said = Vec::new();
        if let Some(display) = &mut self.display {
            display.events(&mut said, is_on);
            display.own(&mut news, &self.listener);
        }
        events(&mut said, &mut news);
        if said.is_empty() && heartbeat {
            event(&mut said, "values", &json!({ "at": news.at }));
        }
        (!said.is_empty()).then_some(said)
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.values.connections.leave(&self.id);
        self.values.gone(&self.id);
    }
}
