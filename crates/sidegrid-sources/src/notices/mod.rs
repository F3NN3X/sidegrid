//! Windows' notifications, of the apps that a person has chosen, or of every one. It is off until `notices.apps` has something in it or
//! `notices.every` is on, asks only for Windows' status until then, and asks for nothing by itself: when Windows has not allowed it, it says so and waits. What a
//! notification says is handed to the host and never logged. The ones that were there before it started are not handed over.
#[cfg(test)]
mod tests;

use crate::blocking::Calls;
use crate::host::{Context, Run, Source};
use crate::reading::{Notice, State};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;

/// While nothing is chosen, or Windows has not allowed it, it looks again after this.
const AGAIN: Duration = Duration::from_secs(5);
/// Without Windows' event, the list is looked at this often; with it, only now and then, in case one was missed.
const POLL: Duration = Duration::from_secs(2);
const SAFETY: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Allowed,
    /// Windows has said no, or has not been asked, which it is not by this source.
    NotAllowed,
}

/// Whose notifications are read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Apps {
    /// Also of those that are installed later.
    Every,
    /// As they are written in the settings, lowercase.
    These(Vec<String>),
}

impl Apps {
    fn is_none(&self) -> bool {
        matches!(self, Self::These(all) if all.is_empty())
    }

    pub fn has(&self, app: &str) -> bool {
        match self {
            Self::Every => true,
            Self::These(all) => all.contains(&app.to_lowercase()),
        }
    }
}

/// Windows' own listener.
pub trait Listener: Send + Sync + 'static {
    fn access(&self) -> Access;
    /// Registers for Windows' event of a change, which calls `wake`. False when that does not work for this program. Never two
    /// registrations at once.
    fn watch(&self, wake: Box<dyn Fn() + Send + Sync>) -> bool;
    /// Takes the event off.
    fn unwatch(&self);
    /// The notifications that are there now, and what they say only of the apps given; None when Windows cannot say.
    fn list(&self, apps: &Apps) -> Option<Vec<Notice>>;
}

#[cfg(windows)]
pub type System = crate::win::notices::System;
/// Where there is no Windows, there are no notifications.
#[cfg(not(windows))]
#[derive(Default)]
pub struct System;
#[cfg(not(windows))]
impl Listener for System {
    fn access(&self) -> Access {
        Access::NotAllowed
    }
    fn watch(&self, _wake: Box<dyn Fn() + Send + Sync>) -> bool {
        false
    }
    fn unwatch(&self) {}
    fn list(&self, _apps: &Apps) -> Option<Vec<Notice>> {
        None
    }
}

pub struct Notices<L: Listener = System> {
    listener: Arc<L>,
    calls: Calls,
}

impl Default for Notices {
    fn default() -> Self {
        Self::on(System::default())
    }
}

impl<L: Listener> Notices<L> {
    pub fn on(listener: L) -> Self {
        Self {
            listener: Arc::new(listener),
            calls: Calls::default(),
        }
    }

    async fn ask<T: Send + 'static>(
        &self,
        call: impl FnOnce(&L) -> T + Send + 'static,
    ) -> Option<T> {
        self.calls.ask(&self.listener, call).await
    }
}

/// The apps that were chosen; none when nothing is.
fn chosen(context: &Context) -> Apps {
    if context.setting("notices.every").and_then(|v| v.as_bool()) == Some(true) {
        return Apps::Every;
    }
    let apps = context
        .setting("notices.apps")
        .and_then(|v| v.as_array().cloned())
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_lowercase))
        .filter(|a| !a.is_empty())
        .collect();
    Apps::These(apps)
}

/// What it has done, so that it can be undone: also when the source is stopped in the middle of a wait, which drops this.
struct Held<'a, L: Listener> {
    context: &'a Context,
    listener: Arc<L>,
    /// The ids there were; None until a list has been read, which is only to know what was there before.
    known: Option<HashSet<String>>,
    /// What was handed over, with the app it was of.
    handed: HashMap<String, String>,
    /// Windows' event was asked for, and may be registered, also when the answer never came. Until `unwatch` has run.
    asked: bool,
    /// It is registered, so there is no need to look often.
    event: bool,
}

impl<L: Listener> Drop for Held<'_, L> {
    fn drop(&mut self) {
        if self.asked {
            let listener = self.listener.clone();
            // Where it may wait, and not waited for.
            tokio::task::spawn_blocking(move || listener.unwatch());
        }
        for id in self.handed.keys() {
            self.context.notice_gone(id);
        }
    }
}

impl<L: Listener> Notices<L> {
    /// Takes everything back: the event off, and what was handed over said to be gone.
    async fn let_go(&self, held: &mut Held<'_, L>) {
        held.event = false;
        if held.asked && self.ask(|l| l.unwatch()).await.is_some() {
            held.asked = false;
        }
        for (id, _) in held.handed.drain() {
            held.context.notice_gone(&id);
        }
        held.known = None;
    }
}

impl<L: Listener> Source for Notices<L> {
    fn id(&self) -> &'static str {
        "notices"
    }

    fn declares(&self) -> &'static [&'static str] {
        &[]
    }

    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(async move {
            let woken = Arc::new(Notify::new());
            let mut held = Held {
                context,
                listener: self.listener.clone(),
                known: None,
                handed: HashMap::new(),
                asked: false,
                event: false,
            };
            let mut said: Option<State> = None;
            loop {
                let apps = chosen(context);
                // Whether Windows allows it is asked at each look; nothing is asked while nothing is chosen.
                let access = if apps.is_none() {
                    None
                } else {
                    self.ask(|l| l.access()).await
                };
                let state = match (apps.is_none(), access) {
                    (true, _) => Some(State::Ok {
                        note: Some("Off until apps are chosen.".into()),
                    }),
                    (false, Some(Access::Allowed)) => None,
                    (false, Some(Access::NotAllowed)) => Some(State::Stopped {
                        code: "not-allowed".into(),
                        say: "Windows has not allowed Sidegrid to read notifications. Allow it in Windows' settings, under Privacy and Notifications.".into(),
                    }),
                    // A call that has not come back: nothing is said of the access, and nothing is read.
                    (false, None) => Some(State::Waiting),
                };
                if let Some(state) = state {
                    // A call that has not come back leaves what was handed over as it is; anything else lets it go.
                    if !(access.is_none() && !apps.is_none()) {
                        self.let_go(&mut held).await;
                    }
                    if said.as_ref() != Some(&state) {
                        context.state(state.clone());
                        said = Some(state);
                    }
                    if !context.pause(AGAIN).await {
                        return Ok(());
                    }
                    continue;
                }
                if !held.event {
                    held.asked = true;
                    let wake = woken.clone();
                    held.event = self
                        .ask(move |l| l.watch(Box::new(move || wake.notify_one())))
                        .await
                        == Some(true);
                }
                let ok = State::Ok { note: None };
                if said.as_ref() != Some(&ok) {
                    context.state(ok.clone());
                    said = Some(ok);
                }
                let wanted = apps.clone();
                if let Some(Some(list)) = self.ask(move |l| l.list(&wanted)).await {
                    let there: HashSet<&str> = list.iter().map(|n| n.id.as_str()).collect();
                    match &held.known {
                        // The first list that is read only says what was there before: none of it is handed over.
                        None => {}
                        Some(known) => {
                            for n in list.iter().filter(|n| !known.contains(&n.id)) {
                                if apps.has(&n.app) {
                                    held.handed.insert(n.id.clone(), n.app.to_lowercase());
                                    context.notice(n.clone());
                                }
                            }
                        }
                    }
                    // What went, and what is of an app that is no longer chosen, is said to be gone.
                    let gone: Vec<String> = held
                        .handed
                        .iter()
                        .filter(|(id, app)| !there.contains(id.as_str()) || !apps.has(app))
                        .map(|(id, _)| id.clone())
                        .collect();
                    for id in gone {
                        held.handed.remove(&id);
                        context.notice_gone(&id);
                    }
                    held.known = Some(list.into_iter().map(|n| n.id).collect());
                }
                tokio::select! {
                    () = woken.notified() => {}
                    on = context.pause(if held.event { SAFETY } else { POLL }) => {
                        if !on {
                            return Ok(());
                        }
                    }
                }
            }
        })
    }
}
