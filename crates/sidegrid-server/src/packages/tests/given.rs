//! What the user gives away has nothing in it that is only theirs, and works for somebody else.
use super::*;
use crate::store::{Doc, Kind as Of};
use image::codecs::jpeg::JpegEncoder;
use sidegrid_formats::copied;
use std::collections::BTreeMap;
use std::io::{Cursor, Read};

/// None of these may ever be in a file that is given away, in any letters.
pub const SECRETS: [&str; 24] = [
    "nas.home.lan",
    "192.168.7.9",
    "cellar",
    "oslo",
    "attic",
    "anna",
    "s3cr3tkeyab12cd34ef",
    "C:\\\\",
    "/home/",
    "my hot chip",
    "livingroom",
    "kitchen tablet",
    "tower-pc",
    "camwrote",
    "cam.example.com",
    "d:/pics",
    "private-channel",
    "scene seven",
    "other-screen",
    "hooks.example.net",
    "note.example.org",
    "wrote-by-phone",
    "backyard",
    "sk-0123456789abcdef",
];

fn photo() -> Vec<u8> {
    let mut bytes = Vec::new();
    let pixels = [120u8; 16 * 8 * 3];
    let mut to = JpegEncoder::new(&mut bytes);
    to.encode(&pixels, 16, 8, image::ExtendedColorType::Rgb8)
        .expect("a picture");
    let wrote = b"Exif\0\0CamWrote Oslo 59.91";
    let size = (wrote.len() as u16 + 2).to_be_bytes();
    [&bytes[..2], &[0xff, 0xe1], &size, wrote, &bytes[2..]].concat()
}

/// One whose licence lets others have it.
pub fn font() -> Vec<u8> {
    include_bytes!("../../../../../web/ui/fonts/geist.woff2").to_vec()
}

/// Every file of a package, unpacked.
pub fn unpacked(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).expect("an archive");
    let count = archive.len();
    let one = |at| {
        let mut file = archive.by_index(at).expect("a file");
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).expect("read");
        (file.name().expect("a name").to_string(), bytes)
    };
    (0..count).map(one).collect()
}

pub fn is_clean(files: &BTreeMap<String, Vec<u8>>) {
    for (name, bytes) in files {
        let text = format!("{name}\n{}", String::from_utf8_lossy(bytes)).to_lowercase();
        for secret in SECRETS {
            assert!(
                !text.contains(&secret.to_lowercase()),
                "{secret} is in {text}"
            );
        }
    }
}

impl Scratch {
    pub fn has(&self, file: &str, bytes: &[u8]) {
        let file = self.data().join(file);
        fs::create_dir_all(file.parent().expect("a folder")).expect("made");
        fs::write(file, bytes).expect("written");
    }

    pub fn says(&self, file: &str, doc: &Value) {
        self.has(file, doc.to_string().as_bytes());
    }

    /// The file of a plugin that connects to a server, with a widget that shows it.
    pub fn plugin(&self) -> Vec<u8> {
        let made = self.0.join("made");
        fs::create_dir_all(&made).expect("made");
        create(Kind::Plugin, "acme.nas", &made).expect("a package");
        let folder = made.join("acme.nas");
        fs::create_dir_all(folder.join("widgets/box")).expect("made");
        let widget = json!({
            "format": 1, "title": "Box", "icon": "cpu", "view": { "number": "this.load", "size": "XXL" }
        });
        fs::write(folder.join("widgets/box/widget.json"), widget.to_string()).expect("written");
        let plugin = folder.join("plugin/plugin.json");
        let mut doc = parsed(&plugin);
        doc["commands"] = json!({ "restart": {
            "title": "Restart", "with": { "box": "text" }, "confirm": "hold", "send": { "method": "POST", "path": "api/restart" }
        } });
        fs::write(plugin, doc.to_string()).expect("written");
        packed(&folder, &setup()).expect("packed")
    }

    /// All that can be known of somebody, wherever it can be written.
    pub fn somebody(&self) {
        self.says("state/connections.json", &json!({ "format": 1, "connections": [
            { "id": "cellar", "title": "NAS of Anna", "for": "acme.nas/main", "address": "https://nas.home.lan:8006" },
            { "id": "attic", "title": "Backyard", "for": "weather", "fields": { "place": "Oslo", "service": "met" } },
            { "id": "livingroom", "title": "Deck", "for": "deck" }
        ] }));
        self.says(
            "state/displays.json",
            &json!({ "format": 1, "displays": [{ "id": "tablet", "title": "Kitchen tablet" }] }),
        );
        self.says(
            "state/settings.json",
            &json!({ "format": 1, "names": { "cpu.temp": "My hot chip" } }),
        );
        self.has("mine/files/anna-oslo.jpg", &photo());
        self.has("mine/files/serif.woff2", &font());
        self.has("mine/screens/desk/files/camwrote.jpg", &photo());
        self.says(
            "mine/changes/sidegrid/classic.json",
            &json!({
                "format": 1, "theme": "sidegrid/classic", "colors": { "": { "accent": "#ff8800" } }
            }),
        );
        self.says("mine/themes/neon/theme.json", &json!({
            "format": 1, "title": "Neon", "about": "For Anna, see https://note.example.org",
            "colors": { "screen": "#101418", "card": "#1a2027", "text": "#f1f4f7", "accent": "#4fb3a5" }
        }));
        self.says("mine/widgets/nas/widget.json", &json!({
            "format": 1, "title": "Own box", "about": "The one in Oslo", "icon": "cpu", "source": "pkg.acme.nas",
            "view": { "number": "this.load", "size": "XXL" }
        }));
        self.says("mine/widgets/drawn/widget.json", &json!({
            "format": 1, "title": "Drawn", "icon": "cpu", "script": "view.js", "reads": ["cpu.load"]
        }));
        self.has(
            "mine/widgets/drawn/view.js",
            b"export default ({ read }) => ({ number: read('cpu.load') });\n",
        );
        self.says("mine/widgets/told/widget.json", &json!({
            "format": 1, "title": "Told", "icon": "cpu", "script": "view.js", "reads": ["cpu.load"]
        }));
        self.has(
            "mine/widgets/told/view.js",
            b"// from https://hooks.example.net\nexport default () => ({ text: 'x' });\n",
        );
        let card = |id: &str, widget: &str, at: usize, more: Value| {
            let mut card =
                json!({ "id": id, "widget": widget, "at": [at % 12, at / 12 * 2, 2, 2] });
            card.as_object_mut()
                .expect("a card")
                .extend(more.as_object().expect("more").clone());
            card
        };
        let cards = [
            card("a", "acme.nas/box", 0, json!({ "connection": "cellar" })),
            card(
                "b",
                "mine/nas",
                2,
                json!({ "connection": "cellar", "title": "In Oslo" }),
            ),
            card(
                "c",
                "sidegrid/forecast",
                4,
                json!({ "connection": "attic" }),
            ),
            card(
                "d",
                "sidegrid/web-page",
                6,
                json!({ "settings": { "url": "https://cam.example.com/?key=S3cr3tKeyAb12Cd34Ef" } }),
            ),
            card(
                "e",
                "sidegrid/value",
                8,
                json!({
                    "settings": { "value": "weather.attic.temp", "name": "me@note.example.org" },
                    "values": { "weather.attic.temp": { "label": "Anna's roof", "decimals": 0 } }
                }),
            ),
            card(
                "f",
                "sidegrid/value",
                10,
                json!({
                    "settings": { "value": "deck.livingroom.name", "name": "sk-0123456789abcdef" },
                    "tap": { "do": "deck.press", "with": { "deck": "livingroom", "key": 3 } }
                }),
            ),
            card(
                "g",
                "sidegrid/picture",
                12,
                json!({ "settings": { "picture": "mine/anna-oslo.jpg", "caption": "C:\\Users\\anna\\x.jpg" } }),
            ),
            card(
                "h",
                "sidegrid/picture",
                14,
                json!({
                    "settings": { "picture": "https://cam.example.com/a.jpg", "caption": "see /home/anna" },
                    "backdrop": { "picture": "https://cam.example.com/b.jpg", "dim": 40 }
                }),
            ),
            card("i", "mine/drawn", 16, json!({ "title": "D:/pics" })),
            card("j", "mine/told", 18, json!({})),
            card(
                "k",
                "sidegrid/volumes",
                20,
                json!({ "settings": { "channels": [{ "channel": "private-channel", "name": "Kitchen tablet" }] } }),
            ),
            card(
                "l",
                "sidegrid/cpu",
                22,
                json!({
                    "tap": { "screen": "mine/other-screen" }, "hold": { "screen": "mine/desk" }, "title": "192.168.7.9"
                }),
            ),
            card(
                "m",
                "sidegrid/buttons",
                24,
                json!({ "settings": { "buttons": [
                { "title": "TOWER-PC", "icon": "play", "do": { "do": "obs.scene", "with": { "scene": "Scene seven at nas.home.lan" } } },
                { "title": "Next", "icon": "next", "do": { "do": "media.next" }, "obs": "scene", "scene": "Scene seven" }
            ] } }),
            ),
        ];
        let second = card("n", "sidegrid/cpu", 0, json!({}));
        let touched =
            json!({ "tap": { "do": "pkg.acme.nas.cellar.restart", "with": { "box": "one" } } });
        let touched = card("o", "sidegrid/clock", 0, touched);
        self.says("mine/screens/desk/screen.json", &json!({
            "format": 1, "title": "Rack", "about": "Next to the one in Oslo", "size": { "width": 1920, "height": 480 },
            "grid": { "columns": 12, "rows": 8 }, "theme": "sidegrid/classic", "font": "serif",
            "background": { "picture": "files/camwrote.jpg" },
            "pages": [
                { "id": "main", "title": "Main", "cards": cards },
                { "id": "three", "title": "Three", "cards": [touched] },
                { "id": "two", "title": "My hot chip", "theme": "mine/neon", "cards": [second],
                  "badge": { "value": "weather.attic.temp", "above": 20 } }
            ],
            "rules": [{ "id": "r", "when": { "value": "deck.livingroom.name", "is": "Anna" }, "page": "two" }],
            "island": { "idle": ["values"], "values": [{ "value": "cpu.temp", "label": "My hot chip" }] }
        }));
    }
}

pub fn screen(page: Option<&str>) -> Wanted {
    Wanted {
        page: page.map(str::to_string),
        name: "mine/desk".into(),
        kind: Of::Screens,
        alerts: None,
        title: None,
        author: None,
        chosen: None,
    }
}

pub fn give(packages: &Packages, wanted: &Wanted) -> (Value, Vec<u8>) {
    let told = packages.give(wanted, "TOWER-PC").expect("it is given");
    let name = told["export"].as_str().expect("a name");
    let (_, bytes) = packages.given(name).expect("the file");
    assert!(packages.given(name).is_err(), "it is given once");
    (told, bytes)
}

#[test]
fn nothing_private_leaves_and_somebody_else_can_use_it() {
    let scratch = Scratch::new("given");
    let packages = scratch.open();
    let plugin = scratch.plugin();
    install(&packages, &plugin);
    scratch.somebody();

    let (told, bytes) = give(&packages, &screen(None));
    let files = unpacked(&bytes);
    is_clean(&files);
    let has = |part: &str| files.keys().any(|name| name.contains(part));
    for part in [
        "widgets/widget-2/widget.json",
        "widgets/widget-1/view.js",
        "themes/theme-1/theme.json",
        "themes/theme-2/",
        "fonts/own-font.woff2",
        "fonts/own-font.txt",
        "files/picture-2.jpg",
    ] {
        assert!(has(part), "{part} of {:?} {told}", files.keys());
    }
    assert!(!has("widgets/widget-3"), "its script has an address");
    let said = told["left"].to_string();
    for what in [
        "Connection selection",
        "Addresses",
        "Possible access keys",
        "Custom value names",
        "“Told”",
    ] {
        assert!(said.contains(what), "{what}: {said}");
    }
    let theme = files
        .iter()
        .find(|(name, _)| name.ends_with("themes/theme-1/theme.json"));
    assert!(String::from_utf8_lossy(theme.expect("the theme").1).contains("#ff8800"));

    // A page and a theme by themselves.
    let (_, page) = give(&packages, &screen(Some("two")));
    let page = unpacked(&page);
    is_clean(&page);
    assert!(!page.keys().any(|name| name.contains("widgets/")));
    let (_, theme) = give(
        &packages,
        &Wanted {
            name: "mine/neon".into(),
            kind: Of::Themes,
            ..screen(None)
        },
    );
    is_clean(&unpacked(&theme));

    // Somebody else has to have the plugin, and then has all of it.
    let other = Scratch::new("given-to");
    let theirs = other.open();
    assert!(matches!(theirs.offer(&bytes), Err(Not::Say(say)) if say.contains("acme.nas")));
    install(&theirs, &plugin);
    let told = install(&theirs, &bytes);
    let id = told["id"].as_str().expect("an id").to_string();
    assert_eq!(told["ask"], "hold", "it has a script");
    other.says("mine/screens/rack/screen.json", &json!({ "format": 1 }));
    let root = other.data();
    let from = format!("{id}/rack");
    let chosen = BTreeMap::from([("acme.nas/main".to_string(), "shed".to_string())]);
    let copy = |to: &str| {
        theirs.store.copy(
            &from,
            &Doc::new(Of::Screens, Some(to)).expect("a name"),
            &|root, doc| {
                copied(
                    root,
                    "screens",
                    (&from, to),
                    doc,
                    (&chosen, &BTreeMap::new()),
                    &BTreeMap::new(),
                );
                Ok(())
            },
        )
    };
    assert!(
        matches!(copy("rack"), Err(Refused::Stale(_))),
        "never over one that is there"
    );
    let saved = copy("rack-2").expect("beside it");
    let errors: Vec<_> = saved
        .findings
        .iter()
        .filter(|f| f.rule == sidegrid_formats::Rule::Names)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
    let doc = parsed(&root.join("mine/screens/rack-2/screen.json"));
    let cards = &doc["pages"][0]["cards"];
    assert_eq!(cards[0]["connection"], "shed");
    assert_eq!(
        cards[1]["connection"], "shed",
        "a widget that was made from the plugin's"
    );
    let shown = sidegrid_formats::screen::shown(&root, doc);
    assert!(shown.gone.is_empty(), "{:?}", shown.gone);
    assert!(
        shown.uses.values.contains("pkg.acme.nas.shed.load"),
        "{:?}",
        shown.uses.values
    );
    let sent = |command: &str| {
        shown
            .uses
            .commands
            .iter()
            .any(|sent| sent.command == command)
    };
    assert!(
        sent("pkg.acme.nas.shed.restart"),
        "{:?}",
        shown.uses.commands
    );

    // Without the plugin all of it is kept, and can still be saved.
    theirs.remove("acme.nas", false).expect("removed");
    let kept = parsed(&root.join("mine/screens/rack-2/screen.json"));
    let place = sidegrid_formats::Place::Screen("rack-2");
    let found = sidegrid_formats::check_document(&root, place, &kept);
    let errors: Vec<_> = found
        .iter()
        .filter(|f| f.level == sidegrid_formats::Level::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn a_file_by_itself_is_looked_at_like_a_package() {
    let scratch = Scratch::new("loose");
    let packages = scratch.open();
    let refused = |bytes: &[u8], part: &str| match packages.offer(bytes) {
        Err(Not::Say(say)) => assert!(say.contains(part), "{say}"),
        Err(Not::Package(findings, _) | Not::Loose(_, findings, _)) => assert!(
            findings.iter().any(|f| f.problem.contains(part)),
            "{findings:?}"
        ),
        other => panic!("{part}: {other:?}"),
    };
    let screen = json!({
        "format": 1, "title": "Desk", "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 2 },
        "theme": "sidegrid/classic",
        "pages": [{ "id": "one", "title": "One", "cards": [
            { "id": "a", "widget": "sidegrid/forecast", "connection": "oslo", "at": [0, 0, 4, 2] }
        ] }]
    });
    let told = install(&packages, screen.to_string().as_bytes());
    assert_eq!(told["inside"]["screens"][0]["title"], "Desk");
    let text = fs::read_to_string(
        scratch
            .data()
            .join(PACKAGES)
            .join(told["id"].as_str().expect("an id"))
            .join("screens/desk/screen.json"),
    );
    assert!(!text.expect("read").contains("oslo"));
    // The very same again is no other one, and asks for nothing.
    assert_eq!(
        packages
            .offer(screen.to_string().as_bytes())
            .expect("the same")["ask"],
        "no"
    );

    let mut own = screen.clone();
    own["pages"][0]["cards"][0]["widget"] = "mine/gauge".into();
    refused(own.to_string().as_bytes(), "aren't in the file");
    own["pages"][0]["cards"][0]["widget"] = "sidegrid/nothing".into();
    refused(own.to_string().as_bytes(), "nothing");
    refused(
        br#"{"format":1,"title":"Drawn","icon":"cpu","script":"view.js","reads":["cpu.load"]}"#,
        "no view.js",
    );
    refused(br#"{"version":21,"profiles":[]}"#, "InfoPanel Studio");
    refused(br#"{"format":1,"displays":[]}"#, "Settings file");
    refused(b"{\"format\":1,", "incomplete JSON");
    for old in ["themely.json", "canvas.json", "pack/manifest.json"] {
        let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        archive.start_file(old, options).expect("begun");
        refused(
            archive.finish().expect("an archive").get_ref(),
            "InfoPanel Studio",
        );
    }
    refused(b"PK\x03\x04 and no archive", "");
}

#[test]
fn each_file_of_a_font_goes_only_when_its_own_licence_lets_it() {
    const USUAL: &[u8] = include_bytes!("../../../../../tests/fixtures/fonts/rajdhani-400.ttf");
    const BOLD: &[u8] = include_bytes!("../../../../../tests/fixtures/fonts/rajdhani-700.ttf");
    // The same font, but it says nothing of a licence that is known.
    let sold = |font: &[u8]| {
        let wide = |text: &str| -> Vec<u8> { text.bytes().flat_map(|b| [0, b]).collect() };
        let (free, sold) = (wide("scripts.sil.org/OFL"), wide("example.com/sold-by"));
        let at = font.windows(free.len()).position(|own| own == free);
        let at = at.expect("its licence");
        [&font[..at], &sold, &font[at + free.len()..]].concat()
    };
    let packed = |font: &[u8]| crate::store::pack(font, None).expect("a font");
    for (name, usual, bold, goes, stays) in [
        (
            "sold-bold",
            packed(USUAL),
            packed(&sold(BOLD)),
            "400",
            "weight 700",
        ),
        (
            "sold-usual",
            packed(&sold(USUAL)),
            packed(BOLD),
            "700",
            "weight 400",
        ),
    ] {
        let scratch = Scratch::new(name);
        let packages = scratch.open();
        scratch.somebody();
        scratch.has("mine/files/serif.woff2", &usual);
        scratch.has("mine/files/serif-bold.woff2", &bold);
        let (told, bytes) = give(&packages, &screen(None));
        let files = unpacked(&bytes);
        let theme = files
            .iter()
            .find(|(name, _)| name.ends_with("themes/theme-1/theme.json"));
        let theme: Value = serde_json::from_slice(theme.expect("the theme").1).expect("JSON");
        let fonts = theme["fonts"].as_array().expect("fonts");
        assert!(fonts.iter().all(|own| own["weight"] == goes), "{fonts:?}");
        let has = |own: &Vec<u8>| files.values().any(|bytes| bytes == own);
        let is_usual = goes == "400";
        assert_eq!((has(&usual), has(&bold)), (is_usual, !is_usual), "{told}");
        let left = told["left"].to_string();
        assert!(left.contains(&format!("“Rajdhani”, {stays}")), "{left}");
    }
}

#[test]
fn a_widget_by_itself_goes_and_is_somebody_elses_own_then() {
    let scratch = Scratch::new("given-widget");
    let packages = scratch.open();
    let plugin = scratch.plugin();
    install(&packages, &plugin);
    scratch.somebody();
    let widget = |name: &str| Wanted {
        name: name.into(),
        kind: Of::Widgets,
        ..screen(None)
    };
    let all: Vec<_> = ["mine/nas", "mine/drawn"]
        .into_iter()
        .map(|name| {
            let (_, bytes) = give(&packages, &widget(name));
            let files = unpacked(&bytes);
            is_clean(&files);
            (bytes, files)
        })
        .collect();
    for ((_, files), part) in all.iter().zip(["widget.json", "view.js"]) {
        let part = format!("widgets/widget-1/{part}");
        assert!(files.keys().any(|name| name.ends_with(&part)), "{part}");
    }
    let script = packages.give(&widget("mine/told"), "TOWER-PC");
    assert!(
        matches!(script, Err(Not::Say(say)) if say.contains("Script may contain personal data"))
    );
    let of_others = packages.give(&widget("acme.nas/box"), "TOWER-PC");
    assert!(matches!(of_others, Err(Not::Missing)));

    let other = Scratch::new("given-widget-to");
    let theirs = other.open();
    assert!(matches!(theirs.offer(&all[0].0), Err(Not::Say(say)) if say.contains("acme.nas")));
    install(&theirs, &plugin);
    let root = other.data();
    other.says("mine/widgets/own-box/widget.json", &json!({ "format": 1 }));
    let copy = |id: &str, to: &str| {
        let from = format!("{id}/widget-1");
        let doc = Doc::new(Of::Widgets, Some(to)).expect("a name");
        let none = BTreeMap::new();
        theirs.store.copy(&from, &doc, &|root, doc| {
            copied(
                root,
                "widgets",
                (&from, to),
                doc,
                (&none, &none),
                &BTreeMap::new(),
            );
            Ok(())
        })
    };
    let ids: Vec<String> = all
        .iter()
        .map(|(bytes, _)| {
            install(&theirs, bytes)["id"]
                .as_str()
                .expect("an id")
                .into()
        })
        .collect();
    assert!(
        matches!(copy(&ids[0], "own-box"), Err(Refused::Stale(_))),
        "never over one that is there"
    );
    for (id, to) in ids.iter().zip(["own-box-2", "drawn"]) {
        copy(id, to).expect("one of their own");
        // It is whole without the package it came in.
        theirs.remove(id, false).expect("removed");
        let doc = parsed(&root.join(format!("mine/widgets/{to}/widget.json")));
        let found =
            sidegrid_formats::check_document(&root, sidegrid_formats::Place::Widget(to), &doc);
        let is_wrong = |f: &sidegrid_formats::Finding| f.level == sidegrid_formats::Level::Error;
        assert!(!found.iter().any(is_wrong), "{found:?}");
    }
    let doc = parsed(&root.join("mine/widgets/own-box-2/widget.json"));
    assert_eq!(doc["source"], "pkg.acme.nas");
}

/// A theme that was given before, and copied, has the names that its pictures got then.
#[test]
fn pictures_with_the_names_of_an_earlier_time_stay_two() {
    let scratch = Scratch::new("given-pictures");
    let packages = scratch.open();
    let names = ["picture-1.jpg", "picture-2.jpg"];
    scratch.says("mine/themes/neon/theme.json", &json!({
        "format": 1, "title": "Neon",
        "colors": { "screen": "#101418", "card": "#1a2027", "text": "#f1f4f7", "accent": "#4fb3a5" },
        "background": { "fill": [{ "image": names[0] }, { "image": names[1] }, "screen"] }
    }));
    for name in names {
        scratch.has(&format!("mine/themes/neon/images/{name}"), &photo());
    }
    let id = |name| format!("picture themes mine/neon images/{name}");
    let wanted = Wanted {
        name: "mine/neon".into(),
        kind: Of::Themes,
        chosen: Some(names.map(|name| (id(name), String::new())).into()),
        ..screen(None)
    };
    let (_, bytes) = give(&packages, &wanted);
    let files = unpacked(&bytes);
    let theme = files.iter().find(|(name, _)| name.ends_with("/theme.json"));
    let (at, theme) = theme.expect("a theme");
    let theme: Value = serde_json::from_slice(theme).expect("JSON");
    let new = [0, 1].map(|n| {
        let name = theme["background"]["fill"][n]["image"].as_str();
        name.expect("a picture").to_string()
    });
    assert_ne!(new[0], new[1]);
    for name in new {
        let file = at.replace("theme.json", &format!("images/{name}"));
        assert!(files.contains_key(&file), "{file}");
    }
}
