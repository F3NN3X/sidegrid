//! Scenes that begin by themselves as long as something holds, and go back once that is over: only when, and never what is done then. Whoever
//! presses a scene has the last word: until what it waits for was over once, it doesn't begin again, and it doesn't go back by itself.
use super::{By, Job, begin, end_of};
use crate::displays::Caller;
use crate::http::Shared;
use crate::logic::{Start, View, can_decide};
use crate::store::Store;
use crate::values::Stands;
use crate::values::known::Known;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sidegrid_formats::types::{Condition, Scene, SceneStep};
use sidegrid_logic::{Values, holds, names_in};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::time::sleep_until;

const FILE: &str = "scenes-by-themselves.json";
/// How long it has to hold, or to be over, when the scene says nothing. In seconds.
const USUAL: f64 = 3.0;
/// From one time a scene begins by itself to the next, at least.
const APART: Duration = Duration::from_secs(30);
/// A value that nobody knows any more, as of a program that was closed, isn't over at once.
const UNKNOWN: Duration = Duration::from_secs(60);
/// One that still runs, or goes back, is looked at again after this.
const SOON: Duration = Duration::from_millis(500);
/// What can't go back yet, as while a program is just starting, is tried again after this, and for so long.
const AGAIN: Duration = Duration::from_secs(15);
const MOST: Duration = Duration::from_secs(600);
/// What is known of a scene that was deleted, or begins by itself no longer, is kept for so long: it can be put back.
const KEPT: Duration = Duration::from_secs(3600);
/// Values that change are looked at this often at most.
const BETWEEN: Duration = Duration::from_millis(100);

/// Where a scene is between two times that what it waits for holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Stand {
    /// It begins once that holds.
    #[default]
    Ready,
    /// It began by itself, and goes back once that is over.
    Follows,
    /// Nothing is to be done until that was over once.
    Spent,
}

/// One that can begin by itself.
#[derive(Debug, Default)]
struct One {
    /// What it is made of, but for its name. None: there is no such scene now, and `since` is when that was seen.
    of: Option<(Condition, Vec<SceneStep>)>,
    lasts: Duration,
    goes_back: bool,
    stand: Stand,
    /// It was made or changed since it was last ready, and hasn't run: it is ready once that is seen not to hold.
    is_new: bool,
    /// Since when it could be another one.
    since: Option<Instant>,
    /// Whether that held at the last look.
    was_on: bool,
    began: Option<Instant>,
    /// The values that were known when that held last. Only one of these can be lost.
    known: BTreeSet<String>,
    /// It is just going back.
    goes: bool,
    /// It couldn't all go back: since when, and when it is tried again.
    again: Option<(Instant, Instant)>,
}

/// What the scenes are at.
#[derive(Default)]
pub(super) struct Open {
    /// Those that run, or go back.
    pub runs: HashSet<String>,
    /// Those that changed something that can still go back.
    pub can: HashSet<String>,
}

/// What somebody did with a scene.
#[derive(Clone, Copy)]
pub(super) enum Touch {
    Run,
    Stop,
    Back,
}

#[derive(Debug, PartialEq)]
enum Do {
    Begin(String),
    Back(String),
}

/// What is known from before this start.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Noted {
    stands: BTreeMap<String, Stand>,
    /// Those that somebody ran, and that didn't go back since: what they changed is theirs.
    theirs: BTreeSet<String>,
    /// The values that each waits for and that were known.
    known: BTreeMap<String, BTreeSet<String>>,
}

#[derive(Default)]
pub(super) struct Itself {
    all: BTreeMap<String, One>,
    noted: Noted,
    /// The scenes were read once, so another one is a new one.
    is_read: bool,
}

impl Itself {
    pub fn remember(&mut self, store: &Store) {
        let found = store.own_file(FILE).ok().flatten().unwrap_or_default();
        self.noted = serde_json::from_slice(&found).unwrap_or_default();
    }

    /// The scenes there are now. One that is new or another one doesn't begin at once: somebody can be just making it.
    pub fn set(&mut self, scenes: &[Scene]) {
        let mut old = std::mem::take(&mut self.all);
        let is_known = |id: &str| scenes.iter().any(|scene| *scene.id == *id);
        self.noted.theirs.retain(|id| is_known(id));
        for scene in scenes {
            let Some(when) = scene.when.clone().filter(can_decide) else {
                continue;
            };
            let id = scene.id.to_string();
            let of = Some((when, scene.steps.clone()));
            let mut one = old.remove(&id).unwrap_or_default();
            if one.of != of {
                let noted = self.noted.stands.get(&id).copied();
                one.is_new |= self.is_read && one.stand == Stand::Ready;
                one.stand = match (self.is_read, one.stand) {
                    (false, _) => noted.unwrap_or_default(),
                    (true, Stand::Follows) => Stand::Follows,
                    (true, _) => Stand::Spent,
                };
                if !self.is_read {
                    one.known = self.noted.known.get(&id).cloned().unwrap_or_default();
                }
                (one.of, one.since) = (of, None);
            }
            one.lasts = Duration::from_secs_f64(scene.for_.unwrap_or(USUAL).max(0.0));
            one.goes_back = scene.back == Some(true);
            self.all.insert(id, one);
        }
        // One that ran and is put back is no new one: it still waits until what it waits for is over.
        for (id, mut one) in old {
            if one.stand != Stand::Ready && !one.is_new {
                if one.of.take().is_some() {
                    one.since = None;
                }
                self.all.insert(id, one);
            }
        }
        self.is_read = true;
    }

    /// Somebody ran this scene themselves, or had it stop or go back.
    pub fn touched(&mut self, id: &str, how: Touch) {
        match how {
            Touch::Run => _ = self.noted.theirs.insert(id.into()),
            Touch::Back => _ = self.noted.theirs.remove(id),
            Touch::Stop => {}
        }
        if let Some(one) = self.all.get_mut(id) {
            (one.stand, one.since, one.is_new) = (Stand::Spent, None, false);
            (one.goes, one.again) = (false, None);
        }
    }

    /// It couldn't begin, as it was just going back: it is to be tried again.
    fn didnt_begin(&mut self, id: &str, now: Instant) {
        if let Some(one) = self.all.get_mut(id) {
            // What still waits to go back does so if it doesn't come to begin.
            one.stand = match one.again {
                Some(_) => Stand::Follows,
                None => Stand::Ready,
            };
            one.since = now.checked_sub(one.lasts);
            one.began = None;
        }
    }

    /// It has begun, so what still waited to go back is its own again.
    fn did_begin(&mut self, id: &str) {
        if let Some(one) = self.all.get_mut(id) {
            one.again = None;
        }
    }

    /// It went back. `is_all`: nothing is left that could still go back by itself.
    fn went_back(&mut self, id: &str, is_all: bool, now: Instant) {
        let one = self.all.get_mut(id).filter(|one| one.goes);
        let Some(one) = one else { return };
        one.goes = false;
        let first = one.again.map_or(now, |(first, _)| first);
        if is_all || now >= first + MOST {
            (one.stand, one.since, one.again) = (Stand::Ready, None, None);
        } else {
            one.again = Some((first, now + AGAIN));
        }
    }

    fn names(&self) -> BTreeSet<String> {
        let all = self.all.values().filter_map(|one| one.of.as_ref());
        all.flat_map(|(when, _)| names_in(when)).collect()
    }

    /// What is to be done now, and when to look again.
    fn look(
        &mut self,
        now: Instant,
        known: &dyn Values,
        open: &Open,
    ) -> (Vec<Do>, Option<Instant>) {
        let (mut all, mut next) = (Vec::new(), Vec::new());
        self.noted
            .theirs
            .retain(|id| open.can.contains(id) || open.runs.contains(id));
        self.all.retain(|_, one| {
            one.of.is_some() || now.duration_since(*one.since.get_or_insert(now)) < KEPT
        });
        for (id, one) in &mut self.all {
            let Some((when, _)) = &one.of else { continue };
            if one.goes {
                continue;
            }
            let is_on = holds(when, known, None);
            let is_known = |name: &String| known.get(name).is_some_and(|value| !value.is_null());
            if is_on != one.was_on {
                (one.was_on, one.since) = (is_on, None);
            }
            if one.is_new && !is_on && names_in(when).iter().all(is_known) {
                (one.stand, one.since, one.is_new) = (Stand::Ready, None, false);
            }
            // It holds before all of it is back, so it is done anew. Until it is, that still waits to go back.
            let is_anew = is_on && one.again.is_some();
            // Whether it is to stay where it is.
            if !is_anew && is_on != (one.stand == Stand::Ready) {
                one.since = None;
                if is_on {
                    one.known = names_in(when).into_iter().filter(is_known).collect();
                }
                continue;
            }
            let since = *one.since.get_or_insert(now);
            let mut at = since + one.lasts;
            if is_on {
                at = at.max(one.began.map_or(at, |began| began + APART));
            } else if let Some((_, again)) = one.again {
                at = again;
            } else {
                // One that never was known, as of a program that isn't used, isn't waited for.
                let mut names = names_in(when).into_iter();
                let was = |name: &String| one.known.is_empty() || one.known.contains(name);
                if names.any(|name| was(&name) && !is_known(&name)) {
                    at = at.max(since + UNKNOWN);
                }
            }
            if now < at {
                next.push(at);
                continue;
            }
            if is_on && open.runs.contains(id) {
                next.push(now + SOON);
                continue;
            }
            one.since = None;
            if is_on {
                one.began = Some(now);
                one.known = names_in(when).into_iter().filter(is_known).collect();
                let follows = one.goes_back && !self.noted.theirs.contains(id);
                one.stand = if follows {
                    Stand::Follows
                } else {
                    Stand::Spent
                };
                all.push(Do::Begin(id.clone()));
            } else if one.stand == Stand::Follows && one.goes_back {
                // It isn't over until all of it is back.
                one.goes = true;
                all.push(Do::Back(id.clone()));
            } else {
                (one.stand, one.again, one.is_new) = (Stand::Ready, None, false);
            }
        }
        (all, next.into_iter().min())
    }

    /// What is to be known after another start.
    fn note(&mut self) -> Value {
        let all = self.all.iter().filter(|(_, one)| one.of.is_some());
        let stands = all.clone().filter(|(_, one)| one.stand != Stand::Ready);
        self.noted.stands = stands.map(|(id, one)| (id.clone(), one.stand)).collect();
        let known = all.filter(|(_, one)| !one.known.is_empty());
        self.noted.known = known
            .map(|(id, one)| (id.clone(), one.known.clone()))
            .collect();
        json!(self.noted)
    }
}

/// Has them begin and go back, as long as Sidegrid runs.
pub async fn follow(shared: Arc<Shared>) {
    let mut known = Known::of(Stands::Scenes);
    let mut start = Some(Start::new(Instant::now()));
    let (mut slow, mut fast) = (
        shared.values.slow.subscribe(),
        shared.values.fast.subscribe(),
    );
    let mut news = shared.scenes.news.subscribe();
    let mut written = Value::Null;
    loop {
        let (did, note, next, has_names) = {
            let mut itself = shared.scenes.itself();
            let names = itself.names();
            known.read(names.iter().cloned().collect(), &shared.values);
            known.look(&shared.values);
            let now = Instant::now();
            let waits = start.as_mut();
            let waits = waits.and_then(|start| start.waits(&names, &known, &shared.values, now));
            if waits.is_none() {
                start = None;
            }
            let (did, next) = match waits {
                Some(until) => (Vec::new(), Some(until)),
                None => itself.look(
                    now,
                    &View {
                        known: &known,
                        own: BTreeMap::new(),
                    },
                    &shared.scenes.open(),
                ),
            };
            (did, itself.note(), next, !names.is_empty())
        };
        if note != written {
            // Before anything is done: it can end in the middle of it.
            let (store, bytes) = (Arc::clone(&shared.store), note.to_string());
            let write = move || store.write_own_file(FILE, bytes.as_bytes()).is_ok();
            if tokio::task::spawn_blocking(write).await.unwrap_or(false) {
                written = note;
            }
        }
        for one in did {
            match one {
                Do::Begin(id) => begins(&shared, &id),
                Do::Back(id) => _ = tokio::spawn(ends(Arc::clone(&shared), id)),
            }
        }
        // Many come at once.
        tokio::time::sleep(BETWEEN).await;
        let later = async {
            match next {
                Some(at) => sleep_until(at.into()).await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            () = shared.stop.wait() => return,
            _ = slow.changed() => {}
            _ = fast.changed(), if has_names => {}
            _ = news.changed() => {}
            () = later => {}
        }
    }
}

fn by() -> By {
    By {
        caller: Caller::App,
        on: None,
        // Whoever made it chose that it begins.
        confirmed: true,
        itself: true,
    }
}

fn begins(shared: &Arc<Shared>, id: &str) {
    let Some(scene) = shared.scenes.scene(id) else {
        return;
    };
    if begin(shared, by(), scene, Job::Run).is_ok() {
        shared.scenes.itself().did_begin(id);
    } else {
        shared.scenes.itself().didnt_begin(id, Instant::now());
        shared.scenes.news.send_replace(());
    }
}

/// Goes back. When it hasn't come to its end yet, what is left of it is left out.
async fn ends(shared: Arc<Shared>, id: String) {
    let running = {
        let own = shared.scenes.lock();
        own.running(&id).map(|run| {
            run.ends.send_replace(Some("It is over already."));
            run.hears.clone()
        })
    };
    if let Some(mut running) = running {
        let _ = end_of(&mut running).await;
    }
    // Somebody can have had it go back a moment ago.
    let scene = shared.scenes.scene(&id);
    if let Some(scene) = scene.filter(|_| shared.scenes.waits(&id))
        && let Ok(mut hears) = begin(&shared, by(), scene, Job::Back)
    {
        let _ = end_of(&mut hears).await;
    }
    let is_all = !shared.scenes.waits(&id);
    let now = Instant::now();
    shared.scenes.itself().went_back(&id, is_all, now);
    shared.scenes.news.send_replace(());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scene that begins once `on` is true, and goes back.
    fn scene(title: &str) -> Scene {
        let mute = json!({ "do": "audio.mute", "with": { "channel": "output:0", "on": true } });
        let scene = json!({ "id": "quiet", "title": title, "steps": [{ "do": mute }], "when": "on", "back": true });
        serde_json::from_value(scene).expect("a scene")
    }

    /// With the seconds since it began, and whether what it changed can go back.
    struct Desk {
        itself: Itself,
        from: Instant,
        open: Open,
        /// What it changed can't go back yet.
        is_late: bool,
    }

    impl Desk {
        fn new(noted: Noted) -> Self {
            let mut itself = Itself {
                noted,
                ..Itself::default()
            };
            itself.set(&[scene("Quiet")]);
            Self {
                itself,
                from: Instant::now(),
                open: Open::default(),
                is_late: false,
            }
        }

        fn at(&mut self, second: u64, on: Option<bool>) -> &'static str {
            let known: BTreeMap<_, _> = [("on".to_string(), json!(on))].into();
            let now = self.from + Duration::from_secs(second);
            let (did, _) = self.itself.look(now, &known, &self.open);
            match did.as_slice() {
                [] => "",
                [Do::Begin(_)] => {
                    self.itself.did_begin("quiet");
                    "begins"
                }
                [Do::Back(_)] if self.is_late => {
                    self.itself.went_back("quiet", false, now);
                    "in vain"
                }
                [Do::Back(_)] => {
                    self.itself.went_back("quiet", true, now);
                    "back"
                }
                more => panic!("{more:?}"),
            }
        }

        fn all(&mut self, looks: &[(u64, bool, &str)]) {
            for (second, on, does) in looks {
                assert_eq!(self.at(*second, Some(*on)), *does, "at {second}");
            }
        }
    }

    #[test]
    fn it_begins_and_goes_back_once_that_lasts_and_not_too_often() {
        let mut desk = Desk::new(Noted::default());
        desk.all(&[(0, true, ""), (2, false, ""), (3, true, ""), (5, true, "")]);
        desk.all(&[(6, true, "begins"), (9, true, ""), (10, false, "")]);
        desk.all(&[(11, true, ""), (12, false, ""), (15, false, "back")]);
        desk.all(&[(16, true, ""), (20, true, ""), (36, true, "begins")]);
    }

    #[test]
    fn whoever_presses_it_has_the_last_word() {
        for how in [Touch::Back, Touch::Stop] {
            let mut desk = Desk::new(Noted::default());
            desk.all(&[(0, true, ""), (3, true, "begins")]);
            desk.itself.touched("quiet", how);
            desk.all(&[(40, true, ""), (80, true, ""), (90, false, "")]);
            desk.all(&[(93, false, ""), (94, true, ""), (97, true, "begins")]);
        }
        // What somebody ran themselves stays as they have it, as long as it is there.
        let mut desk = Desk::new(Noted::default());
        desk.open.can.insert("quiet".into());
        desk.itself.touched("quiet", Touch::Run);
        desk.all(&[(0, false, ""), (3, false, ""), (4, true, "")]);
        desk.all(&[(7, true, "begins"), (8, false, ""), (11, false, "")]);
        desk.open.can.clear();
        desk.all(&[(40, true, ""), (43, true, "begins"), (44, false, "")]);
        assert_eq!(desk.at(47, Some(false)), "back");
    }

    #[test]
    fn after_a_restart_it_isnt_done_again_but_still_goes_back() {
        let mut desk = Desk::new(Noted::default());
        desk.all(&[(0, true, ""), (3, true, "begins")]);
        let noted = serde_json::from_value(desk.itself.note()).expect("as it was written");
        let mut desk = Desk::new(noted);
        // A source that isn't there yet, or a program that was closed, is no answer for a while.
        assert_eq!((desk.at(0, None), desk.at(59, None)), ("", ""));
        desk.all(&[(60, true, ""), (99, true, ""), (100, false, "")]);
        assert_eq!(desk.at(103, Some(false)), "back");
        desk.all(&[(110, true, ""), (113, true, "begins"), (114, false, "")]);
        assert_eq!((desk.at(115, None), desk.at(174, None)), ("", "back"));
    }

    #[test]
    fn one_that_is_just_being_made_waits_for_the_next_time() {
        let mut desk = Desk::new(Noted::default());
        let mut other = scene("Quiet");
        other.steps.push(other.steps[0].clone());
        desk.all(&[(0, true, "")]);
        desk.itself.set(&[other.clone()]);
        desk.all(&[(5, true, ""), (50, true, ""), (51, false, "")]);
        desk.all(&[(54, false, ""), (55, true, "")]);
        // Another name is no other scene.
        other.title = scene("Silence").title;
        desk.itself.set(&[other]);
        desk.all(&[(58, true, "begins")]);
    }

    #[test]
    fn one_that_was_just_saved_is_ready_as_soon_as_its_condition_is_over() {
        let mut desk = Desk::new(Noted::default());
        let mut other = scene("Quiet");
        let mut change = |desk: &mut Desk| {
            other.steps.push(other.steps[0].clone());
            desk.itself.set(&[other.clone()]);
        };
        // It holds already: not now. It is over for a second only, and then it is the next time.
        change(&mut desk);
        desk.all(&[(0, true, ""), (9, true, ""), (10, false, "")]);
        desk.all(&[(11, true, ""), (14, true, "begins")]);
        // One that ran is no new one when it is changed, nor does a value that nobody knows say that it is over.
        desk.itself.touched("quiet", Touch::Stop);
        change(&mut desk);
        desk.all(&[(50, false, ""), (51, true, ""), (60, true, "")]);
        let mut desk = Desk::new(Noted::default());
        change(&mut desk);
        assert_eq!(desk.at(0, None), "");
        desk.all(&[(1, true, ""), (9, true, "")]);
    }

    #[test]
    fn one_that_ran_and_is_put_back_is_no_new_one() {
        let mut desk = Desk::new(Noted::default());
        desk.all(&[(0, true, ""), (3, true, "begins")]);
        desk.itself.touched("quiet", Touch::Stop);
        let none = Itself::default().note();
        desk.itself.set(&[]);
        assert_eq!(desk.itself.note(), none, "nothing of it is written");
        desk.all(&[(40, true, "")]);
        desk.itself.set(&[scene("Quiet")]);
        desk.all(&[
            (41, false, ""),
            (42, true, ""),
            (45, true, ""),
            (99, true, ""),
        ]);
        // Nobody puts it back.
        desk.itself.set(&[]);
        desk.all(&[(100, true, ""), (4000, true, "")]);
        assert!(desk.itself.all.is_empty());
    }

    #[test]
    fn what_cant_go_back_yet_is_tried_again_for_a_while() {
        let mut desk = Desk::new(Noted::default());
        desk.all(&[(0, true, ""), (3, true, "begins"), (4, false, "")]);
        desk.is_late = true;
        desk.all(&[
            (7, false, "in vain"),
            (8, false, ""),
            (22, false, "in vain"),
        ]);
        desk.is_late = false;
        desk.all(&[(36, false, ""), (37, false, "back"), (60, false, "")]);
        // It holds again before all of it is back.
        desk.all(&[(70, true, ""), (73, true, "begins"), (74, false, "")]);
        desk.is_late = true;
        desk.all(&[
            (77, false, "in vain"),
            (80, true, ""),
            (103, true, "begins"),
        ]);
        // It has an end.
        desk.all(&[(104, false, ""), (107, false, "in vain")]);
        desk.all(&[(707, false, "in vain"), (800, false, "")]);
    }

    #[test]
    fn a_moment_that_is_too_short_to_begin_ends_no_try_to_go_back() {
        let mut desk = Desk::new(Noted::default());
        desk.all(&[(0, true, ""), (3, true, "begins"), (4, false, "")]);
        desk.is_late = true;
        desk.all(&[(7, false, "in vain"), (10, true, ""), (11, false, "")]);
        desk.all(&[(22, false, "in vain"), (36, true, "")]);
        desk.is_late = false;
        desk.all(&[(37, false, "back"), (38, false, "")]);

        // It comes to begin, but can't.
        desk.all(&[(40, true, ""), (43, true, "begins"), (44, false, "")]);
        desk.is_late = true;
        desk.all(&[(47, false, "in vain"), (71, true, "")]);
        let known: BTreeMap<_, _> = [("on".to_string(), json!(true))].into();
        let now = desk.from + Duration::from_secs(74);
        let (did, _) = desk.itself.look(now, &known, &desk.open);
        assert_eq!(did, [Do::Begin("quiet".into())]);
        desk.itself.didnt_begin("quiet", now);
        desk.is_late = false;
        desk.all(&[(75, false, "back")]);
    }

    #[test]
    fn while_it_still_goes_back_it_waits_to_begin() {
        let mut desk = Desk::new(Noted::default());
        desk.open.runs.insert("quiet".into());
        desk.all(&[(0, true, ""), (3, true, ""), (4, true, "")]);
        desk.open.runs.clear();
        desk.all(&[(5, true, "begins")]);
        // It was going back after all, just in that moment.
        let now = desk.from + Duration::from_secs(5);
        desk.itself.didnt_begin("quiet", now);
        desk.all(&[(6, true, "begins"), (7, false, ""), (10, false, "back")]);
    }

    #[test]
    fn only_a_value_that_was_known_is_waited_for() {
        let mut either = scene("Quiet");
        either.when = serde_json::from_value(json!({ "any": ["on", "other"] })).expect("one");
        let mut itself = Itself::default();
        itself.set(&[either]);
        let from = Instant::now();
        let mut at = |second: u64, on: Option<bool>| {
            // Nobody ever says the other one.
            let known: BTreeMap<_, _> = [("on".to_string(), json!(on))].into();
            let now = from + Duration::from_secs(second);
            itself.look(now, &known, &Open::default()).0.len()
        };
        assert_eq!((at(0, Some(true)), at(3, Some(true))), (0, 1));
        assert_eq!((at(4, Some(false)), at(7, Some(false))), (0, 1));
    }
}
