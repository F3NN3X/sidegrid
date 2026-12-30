//! No key of a format is forgotten: each is given something of somebody's, as the schemas say they can be written.
use super::shape::{Shape, Way};
use super::*;

/// What stands there when nobody asks for anything else.
fn least(shape: &Shape, deep: usize) -> Value {
    let parts = shape.ways().iter().map(Way::parts);
    let has = |key: &str| parts.clone().flatten().find_map(|part| part.get(key));
    if let Some(only) = has("const").or_else(|| has("enum")?.get(0)) {
        return only.clone();
    }
    let of = |is: &str| {
        let is_one = |way: &&Way| way.parts().iter().any(|part| part["type"] == is);
        // Some hold others of their kind, and those others: one that doesn't.
        let holds = |way: &&Way| {
            let mut keys = way
                .parts()
                .iter()
                .filter_map(|part| part["required"].as_array());
            keys.any(|keys| {
                keys.iter().filter_map(Value::as_str).any(|key| {
                    let (child, _) = way.at(key);
                    ["array", "object"].iter().any(|is| {
                        let mut parts = child.ways().iter().flat_map(Way::parts);
                        parts.any(|part| part["type"] == *is)
                    })
                })
            })
        };
        shape.ways().iter().filter(is_one).min_by_key(holds)
    };
    if let Some(way) = of("object").filter(|_| of("string").is_none()) {
        return Value::Object(object(way, deep));
    }
    if of("array").is_some() {
        let (inside, count) = shape.items();
        return (0..count).map(|_| least(&inside, deep + 1)).collect();
    }
    match (of("number").or_else(|| of("integer")), of("boolean")) {
        (Some(_), _) => 1.into(),
        (_, Some(_)) => true.into(),
        _ => "x".into(),
    }
}

/// With all it has to have.
fn object(way: &Way, deep: usize) -> Map<String, Value> {
    assert!(deep < 12, "it never ends");
    let all = way
        .parts()
        .iter()
        .filter_map(|part| part["required"].as_array());
    let keys = all.flatten().filter_map(Value::as_str);
    keys.map(|key| (key.to_string(), least(&way.at(key).0, deep + 1)))
        .collect()
}

/// The keys of an object that the format names, and one that somebody makes up when it lets them.
fn keys(way: &Way) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for part in way.parts() {
        found.extend(
            part["properties"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(key, _)| key.clone()),
        );
        if part["additionalProperties"].is_object() {
            found.insert("made-up".into());
        }
    }
    found
}

fn takes_text(way: &Way) -> bool {
    way.parts().iter().any(|part| {
        let is = &part["type"];
        is == "string"
            || is
                .as_array()
                .is_some_and(|all| all.contains(&"string".into()))
    })
}

#[test]
fn whatever_the_schemas_let_somebody_write_is_looked_at() {
    let own = Own {
        connections: vec![("weather".into(), "attic".into())],
        ids: vec!["attic".into()],
        words: vec!["Oslo".into()],
        names: vec!["CPU".into()],
    };
    let known = [Known::builtin()];
    let parts = Parts::of(&known);
    let mut to_do: Vec<(String, Shape)> = ["Screen", "Widget", "Theme", "ThemeChanges"]
        .map(|title| (title.to_string(), Shape::of(title)))
        .to_vec();
    let (mut seen, mut tried) = (BTreeSet::new(), 0);
    while let Some((path, shape)) = to_do.pop() {
        for way in shape.ways() {
            // The same schemas are the same place.
            if !seen.insert(
                way.parts()
                    .iter()
                    .map(|part| std::ptr::from_ref(*part) as usize)
                    .collect::<Vec<_>>(),
            ) {
                continue;
            }
            if way.parts().iter().any(|part| part["items"].is_object()) {
                to_do.push((format!("{path}[]"), shape.items().0));
            }
            for key in keys(way) {
                let (child, _) = way.at(&key);
                // Thirty elements have the same keys from one schema.
                let from = way.parts().iter().rev();
                let mut from = from.filter_map(|part| part["properties"].get(&key));
                let is_new = from
                    .next()
                    .is_none_or(|own| seen.insert(vec![std::ptr::from_ref(own) as usize]));
                if !is_new {
                    continue;
                }
                let here = format!("{path}.{key}");
                to_do.push((here.clone(), child.clone()));
                let (inside, _) = child.items();
                let is_in_list = inside.ways().iter().any(takes_text);
                // An id is a word like any other where none can stand.
                let mut names = ["Id", "ValueName"].iter();
                let has_ids = key.starts_with("connection")
                    || names.any(|name| child.is(name) || inside.is(name));
                if !is_in_list && !child.ways().iter().any(takes_text) {
                    continue;
                }
                for text in [
                    "oslo",
                    "in Oslo",
                    "nas.home.lan",
                    "https://a.example/x",
                    "C:\\x\\y",
                    "attic",
                ] {
                    if text == "attic" && !has_ids {
                        continue;
                    }
                    let mut map = object(way, 0);
                    let given = if is_in_list {
                        json!([text])
                    } else {
                        text.into()
                    };
                    map.insert(key.clone(), given);
                    let mut cleaner = Cleaner::new(&own, &known, &parts);
                    let at = path
                        .rsplit('.')
                        .next()
                        .unwrap_or_default()
                        .trim_end_matches("[]");
                    let stays = cleaner.object(&shape, &mut map, at);
                    let left = Value::Object(map).to_string();
                    let is_told = cleaner.ids.iter().any(|id| id == text);
                    // What names a part of a package is no text, and those that go with it are called otherwise.
                    let is_part = child.is("PartName") || inside.is("PartName");
                    let is_source = here == "Widget.source";
                    let is_id =
                        (child.is("Id") || inside.is("Id")) && !text.contains(['.', ' ', '\\']);
                    tried += 1;
                    assert!(
                        !stays
                            || !left.contains(&json!(text).to_string())
                            || is_told
                            || is_part
                            || is_source
                            || (child.is("Id") || inside.is("Id")) && !is_id,
                        "{here}: {text} is in {left}"
                    );
                    assert!(
                        !stays
                            || is_part
                            || !cleaner.left.is_empty()
                            || is_told
                            || is_source
                            || is_id
                            || child.is("Id")
                            || inside.is("Id"),
                        "{here}: {text} went without a word"
                    );
                }
            }
        }
    }
    assert!(tried > 1000, "{tried}");
}

/// What comes with Sidegrid is nobody's, whatever somebody calls their things.
#[test]
fn an_ordinary_widget_or_screen_stays_whole() {
    let known = [Known::builtin()];
    let parts = Parts::of(&known);
    let own = Own {
        connections: ["obs/obs-studio", "deck/stream-deck", "acme.nas/host/host"]
            .map(|both| both.rsplit_once('/').expect("two"))
            .map(|(of, id)| (of.to_string(), id.to_string()))
            .to_vec(),
        ids: vec!["studio-pc".into()],
        words: vec!["TOWER-PC".into(), "Trondheim".into()],
        names: [
            "CPU",
            "Load",
            "GPU temp",
            "Drives",
            "OBS Studio",
            "Living room",
        ]
        .map(String::from)
        .to_vec(),
    };
    let clean = |title: &str, doc: &Value| {
        let mut left = doc.clone();
        let mut cleaner = Cleaner::new(&own, &known, &parts);
        cleaner.clean(title, &mut left);
        (left, cleaner.left, cleaner.ids)
    };
    let builtin = Known::builtin();
    assert!(builtin.widgets.len() > 40 && !builtin.screens.is_empty());
    let all = builtin.widgets.iter().map(|one| ("Widget", one));
    let all = all.chain(builtin.screens.iter().map(|one| ("Screen", one)));
    let all = all.chain(builtin.themes.iter().map(|one| ("Theme", one)));
    for (title, (name, doc)) in all {
        let (is, left, ids) = clean(title, doc);
        // A deck, a scene and a value that somebody has to have.
        let lost = match name.as_str() {
            "deck" | "tracker" => BTreeSet::from([Left::Thing]),
            "buttons" => BTreeSet::from([Left::Touch]),
            _ => {
                assert_eq!(is, *doc, "{name}");
                BTreeSet::new()
            }
        };
        let left: BTreeSet<Left> = left.into_keys().collect();
        assert!(left == lost && ids.is_empty(), "{name}: {left:?} {ids:?}");
    }
    let rule = |id: &str, show: &str| json!({ "id": id, "title": "CPU", "when": "game.running", "show": show });
    let screen = json!({
        "format": 1, "title": "CPU", "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 2 },
        "theme": "sidegrid/classic",
        "pages": [{ "id": "cpu", "title": "CPU", "cards": [
            { "id": "a", "widget": "sidegrid/cpu", "at": [0, 0, 1, 1], "title": "GPU temp" },
            { "id": "b", "widget": "sidegrid/on-air", "at": [1, 0, 1, 1], "title": "OBS Studio" },
            { "id": "c", "widget": "sidegrid/deck", "at": [2, 0, 1, 1], "title": "Stream Deck" },
            { "id": "d", "widget": "sidegrid/ping", "at": [3, 0, 1, 1], "title": "Host" },
            { "id": "e", "widget": "sidegrid/ping", "at": [0, 1, 1, 1], "title": "My studio PC" }
        ] }],
        "island": { "rules": [rule("u", "CPU {cpu.temp}")] }
    });
    assert_eq!(clean("Screen", &screen).0, screen);

    // One of them that is somebody's goes, with its rule, and that is said.
    let mut other = screen.clone();
    other["pages"][0]["cards"][0]["title"] = "Living room".into();
    other["island"]["rules"] = json!([rule("u", "Living room"), rule("v", "x")]);
    other["rules"] = json!([
        { "id": "w", "when": { "value": "pc.name", "is": "TOWER-PC" }, "page": "cpu" }
    ]);
    let (doc, left, _) = clean("Screen", &other);
    assert!(!doc.to_string().contains("Living"), "{doc}");
    assert_eq!(doc["island"]["rules"].as_array().map(Vec::len), Some(1));
    assert_eq!(
        left[&Left::Rule],
        BTreeSet::from(["".to_string(), "CPU".to_string()])
    );

    // A card that waits for something of somebody's stays, and is always there.
    let mut waits = screen.clone();
    waits["pages"][0]["cards"][0]["when"] = json!({ "value": "pc.name", "is": "TOWER-PC" });
    waits["pages"][0]["cards"][0]["closes"] = true.into();
    waits["pages"][0]["cards"][1]["when"] = "game.running".into();
    let (doc, left, _) = clean("Screen", &waits);
    let mut wanted = screen.clone();
    wanted["pages"][0]["cards"][1]["when"] = "game.running".into();
    assert_eq!(doc, wanted);
    assert_eq!(left[&Left::Waits].len(), 1);

    // An id is found where one can stand.
    assert!(own.is_in_code("studio-pc", &parts) && !own.is_in_code("obs-studio", &parts));
    let is = |text: &str| own.find(text, false, &parts).is_some();
    assert!(is("In Trondheim") && !is("The studio PC"));
    // The clock knows Oslo by name, and somebody lives there.
    assert!(!super::common::is_common("Oslo") && super::common::is_common("cpu"));
}

/// Settings, their presets and what a card chooses are typed by the widget and not by the format.
/// Good test, it found this: an id of a chat channel would have gone out with a shared screen.
#[test]
fn what_a_widget_lets_somebody_choose_is_looked_at_as_what_it_is() {
    let own = Own {
        connections: vec![("weather".into(), "attic".into())],
        ids: vec!["attic".into()],
        words: vec!["Oslo".into(), "TOWER-PC".into()],
        names: vec!["Load".into()],
    };
    let known = [Known::builtin()];
    let parts = Parts::of(&known);
    let mut doc = json!({
        "format": 1, "title": "Any", "icon": "cpu",
        "settings": [
            { "type": "text", "id": "a", "title": "Oslo", "default": "Oslo" },
            { "type": "value", "id": "b", "title": "B", "default": "weather.attic.temp" },
            { "type": "choice", "id": "c", "title": "C", "default": "oslo",
              "options": [{ "value": "oslo", "title": "Here" }, { "value": "x", "title": "In Oslo" }, { "value": "y", "title": "Y" }] },
            { "type": "choice", "id": "d", "title": "D", "from": "obs.scenes", "default": "Scene seven" },
            { "type": "action", "id": "e", "title": "E", "default": { "do": "obs.scene", "with": { "scene": "Scene seven" } } },
            { "type": "list", "id": "f", "title": "F", "fields": [{ "type": "text", "id": "g", "title": "G", "default": "Oslo" }],
              "default": [{ "g": "Oslo" }] },
            { "type": "action", "id": "i", "title": "I", "default": { "do": "openrgb.color", "with": { "color": "#ff8800" } } },
            { "type": "action", "id": "j", "title": "J", "default": { "do": "openrgb.color", "with": { "color": "Attic lamp" } } },
            { "type": "action", "id": "k", "title": "K", "default": { "do": "openrgb.color", "with": { "color": "#ff8800", "device": "1f2e3d" } } },
            { "type": "values", "id": "h", "title": "H", "default": ["cpu.load", "batteries.my-phone.level", "discord.room.410020030040050060.name", "drives.c.free"] },
            { "type": "action", "id": "l", "title": "L", "default": { "do": "discord.join", "with": { "channel": "410020030040050060" } } },
            { "type": "choice", "id": "m", "title": "M", "from": "discord.channels", "many": true, "default": ["410020030040050060"] }
        ],
        "presets": [{ "id": "p", "title": "Oslo", "settings": { "a": "Oslo", "c": "oslo", "d": "Scene seven", "h": ["cpu.load"] } }],
        "view": { "col": [
            { "number": "{cpu.load}" },
            { "text": "x", "if": { "value": "pc.name", "is": "TOWER-PC" } },
            { "text": "y", "if": { "value": "pc.name", "has": "TOWER-PC" } },
            { "text": "z", "if": { "all": ["cpu.load", { "value": "pc.name", "not": ["a", "TOWER-PC"] }] } }
        ] }
    });
    let mut cleaner = Cleaner::new(&own, &known, &parts);
    cleaner.clean("Widget", &mut doc);
    let text = doc.to_string().to_lowercase();
    for word in [
        "oslo",
        "attic",
        "scene seven",
        "tower-pc",
        "410020030040050060",
    ] {
        assert!(!text.contains(word), "{word}: {doc}");
    }
    assert_eq!(doc["settings"][1]["default"], "weather.temp");
    assert_eq!(doc["settings"][2]["default"], "x");
    let color = json!({ "do": "openrgb.color", "with": { "color": "#ff8800" } });
    assert_eq!(doc["settings"][6]["default"], color, "a color is nobody's");
    assert_eq!(doc["settings"][7].get("default"), None);
    assert_eq!(doc["settings"][8].get("default"), None);
    assert_eq!(
        doc["settings"][9]["default"],
        json!(["cpu.load", "drives.c.free"]),
        "“Load” is no name here"
    );
    assert_eq!(doc["view"]["col"], json!([{ "number": "{cpu.load}" }]));
    let mut sink = crate::Sink::new("");
    crate::explain::check("Widget", &doc, &mut sink);
    assert!(sink.findings.is_empty(), "{:?}", sink.findings);
}
