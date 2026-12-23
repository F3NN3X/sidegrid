//! A screen with every kind of part, each with something private in it: what is left of it still is a screen, for somebody else.
use super::given::{SECRETS, is_clean, screen, unpacked};
use super::*;
use std::collections::BTreeMap;

fn left(told: &Value) -> String {
    told["left"].to_string()
}

/// The one file of this package that ends so, as JSON.
fn doc(files: &BTreeMap<String, Vec<u8>>, end: &str) -> Value {
    let found = files.iter().find(|(name, _)| name.ends_with(end));
    let (_, bytes) = found.unwrap_or_else(|| panic!("{end} of {:?}", files.keys()));
    serde_json::from_slice(bytes).expect("JSON")
}

fn private_touch() -> Value {
    json!({ "do": "obs.scene", "with": { "scene": "Scene seven" } })
}

fn every_part() -> Value {
    let is_here = json!({ "value": "pc.name", "is": "TOWER-PC" });
    let key = |id: &str, tap: Value| json!({ "id": id, "title": "Go", "icon": "play", "tap": tap });
    let page_keys = json!([
        { "page": "oslo", "title": "One", "icon": "home" }, { "page": "two", "title": "Two" }
    ]);
    json!({
        "format": 1, "title": "Rack", "about": "Oslo", "size": { "width": 1920, "height": 960 },
        "grid": { "columns": 12, "rows": 8 }, "theme": "sidegrid/classic", "font": "serif",
        "background": { "picture": "files/camwrote.jpg", "dim": 20 },
        "pages": [
            { "id": "oslo", "title": "Oslo", "icon": { "letters": "me" }, "badge": is_here, "theme": "mine/neon",
              "background": { "picture": "https://cam.example.com/a.jpg", "blur": 4 }, "cards": [
                { "id": "anna", "widget": "sidegrid/cpu", "at": [0, 0, 2, 2], "title": "anna",
                  "swipe": { "left": { "page": "two" }, "right": private_touch(), "if": is_here },
                  "hold": { "keys": [{ "title": "Oslo", "tap": { "page": "two" } }, { "title": "B", "tap": private_touch() }] },
                  "backdrop": { "picture": "files/none.jpg", "dim": 40 } },
                { "id": "b", "widget": "sidegrid/clock", "at": [2, 0, 2, 2], "icon": "files/none.png",
                  "tap": [{ "page": "oslo" }, private_touch()] },
                { "id": "c", "widget": "mine/nas", "at": [4, 0, 2, 2], "connection": "cellar",
                  "values": { "cpu.temp": { "label": "My hot chip", "unit": "oslo" } } },
                { "id": "d", "widget": "sidegrid/page-keys", "at": [6, 0, 2, 2], "settings": { "pages": page_keys } },
                { "id": "e", "widget": "sidegrid/picture", "at": [8, 0, 2, 2], "settings": { "picture": "mine/large.png" } },
                { "id": "f", "widget": "mine/oslo-weather", "at": [10, 0, 2, 2] }
            ] },
            { "id": "two", "title": "Two", "cards": [
                { "id": "g", "widget": "sidegrid/page-keys", "at": [0, 0, 2, 2], "settings": { "pages": page_keys } }
            ] }
        ],
        "rules": [
            { "id": "r", "when": { "all": ["game.running", is_here] }, "page": "oslo" },
            { "id": "s", "when": "game.running", "page": "oslo" }
        ],
        "pinned": [
            { "id": "p", "edge": "left", "size": 40, "rail": [key("k", private_touch()), { "space": true }] },
            { "id": "q", "edge": "top", "size": 40, "name": "Oslo", "rail": [
                { "pages": true }, key("l", json!({ "page": "oslo" })), key("m", private_touch()),
                key("n", json!([private_touch()])), { "id": "o", "widget": "mine/nas", "connection": "cellar" }
            ] },
            { "id": "t", "edge": "right", "size": 40, "widget": "sidegrid/cpu", "title": "anna", "pages": ["oslo"],
              "backdrop": { "picture": "https://cam.example.com/b.jpg", "dim": 4 } }
        ],
        "island": {
            "font": "camfont", "idle": ["time", "values"], "values": [{ "value": "deck.livingroom.none", "label": "Anna" }],
            "rules": [
                { "id": "u", "title": "Oslo", "when": "game.running", "show": "Go", "open": { "col": [
                    { "text": "In Oslo" }, { "button": "Go", "tap": private_touch() }, { "number": "{cpu.load}" }
                ] }, "tap": private_touch() },
                { "id": "v", "title": "V", "when": { "value": "pc.name", "has": "TOWER-PC" }, "show": "x" },
                { "id": "w", "title": "W", "when": "game.running", "show": "{pc.name} of Anna" }
            ]
        }
    })
}

/// Somebody with that screen, and "Anna" is the name of one of their values.
fn with_every_part(name: &str) -> (Scratch, Arc<Packages>, Vec<u8>) {
    let scratch = Scratch::new(name);
    let packages = scratch.open();
    let plugin = scratch.plugin();
    install(&packages, &plugin);
    scratch.somebody();
    scratch.says(
        "state/settings.json",
        &json!({ "format": 1, "names": { "cpu.temp": "My hot chip", "gpu.temp": "Anna", "cpu.load": "Load" } }),
    );
    // More than a file in a package can be, of what can't be made smaller.
    let noise = image::RgbImage::from_fn(2700, 2700, |x, y| {
        let n = x
            .wrapping_mul(2_654_435_761)
            .wrapping_add(y.wrapping_mul(1_597_334_677));
        let n = (n ^ (n >> 15)).wrapping_mul(2_246_822_519);
        image::Rgb(
            (n ^ (n >> 13)).to_le_bytes()[..3]
                .try_into()
                .expect("three"),
        )
    });
    let mut large = Vec::new();
    noise
        .write_to(
            &mut std::io::Cursor::new(&mut large),
            image::ImageFormat::Png,
        )
        .expect("a picture");
    assert!(large.len() > 20_000_000);
    scratch.has("mine/files/large.png", &large);
    scratch.says(
        "mine/widgets/oslo-weather/widget.json",
        &json!({
            "format": 1, "title": "Oslo", "icon": "cpu", "script": "view.js", "reads": ["cpu.load"]
        }),
    );
    scratch.has(
        "mine/widgets/oslo-weather/view.js",
        b"// what the load is\nexport default ({ read }) => ({ number: read('cpu.load') });\n",
    );
    scratch.says("mine/screens/desk/screen.json", &every_part());
    (scratch, packages, plugin)
}

#[test]
fn a_screen_with_something_private_in_every_part_can_be_given_and_opened() {
    let (scratch, packages, plugin) = with_every_part("whole");
    let (told, bytes) = super::given::give(&packages, &screen(None));
    let files = unpacked(&bytes);
    is_clean(&files);
    let whole: String = files
        .keys()
        .cloned()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    assert!(
        SECRETS.iter().all(|secret| !whole.contains(secret)),
        "{whole}"
    );
    let given = doc(&files, "screens/rack/screen.json");
    let pinned = given["pinned"].as_array().expect("some");
    assert_eq!(pinned.len(), 2, "a rail without keys is gone: {given}");
    assert_eq!(
        pinned[0]["rail"].as_array().map(Vec::len),
        Some(3),
        "{given}"
    );
    assert!(given["island"].get("idle").is_none() && given["island"].get("font").is_none());
    assert_eq!(given["island"]["rules"].as_array().map(Vec::len), Some(1));
    assert_eq!(given["rules"].as_array().map(Vec::len), Some(1));
    // The page is called otherwise, wherever it is named.
    let page = &given["pages"][0]["id"];
    assert_eq!(
        (page, &given["pages"][0]["title"]),
        (&"page-1".into(), &"Page".into())
    );
    assert_eq!(&given["rules"][0]["page"], page);
    assert_eq!(
        &given["pages"][1]["cards"][0]["settings"]["pages"][0]["page"],
        page
    );
    for what in [
        "Keys of the rail",
        "The island's own font",
        "The picture large.png",
        "larger than 20 MB",
        "What a touch does with something of this PC",
    ] {
        assert!(left(&told).contains(what), "{what}: {}", left(&told));
    }
    assert!(
        files
            .keys()
            .any(|name| name.ends_with("widgets/widget-2/view.js")),
        "“Load” is no secret"
    );
    let (again, same) = super::given::give(&packages, &screen(None));
    assert_eq!(
        (&again["id"], same),
        (&told["id"], bytes.clone()),
        "the same screen is the same file"
    );

    // One page of it.
    let (told, one) = super::given::give(&packages, &screen(Some("two")));
    assert!(left(&told).contains("The rules that show a page"), "{told}");
    let one = doc(&unpacked(&one), "screen.json");
    let keys = &one["pages"][0]["cards"][0]["settings"]["pages"];
    assert_eq!(keys.as_array().map(Vec::len), Some(1), "{keys}");

    let other = Scratch::new("whole-to");
    let theirs = other.open();
    install(&theirs, &plugin);
    let id = install(&theirs, &bytes)["id"]
        .as_str()
        .expect("an id")
        .to_string();

    // They give it on, and nobody needs the first file for that.
    let mut desk = json!({
        "format": 1, "title": "Next", "size": { "width": 1920, "height": 480 }, "grid": { "columns": 12, "rows": 8 },
        "theme": format!("{id}/theme-1"), "pages": [{ "id": "main", "title": "Main", "cards": [
            { "id": "a", "widget": format!("{id}/widget-1"), "at": [0, 0, 2, 2] },
            { "id": "b", "widget": format!("{id}/widget-2"), "at": [2, 0, 2, 2] },
            { "id": "c", "widget": format!("{id}/gone"), "at": [4, 0, 2, 2] },
            { "id": "d", "widget": "sidegrid/clock", "at": [6, 0, 2, 2], "tap": { "screen": format!("{id}/rack") } }
        ] }]
    });
    other.says("mine/screens/desk/screen.json", &desk);
    let (told, next) = super::given::give(&theirs, &screen(None));
    let files = unpacked(&next);
    assert!(
        !files
            .values()
            .any(|file| String::from_utf8_lossy(file).contains(&id)),
        "{told}"
    );
    for end in [
        "widgets/widget-1/widget.json",
        "widgets/widget-2/view.js",
        "themes/theme-1/theme.json",
    ] {
        assert!(
            files.keys().any(|name| name.ends_with(end)),
            "{end}: {told}"
        );
    }
    let third = Scratch::new("whole-third");
    let theirs = third.open();
    install(&theirs, &plugin);
    install(&theirs, &next);

    // What isn't right in it is said, and not that nothing was installed.
    desk["pages"][0]["cards"][3]["at"] = json!([0, 0, 2, 2]);
    other.says("mine/screens/desk/screen.json", &desk);
    let theirs = other.open();
    let not = theirs.give(&screen(None), "PC");
    assert!(
        matches!(&not, Err(Not::Export(why, 0)) if !why.is_empty()),
        "{not:?}"
    );
    drop(scratch);
}

#[test]
fn nothing_goes_out_while_nobody_can_say_what_is_private() {
    let scratch = Scratch::new("unread");
    let packages = scratch.open();
    scratch.somebody();
    let give = || packages.give(&screen(Some("two")), "TOWER-PC");
    give().expect("it can be read");
    for (file, broken) in [
        ("connections.json", &b"{\"format\":1,"[..]),
        ("displays.json", b"[]"),
        ("settings.json", b"{ \"names\": [\"Anna\"] }"),
        ("connections.json", b"{ \"connections\": \"none\" }"),
    ] {
        let path = scratch.data().join("state").join(file);
        let was = fs::read(&path).expect("read");
        fs::write(&path, broken).expect("written");
        let not = give();
        assert!(
            matches!(&not, Err(Not::Say(say)) if say.contains(file)),
            "{file}: {not:?}"
        );
        fs::write(&path, was).expect("written");
    }
    for file in ["connections.json", "displays.json", "settings.json"] {
        fs::remove_file(scratch.data().join("state").join(file)).expect("gone");
    }
    give().expect("nothing is connected");
}

/// A widget of one package that was made from the plugin of another one, on a screen of a third.
#[test]
fn a_screen_says_what_a_widget_does_that_was_made_from_another_plugin() {
    let scratch = Scratch::new("behind");
    let packages = scratch.open();
    install(&packages, &scratch.plugin());
    let made = scratch.0.join("made");
    let write = |file: &Path, change: &dyn Fn(&mut Value)| {
        let mut doc = parsed(file);
        change(&mut doc);
        fs::write(file, doc.to_string()).expect("written");
    };
    create(Kind::Widget, "acme.made", &made).expect("a package");
    let folder = made.join("acme.made");
    write(&folder.join("sidegrid.json"), &|doc| {
        doc["needs"] = json!({ "packages": { "acme.nas": "0.1.0" } });
    });
    let widget = json!({
        "format": 1, "title": "Made", "icon": "cpu", "source": "pkg.acme.nas", "several": true,
        "view": { "button": "Restart", "tap": { "do": "this.restart", "with": { "box": "one" } } }
    });
    fs::write(folder.join("widgets/made/widget.json"), widget.to_string()).expect("written");
    install(&packages, &packed(&folder, &setup()).expect("packed"));

    create(Kind::Screen, "acme.shows", &made).expect("a package");
    let folder = made.join("acme.shows");
    write(&folder.join("sidegrid.json"), &|doc| {
        doc["needs"] = json!({ "packages": { "acme.made": "0.1.0" } });
    });
    write(&folder.join("screens/shows/screen.json"), &|doc| {
        doc["pages"][0]["cards"] = json!([{ "id": "a", "widget": "acme.made/made", "at": [0, 0, 2, 2], "connections": "all" }]);
    });
    let told = packages
        .offer(&packed(&folder, &setup()).expect("packed"))
        .expect("one");
    assert!(told["asks"].to_string().contains("Restart"), "{told}");
}

#[test]
fn a_file_by_itself_says_which_font_it_doesnt_have() {
    let scratch = Scratch::new("font");
    let packages = scratch.open();
    let screen = json!({
        "format": 1, "title": "Desk", "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 2 },
        "theme": "sidegrid/classic", "font": "serif", "island": { "font": "sans" },
        "pages": [{ "id": "one", "title": "One", "cards": [] }]
    });
    let told = packages.offer(screen.to_string().as_bytes()).expect("one");
    let left = told["left"].as_array().expect("both");
    assert_eq!(left.len(), 2, "{told}");
    scratch.has("mine/files/serif.woff2", &super::given::font());
    let told = packages.offer(screen.to_string().as_bytes()).expect("one");
    assert_eq!(told["left"].as_array().map(Vec::len), Some(1), "{told}");
}

/// A picture as an editor writes it, with who made it and where.
const SIGNED: &str = r##"<?xml version="1.0"?>
<!-- by Anna in Oslo -->
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><title>Oslo</title><desc>The NAS of Anna</desc>
<path d="M0 0L5 5" fill="#ff8800"><title>Attic</title></path></svg>"##;

#[test]
fn a_widget_of_somebody_else_brings_nothing_of_the_users_and_usual_names_stay() {
    let scratch = Scratch::new("passed-on");
    let packages = scratch.open();
    install(&packages, &scratch.plugin());
    scratch.somebody();
    // Each goes by what anybody calls it. The first is a value, and the last is in a field.
    let plugin = parsed(
        &scratch
            .data()
            .join(PACKAGES)
            .join("acme.nas/plugin/plugin.json"),
    );
    let usual = plugin["connections"][0]["title"].as_str().expect("a title");
    let kind = plugin["connections"][0]["id"].as_str().expect("an id");
    let called = |title: &str| crate::displays::new_id(title, kind, |_| false);
    let id = called(usual);
    scratch.says(
        "state/settings.json",
        &json!({ "format": 1, "names": { "cpu.temp": "CPU" } }),
    );
    scratch.says("state/connections.json", &json!({ "format": 1, "connections": [
        { "id": "obs-studio", "title": "OBS Studio", "for": "obs", "address": "http://127.0.0.1:4455" },
        { "id": "stream-deck", "title": "Stream Deck", "for": "deck" },
        { "id": id, "title": usual, "for": format!("acme.nas/{kind}"), "address": "https://nas.home.lan:8006" },
        { "id": format!("{id}-2"), "title": "Backyard", "for": format!("acme.nas/{kind}"), "address": "https://nas.home.lan:8007" },
        { "id": "oslo", "title": "Oslo", "for": "weather", "fields": { "place": "Oslo", "service": "met" } }
    ] }));

    let made = scratch.0.join("made");
    create(Kind::Widget, "shared.den-1a2b3c4d", &made).expect("a package");
    let folder = made.join("shared.den-1a2b3c4d");
    let mut manifest = parsed(&folder.join("sidegrid.json"));
    manifest["title"] = "Den".into();
    fs::write(folder.join("sidegrid.json"), manifest.to_string()).expect("written");
    let widgets = fs::read_dir(folder.join("widgets"))
        .expect("read")
        .flatten();
    let widget = widgets.map(|own| own.file_name()).next().expect("one");
    let widget = widget.to_str().expect("a name");
    let frame = json!({
        "format": 1, "title": "Frame", "icon": "cpu",
        "settings": [{ "type": "text", "id": "p", "title": "Picture", "default": "mine/den.svg" }],
        "view": { "text": "{set.p}" }
    });
    fs::write(
        folder.join(format!("widgets/{widget}/widget.json")),
        frame.to_string(),
    )
    .expect("written");
    install(&packages, &packed(&folder, &setup()).expect("packed"));

    for name in ["den", "signed"] {
        scratch.has(&format!("mine/files/{name}.svg"), SIGNED.as_bytes());
    }
    let titles = [
        "CPU",
        "OBS Studio",
        "Stream Deck",
        usual,
        "Oslo",
        "Backyard",
    ];
    let cards = titles.iter().enumerate().map(|(at, title)| {
        json!({ "id": called(title), "widget": "sidegrid/cpu", "at": [at, 0, 1, 1], "title": title })
    });
    let mut cards: Vec<Value> = cards.collect();
    cards.push(
        json!({ "id": "f", "widget": format!("shared.den-1a2b3c4d/{widget}"), "at": [6, 0, 1, 1] }),
    );
    cards.push(json!({ "id": "g", "widget": "sidegrid/picture", "at": [7, 0, 1, 1], "settings": { "picture": "mine/signed.svg" } }));
    scratch.says("mine/screens/desk/screen.json", &json!({
        "format": 1, "title": "CPU", "size": { "width": 1920, "height": 480 }, "grid": { "columns": 12, "rows": 2 },
        "theme": "sidegrid/classic", "pages": [{ "id": "cpu", "title": "CPU", "cards": cards }],
        "island": { "rules": [{ "id": "r", "title": "CPU", "when": "game.running", "show": "CPU {cpu.temp}" }] }
    }));

    let (told, bytes) = super::given::give(&packages, &screen(None));
    let files = unpacked(&bytes);
    is_clean(&files);
    let given = doc(&files, "screen.json");
    let page = &given["pages"][0];
    let cards = page["cards"].as_array().expect("some");
    let stays = |at: usize| {
        let (id, title) = (&cards[at]["id"], &cards[at]["title"]);
        (id == &called(titles[at]), title == titles[at])
    };
    let all: Vec<_> = (0..titles.len()).map(stays).collect();
    let (yes, no) = ((true, true), (false, false));
    assert_eq!(all, [yes, yes, yes, yes, no, no], "{page}");
    assert_eq!(
        (&page["id"], &page["title"], &given["title"]),
        (&"cpu".into(), &"CPU".into(), &"CPU".into())
    );
    assert_eq!(given["island"]["rules"][0]["show"], "CPU {cpu.temp}");

    let pictures: Vec<_> = files
        .iter()
        .filter(|(name, _)| name.contains("/files/"))
        .collect();
    assert_eq!(
        pictures.len(),
        1,
        "only that of the user's own screen: {told}"
    );
    let picture = String::from_utf8_lossy(pictures[0].1);
    assert!(
        picture.contains("M0 0L5 5") && !picture.contains("title") && !picture.contains("desc"),
        "{picture}"
    );
    assert!(left(&told).contains("The picture den.svg"), "{told}");

    let inside = told["inside"].to_string();
    assert!(
        inside.contains("The widget “Frame” from the shared file “Den”"),
        "{inside}"
    );
    let about = &doc(&files, "sidegrid.json")["about"];
    assert_eq!(about, "Parts of it came from the shared file “Den”.");
}
