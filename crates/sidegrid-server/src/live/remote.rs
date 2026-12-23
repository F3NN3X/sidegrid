//! What a remote hears on its connection: how the displays are, all of it each time any of it is something else, at most four times a second,
//! and with it the values it asked for, when it may read them.
//! Nothing waits in a line for one that reads slowly: what it gets next is how it is then.
use super::feed::{EVERY, SLOW, VERSION, event};
use super::{Connections, Ended, Reading};
use crate::agents::requests::All;
use crate::displays::Caller;
use crate::http::Writing;
use crate::stop::Stop;
use crate::values::Values;
use crate::values::pattern::Asked;
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::sync::{Notify, watch};
use tokio::time::{Instant, sleep_until};

/// What it is told of, and what says that it can be another one.
pub struct Heard {
    pub state: Box<dyn Fn() -> Value + Send>,
    pub logic: watch::Receiver<()>,
    /// Whether it may read values at this moment.
    pub reads: Box<dyn Fn() -> bool + Send>,
}

pub struct Remote {
    values: Arc<Values>,
    id: String,
    heard: Heard,
    /// Only how many there are is told.
    asks: watch::Receiver<All>,
    came: watch::Receiver<()>,
    moved: watch::Receiver<Option<u16>>,
    /// The port it came by.
    port: u16,
    /// Told when it asks for other values, may read them or not any more, and when it has to end.
    end: Arc<Notify>,
    writing: Arc<Writing>,
    stop: Stop,
    said: Option<Value>,
    has_news: bool,
    /// The values it asked for, what it has of them, and what says that one can be another.
    asked: Arc<Asked>,
    reading: Reading,
    slow: watch::Receiver<()>,
    fast: watch::Receiver<()>,
    has_values: bool,
    /// It has said its last.
    over: bool,
    /// When it was last looked how the displays are, and when it last said anything at all.
    looked: Instant,
    spoke: Instant,
}

impl Remote {
    /// None when there are too many.
    pub fn connect(
        values: &Arc<Values>,
        caller: Caller,
        heard: Heard,
        (writing, port): (Arc<Writing>, u16),
        stop: Stop,
    ) -> Option<Self> {
        let connections: &Connections = &values.connections;
        let (id, end) = connections.enter(Vec::new(), caller, false, true)?;
        let now = Instant::now();
        Some(Self {
            asks: values.asks.hear(),
            came: connections.came.subscribe(),
            moved: connections.moved.subscribe(),
            values: Arc::clone(values),
            id,
            heard,
            port,
            end,
            writing,
            stop,
            said: None,
            has_news: true,
            asked: Arc::default(),
            reading: Reading::default(),
            slow: values.slow.subscribe(),
            fast: values.fast.subscribe(),
            has_values: false,
            over: false,
            looked: now,
            spoke: now,
        })
    }

    fn last(&mut self, name: &str, data: &Value) -> Option<Vec<u8>> {
        self.over = true;
        let mut said = Vec::new();
        event(&mut said, name, data);
        Some(said)
    }

    /// The next thing to send. None when the server is to stop, or the connection has to end.
    pub async fn next(&mut self) -> Option<Vec<u8>> {
        loop {
            if self.over {
                return None;
            }
            if let Some(ended) = self.values.connections.ended(&self.id) {
                if ended == Ended::Replaced || self.writing.is_stuck() {
                    return None;
                }
                return self.last("pair", &json!({}));
            }
            let to = *self.moved.borrow_and_update();
            if let Some(to) = to.filter(|to| *to != self.port) {
                return self.last("moved", &json!({ "from": self.port, "to": to }));
            }
            let due = match (&self.said, self.has_news || self.has_values) {
                (None, _) => self.looked,
                (_, true) => self.looked + SLOW,
                (_, false) => self.spoke + EVERY,
            };
            let quiet = !self.has_news;
            let listens = !self.has_values && !self.asked.is_empty();
            // Their senders are held by the values and by what `state` holds, so none of them ends.
            tokio::select! {
                biased;
                () = self.stop.wait() => return None,
                () = self.end.notified() => { self.has_values = true; continue }
                _ = self.moved.changed() => continue,
                _ = self.heard.logic.changed(), if quiet => { self.has_news = true; continue }
                _ = self.asks.changed(), if quiet => { self.has_news = true; continue }
                _ = self.came.changed(), if quiet => { self.has_news = true; continue }
                _ = self.slow.changed(), if listens => { self.has_values = true; continue }
                _ = self.fast.changed(), if listens => { self.has_values = true; continue }
                () = sleep_until(due) => {}
            }
            tokio::select! {
                biased;
                () = self.stop.wait() => return None,
                () = self.end.notified() => { self.has_values = true; continue }
                () = self.writing.done() => {}
            }
            if let Some(said) = self.message() {
                self.spoke = Instant::now();
                return Some(said);
            }
        }
    }

    fn message(&mut self) -> Option<Vec<u8>> {
        let mut said = Vec::new();
        if self.said.is_none() {
            let open = json!({ "connection": self.id, "version": VERSION, "every": EVERY.as_millis() as u64 });
            event(&mut said, "open", &open);
        }
        // Whatever comes from here on is news again.
        self.looked = Instant::now();
        if std::mem::take(&mut self.has_news) {
            let state = (self.heard.state)();
            if self.said.as_ref() != Some(&state) {
                event(&mut said, "state", &state);
                self.said = Some(state);
            }
        }
        if std::mem::take(&mut self.has_values)
            && let Some(values) = self.values()
        {
            event(&mut said, "values", &values);
        }
        if said.is_empty() && self.spoke.elapsed() >= EVERY {
            said.extend_from_slice(b": still here\n\n");
        }
        (!said.is_empty()).then_some(said)
    }

    /// The values that are others now, and all of them when it has asked anew.
    fn values(&mut self) -> Option<Value> {
        let asked = self.values.connections.asked_by(&self.id);
        if !Arc::ptr_eq(&asked, &self.asked) {
            (self.asked, self.reading) = (asked, Reading::default());
        }
        let reads = (self.heard.reads)();
        self.reading.next(&self.values, &self.asked, reads)
    }
}

impl Drop for Remote {
    fn drop(&mut self) {
        self.values.connections.leave(&self.id);
    }
}
