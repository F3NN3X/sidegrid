//! What a display is told on its connection beside the values: its page, its screen, its alerts, its island and how bright it is. It is
//! said when it is another one than what was said last.
use super::feed::event;
use crate::displays::may::May;
use crate::logic::told::Told;
use crate::values::message::{Listener, News};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::watch;

pub struct Hearing {
    told: watch::Receiver<Arc<Told>>,
    /// It sees nothing but what its screen names. The app sees everything, also when it asks for a display.
    is_shut_in: bool,
    pub has_news: bool,
    /// What it was told it may see.
    may: Option<Arc<May>>,
    said: HashMap<&'static str, Value>,
    /// The values that are this display's own, as they were said.
    own: HashMap<&'static str, Value>,
}

impl Hearing {
    pub fn new(told: watch::Receiver<Arc<Told>>, is_shut_in: bool) -> Self {
        Self {
            told,
            is_shut_in,
            has_news: false,
            may: None,
            said: HashMap::new(),
            own: HashMap::new(),
        }
    }

    /// Waits until there is something new. When nobody can tell any more, for ever.
    pub async fn news(&mut self) {
        if self.has_news || self.told.changed().await.is_err() {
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

    /// Writes what is new.
    pub fn events(&mut self, to: &mut Vec<u8>) {
        self.has_news = false;
        let told = Arc::clone(&self.told.borrow_and_update());
        for (name, data) in &told.events {
            if self.said.get(name) != Some(data) {
                event(to, name, &told.now(name, data));
                self.said.insert(name, data.clone());
            }
        }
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
