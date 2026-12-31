//! What one live connection says, and when: changes at most four times a second, meters at most twenty times, and otherwise that it is
//! still there. The next message is only made when the last one is on its way.
use super::{Ended, Hearing, Reading};
use crate::clock;
use crate::http::Writing;
use crate::stop::Stop;
use crate::store::{Hears, Kind, Name};
use crate::values::Values;
use crate::values::message::{Listener, News};
use crate::values::pattern::Asked;
use serde_json::{Value, json};
use sidegrid_sources::Host;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Notify, watch};
use tokio::time::{Instant, sleep_until};

/// The version of what is said.
pub(super) const VERSION: u32 = 1;
pub(super) const SLOW: Duration = Duration::from_millis(250);
const FAST: Duration = Duration::from_millis(50);
/// Both of them on a display that is dark. Under the time after which a graph takes the PC to have slept and asks for its history again
/// (`past.ts`, 10 s), and after which a block of a condition shows that nobody knows (`log.ts`, 5 s).
const DARK: Duration = Duration::from_secs(4);
/// It says something at least this often.
pub(super) const EVERY: Duration = Duration::from_secs(10);

pub struct Feed {
    values: Arc<Values>,
    id: String,
    listener: Listener,
    /// Told when it listens to something else, or has to end.
    new_names: Arc<Notify>,
    /// What the display it is for is told beside the values.
    display: Option<Hearing>,
    /// Which files are others now. Only for the app and for another PC that edits.
    files: Option<Hears>,
    /// Of another PC that edits: it is told the values in this way, and in no other.
    editor: Option<(Arc<Asked>, Reading)>,
    slow: watch::Receiver<()>,
    fast: watch::Receiver<()>,
    moved: watch::Receiver<Option<u16>>,
    /// The port it came by.
    port: u16,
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

/// The files that are others now, as `WireLive` has them. Another PC that edits hears of those it may read.
fn changed(to: &mut Vec<u8>, files: &mut Hears, is_editor: bool) {
    let one = |(name, version): (Name, Option<String>)| {
        let mut told = json!({ "kind": name.kind });
        for (key, value) in [
            ("id", Some(name.id)),
            ("file", Some(name.file)),
            ("version", version),
        ] {
            if let Some(value) = value.filter(|value| !value.is_empty()) {
                told[key] = value.into();
            }
        }
        told
    };
    if files.was_restored() {
        event(to, "restored", &json!({}));
    }
    let is_its = |kind: &str| Kind::named(kind).is_ok_and(Kind::is_for_editors);
    let all = files.changed().into_iter();
    let all = all.filter(|(name, _)| !is_editor || is_its(name.kind));
    let all: Vec<Value> = all.map(one).collect();
    if !all.is_empty() {
        event(to, "files", &json!({ "files": all }));
    }
}

impl Feed {
    /// Its page is on another device than this PC.
    pub fn set_far(&self) {
        self.values.connections.set_far(&self.id);
    }

    /// Its page came by https.
    pub fn set_secure(&self) {
        self.values.connections.set_secure(&self.id);
    }

    pub(super) fn new(
        values: Arc<Values>,
        id: String,
        new_names: Arc<Notify>,
        (display, files): (Option<Hearing>, Option<Hears>),
        (writing, port): (Arc<Writing>, u16),
        stop: Stop,
    ) -> Self {
        let now = Instant::now();
        Self {
            slow: values.slow.subscribe(),
            fast: values.fast.subscribe(),
            moved: values.connections.moved.subscribe(),
            values,
            id,
            listener: Listener::default(),
            new_names,
            display,
            files,
            editor: None,
            port,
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

    /// The same for another PC that edits.
    pub(super) fn of_editor(mut self) -> Self {
        self.editor = Some(Default::default());
        self
    }

    /// The values that another PC that edits has not heard yet. None for everybody else, and when there is nothing new.
    fn read_as_editor(&mut self) -> Option<Value> {
        let (asked, reading) = self.editor.as_mut()?;
        let now = self.values.connections.asked_by(&self.id);
        if !Arc::ptr_eq(&now, asked) {
            (*asked, *reading) = (now, Reading::default());
        }
        let mut told = reading.next(&self.values, asked, true)?;
        Some(json!({ "at": clock::millis(), "set": told["values"].take() }))
    }

    /// Its last word, when the server is at another port than the one it came by.
    fn elsewhere(&mut self) -> Option<Vec<u8>> {
        let to = (*self.moved.borrow_and_update()).filter(|to| *to != self.port)?;
        self.over = true;
        let mut said = Vec::new();
        event(&mut said, "moved", &json!({ "from": self.port, "to": to }));
        Some(said)
    }

    /// The next thing to send, when there is one. None when the server is to stop, or the connection has to end.
    pub async fn next(&mut self) -> Option<Vec<u8>> {
        if !self.opened {
            self.opened = true;
            // It can have come there since, or while the server went.
            return Some(self.elsewhere().unwrap_or_else(|| self.open()));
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
            let has_files = self.files.as_ref().is_some_and(|f| f.has_news);
            if has_files || self.display.as_ref().is_some_and(|d| d.has_news) {
                due = Instant::now();
            }
            if self.has_slow {
                due = due.min(self.said_slow + self.pace(SLOW));
            }
            if self.has_fast {
                due = due.min(self.said_fast + self.pace(FAST));
            }
            let (stop, is_fast) = (self.stop.clone(), self.listener.is_fast());
            // The sender of the two is held by the values, so neither ends.
            let display = async {
                match &mut self.display {
                    Some(display) => display.news().await,
                    None => std::future::pending().await,
                }
            };
            let files = async {
                match &mut self.files {
                    Some(files) => files.news().await,
                    None => std::future::pending().await,
                }
            };
            tokio::select! {
                biased;
                () = stop.wait() => return None,
                () = self.new_names.notified() => {
                    if self.values.connections.reloads(&self.id) {
                        let mut said = Vec::new();
                        event(&mut said, "reload", &json!({}));
                        // It can have asked for other names too.
                        self.new_names.notify_one();
                        return Some(said);
                    }
                    if let Some(title) = self.values.connections.named(&self.id) {
                        let mut said = Vec::new();
                        event(&mut said, "name", &json!({ "title": title }));
                        self.new_names.notify_one();
                        return Some(said);
                    }
                    if let Some(say) = self.values.connections.has_failed(&self.id) {
                        let mut said = Vec::new();
                        event(&mut said, "failed", &json!({ "say": say }));
                        self.new_names.notify_one();
                        return Some(said);
                    }
                    if self.editor.is_none() {
                        let asked = self.values.connections.asked_by(&self.id);
                        let listener = &mut self.listener;
                        self.values.look(|held, _, _| listener.ask(held, asked));
                    }
                    self.has_slow = true;
                    continue;
                }
                _ = self.moved.changed() => {
                    // The sender is held by the values, so this only comes with news.
                    match self.elsewhere() {
                        Some(said) => return Some(said),
                        None => continue,
                    }
                }
                () = display => continue,
                () = files => continue,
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
            // What lights a display has the values of now in it, however short ago they were said.
            let lights = self.display.as_ref().is_some_and(Hearing::lights);
            let slow = lights || (self.has_slow && now >= self.said_slow + self.pace(SLOW));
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

    /// The time between two messages that are `lit` apart on a display that can be seen. Looked up each time: it can have been lit
    /// while something was waited for.
    fn pace(&self, lit: Duration) -> Duration {
        let is_dark = self.display.as_ref().is_some_and(Hearing::is_dark);
        if is_dark { DARK } else { lit }
    }

    fn open(&mut self) -> Vec<u8> {
        let open =
            json!({ "connection": self.id, "version": VERSION, "every": EVERY.as_millis() as u64 });
        if self.editor.is_some() {
            let mut said = Vec::new();
            event(&mut said, "open", &open);
            let values = self.read_as_editor();
            let mut values = values.unwrap_or_else(|| json!({ "at": clock::millis(), "set": {} }));
            values["full"] = true.into();
            event(&mut said, "values", &values);
            return said;
        }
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
        if self.editor.is_some() {
            let mut said = Vec::new();
            if let Some(files) = self.files.as_mut().filter(|files| files.has_news) {
                changed(&mut said, files, true);
            }
            let values = slow.then(|| self.read_as_editor()).flatten();
            let still = || heartbeat.then(|| json!({ "at": clock::millis() }));
            if let Some(values) = values.or_else(still) {
                event(&mut said, "values", &values);
            }
            return (!said.is_empty()).then_some(said);
        }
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
        if let Some(files) = self.files.as_mut().filter(|files| files.has_news) {
            changed(&mut said, files, false);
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
