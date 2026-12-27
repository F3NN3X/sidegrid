//! What all the decks have together: what the user wants, whether the app trusts us, and what is told of them.
use super::apps::Apps;
use super::decks::{Deck, KEY, decks_of, gone_of, is_same};
use super::pairing::Pairing;
use super::seal;
use super::shown::{Doing, NAMES, Shown};
use crate::connection::Secret;
use crate::reading::NOT_RUNNING;
use crate::{Context, Described, Reading, State};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard, PoisonError};
use tokio::sync::watch;

/// What there is to do. Without a key: nothing.
#[derive(Clone, Default)]
pub struct Want {
    pub key: Option<Secret>,
    pub decks: Vec<Deck>,
}

pub struct Desk<'a> {
    pub ctx: &'a Context,
    /// Told also when the user wants the same once more.
    pub want: watch::Sender<Want>,
    pub pairing: Pairing,
    pub apps: Apps,
    /// Where a test has its stand-in.
    pub port: Option<u16>,
    shown: Mutex<BTreeMap<String, Shown>>,
    /// How often the connection was saved when it was last looked at.
    saves: Mutex<Option<u64>>,
}

/// The code the app shows for this key.
fn code(key: &Secret) -> String {
    let code = seal::key(key).map(|key| seal::code(key.public_key().as_bytes()));
    code.unwrap_or_default()
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<'a> Desk<'a> {
    pub fn new(ctx: &'a Context, port: Option<u16>) -> Self {
        Self {
            ctx,
            want: watch::Sender::default(),
            pairing: Pairing::default(),
            apps: Apps::default(),
            port,
            shown: Mutex::default(),
            saves: Mutex::default(),
        }
    }

    pub fn deck(&self, id: &str) -> Option<Deck> {
        let want = self.want.borrow();
        want.decks.iter().find(|d| d.id == id).cloned()
    }

    /// Looks at the connection again, and has every deck hear of it.
    pub fn look(&self) {
        let saved = self.ctx.connections().into_iter().next();
        let want = saved.as_ref().map_or_else(Want::default, |saved| Want {
            key: saved
                .secrets
                .get(KEY)
                .filter(|k| seal::key(k).is_some())
                .cloned(),
            decks: decks_of(&saved.fields),
        });
        match &want.key {
            Some(_) => {
                let gone = saved.as_ref().map(|saved| gone_of(&saved.fields));
                self.apps.want(&want.decks, &gone.unwrap_or_default());
            }
            None => self.apps.forget(),
        }
        self.show_only(&want.decks);
        let decks = want.decks.clone();
        if want.key != self.want.borrow().key {
            self.pairing.is_other();
        }
        if want.key.is_none() || self.apps.is_known() {
            self.look_at_saves(saved.map(|saved| saved.saves), want.key.as_ref());
        }
        self.want.send_replace(want);
        for deck in &decks {
            self.tell(&deck.id);
        }
        self.tell_state();
    }

    /// Whoever saves it wants the app asked: that is what Pair does. When it was only started or switched on, a no still counts.
    fn look_at_saves(&self, saves: Option<u64>, key: Option<&Secret>) {
        let before = std::mem::replace(&mut *lock(&self.saves), saves);
        let Some(key) = key.filter(|_| saves != before) else {
            return;
        };
        if before.is_some() {
            self.apps.say_no(None);
        }
        if !self.apps.is_no(&code(key)) {
            self.pairing.want();
        }
    }

    /// The user said whether the app is to trust us with this key.
    pub fn answered(&self, key: &Secret, trusted: bool) {
        self.apps.say_no((!trusted).then(|| code(key)));
    }

    /// Has every deck let go of its keys and its link.
    pub fn leave(&self) {
        self.want.send_replace(Want::default());
    }

    /// Those with something to do: what is wanted, and what has to go. None before it is known which are ours.
    pub fn ids(&self) -> BTreeSet<String> {
        let want = self.want.borrow();
        if want.key.is_none() || !self.apps.is_known() {
            return BTreeSet::new();
        }
        let wanted = want.decks.iter().map(|d| d.id.clone());
        wanted.chain(self.apps.leaving()).collect()
    }

    /// Changes what is shown of a deck that is there, without telling it yet.
    pub fn change(&self, id: &str, change: impl FnOnce(&mut Shown)) {
        lock(&self.shown).get_mut(id).map(change);
    }

    /// How its link is doing from now on. Unless that is [`Doing::Ready`] there are no keys to show.
    pub fn doing(&self, id: &str, doing: Doing) {
        self.change(id, |shown| {
            if doing == Doing::Ready {
                shown.doing = doing;
            } else {
                *shown = Shown::new(doing);
            }
        });
        self.tell(id);
        self.tell_state();
    }

    /// Only these are shown from now on. The values of the others are empty.
    fn show_only(&self, decks: &[Deck]) {
        let mut shown = lock(&self.shown);
        let is_gone = |id: &&String| decks.iter().all(|d| d.id != **id);
        let gone: Vec<String> = shown.keys().filter(is_gone).cloned().collect();
        for id in &gone {
            shown.remove(id);
            let empty = NAMES.map(|(name, ..)| Reading::empty(format!("deck.{id}.{name}")));
            self.ctx.publish(empty.into());
        }
        for deck in decks {
            let old = self.deck(&deck.id);
            // Under another name it is another one in the app, so what is shown is of the old one.
            if old.is_none_or(|old| !is_same(&old.name, &deck.name)) {
                shown.insert(deck.id.clone(), Shown::new(Doing::Opening));
            }
        }
        let mut named = Vec::new();
        for deck in decks {
            named.extend(NAMES.iter().filter_map(|(name, label, kind)| {
                Some(Described {
                    name: format!("deck.{}.{name}", deck.id),
                    label: format!("{}: {label}", deck.name),
                    kind: (*kind)?,
                    unit: None,
                    suffix: None,
                })
            }));
        }
        self.ctx.describe(named);
    }

    /// Publishes a deck with its keys.
    pub fn tell(&self, id: &str) {
        let Some(deck) = self.deck(id) else { return };
        let Some(shown) = lock(&self.shown).get(id).cloned() else {
            return;
        };
        let of = |name: &str, value: Value| Reading::new(format!("deck.{id}.{name}"), value);
        let (page, pages) = shown.page.unzip();
        self.ctx.publish(vec![
            of("name", deck.name.as_str().into()),
            of("columns", deck.columns.into()),
            of("page", page.map(|p| p.saturating_add(1)).into()),
            of("pages", pages.into()),
            of("keys", shown.keys(&deck)),
        ]);
    }

    /// The list of the decks, to choose one from.
    fn list(&self) -> Reading {
        let shown = lock(&self.shown);
        let row = |deck: &Deck| {
            let state = match shown.get(&deck.id).map(|s| &s.doing) {
                Some(Doing::Ready) => "ready",
                Some(Doing::Absent) => "away",
                Some(Doing::Wrong(_)) => "wrong",
                _ => "waiting",
            };
            json!({ "id": deck.id, "name": deck.name, "columns": deck.columns, "rows": deck.rows, "state": state })
        };
        let decks = &self.want.borrow().decks;
        Reading::new("deck.decks", decks.iter().map(row).collect::<Vec<_>>())
    }

    /// Says how the whole of it is doing, in one sentence.
    pub fn tell_state(&self) {
        let (state, is_ready) = self.state();
        self.ctx
            .publish(vec![Reading::new("deck.connected", is_ready), self.list()]);
        self.ctx.state(state.clone());
        if let Some(saved) = self.ctx.connections().first() {
            self.ctx.connection(&saved.id, state);
        }
    }

    /// The same, and whether any key can be pressed. As long as one can, the source reads.
    fn state(&self) -> (State, bool) {
        let want = self.want.borrow();
        let ok = |say: Option<String>| State::Ok { note: say };
        let Some(key) = &want.key else {
            return (ok(None), false);
        };
        if want.decks.is_empty() {
            let say = "Add a deck, and it is there in the Stream Deck app.";
            return (ok(Some(say.into())), false);
        }
        let shown = lock(&self.shown);
        let is_ready = shown.values().any(|s| s.doing == Doing::Ready);
        let state = match self.trouble(&want.decks, &shown, key) {
            trouble if is_ready => ok(trouble.map(|(_, say)| say)),
            None => State::Waiting,
            Some((code, say)) => State::Stopped {
                code: code.into(),
                say,
            },
        };
        (state, is_ready)
    }

    /// What the user should know first.
    fn trouble(
        &self,
        decks: &[Deck],
        shown: &BTreeMap<String, Shown>,
        key: &Secret,
    ) -> Option<(&'static str, String)> {
        let has = |doing: &Doing| shown.values().any(|s| s.doing == *doing);
        if has(&Doing::Unknown) && self.pairing.is_asking() {
            let say = format!("Confirm the code {} in the Stream Deck app.", code(key));
            return Some(("pair", say));
        }
        if has(&Doing::Unknown) {
            let say = "The Stream Deck app doesn't trust Sidegrid. Press Pair to ask it again.";
            return Some(("pair", say.into()));
        }
        if has(&Doing::Absent) {
            return Some((NOT_RUNNING, "The Stream Deck app isn't running.".into()));
        }
        decks
            .iter()
            .find_map(|deck| match &shown.get(&deck.id)?.doing {
                Doing::Wrong(why) => Some(("deck", format!("{}: {why}", deck.name))),
                _ => None,
            })
    }
}
