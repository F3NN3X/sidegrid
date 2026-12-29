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

/// A step of a scene, as the scene does it.
async fn step(values: &Values, all: &mut Kept, command: &str, with: Value) {
    let with = map(with);
    let one = One::sent(values, command, &with).expect("it goes back");
    keep(all, one);
    let went = ask_of(values, "night", command, with, false).await;
    assert!(went.is_ok(), "{command}");
}

async fn go_back(values: &Values, all: &Kept) -> Vec<Result<(), String>> {
    let mut went = Vec::new();
    for one in all.iter().rev() {
        let Thing::Sent(command, of) = &one.thing else {
            panic!("only sound here");
        };
        went.push(sent(values, one, command, of).await);
    }
    went
}

#[test]
fn only_what_is_still_as_the_scene_left_it_goes_back() {
    let root = std::env::temp_dir().join(format!("sidegrid-scene-back-{}", std::process::id()));
    let sound = Arc::new(Mutex::new(vec![(80, false), (60, true)]));
    let sources: [Arc<dyn Source>; 1] = [Arc::new(Sound(Arc::clone(&sound)))];
    let store = Arc::new(Store::open(&root, "2.0.0"));
    let history = Arc::new(History::open(Arc::clone(&store)));
    let values = Values::new(Arc::clone(&store), Arc::clone(&history), &sources);
    let unread = One::sent(
        &values,
        "audio.level",
        &map(json!({ "channel": "output:0", "value": 9 })),
    );
    let unread = vec![unread.expect("it goes back")];
    assert!(!can(&unread), "nobody could say how it was");
    let with = map(json!({ "on": true }));
    let mut call = One::sent(&values, "discord.mute", &with).expect("it goes back");
    assert!(call.told(&json!(false)), "Discord says so with its answer");
    assert!(can(&vec![call]));

    let running = run::Sources::start(sources.into(), &values).expect("started");
    let waits = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .expect("a runtime");
    waits.block_on(all_of_it(&values, &store, &sound));
    running.stop();
    history.close();
    let _ = std::fs::remove_dir_all(&root);
}

async fn all_of_it(values: &Values, store: &Store, sound: &Mutex<Vec<(u64, bool)>>) {
    let is_there = async {
        while !is_output(values, &json!("output:0"))
            || !values.look(|held, _, _| held.is_ok("audio"))
        {
            tokio::time::sleep(LOOKS).await;
        }
    };
    let patience = Duration::from_secs(10);
    tokio::time::timeout(patience, is_there)
        .await
        .expect("it runs");
    let now = || sound.lock().expect("sound").clone();

    let mut all = Kept::new();
    step(
        values,
        &mut all,
        "audio.level",
        json!({ "channel": "output:0", "value": 30 }),
    )
    .await;
    // It is pressed before anybody has said what came of it.
    assert_eq!(go_back(values, &all).await, [Ok(())]);
    assert_eq!(now(), [(80, false), (60, true)]);

    all.clear();
    step(
        values,
        &mut all,
        "audio.level",
        json!({ "channel": "output:0", "value": 30 }),
    )
    .await;
    step(
        values,
        &mut all,
        "audio.mute",
        json!({ "channel": "output:0" }),
    )
    .await;
    step(
        values,
        &mut all,
        "audio.mute",
        json!({ "channel": "output:1", "on": true }),
    )
    .await;
    assert_eq!(all.len(), 2, "what was so already is left out");
    settled(
        values,
        ("audio.level", &map(json!({ "channel": "output:0" }))),
        &json!(30),
        Some(patience),
    )
    .await;
    // Run once more: what the scene left isn't what it was before.
    step(
        values,
        &mut all,
        "audio.level",
        json!({ "channel": "output:0", "value": 20 }),
    )
    .await;
    assert_eq!(all[0].before, 80);
    // Somebody turns it up.
    let other = map(json!({ "channel": "output:0", "value": 50 }));
    values
        .ask("audio", "audio.level", other)
        .await
        .expect("done");
    settled(
        values,
        ("audio.level", &map(json!({ "channel": "output:0" }))),
        &json!(50),
        Some(patience),
    )
    .await;
    assert_eq!(
        go_back(values, &all).await,
        [Ok(()), Err(SINCE.to_string())]
    );
    assert_eq!(now(), [(50, false), (60, true)]);

    let kept = HashMap::from([("night".to_string(), all)]);
    write(store, &kept);
    let mut read = read(store);
    let mut own = kept["night"].clone();
    own.iter_mut().for_each(|one| one.at = None);
    assert_eq!(read.remove("night"), Some(own));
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
    assert_eq!(super::paper(&paper, &one).await, Ok(()));
    assert_eq!((&shows().pictures[0].1, shows().position), (&old, 2));

    paper.put(&next).expect("set");
    made.0.lock().expect("the desktop").pictures[0].1 = root.join("state/other.jpg");
    std::fs::write(root.join("state/other.jpg"), "other").expect("written");
    assert_eq!(super::paper(&paper, &one).await, Err(SINCE.into()));
    made.0.lock().expect("the desktop").is_slideshow = true;
    let why = super::paper(&paper, &one).await.expect_err("a slideshow");
    assert!(why.contains("slideshow"), "{why}");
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
