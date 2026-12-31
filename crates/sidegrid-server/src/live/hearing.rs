//! What a display is told on its connection beside the values: its page, its screen, its alerts, its island and how bright it is. It is
//! said when it is another one than what was said last.
use super::feed::event;
use crate::agents::requests::All;
use crate::displays::may::May;
use crate::logic::told::Told;
use crate::values::message::{Listener, News};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::watch;

/// What `power` says of a display that shows nothing.
fn is_off(power: &Value) -> bool {
    power["brightness"].as_f64() == Some(0.0)
}

pub struct Hearing {
    told: watch::Receiver<Arc<Told>>,
    /// It sees nothing but what its screen names. The app sees everything, also when it asks for a display.
    is_shut_in: bool,
    /// What the agents ask. None: this isn't a display, or its page has no place for it.
    asks: Option<watch::Receiver<All>>,
    pub has_news: bool,
    /// What it was told it may see.
    may: Option<Arc<May>>,
    said: HashMap<&'static str, Value>,
    /// The values that are this display's own, as they were said.
    own: HashMap<&'static str, Value>,
}

impl Hearing {
    pub fn new(
        told: watch::Receiver<Arc<Told>>,
        is_shut_in: bool,
        asks: Option<watch::Receiver<All>>,
    ) -> Self {
        Self {
            told,
            is_shut_in,
            asks,
            has_news: false,
            may: None,
            said: HashMap::new(),
            own: HashMap::new(),
        }
    }

    /// Waits until there is something new. When nobody can tell any more, for ever.
    pub async fn news(&mut self) {
        if self.has_news {
            std::future::pending::<()>().await;
        }
        let asks = async {
            match &mut self.asks {
                Some(asks) => asks.changed().await.is_ok(),
                None => std::future::pending().await,
            }
        };
        let is_new = tokio::select! {
            told = self.told.changed() => told.is_ok(),
            is_new = asks => is_new,
        };
        if !is_new {
            std::future::pending::<()>().await;
        }
        self.has_news = true;
    }

    /// What it may see from now on, when that is something else than before.
    pub fn may(&mut self) -> Option<Arc<May>> {
        if !self.is_shut_in {
            return None;
        }
        let may = Arc::clone(&self.told.borrow().may);
        let is_same = self.may.as_ref().is_some_and(|own| Arc::ptr_eq(own, &may));
        self.may = Some(Arc::clone(&may));
        (!is_same).then_some(may)
    }

    /// What the agents ask, when it is something else than what was said last. Nothing, for a display that may not answer.
    fn asked(&mut self, to: &mut Vec<u8>, is_on: bool) {
        const NAME: &str = "asks";
        let Some(asks) = &mut self.asks else {
            return;
        };
        let may = is_on && self.told.borrow().display["answer"] == true;
        let all = asks.borrow_and_update().clone();
        let all = if may { all } else { All::default() };
        let shown: Value = all.iter().map(|asked| asked.shown()).collect();
        let before = self.said.get(NAME);
        if before.map_or(all.is_empty(), |before| *before == shown) {
            return;
        }
        let one = |asked: &crate::agents::requests::Asked| {
            let mut one = asked.shown();
            one["left"] = asked.left().into();
            one
        };
        let now: Vec<Value> = all.iter().map(|asked| one(asked)).collect();
        event(to, NAME, &json!({ "asks": now }));
        self.said.insert(NAME, shown);
    }

    /// Its display is dark. Never for the app that looks at one.
    pub fn is_dark(&self) -> bool {
        let told = self.told.borrow();
        let is_dark = |(name, data): &(_, Value)| *name == "power" && is_off(data);
        self.is_shut_in && told.events.iter().any(is_dark)
    }

    /// It was told last that it is dark, and it isn't any more.
    pub fn lights(&self) -> bool {
        self.is_shut_in && self.said.get("power").is_some_and(is_off) && !self.is_dark()
    }

    /// Writes what is new. `is_on`: an agent may be answered on a display at all.
    pub fn events(&mut self, to: &mut Vec<u8>, is_on: bool) {
        self.has_news = false;
        let told = Arc::clone(&self.told.borrow_and_update());
        for (name, data) in &told.events {
            if self.said.get(name) != Some(data) {
                event(to, name, &told.now(name, data));
                self.said.insert(name, data.clone());
            }
        }
        self.asked(to, is_on);
    }

    /// Puts the display's own values in with the others.
    pub fn own(&mut self, news: &mut News, listener: &Listener) {
        let told = Arc::clone(&self.told.borrow());
        self.own.retain(|name, _| listener.wants(name));
        for (name, value) in &told.own {
            if listener.wants(name) && self.own.get(name) != Some(value) {
                self.own.insert(name, value.clone());
                news.say(name, value.clone());
            }
        }
    }
}
