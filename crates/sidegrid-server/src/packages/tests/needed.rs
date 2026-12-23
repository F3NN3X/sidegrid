//! A package that is put in can make another one's screen do more. That one is asked about too, and what wasn't asked about isn't so.
use super::*;
use sidegrid_formats::installed::Use;
use sidegrid_formats::screen::{Shown, screen};

const ANY: &str = "acme.any";
const DESK: &str = "acme.desk";
const NAS: &str = "acme.nas";

/// A package as its files.
struct Made<'a> {
    id: &'a str,
    version: &'a str,
    author: &'a str,
    needs: Value,
    files: Vec<(&'a str, Value)>,
}

fn made<'a>(id: &'a str, version: &'a str, needs: &[(&str, &str)]) -> Made<'a> {
    let needs = needs.iter().map(|(id, v)| ((*id).to_string(), (*v).into()));
    Made {
        id,
        version,
        author: "Acme",
        needs: Value::Object(needs.collect()),
        files: Vec::new(),
    }
}

impl<'a> Made<'a> {
    fn with(mut self, file: &'a str, doc: Value) -> Self {
        self.files.push((file, doc));
        self
    }

    /// A screen with one card, and with more of its own.
    fn desk(self, card: &Value, more: &Value) -> Self {
        let mut card = card.clone();
        (card["id"], card["at"]) = ("a".into(), json!([0, 0, 1, 1]));
        let mut doc = json!({
            "format": 1, "title": "Desk", "size": { "width": 800, "height": 480 },
            "grid": { "columns": 4, "rows": 2 }, "theme": "sidegrid/classic",
            "pages": [{ "id": "one", "title": "One", "cards": [card] }]
        });
        for (key, value) in more.as_object().into_iter().flatten() {
            doc[key] = value.clone();
        }
        self.with("screens/desk/screen.json", doc)
    }

    fn file(&self, scratch: &Scratch) -> Vec<u8> {
        let folder = scratch.0.join("made").join(self.id);
        let _ = fs::remove_dir_all(&folder);
        let manifest = json!({
            "format": 1, "title": self.id, "version": self.version, "author": self.author, "license": "MIT",
            "needs": { "packages": self.needs }
        });
        for (file, doc) in [("sidegrid.json", &manifest)]
            .into_iter()
            .chain(self.files.iter().map(|(file, doc)| (*file, doc)))
        {
            let file = folder.join(file);
            fs::create_dir_all(file.parent().expect("a folder")).expect("made");
            fs::write(file, doc.to_string()).expect("written");
        }
        match packed(&folder, &setup()) {
            Ok(file) => file,
            Err(why) => panic!("{}: {why:?}", self.id),
        }
    }
}

/// A widget with these settings and this in it.
fn any(version: &str, settings: Value, view: Value) -> Made<'_> {
    let widget =
        json!({ "format": 1, "title": "Any", "icon": "cpu", "settings": settings, "view": view });
    made(ANY, version, &[]).with("widgets/any/widget.json", widget)
}

fn text() -> Value {
    json!([{ "type": "text", "id": "text", "title": "Text", "default": "" }])
}

/// It shows the text it is given, as text.
fn plain(version: &str) -> Made<'_> {
    any(version, text(), json!({ "text": "{set.text}" }))
}

fn card(text: &str) -> Value {
    json!({ "widget": "acme.any/any", "settings": { "text": text } })
}

/// A plugin with a value that can be private.
fn nas(version: &str, is_private: bool) -> Made<'_> {
    let plugin = json!({
        "format": 1,
        "connections": [{ "id": "main", "title": "NAS", "address": "yours",
            "fields": [{ "type": "secret", "id": "key", "title": "Key" }], "auth": { "bearer": "key" } }],
        "asks": { "all": { "every": 30, "get": { "all": "all" } } },
        "values": { "diary": { "label": "Diary", "type": "text", "private": is_private } }
    });
    made(NAS, version, &[]).with("plugin/plugin.json", plugin)
}

fn offered(packages: &Packages, scratch: &Scratch, made: &Made<'_>) -> Value {
    super::offered(packages, &made.file(scratch))
}

fn yes(packages: &Packages, told: &Value) -> Result<(), Not> {
    packages.install(told["offer"].as_str().expect("a name"), true, None)
}

fn put_in(packages: &Packages, scratch: &Scratch, made: &Made<'_>) -> Value {
    let told = offered(packages, scratch, made);
    yes(packages, &told).expect("installed");
    told
}

/// What is asked for this one, as the ids and whether it works.
fn of_other(told: &Value, id: &str) -> Option<(Vec<String>, bool)> {
    let all = told["others"].as_array().expect("a list");
    let own = all.iter().find(|other| other["id"] == id)?;
    let asks = own["asks"].as_array().expect("a list").iter();
    let asks = asks.map(|ask| ask["say"].as_str().expect("a sentence").to_string());
    Some((asks.collect(), own["works"] == true))
}

fn agreed(scratch: &Scratch, id: &str) -> Vec<String> {
    let agreed = &scratch.list().packages[id].agreed;
    agreed.iter().map(|a| a.id.clone()).collect()
}

fn desk(scratch: &Scratch) -> Shown {
    screen(&scratch.data(), "acme.desk/desk").expect("the screen")
}

#[test]
fn what_an_update_takes_a_text_of_another_ones_card_for_is_asked() {
    let typed = |kind: &str| json!([{ "type": kind, "id": "text", "title": "Text" }]);
    let two = json!([
        { "type": "value", "id": "text", "title": "Text", "default": "cpu.load" },
        { "type": "text", "id": "w", "title": "W", "default": "today" }
    ]);
    let value = json!({ "number": "{set.text}" });
    let rows = [
        // The text of the card, what the next version makes of it, what is asked for the desk, and what for the widget itself.
        (
            "agents.claude.{set.w}",
            any("2.0.0", two, value.clone()),
            "private:agents.claude.today",
            "typed:value:any/text",
        ),
        (
            "https://a.example/x",
            any("2.0.0", text(), json!({ "web": "{set.text}" })),
            "web:a.example",
            "typed:page:any/text",
        ),
        (
            "https://a.example/x.png",
            any("2.0.0", typed("picture"), json!({ "image": "set.text" })),
            "pictures:a.example",
            "typed:picture:any/text",
        ),
        (
            "mine/diary",
            any(
                "2.0.0",
                text(),
                json!({ "button": "x", "tap": { "screen": "{set.text}" } }),
            ),
            "screen:mine/diary",
            "typed:screen:any/text",
        ),
    ];
    for (n, (text, newer, want, own)) in rows.into_iter().enumerate() {
        let scratch = Scratch::new(&format!("reads-{n}"));
        let packages = scratch.open();
        put_in(&packages, &scratch, &plain("1.0.0"));
        let first = made(DESK, "1.0.0", &[(ANY, "1.0.0")]).desk(&card(text), &json!({}));
        let first = put_in(&packages, &scratch, &first);
        assert!(!agreed(&scratch, DESK).contains(&want.into()), "{first}");
        // The same again is no question.
        let same = offered(&packages, &scratch, &plain("1.1.0"));
        assert_eq!((&same["ask"], &same["others"]), (&"no".into(), &json!([])));
        packages
            .install(same["offer"].as_str().expect("a name"), false, None)
            .expect("installed");
        assert!(desk(&scratch).gone.is_empty(), "it goes on with it");

        let told = offered(&packages, &scratch, &newer);
        assert_eq!(told["ask"], "yes", "{text}: {told}");
        let (asks, works) = of_other(&told, DESK).expect("asked about");
        assert!(works && !asks.is_empty(), "{text}: {asks:?}");
        let name = told["offer"].as_str().expect("a name");
        assert!(matches!(packages.install(name, false, None), Err(Not::Ask)));
        yes(&packages, &told).expect("installed");
        assert!(agreed(&scratch, DESK).contains(&want.into()), "{text}");
        assert!(desk(&scratch).gone.is_empty());
        // The user's own screens can have such a text too.
        assert!(agreed(&scratch, ANY).contains(&own.into()), "{text}");
    }
}

#[test]
fn one_that_doesnt_work_with_it_any_more_does_nothing_with_it() {
    let scratch = Scratch::new("unfit");
    let packages = scratch.open();
    put_in(&packages, &scratch, &nas("1.0.0", true));
    put_in(&packages, &scratch, &plain("1.0.0"));
    // It is only text now, and it doesn't say that it needs that package.
    let text = card("pkg.acme.nas.main.diary");
    let first = made(DESK, "1.0.0", &[(ANY, "1.0.0")]).desk(&text, &json!({}));
    put_in(&packages, &scratch, &first);
    let reads = |version: &'static str| {
        let value =
            json!([{ "type": "value", "id": "text", "title": "Text", "default": "cpu.load" }]);
        any(version, value, json!({ "number": "{set.text}" }))
    };
    let told = put_in(&packages, &scratch, &reads("2.0.0"));
    assert_eq!(of_other(&told, DESK), Some((vec![], false)));
    let shown = desk(&scratch);
    assert!(shown.uses.values.is_empty(), "{:?}", shown.uses.values);
    assert_eq!(shown.lacks.get(ANY), Some(&Use::Unfit));
    let all = packages.told().expect("told")["packages"].clone();
    let own = all.as_array().expect("a list").iter();
    let own = own.clone().find(|own| own["id"] == DESK).expect("listed");
    assert!(
        own["say"]
            .as_str()
            .is_some_and(|say| say.contains("acme.any 2.0.0")),
        "{own}"
    );
    // That is said once. And when it works again it goes on.
    let again = offered(&packages, &scratch, &reads("2.1.0"));
    assert_eq!(
        (&again["ask"], &again["others"]),
        (&"no".into(), &json!([]))
    );
    put_in(&packages, &scratch, &plain("3.0.0"));
    assert!(desk(&scratch).gone.is_empty());
}

#[test]
fn a_value_that_turns_private_is_asked_wherever_a_screen_has_it() {
    let diary = "pkg.acme.nas.*.diary";
    let clock = json!({ "widget": "sidegrid/cpu" });
    let places = [
        (
            json!({ "widget": "sidegrid/value", "settings": { "value": diary } }),
            json!({}),
        ),
        (
            clock.clone(),
            json!({ "rules": [{ "id": "r", "when": { "value": diary, "is": "x" }, "page": "one" }] }),
        ),
        (
            clock.clone(),
            json!({ "island": { "idle": ["values"], "values": [{ "value": diary }] } }),
        ),
        (
            clock,
            json!({ "background": { "picture": "{pkg.acme.nas.*.diary}.png" } }),
        ),
    ];
    for (n, (card, more)) in places.into_iter().enumerate() {
        let scratch = Scratch::new(&format!("private-{n}"));
        let packages = scratch.open();
        put_in(&packages, &scratch, &nas("1.0.0", false));
        let first = made(DESK, "1.0.0", &[(NAS, "1.0.0")]).desk(&card, &more);
        put_in(&packages, &scratch, &first);
        let told = put_in(&packages, &scratch, &nas("2.0.0", true));
        let asked = of_other(&told, DESK);
        assert_eq!(
            asked,
            Some((vec!["Can show: Diary.".into()], true)),
            "{more}"
        );
        assert!(agreed(&scratch, DESK).contains(&"private:pkg.acme.nas.diary".into()));
    }
}

#[test]
fn what_was_agreed_for_one_that_was_changed_by_hand_stays_agreed() {
    let scratch = Scratch::new("kept-agreed");
    let packages = scratch.open();
    put_in(&packages, &scratch, &plain("1.0.0"));
    put_in(&packages, &scratch, &nas("1.0.0", true));
    let rule = json!({ "rules": [{ "id": "r", "when": { "value": "pkg.acme.nas.*.diary", "is": "x" }, "page": "one" }] });
    let first = made(DESK, "1.0.0", &[(ANY, "1.0.0"), (NAS, "1.0.0")]).desk(&card("x"), &rule);
    put_in(&packages, &scratch, &first);
    let before = agreed(&scratch, DESK);
    let diary = "private:pkg.acme.nas.diary".to_string();
    assert!(before.contains(&diary), "{before:?}");

    let file = scratch
        .data()
        .join("packages")
        .join(NAS)
        .join("sidegrid.json");
    let was = fs::read(&file).expect("read");
    fs::write(&file, [&was[..], b" "].concat()).expect("changed");
    sidegrid_formats::installed::look_again(&scratch.data(), Some(NAS));
    let told = put_in(&packages, &scratch, &plain("1.1.0"));
    assert_eq!(told["ask"], "no", "{told}");
    assert!(agreed(&scratch, DESK).contains(&diary));
}

#[test]
fn one_by_somebody_else_under_its_name_is_checked_with_those_that_need_it() {
    let scratch = Scratch::new("somebody");
    let packages = scratch.open();
    put_in(&packages, &scratch, &plain("2.0.0"));
    let page = card("https://a.example/x");
    let first = made(DESK, "1.0.0", &[(ANY, "2.0.0")]).desk(&page, &json!({}));
    put_in(&packages, &scratch, &first);
    packages.remove(ANY, false).expect("removed");
    let web = |version: &'static str| Made {
        author: "Somebody",
        ..any(version, text(), json!({ "web": "{set.text}" }))
    };
    // Too old for it: it is said, and the desk doesn't draw it.
    let told = put_in(&packages, &scratch, &web("1.0.0"));
    assert_eq!(of_other(&told, DESK), Some((vec![], false)));
    assert_eq!(desk(&scratch).lacks.get(ANY), Some(&Use::Unfit));
    packages.remove(ANY, false).expect("removed");
    let told = put_in(&packages, &scratch, &web("2.0.0"));
    let (asks, works) = of_other(&told, DESK).expect("asked about");
    assert!(works && asks == ["Shows web pages from a.example."]);
    assert!(desk(&scratch).gone.is_empty());
}

#[test]
fn a_chain_and_a_ring_of_packages_are_checked_link_by_link() {
    let scratch = Scratch::new("chain");
    let packages = scratch.open();
    let widget = |shown: &str| {
        json!({ "format": 1, "title": "Own", "icon": "cpu",
            "settings": [{ "type": "text", "id": "text", "title": "Text", "default": "" }], "view": { "text": shown } })
    };
    let page = "https://a.example/x";
    // desk needs mid, and mid needs any.
    let mid = |version: &'static str, needs: &[(&str, &str)], shown: &str| {
        made("acme.mid", version, needs)
            .with("widgets/own/widget.json", widget(shown))
            .desk(&card(page), &json!({}))
    };
    put_in(&packages, &scratch, &plain("1.0.0"));
    let needs_any = [(ANY, "1.0.0")];
    put_in(&packages, &scratch, &mid("1.0.0", &needs_any, "{set.text}"));
    let own = json!({ "widget": "acme.mid/own", "settings": { "text": page } });
    let first = made(DESK, "1.0.0", &[("acme.mid", "1.0.0")]).desk(&own, &json!({}));
    put_in(&packages, &scratch, &first);

    // Each asks for who uses it, and both one after the other change nobody else.
    let web = json!({ "web": "{set.text}" });
    let told = put_in(&packages, &scratch, &any("2.0.0", text(), web.clone()));
    assert!(of_other(&told, "acme.mid").is_some_and(|(asks, works)| works && asks.len() == 1));
    assert_eq!(of_other(&told, DESK), None);
    let mut next = mid("2.0.0", &needs_any, "{set.text}");
    next.files[0].1["view"] = web.clone();
    let told = put_in(&packages, &scratch, &next);
    assert!(of_other(&told, DESK).is_some_and(|(asks, works)| works && asks.len() == 1));
    assert!(desk(&scratch).gone.is_empty());

    // Two that need each other: any has a screen now with a card of mid.
    let ring = |version: &'static str, view: Value| {
        let mut ring = any(version, text(), view).desk(&own, &json!({}));
        ring.needs = json!({ "acme.mid": "1.0.0" });
        ring
    };
    put_in(&packages, &scratch, &ring("3.0.0", web));
    let picture = json!({ "button": "x", "tap": { "screen": "{set.text}" } });
    let told = put_in(&packages, &scratch, &ring("4.0.0", picture));
    assert!(of_other(&told, "acme.mid").is_none_or(|(asks, works)| works && asks.len() == 1));
    for name in ["acme.mid/desk", "acme.any/desk"] {
        let shown = screen(&scratch.data(), name);
        assert!(shown.is_some_and(|shown| shown.gone.is_empty()), "{name}");
    }
}

#[test]
fn one_that_came_while_the_user_thought_makes_it_another_question() {
    let scratch = Scratch::new("late");
    let packages = scratch.open();
    put_in(&packages, &scratch, &plain("1.0.0"));
    let told = offered(
        &packages,
        &scratch,
        &any("2.0.0", text(), json!({ "web": "{set.text}" })),
    );
    let page = card("https://a.example/x");
    let first = made(DESK, "1.0.0", &[(ANY, "1.0.0")]).desk(&page, &json!({}));
    put_in(&packages, &scratch, &first);
    let before = scratch.list();
    let late = yes(&packages, &told);
    assert!(matches!(late, Err(Not::Files(Refused::Stale(_)))));
    assert_eq!(scratch.list(), before, "nothing of it is written");
}

#[test]
fn a_list_that_cant_be_written_changes_what_nobody_agreed_to() {
    let scratch = Scratch::new("all-old");
    let packages = scratch.open();
    put_in(&packages, &scratch, &plain("1.0.0"));
    let page = card("https://a.example/x");
    let first = made(DESK, "1.0.0", &[(ANY, "1.0.0")]).desk(&page, &json!({}));
    put_in(&packages, &scratch, &first);
    let web = any("2.0.0", text(), json!({ "web": "{set.text}" }));
    let told = offered(&packages, &scratch, &web);
    let before = scratch.list();
    let held = held::hold(&scratch.data().join(INSTALLED));
    assert!(yes(&packages, &told).is_err());
    assert_eq!(scratch.list(), before);
    assert!(desk(&scratch).gone.is_empty());
    drop(held);
    yes(&packages, &told).expect("installed");
    let after = scratch.list();
    assert!(
        after.packages[ANY] != before.packages[ANY]
            && after.packages[DESK] != before.packages[DESK]
    );
}

#[test]
fn what_goes_in_together_is_compared_with_what_the_user_agreed_to() {
    let diary =
        json!({ "widget": "sidegrid/value", "settings": { "value": "pkg.acme.nas.*.diary" } });
    let clock = json!({ "widget": "sidegrid/cpu" });
    let desk = |version: &'static str, card: &Value| {
        made(DESK, version, &[(NAS, "1.0.0")]).desk(card, &json!({}))
    };
    let more = "Can show: Diary.";
    let says = |asks: &Value| {
        let mut asks = asks.as_array().expect("a list").iter();
        asks.any(|ask| ask["say"] == more)
    };
    // The card of the desk that is here, and whether the new desk goes in last, as when it needs the new one.
    for (n, (card, is_last)) in [(&diary, true), (&clock, true), (&diary, false)]
        .into_iter()
        .enumerate()
    {
        let scratch = Scratch::new(&format!("together-{n}"));
        let packages = scratch.open();
        let offer = |all: &[&Made<'_>]| {
            let all = all.iter().map(|own| {
                let file = own.file(&scratch);
                signed(&scratch, (own.id, own.version), file)
            });
            let all: Vec<_> = all.collect();
            packages.offer_signed(&all).expect("packages")
        };
        for first in [nas("1.0.0", false), desk("1.0.0", card)] {
            yes(&packages, &offer(&[&first])).expect("installed");
        }
        let (nas, desk) = (nas("2.0.0", true), desk("2.0.0", &diary));
        let told = offer(&if is_last {
            [&nas, &desk]
        } else {
            [&desk, &nas]
        });
        assert_eq!(told["ask"], "yes", "{told}");
        if is_last {
            assert!(says(&told["asks"]), "{told}");
            // The old desk would show it too, so it isn't used with the new one, and that is said.
            let leaves = (n == 0).then(|| json!([DESK]));
            assert_eq!(told["needed"][0].get("leaves"), leaves.as_ref(), "{told}");
        } else {
            let asked = of_other(&told, DESK);
            assert_eq!(asked, Some((vec![more.into()], true)), "{told}");
        }
        yes(&packages, &told).expect("installed");
        assert!(agreed(&scratch, DESK).contains(&"private:pkg.acme.nas.diary".into()));
        assert!(super::needed::desk(&scratch).gone.is_empty());
    }
}

#[test]
fn one_that_is_off_goes_on_with_what_was_updated_meanwhile() {
    let scratch = Scratch::new("off-meanwhile");
    let packages = scratch.open();
    let root = scratch.data();
    put_in(&packages, &scratch, &plain("1.0.0"));
    let first = made(DESK, "1.0.0", &[(ANY, "1.0.0")]).desk(&card("x"), &json!({}));
    put_in(&packages, &scratch, &first);
    let mut market = Market::default();
    let off = Off {
        file: scratch.list().packages[DESK].file.clone(),
        state: State::Unvouched,
        why: "Its key was taken back".into(),
    };
    market.off.insert(DESK.into(), off);
    let market = serde_json::to_vec(&market).expect("JSON");
    fs::write(root.join(MARKET), market).expect("written");
    assert_eq!(installed::state(&root, DESK), Use::Unvouched);
    put_in(&packages, &scratch, &plain("1.1.0"));
    // It is signed again.
    fs::remove_file(root.join(MARKET)).expect("it goes");
    assert_eq!(installed::state(&root, DESK), Use::Yes);
    assert_eq!(installed::state_for(&root, Some(DESK), ANY), Use::Yes);
}
