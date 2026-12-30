//! With sound that isn't there: nothing here reaches that of this PC.
use super::*;
use crate::history::History;
use crate::values::run;
use sidegrid_formats::embedded_sources;
use sidegrid_sources::{Command, Context, Reading, Run, Source, State};
use std::sync::Mutex;

/// Two outputs. It says how they are, and does what it is told.
struct Sound(Arc<Mutex<Vec<(u64, bool)>>>, Arc<Mutex<Uses>>);

/// The output that is used, the microphone, and the one for calls.
type Uses = [&'static str; 3];
const USES: Uses = ["output:0", "input:0", "input:0"];

fn readings(all: &[(u64, bool)], uses: Uses) -> Vec<Reading> {
    let one = |(at, (level, muted)): (usize, &(u64, bool))| json!({ "id": format!("output:{at}"), "name": format!("Out {at}"), "level": level, "muted": muted });
    let rows: Vec<_> = all.iter().enumerate().map(one).collect();
    vec![
        Reading::new("audio.channels", rows.clone()),
        Reading::new("audio.outputs", rows),
        Reading::new("audio.id", uses[0]),
        Reading::new(
            "audio.inputs",
            json!([{ "id": "input:0" }, { "id": "input:1" }]),
        ),
        Reading::new("audio.input.id", uses[1]),
        Reading::new("audio.input.calls.id", uses[2]),
    ]
}

impl Source for Sound {
    fn id(&self) -> &'static str {
        "audio"
    }

    fn declares(&self) -> &'static [&'static str] {
        &["audio"]
    }

    fn answers(&self) -> bool {
        true
    }

    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(async move {
            let uses = || *self.1.lock().expect("sound");
            context.publish(readings(&self.0.lock().expect("sound"), uses()));
            context.state(State::Ok { note: None });
            while let Some(asked) = context.asked().await {
                let Command { name, with } = asked.command.clone();
                let now = {
                    let mut all = self.0.lock().expect("sound");
                    let at = usize::from(with["channel"] == "output:1");
                    match name.as_str() {
                        "audio.use" => {
                            let mut uses = self.1.lock().expect("sound");
                            match with["channel"].as_str().expect("one") {
                                "output:1" => uses[0] = "output:1",
                                "output:0" => uses[0] = "output:0",
                                "input:1" => uses[1..].fill("input:1"),
                                _ => uses[1..].fill("input:0"),
                            }
                        }
                        "audio.level" => {
                            all[at].0 = with["value"].as_f64().expect("a level") as u64
                        }
                        _ => all[at].1 = with["on"].as_bool().unwrap_or(!all[at].1),
                    }
                    all.clone()
                };
                asked.answer(Ok(()));
                // As Windows, it says so a moment later.
                tokio::time::sleep(Duration::from_millis(100)).await;
                context.publish(readings(&now, uses()));
            }
            Ok(())
        })
    }
}

fn map(value: Value) -> Map<String, Value> {
    value.as_object().expect("an object").clone()
}

type All = HashMap<String, Kept>;

/// The sound there is, and what the scenes keep of it.
struct Desk<'a> {
    values: &'a Values,
    sound: &'a Mutex<Vec<(u64, bool)>>,
    uses: &'a Mutex<Uses>,
    all: All,
}

const PATIENCE: Duration = Duration::from_secs(10);

impl Desk<'_> {
    /// A step of a scene, as the scene does it. Then its source has said what came of it.
    async fn step(&mut self, scene: &str, command: &str, with: Value) {
        self.steps(scene, command, with, false).await;
    }

    /// `itself`: the scene began by itself.
    async fn steps(&mut self, scene: &str, command: &str, with: Value, itself: bool) {
        let with = map(with);
        let mut one = One::sent(self.values, command, &with).expect("it goes back");
        one.itself = itself;
        let (thing, left) = (one.thing.clone(), one.left.clone());
        take(&mut self.all, scene, one);
        let went = ask_of(self.values, scene, command, with, false).await;
        assert!(went.is_ok(), "{command}");
        let Thing::Sent(command, of) = thing else {
            panic!("only sound here");
        };
        settled(self.values, (&command, &of), &left, Some(PATIENCE)).await;
    }

    /// Somebody does it, and no scene.
    async fn by_hand(&mut self, command: &str, with: Value, is: Value) {
        let mut of = map(with);
        let done = self.values.ask("audio", command, of.clone()).await;
        assert_eq!(done, Ok(()));
        of.remove(made_by(command));
        settled(self.values, (command, &of), &is, Some(PATIENCE)).await;
        for one in self.all.values_mut().flatten() {
            // Its source had the time to say what came of it.
            one.at = one.at.and_then(|at| at.checked_sub(SETTLES));
        }
        look(&mut self.all, self.values);
    }

    /// Why each thing of a scene didn't go back, from the last to the first.
    async fn back(&mut self, scene: &str) -> Vec<Option<String>> {
        let mut all = Vec::new();
        for one in self
            .all
            .get(scene)
            .cloned()
            .unwrap_or_default()
            .iter()
            .rev()
        {
            let Thing::Sent(command, of) = &one.thing else {
                panic!("only sound here");
            };
            all.push(match one.can() {
                false => Some("no".into()),
                true => match sent(self.values, one, (command, of), || true).await {
                    Went::Back | Went::With => None,
                    Went::Never(why) | Went::NotNow(why) => Some(why),
                },
            });
            end(&mut self.all, scene, &one.thing);
        }
        all
    }

    fn now(&self) -> Vec<(u64, bool)> {
        self.sound.lock().expect("sound").clone()
    }
}

fn level(value: u64) -> Value {
    json!({ "channel": "output:0", "value": value })
}

fn mute(on: bool) -> Value {
    json!({ "channel": "output:0", "on": on })
}

/// With sound of its own for each of these.
fn with_sound(name: &str, is: &[(u64, bool)], work: impl AsyncFnOnce(Desk<'_>, &Store)) {
    let root = std::env::temp_dir().join(format!("sidegrid-back-{name}-{}", std::process::id()));
    let sound = Arc::new(Mutex::new(is.to_vec()));
    let uses = Arc::new(Mutex::new(USES));
    let sources: [Arc<dyn Source>; 1] = [Arc::new(Sound(Arc::clone(&sound), Arc::clone(&uses)))];
    let store = Arc::new(Store::open(&root, "2.0.0"));
    let history = Arc::new(History::open(Arc::clone(&store)));
    let values = Values::new(Arc::clone(&store), Arc::clone(&history), &sources);
    let unread = One::sent(&values, "audio.level", &map(level(9))).expect("it goes back");
    assert!(!can(&vec![unread]), "nobody could say how it was");
    let running = run::Sources::start(sources.into(), &values).expect("started");
    let waits = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .expect("a runtime");
    waits.block_on(async {
        let is_ok = || values.look(|held, _, _| held.is_ok("audio"));
        let is_there = async {
            while !is_in(&values, "audio.outputs", &json!("output:0")) || !is_ok() {
                tokio::time::sleep(LOOKS).await;
            }
        };
        let there = tokio::time::timeout(PATIENCE, is_there).await;
        there.expect("it runs");
        let desk = Desk {
            values: &values,
            sound: &sound,
            uses: &uses,
            all: All::new(),
        };
        work(desk, &store).await;
    });
    running.stop();
    history.close();
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn only_what_is_still_as_the_scene_left_it_goes_back() {
    with_sound("left", &[(80, false), (60, true)], async |mut desk, _| {
        // It is pressed before anybody has said what came of it.
        let one = One::sent(desk.values, "audio.level", &map(level(30))).expect("it goes back");
        take(&mut desk.all, "film", one);
        let went = ask_of(desk.values, "film", "audio.level", map(level(30)), false).await;
        assert!(went.is_ok());
        assert_eq!(desk.back("film").await, [None]);
        assert_eq!(desk.now(), [(80, false), (60, true)]);

        desk.step("film", "audio.level", level(30)).await;
        desk.step("film", "audio.mute", json!({ "channel": "output:0" }))
            .await;
        let is_so = json!({ "channel": "output:1", "on": true });
        desk.step("film", "audio.mute", is_so).await;
        assert_eq!(desk.all["film"].len(), 2, "what was so already is left out");
        // Run once more: what the scene left isn't what it was before.
        desk.step("film", "audio.level", level(20)).await;
        desk.by_hand("audio.level", level(50), json!(50)).await;
        let mut went = desk.back("film").await;
        went.sort();
        assert_eq!(went, [None, Some("no".into())]);
        assert_eq!(desk.now(), [(50, false), (60, true)]);
    });
}

#[test]
fn a_scene_takes_over_what_another_one_left() {
    with_sound("two", &[(80, false), (60, true)], async |mut desk, _| {
        // Both mute. The first goes back, and the second still wants it so.
        desk.step("break", "audio.mute", mute(true)).await;
        desk.step("night", "audio.mute", mute(true)).await;
        assert_eq!(desk.back("break").await, []);
        assert!(desk.now()[0].1, "night holds it");
        assert_eq!(desk.back("night").await, [None]);
        assert!(!desk.now()[0].1);

        // The first goes back and is still at its lights when the second begins.
        desk.step("break", "audio.mute", mute(true)).await;
        let old = desk.all["break"][0].clone();
        assert!(still(&desk.all, "break", &old).is_some());
        desk.step("night", "audio.mute", mute(true)).await;
        let Thing::Sent(command, of) = &old.thing else {
            panic!("only sound here");
        };
        let is_still = || still(&desk.all, "break", &old).is_some();
        let went = sent(desk.values, &old, (command, of), is_still).await;
        assert!(matches!(went, Went::Never(why) if why == SINCE));
        assert!(desk.now()[0].1, "night holds it");
        let night = desk.all["night"][0].clone();
        desk.all.get_mut("night").expect("night")[0].since = true;
        assert!(
            still(&desk.all, "night", &night).is_none(),
            "somebody's own"
        );
        desk.all.get_mut("night").expect("night")[0].since = false;
        assert_eq!(desk.back("night").await, [None]);

        // From 80 to 30, and from there to 10: it isn't lost what it was before both.
        desk.step("a", "audio.level", level(30)).await;
        desk.step("b", "audio.level", level(10)).await;
        assert_eq!(desk.back("a").await, []);
        assert_eq!(desk.back("b").await, [None]);
        assert_eq!(desk.now()[0].0, 80);

        // Nothing came of the second: the first has it again.
        desk.step("a", "audio.level", level(30)).await;
        let one = One::sent(desk.values, "audio.level", &map(level(10))).expect("it goes back");
        let were = take(&mut desk.all, "b", one.clone());
        give(&mut desk.all, "b", &one, were);
        assert!(desk.all["b"].is_empty() && desk.all["a"][0].before == 80);
    });
}

#[test]
fn a_scene_by_itself_goes_back_to_what_somebodys_own_scene_left() {
    with_sound("itself", &[(80, false)], async |mut desk, _| {
        desk.step("night", "audio.level", level(10)).await;
        desk.step("night", "audio.mute", mute(true)).await;
        desk.steps("live", "audio.level", level(30), true).await;
        // It is so already, so it stays the other's.
        desk.steps("live", "audio.mute", mute(true), true).await;
        assert_eq!((desk.all["live"].len(), desk.all["night"].len()), (1, 1));
        // Another one by itself takes over from the first, and what is under that.
        desk.steps("game", "audio.level", level(40), true).await;
        assert_eq!(desk.back("game").await, [None]);
        assert_eq!(desk.now(), [(10, true)]);
        assert_eq!(desk.back("night").await, [None, None]);
        assert_eq!(desk.now(), [(80, false)]);

        // Who runs one after it has all of it go back.
        desk.step("night", "audio.level", level(10)).await;
        desk.steps("live", "audio.level", level(30), true).await;
        desk.step("film", "audio.level", level(50)).await;
        assert_eq!(desk.back("film").await, [None]);
        assert_eq!(desk.now()[0].0, 80);

        // What somebody changes meanwhile is of neither, and nothing is lost with a scene.
        desk.step("night", "audio.level", level(10)).await;
        desk.steps("live", "audio.level", level(30), true).await;
        let mut others = desk.all.clone();
        only(&mut others, |id| id != "live");
        let with_live = std::mem::replace(&mut desk.all, others);
        assert_eq!(desk.back("night").await, [None], "it goes back from 30");
        assert_eq!(desk.now()[0].0, 80);
        desk.by_hand("audio.level", level(30), json!(30)).await;
        desk.all = with_live;
        desk.by_hand("audio.level", level(55), json!(55)).await;
        assert_eq!(desk.back("live").await, [Some("no".into())]);
        assert!(!can(&desk.all["night"]));
        assert_eq!(desk.now()[0].0, 55);
    });
}

#[test]
fn back_on_somebodys_own_scene_reaches_what_one_by_itself_has_now() {
    with_sound("under", &[(80, false)], async |mut desk, _| {
        desk.step("night", "audio.level", level(10)).await;
        desk.steps("live", "audio.level", level(30), true).await;
        assert!(those(&desk.all).contains("night"), "its button stays");
        assert_eq!(withdraw(&mut desk.all, "night", |_| true), (1, 0, vec![]));
        assert_eq!(desk.now()[0].0, 30, "that one still wants it so");
        assert!(!those(&desk.all).contains("night"));
        assert_eq!(desk.back("live").await, [None]);
        assert_eq!(desk.now()[0].0, 80);
        assert!(!those(&desk.all).contains("night"));

        // The other one made it what it was at first.
        desk.step("night", "audio.level", level(10)).await;
        desk.steps("live", "audio.level", level(80), true).await;
        assert_eq!(withdraw(&mut desk.all, "night", |_| true), (0, 1, vec![]));
        assert!(those(&desk.all).is_empty());
    });
}

#[test]
fn only_a_person_has_a_microphone_heard_again() {
    let of = |command: &str, channel: &str, before: Value, left: Value| {
        let of = map(json!({ "channel": channel }));
        let mut one = One::new(Thing::Sent(command.into(), of), "One".into(), before, left);
        one.itself = true;
        one
    };
    for (command, channel, before, left, is_so) in [
        ("audio.level", "output:0", json!(80), json!(0), false),
        ("audio.level", "input:0", json!(80), json!(20), true),
        ("audio.level", "input:0", json!(20), json!(80), false),
        ("wavelink.input.gain", "a", json!(80), json!(20), true),
        ("wavelink.level", "a", json!(80), json!(20), false),
        ("wavelink.level", "a", json!(80), json!(0), true),
        ("wavelink.mute", "a", json!(false), json!(true), true),
        ("audio.mute", "app:game", json!(false), json!(true), false),
        (MICROPHONE, "", json!("input:0"), json!("input:1"), true),
    ] {
        let one = of(command, channel, before, left);
        assert_eq!(one.is_for_a_person(), is_so, "{one:?}");
        assert_eq!(waits(&vec![one]), !is_so);
    }
    let up = |before: Value| of("wavelink.send.level", "a", before, json!(50));
    assert!(up(json!(0)).is_silent_channel() && up(Value::Null).is_silent_channel());
    assert!(!up(json!(20)).is_silent_channel());
}

#[test]
fn a_microphone_and_an_output_are_two_things() {
    with_sound("uses", &[(80, false)], async |mut desk, _| {
        let uses = |id: &str| json!({ "channel": id });
        desk.step("film", "audio.use", uses("output:1")).await;
        desk.step("film", "audio.use", uses("input:1")).await;
        let names: Vec<_> = desk.all["film"].iter().map(|one| &*one.name).collect();
        assert_eq!(names, ["Sound output", "Microphone"]);
        let is = |desk: &Desk| *desk.uses.lock().expect("sound");
        assert_eq!(is(&desk), ["output:1", "input:1", "input:1"]);
        assert_eq!(desk.back("film").await, [None, None]);
        assert_eq!(is(&desk), USES);

        // Somebody chooses another one for calls.
        desk.step("film", "audio.use", uses("input:1")).await;
        desk.uses.lock().expect("sound")[2] = "input:0";
        let level = json!({ "channel": "output:0", "value": 70 });
        desk.by_hand("audio.level", level, json!(70)).await;
        assert_eq!(desk.back("film").await, [Some(SINCE.into())]);
        assert_eq!(is(&desk), ["output:0", "input:1", "input:0"]);
    });
}

#[test]
fn a_microphone_beside_another_one_for_calls_does_not_go_back() {
    with_sound("calls", &[(80, false)], async |desk, _| {
        *desk.uses.lock().expect("sound") = ["output:0", "input:0", "input:1"];
        // It is said with the next thing it does.
        let done = desk.values.ask("audio", "audio.level", map(level(70)));
        assert_eq!(done.await, Ok(()));
        let of = map(json!({ "channel": "output:0" }));
        settled(
            desk.values,
            ("audio.level", &of),
            &json!(70),
            Some(PATIENCE),
        )
        .await;
        let with = map(json!({ "channel": "input:1" }));
        let one = One::sent(desk.values, "audio.use", &with).expect("it is known");
        assert!(one.before.is_null() && !one.can());
    });
}

#[test]
fn a_mute_that_is_somebodys_own_by_now_stays() {
    with_sound("hand", &[(80, false)], async |mut desk, _| {
        desk.step("break", "audio.mute", mute(true)).await;
        desk.by_hand("audio.mute", mute(false), json!(false)).await;
        desk.by_hand("audio.mute", mute(true), json!(true)).await;
        assert!(!can(&desk.all["break"]));
        assert_eq!(desk.back("break").await, [Some("no".into())]);
        assert!(desk.now()[0].1);
    });
}

#[test]
fn a_restart_keeps_what_goes_back_but_opens_no_microphone() {
    with_sound("restart", &[(80, false)], async |mut desk, store| {
        desk.step("film", "audio.level", level(30)).await;
        let of = |command: &str, channel: &str| {
            let of = map(json!({ "channel": channel }));
            let thing = Thing::Sent(command.into(), of);
            One::new(thing, "Mute".into(), false.into(), true.into())
        };
        let mics = [
            of("audio.mute", "input:mic"),
            of("wavelink.mute", "a"),
            One::new(
                Thing::Sent("obs.mic".into(), Map::new()),
                "Microphone".into(),
                false.into(),
                true.into(),
            ),
        ];
        assert!(mics.iter().all(One::can), "before the restart");
        let sounds = of("audio.mute", "output:0");
        let film = desk.all.get_mut("film").expect("it keeps something");
        film.extend(mics.clone());
        film.push(sounds);
        lights(&mut desk.all, &json!(["film", "night"]));
        write(store, &desk.all);

        let mut read = read(store);
        assert!(read["night"].is_empty(), "the lights began anew too");
        let can: Vec<_> = read["film"].iter().map(One::can).collect();
        assert_eq!(can, [true, false, false, false, true]);
        // A scene that mutes it now takes over no way to open it.
        let mut again = mics[2].clone();
        again.before = true.into();
        take(&mut read, "night", again);
        assert!(read["night"].is_empty());
        desk.all = read;
        desk.all.get_mut("film").expect("still there").truncate(1);
        assert_eq!(desk.back("film").await, [None]);
        assert_eq!(desk.now()[0].0, 80);
    });
}

/// Nothing of a file that somebody changed can end the server.
#[test]
fn a_command_without_its_channel_is_of_nothing() {
    with_sound("none", &[(80, false)], async |desk, _| {
        let (is, _) = now(desk.values, "audio.level", &Map::new());
        assert!(is.is_null());
    });
}

#[test]
fn what_discord_says_with_its_answer_is_what_was_before() {
    let mut call = One::new(
        Thing::Sent("discord.mute".into(), Map::new()),
        "Microphone in Discord".into(),
        Value::Null,
        true.into(),
    );
    assert!(!call.can() && call.told(&json!(false)) && call.can());
}

#[test]
fn lights_of_a_step_that_failed_can_go_back_unless_their_source_has_none() {
    use crate::values::commands::NotDone;
    let has = |went: NotDone, found: Option<Value>| {
        let mut all = All::new();
        heard(&mut all, "night", &Err(went.into()), found.as_ref());
        all.get("night").is_some_and(can)
    };
    let failed = || NotDone::Failed("cut".into());
    assert!(has(failed(), Some(json!({ "scenes": ["night"] }))));
    assert!(!has(failed(), Some(json!({ "scenes": ["film"] }))));
    assert!(has(failed(), None), "it never said so");
    assert!(!has(NotDone::Stopped, None), "it never came to it");
}

#[test]
fn on_another_screen_a_swipe_is_no_way_out_of_it() {
    let at = |screen: &str, page: &str| json!({ "screen": screen, "page": page });
    let one = One::turned("desk", at("mine/desk", "one"), at("mine/film", "one"));
    assert_eq!(one.name, "Screen");
    assert!(one.is_left(&at("mine/film", "two")) && !one.is_left(&at("mine/other", "one")));
    let one = One::turned("desk", at("mine/desk", "one"), at("mine/desk", "two"));
    assert_eq!(one.name, "Page");
    assert!(one.is_left(&at("mine/desk", "two")) && !one.is_left(&at("mine/desk", "three")));
    let caller = |id: &str| Caller::Display {
        id: id.into(),
        key: String::new(),
    };
    assert!(one.is_for(&caller("desk")) && one.is_for(&Caller::App));
    assert!(!one.is_for(&caller("tablet")), "that one turns no other");
}

#[tokio::test]
async fn the_wallpaper_is_of_the_last_scene_and_stays_kept_until_it_is_back() {
    use crate::wallpaper::tests::Desk;
    let desk = Desk::new("scenes", &[("one", "a"), ("two", "b")]);
    let mut all = All::new();
    let mut runs = |desk: &Desk, scene: &str, picture: &str| {
        let kept = files(all.values());
        let record = desk.paper.look(picture, &kept).expect("a picture");
        take(&mut all, scene, One::wallpaper(&record));
        assert_eq!(desk.paper.put(&record), Ok(()));
        all.clone()
    };
    runs(&desk, "break", &desk.first);
    let two = desk.unplugs("two");
    let all = runs(&desk, "night", &desk.second);
    assert_eq!(all["break"], []);
    let still = || all["night"].first().cloned();
    let went = super::paper(&desk.paper, still).await;
    assert!(matches!(went, Went::NotNow(why) if why.contains("off")));
    // It still has the picture of the first scene.
    desk.plugs(two);
    assert!(matches!(super::paper(&desk.paper, still).await, Went::Back));
    assert_eq!(desk.shows(), [desk.file("a"), desk.file("b")]);
    let went = super::paper(&desk.paper, || None).await;
    assert!(matches!(went, Went::Never(why) if why == SINCE));
}

#[tokio::test]
async fn the_wallpaper_of_somebodys_own_scene_is_there_again_after_one_by_itself() {
    use crate::wallpaper::tests::Desk;
    let desk = Desk::new("itself", &[("one", "a"), ("two", "b")]);
    let mut all = All::new();
    for (scene, picture, itself) in [("night", &desk.first, false), ("live", &desk.second, true)] {
        let kept = files(all.values());
        let record = desk.paper.look(picture, &kept).expect("a picture");
        let mut one = One::wallpaper(&record);
        one.itself = itself;
        take(&mut all, scene, one);
        assert_eq!(desk.paper.put(&record), Ok(()));
    }
    // What is under it needs its files too.
    let first = files(all.values()).contains(&desk.file("a"));
    assert!(first && all["night"].is_empty());
    let live = all["live"][0].clone();
    let went = super::paper(&desk.paper, || Some(live.clone())).await;
    assert!(matches!(went, Went::Back));
    end(&mut all, "live", &Thing::Wallpaper);
    let night = all["night"][0].clone();
    let went = super::paper(&desk.paper, || Some(night.clone())).await;
    assert!(matches!(went, Went::Back));
    assert_eq!(desk.shows(), [desk.file("a"), desk.file("b")]);
}

/// `web/studio/rules/scenes/changes.test.ts` holds the studio to the same list.
#[test]
fn the_studio_says_of_the_same_commands_that_they_go_back() {
    let list: Value =
        serde_json::from_str(include_str!("../../../../../../tests/cases/goes-back.json"))
            .expect("a list");
    let list: Vec<_> = list["commands"].as_array().into_iter().flatten().collect();
    let all = embedded_sources().iter();
    let all = all.filter_map(|(_, source)| source["commands"].as_object());
    let own: Vec<_> = all
        .flat_map(Map::keys)
        .filter(|command| goes_back(command))
        .collect();
    assert_eq!(own.len(), list.len(), "{own:?}");
    assert!(
        own.iter().all(|command| list.contains(&&json!(command))),
        "{own:?}"
    );
}
