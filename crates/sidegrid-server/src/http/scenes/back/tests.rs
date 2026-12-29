//! With sound that isn't there: nothing here reaches that of this PC.
use super::*;
use crate::history::History;
use crate::values::run;
use sidegrid_formats::embedded_sources;
use sidegrid_sources::{Command, Context, Reading, Run, Source, State};
use std::sync::Mutex;

/// Two outputs. It says how they are, and does what it is told.
struct Sound(Arc<Mutex<Vec<(u64, bool)>>>);

fn readings(all: &[(u64, bool)]) -> Vec<Reading> {
    let one = |(at, (level, muted)): (usize, &(u64, bool))| json!({ "id": format!("output:{at}"), "name": format!("Out {at}"), "level": level, "muted": muted });
    let rows: Vec<_> = all.iter().enumerate().map(one).collect();
    vec![
        Reading::new("audio.channels", rows.clone()),
        Reading::new("audio.outputs", rows),
        Reading::new("audio.id", "output:0"),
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
            context.publish(readings(&self.0.lock().expect("sound")));
            context.state(State::Ok { note: None });
            while let Some(asked) = context.asked().await {
                let Command { name, with } = asked.command.clone();
                let now = {
                    let mut all = self.0.lock().expect("sound");
                    let at = usize::from(with["channel"] == "output:1");
                    match name.as_str() {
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
                context.publish(readings(&now));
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
    all: All,
}

const PATIENCE: Duration = Duration::from_secs(10);

impl Desk<'_> {
    /// A step of a scene, as the scene does it. Then its source has said what came of it.
    async fn step(&mut self, scene: &str, command: &str, with: Value) {
        let with = map(with);
        let one = One::sent(self.values, command, &with).expect("it goes back");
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
        for one in self.all.remove(scene).unwrap_or_default().iter().rev() {
            let Thing::Sent(command, of) = &one.thing else {
                panic!("only sound here");
            };
            all.push(match one.can() {
                false => Some("no".into()),
                true => match sent(self.values, one, (command, of), || true).await {
                    Went::Back => None,
                    Went::Never(why) | Went::NotNow(why) => Some(why),
                },
            });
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
    let sources: [Arc<dyn Source>; 1] = [Arc::new(Sound(Arc::clone(&sound)))];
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
            while !is_output(&values, &json!("output:0")) || !is_ok() {
                tokio::time::sleep(LOOKS).await;
            }
        };
        let there = tokio::time::timeout(PATIENCE, is_there).await;
        there.expect("it runs");
        let desk = Desk {
            values: &values,
            sound: &sound,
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
async fn the_wallpaper_comes_back_unless_somebody_chose_another() {
    use crate::wallpaper::stand_in::Made;
    use sidegrid_sources::wallpaper::Found;
    let root = std::env::temp_dir().join(format!("sidegrid-paper-{}", std::process::id()));
    let store = Arc::new(Store::open(&root, "2.0.0"));
    let mut picture = Vec::new();
    let webp = image::codecs::webp::WebPEncoder::new_lossless(&mut picture);
    webp.encode(&[40; 4 * 2 * 3], 4, 2, image::ExtendedColorType::Rgb8)
        .expect("a picture");
    let (name, _) = store
        .add_to_library("harbour.webp", &picture, (4, 2))
        .expect("added");
    let old = root.join("old.jpg");
    std::fs::write(&old, "old").expect("written");
    let found = Found {
        pictures: vec![("one".into(), old.clone()), ("two".into(), old.clone())],
        position: 2,
        kind: Some(0),
        ..Found::default()
    };
    let made = Made(Arc::new(Mutex::new(found)));
    let paper = Arc::new(Wallpaper::on(Arc::clone(&store), Box::new(made.clone())));
    let shows = || made.0.lock().expect("the desktop").clone();

    let now = paper.now().expect("a picture");
    let next = paper
        .with(&now, &format!("mine/{name}"), &[])
        .expect("a file");
    assert!(paper.with(&now, "mine/stranger.jpg", &[]).is_err());
    let file = &next.pictures[0].1;
    // Windows can't read every WebP.
    assert_eq!(file.extension().and_then(|end| end.to_str()), Some("jpg"));
    assert!(file.is_file());
    paper.put(&next).expect("set");
    let one = One::wallpaper(&now, &next);
    // A monitor that is off meanwhile is no change of anybody's.
    made.0.lock().expect("the desktop").pictures.pop();
    assert!(matches!(
        super::paper(&paper, &one, || true).await,
        Went::Back
    ));
    assert_eq!((&shows().pictures[0].1, shows().position), (&old, 2));

    paper.put(&next).expect("set");
    made.0.lock().expect("the desktop").pictures[0].1 = root.join("state/other.jpg");
    std::fs::write(root.join("state/other.jpg"), "other").expect("written");
    assert!(matches!(super::paper(&paper, &one, || true).await, Went::Never(why) if why == SINCE));
    made.0.lock().expect("the desktop").is_slideshow = true;
    let why = super::paper(&paper, &one, || true).await;
    assert!(matches!(why, Went::NotNow(why) if why.contains("slideshow")));
    // Another scene that sets one takes this one over, also when a monitor has gone since.
    let mut fewer = next.clone();
    fewer.pictures.pop();
    let mut all = HashMap::from([("film".to_string(), vec![one.clone()])]);
    take(&mut all, "night", One::wallpaper(&fewer, &now));
    assert_eq!(all["film"], []);
    assert_eq!(
        all.get("night"),
        None,
        "it shows again what there was before both"
    );
    assert_eq!(files([vec![one]].iter()), [old.clone(), old]);
    let _ = std::fs::remove_dir_all(&root);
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
