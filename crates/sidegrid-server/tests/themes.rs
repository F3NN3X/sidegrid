//! A theme as a display is given it: whole, checked again, and nothing in it that could run.
use crate::support;

use serde_json::{Value, json};
use sidegrid_formats::types;
use std::fs;
use std::path::Path;
use support::{Server, code, told};

const FIXTURES: &str = "../sidegrid-formats/tests/fixtures/packages/f3nn3x.anime/themes/anime";

fn write(folder: &Path, file: &str, bytes: &[u8]) {
    let path = folder.join(file);
    fs::create_dir_all(path.parent().expect("a folder")).expect("made");
    fs::write(path, bytes).expect("written");
}

/// One of the user's own, with files that aren't what their names say.
fn hostile(folder: &Path) {
    let theme = json!({
        "format": 1, "title": "Odd",
        "colors": { "screen": "#000000", "card": "#111111", "text": "#eeeeee", "accent": "#5aa9ff" },
        "palettes": [{ "id": "warm", "title": "Warm", "values": { "round": 20 } }],
        "options": [
            { "id": "round", "title": "Corners", "default": 4 },
            { "id": "word", "title": "Word", "default": "Hello" },
            { "id": "hue", "title": "Colour", "default": "accent", "choices": [{ "value": "accent", "title": "Accent" }, { "value": "text", "title": "Text" }] }
        ],
        "fonts": [{ "name": "body", "file": "good.woff2" }],
        "styles": { "card": { "box": { "corners": "{round}", "line": "{hue}" } } }
    });
    write(folder, "theme.json", theme.to_string().as_bytes());
    let good = fs::read(Path::new(FIXTURES).join("fonts/nunito-600.woff2")).expect("a font");
    write(folder, "fonts/good.woff2", &good);
    write(
        folder,
        "fonts/bad.woff2",
        b"<html><script>alert(1)</script>",
    );
    write(folder, "images/bad.png", b"GIF89a");
    let svg = |inside: &str| {
        format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 10 10\">{inside}</svg>")
    };
    write(
        folder,
        "drawings/good.svg",
        svg("<path d=\"M0 0h10v10z\"/>").as_bytes(),
    );
    let bad = [
        ("script", "<script>alert(1)</script>"),
        ("event", "<path d=\"M0 0h10\" onclick=\"alert(1)\"/>"),
        (
            "html",
            "<foreignObject><img src=\"http://out.test/x\"/></foreignObject>",
        ),
        ("outside", "<use href=\"http://out.test/x.svg#a\"/>"),
        (
            "url",
            "<path d=\"M0 0h10\" fill=\"url(http://out.test/x)\"/>",
        ),
    ];
    for (name, inside) in bad {
        write(
            folder,
            &format!("drawings/{name}.svg"),
            svg(inside).as_bytes(),
        );
    }
}

fn screen(theme: &str) -> Value {
    json!({
        "format": 1, "title": "Desk", "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 2 },
        "theme": "sidegrid/classic",
        "pages": [
            { "id": "one", "title": "One", "cards": [] },
            { "id": "two", "title": "Two", "theme": theme, "cards": [] }
        ]
    })
}

#[test]
fn a_display_is_given_its_themes_whole_and_only_what_is_checked() {
    let server = Server::start("themes");
    let folder = server.root.join("mine/themes/odd");
    hostile(&folder);
    let new = [("If-None-Match", "*")];
    let body = screen("mine/odd").to_string();
    let put = server.as_app("PUT", "/api/files/screens/desk", &new, body.as_bytes());
    assert_eq!(put.status, 201);
    let key = format!("Bearer {}", server.pair("displays"));
    let get = |path: &str| server.ask("GET", path, &[("Authorization", &key)], b"");
    let whole = |path: &str| {
        let theme = told(&get(path));
        let _: types::WireTheme =
            serde_json::from_value(theme.clone()).expect("as the schema has it");
        theme
    };

    let own = told(&get("/api/screen"));
    let versions = &own["themes"];
    let classic = whole("/api/themes/sidegrid/classic");
    assert_eq!(versions["sidegrid/classic"], classic["version"]);
    assert!(classic["drawings"]["gauge"].is_string());
    assert_eq!(classic["left"], json!([]));
    // Whatever comes with Sidegrid is worn whole, with each of its files. A display is only given what it wears.
    let ask = |path: &str| server.as_app("GET", path, &[], b"");
    for id in sidegrid_formats::Known::builtin().themes.keys() {
        let theme = told(&ask(&format!("/api/themes/sidegrid/{id}")));
        assert_eq!(theme["left"], json!([]), "{id}");
        for font in theme["fonts"].as_array().expect("a list") {
            let file = font.as_str().expect("a name");
            let at = format!("/api/themes/sidegrid/{id}/fonts/{file}");
            assert_eq!(ask(&at).status, 200, "{at}");
        }
    }

    let odd = whole("/api/themes/mine/odd");
    assert_eq!(versions["mine/odd"], odd["version"]);
    assert_eq!(
        odd["theme"]["styles"]["card"]["box"],
        json!({ "corners": 4, "line": "accent" })
    );
    assert_eq!(odd["fonts"], json!(["good.woff2"]));
    assert_eq!(odd["images"], json!([]));
    let drawings = odd["drawings"].as_object().expect("drawings");
    assert!(drawings.contains_key("good"));
    let text = Value::Object(drawings.clone()).to_string();
    for word in ["script", "alert", "onclick", "foreignObject", "out.test"] {
        assert!(!text.contains(word), "{word} in {text}");
    }
    let left = odd["left"].as_array().expect("a list").len();
    assert!(left >= 2, "what isn't given is said: {odd}");

    // A palette can say what an option is, and somebody can too. What doesn't fit stays as the theme has it.
    let corners = |theme: &Value| theme["theme"]["styles"]["card"]["box"]["corners"].clone();
    let warm = whole("/api/themes/mine/odd?palette=warm");
    assert_eq!(corners(&warm), 20);
    let options = |options: Value| {
        let query: String = options
            .to_string()
            .bytes()
            .map(|b| format!("%{b:02x}"))
            .collect();
        whole(&format!(
            "/api/themes/mine/odd?palette=warm&options={query}"
        ))
    };
    assert_eq!(corners(&options(json!({ "round": 8 }))), 8);
    let wrong = options(json!({ "round": "{word}", "hue": "url(x)", "none": 1, "word": "Hi" }));
    assert_eq!(corners(&wrong), 20);
    assert_eq!(wrong["options"]["hue"], "accent");
    assert_eq!(wrong["options"]["word"], "Hi");
    assert_eq!(wrong["left"].as_array().expect("a list").len(), left + 3);
    let wide = options(json!({ "round": 1e9 }));
    assert_eq!(corners(&wide), 20, "a size there is none of");
    // It goes into every slot there is for it, so it is as short as the format has it.
    let long = options(json!({ "word": "x".repeat(81), "round": { "a": 8 } }));
    assert_eq!(long["options"]["word"], "Hello");
    assert_eq!(corners(&long), 20);
    assert_eq!(long["left"].as_array().expect("a list").len(), left + 2);
    let most = "x".repeat(80);
    assert_eq!(options(json!({ "word": most }))["options"]["word"], most);

    let font = get("/api/themes/mine/odd/fonts/good.woff2");
    assert_eq!(font.status, 200);
    assert_eq!(font.header("content-type"), Some("font/woff2"));
    assert_eq!(font.header("x-content-type-options"), Some("nosniff"));
    for file in [
        "fonts/bad.woff2",
        "images/bad.png",
        "drawings/script.svg",
        "theme.json",
        "fonts/GOOD.woff2",
        "fonts/..%2ftheme.json",
        "fonts/%2e%2e/%2e%2e/%2e%2e/files/x.woff2",
    ] {
        let status = get(&format!("/api/themes/mine/odd/{file}")).status;
        assert_eq!(status, 404, "{file}");
    }
    let other = get("/api/themes/mine/other");
    assert_eq!((other.status, code(&other).as_str()), (403, "not-on-it"));

    // Another drawing makes it another theme.
    write(&folder, "drawings/new.svg", b"<svg/>");
    assert_ne!(whole("/api/themes/mine/odd")["version"], odd["version"]);

    // A file it names that isn't there is said, and the rest of it is worn.
    let mut wrong: Value =
        serde_json::from_slice(&fs::read(folder.join("theme.json")).expect("read")).expect("JSON");
    wrong["fonts"][0]["file"] = json!("gone.woff2");
    write(&folder, "theme.json", wrong.to_string().as_bytes());
    let without = whole("/api/themes/mine/odd");
    assert_eq!(corners(&without), 4);
    let left = without["left"].to_string();
    assert!(left.contains("fonts/gone.woff2"), "{left}");

    // One that isn't as the format has it is not given at all, and why is said.
    wrong["styles"] = Value::Null;
    write(&folder, "theme.json", wrong.to_string().as_bytes());
    let refused = get("/api/themes/mine/odd");
    assert_eq!((refused.status, code(&refused).as_str()), (422, "unusable"));
    let say = told(&refused)["error"]["say"].to_string();
    assert!(say.contains("styles"), "{say}");
}
