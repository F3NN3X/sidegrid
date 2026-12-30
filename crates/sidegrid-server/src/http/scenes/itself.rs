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
    /// What it is made of, but for its name.
    of: Option<(Condition, Vec<SceneStep>)>,
    lasts: Duration,
    goes_back: bool,
    stand: Stand,
    /// Since when it could be another one.
    since: Option<Instant>,
    began: Option<Instant>,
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
                one.stand = match (self.is_read, one.stand) {
                    (false, _) => noted.unwrap_or_default(),
                    (true, Stand::Follows) => Stand::Follows,
                    (true, _) => Stand::Spent,
                };
                (one.of, one.since) = (of, None);
            }
            one.lasts = Duration::from_secs_f64(scene.for_.unwrap_or(USUAL).max(0.0));
            one.goes_back = scene.back == Some(true);
            self.all.insert(id, one);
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
            (one.stand, one.since) = (Stand::Spent, None);
        }
    }

    fn names(&self) -> BTreeSet<String> {
        let all = self.all.values().filter_map(|one| one.of.as_ref());
        all.flat_map(|(when, _)| names_in(when)).collect()
    }

    /// What is to be done now, and when to look again. `open`: the scenes that run, or that changed something that can still go back.
    fn look(
        &mut self,
        now: Instant,
        known: &dyn Values,
        open: &HashSet<String>,
    ) -> (Vec<Do>, Option<Instant>) {
        let (mut all, mut next) = (Vec::new(), Vec::new());
        self.noted.theirs.retain(|id| open.contains(id));
        for (id, one) in &mut self.all {
            let Some((when, _)) = &one.of else { continue };
            let is_on = holds(when, known, None);
            // Whether it is to stay where it is.
            if is_on != (one.stand == Stand::Ready) {
                one.since = None;
                continue;
            }
            let since = *one.since.get_or_insert(now);
            let is_known = |name: &String| known.get(name).is_some_and(|value| !value.is_null());
            let mut at = since + one.lasts;
            if is_on {
                at = at.max(one.began.map_or(at, |began| began + APART));
            } else if !names_in(when).iter().all(is_known) {
                at = at.max(since + UNKNOWN);
            }
            if now < at {
                next.push(at);
                continue;
            }
            one.since = None;
            if is_on {
                one.began = Some(now);
                let follows = one.goes_back && !self.noted.theirs.contains(id);
                one.stand = if follows {
                    Stand::Follows
                } else {
                    Stand::Spent
                };
                all.push(Do::Begin(id.clone()));
            } else {
                if one.stand == Stand::Follows && one.goes_back {
                    all.push(Do::Back(id.clone()));
                }
                one.stand = Stand::Ready;
            }
        }
        (all, next.into_iter().min())
    }

    /// What is to be known after another start.
    fn note(&mut self) -> Value {
        let stands = self.all.iter().filter(|(_, one)| one.stand != Stand::Ready);
        self.noted.stands = stands.map(|(id, one)| (id.clone(), one.stand)).collect();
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
    let scene = shared.scenes.scene(id);
    // One that runs already is somebody's.
    if scene.is_none_or(|scene| begin(shared, by(), scene, Job::Run).is_err()) {
        shared.scenes.itself().touched(id, Touch::Run);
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
    if let Some(scene) = shared
        .scenes
        .scene(&id)
        .filter(|_| shared.scenes.open().contains(&id))
    {
        let _ = begin(&shared, by(), scene, Job::Back);
    }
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
        open: HashSet<String>,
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
                open: HashSet::new(),
            }
        }

        fn at(&mut self, second: u64, on: Option<bool>) -> &'static str {
            let known: BTreeMap<_, _> = [("on".to_string(), json!(on))].into();
            let now = self.from + Duration::from_secs(second);
            let (did, _) = self.itself.look(now, &known, &self.open);
            match did.as_slice() {
                [] => "",
                [Do::Begin(_)] => "begins",
                [Do::Back(_)] => "back",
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
        desk.open.insert("quiet".into());
        desk.itself.touched("quiet", Touch::Run);
        desk.all(&[(0, false, ""), (3, false, ""), (4, true, "")]);
        desk.all(&[(7, true, "begins"), (8, false, ""), (11, false, "")]);
        desk.open.clear();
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
}
