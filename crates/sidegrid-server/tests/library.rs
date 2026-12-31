//! The library: nothing of the user's is lost, no file does more than be looked at, and a display gets only what its screen names.
use crate::support;

use image::codecs::png::PngEncoder;
use image::{DynamicImage, ImageEncoder, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage};
use serde_json::{Value, json};
use sidegrid_formats::types;
use sidegrid_server::client::Reply;
use std::fs;
use std::io::Cursor;
use support::{Server, code, put, told};

const FONT: &[u8] = include_bytes!("../../../web/ui/fonts/geist.woff2");

/// Left red, right blue.
fn photo(width: u32, height: u32, format: ImageFormat) -> Vec<u8> {
    let paint = |x, _| {
        Rgb(if x < width / 2 {
            [220, 20, 20]
        } else {
            [20, 20, 220]
        })
    };
    let mut out = Cursor::new(Vec::new());
    let image = DynamicImage::from(RgbImage::from_fn(width, height, paint));
    image.write_to(&mut out, format).expect("written");
    out.into_inner()
}

/// What a camera writes: how the picture lies (1: as it is, 6: on its side), and more.
fn camera(lies: u8) -> Vec<u8> {
    let head = b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0";
    [&head[..], &[lies], b"\0\0\0\0\0\0\0Some camera"].concat()
}

/// The JPEG with this written in it by its camera, and with a comment.
fn shot(jpeg: &[u8], camera: &[u8]) -> Vec<u8> {
    let part = |kind: u8, inside: &[u8]| {
        let length = u16::try_from(inside.len() + 2).expect("short");
        [&[0xff, kind], &length.to_be_bytes()[..], inside].concat()
    };
    let (camera, note) = (part(0xe1, camera), part(0xfe, b"Some camera"));
    [&jpeg[..2], &camera, &note, &jpeg[2..]].concat()
}

/// A WebP of these parts. The first says what it has, and how large the picture is.
fn webp(has: u8, (width, height): (u8, u8), parts: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let first = [has, 0, 0, 0, width - 1, 0, 0, height - 1, 0, 0];
    let mut out = b"RIFF\0\0\0\0WEBP".to_vec();
    for (kind, inside) in [(b"VP8X", &first[..])].iter().chain(parts) {
        out.extend(*kind);
        out.extend(u32::try_from(inside.len()).expect("short").to_le_bytes());
        out.extend(*inside);
        out.resize(out.len().next_multiple_of(2), 0);
    }
    let length = u32::try_from(out.len() - 8).expect("short");
    out[4..8].copy_from_slice(&length.to_le_bytes());
    out
}

fn add(server: &Server, name: &str, bytes: &[u8]) -> Reply {
    let path = format!("/api/library?name={name}&fills=192x55");
    server.as_app("POST", &path, &[], bytes)
}

fn added(server: &Server, name: &str, bytes: &[u8]) -> String {
    let reply = add(server, name, bytes);
    let said = told(&reply);
    assert_eq!(reply.status, 201, "{said}");
    said["name"].as_str().expect("a name").to_string()
}

/// What the list has of this file.
fn listed(server: &Server, name: &str) -> Value {
    let list = told(&server.as_app("GET", "/api/library", &[], b""));
    let _: types::WireLibrary = serde_json::from_value(list.clone()).expect("as the schema has it");
    let mut files = list["files"].as_array().expect("a list").iter();
    let found = files.find(|file| file["name"] == name);
    found.cloned().unwrap_or_default()
}

fn screen(more: &Value) -> Value {
    let mut doc = json!({
        "format": 1, "title": "Desk", "size": { "width": 800, "height": 480 }, "grid": { "columns": 4, "rows": 2 },
        "theme": "sidegrid/classic", "pages": [{ "id": "one", "title": "Morning", "cards": [] }]
    });
    let more = more.as_object().expect("an object").clone();
    doc.as_object_mut().expect("an object").extend(more);
    doc
}

#[test]
fn what_is_used_goes_only_when_that_was_told_and_comes_back() {
    let server = Server::start("library");
    let own = added(
        &server,
        "Desk%20Photo.png",
        &photo(300, 200, ImageFormat::Png),
    );
    assert_eq!(own, "desk-photo.webp");
    // The very same is one file, whatever it is called.
    let again = told(&add(
        &server,
        "other.png",
        &photo(300, 200, ImageFormat::Png),
    ));
    assert_eq!(again, json!({ "name": own, "had": true }));
    let free = listed(&server, &own);
    assert_eq!((&free["uses"], &free["told"]), (&json!([]), &Value::Null));

    let named = format!("mine/{own}");
    let mut on_page = screen(&json!({ "template": true }));
    on_page["pages"][0]["background"] = json!({ "picture": named });
    put(&server, "/api/files/screens/desk", &on_page);
    put(
        &server,
        "/api/files/screens/hall",
        &screen(&json!({ "background": { "picture": named }, "title": "Hall" })),
    );
    let used = listed(&server, &own);
    let expected = json!([
        { "kind": "screens", "id": "desk", "title": "Desk", "pages": ["Morning"], "everywhere": false, "template": true },
        { "kind": "screens", "id": "hall", "title": "Hall", "pages": [], "everywhere": true, "template": false },
    ]);
    assert_eq!(used["uses"], expected);

    let version = format!("\"{}\"", used["version"].as_str().expect("a version"));
    let from = [("If-Match", version.as_str())];
    let delete = |told: &Value| {
        let told = told
            .as_str()
            .map_or(String::new(), |told| format!("?told={told}"));
        server.as_app("DELETE", &format!("/api/library/{own}{told}"), &from, b"")
    };
    let no = delete(&Value::Null);
    assert_eq!((no.status, code(&no)), (409, "used".into()));
    // It is used in one place more by now.
    put(
        &server,
        "/api/files/screens/wall",
        &screen(&json!({ "background": { "picture": named } })),
    );
    assert_eq!(delete(&used["told"]).status, 409);
    let file = server.root.join("mine/files").join(&own);
    let bytes = fs::read(&file).expect("it is still there");
    assert_eq!(delete(&listed(&server, &own)["told"]).status, 204);
    assert!(!file.exists());

    // Its name stays its own as long as it can come back.
    let next = added(
        &server,
        "desk-photo.png",
        &photo(310, 200, ImageFormat::Png),
    );
    assert_eq!(next, "desk-photo-2.webp");
    let back = || server.as_app("POST", &format!("/api/library/{own}/back"), &from, b"");
    assert_eq!(back().status, 204);
    assert_eq!(fs::read(&file).expect("it is there again"), bytes);
    assert_eq!(
        listed(&server, &own)["uses"].as_array().map(Vec::len),
        Some(3)
    );
    assert_eq!(back().status, 404);

    // Deleted and added again it is the same one, and what names it has it again.
    let version = format!(
        "\"{}\"",
        listed(&server, &own)["version"].as_str().expect("one")
    );
    let told = listed(&server, &own)["told"]
        .as_str()
        .expect("told")
        .to_string();
    let path = format!("/api/library/{own}?told={told}");
    let gone = server.as_app("DELETE", &path, &[("If-Match", &version)], b"");
    assert_eq!(gone.status, 204);
    // Nothing names its twin, which was thrown away after it.
    fs::write(server.root.join("mine/files/twin.webp"), &bytes).expect("written");
    let version = format!("{}", listed(&server, "twin.webp")["version"]);
    let from = [("If-Match", version.as_str())];
    let gone = server.as_app("DELETE", "/api/library/twin.webp", &from, b"");
    assert_eq!(gone.status, 204);
    let same = photo(300, 200, ImageFormat::Png);
    assert_eq!(added(&server, "other.png", &same), own);
    assert_eq!(
        listed(&server, &own)["uses"].as_array().map(Vec::len),
        Some(3)
    );
    // One that no screen can name is no other one of it.
    let by_hand = server.root.join("mine/files/My photo.webp");
    let same = photo(40, 30, ImageFormat::WebP);
    fs::write(&by_hand, &same).expect("written");
    assert_eq!(added(&server, "photo.webp", &same), "photo.webp");

    let tags = json!({ "format": 1, "files": [{ "id": own, "tags": ["warm"] }] });
    put(&server, "/api/files/library", &tags);

    // A font is named without its ending, also by what was changed in a theme.
    let font = added(&server, "Barlow.woff2", FONT);
    let changes = json!({ "format": 1, "theme": "sidegrid/classic", "font": "Barlow" });
    put(&server, "/api/files/changes/sidegrid%2Fclassic", &changes);
    assert_eq!(
        listed(&server, &font)["uses"],
        json!([{ "kind": "changes", "id": "sidegrid/classic" }])
    );
}

#[test]
fn a_file_from_anywhere_is_known_by_its_bytes_and_made_anew() {
    let server = Server::start("library-files");
    let read = |name: &str| fs::read(server.root.join("mine/files").join(name)).expect("a file");

    // It says that it lies on its side, so what was left is at the top. It still fills 192 by 55, and is no larger.
    let jpeg = photo(1200, 800, ImageFormat::Jpeg);
    let lying = shot(&jpeg, &camera(6));
    let name = added(&server, "..%2F..%2FIMG_1.HEIC", &lying);
    assert_eq!(name, "img-1.jpg");
    let kept = read(&name);
    assert!(!kept.windows(11).any(|part| part == b"Some camera"));
    let image = image::load_from_memory(&kept).expect("a picture").to_rgb8();
    assert_eq!(image.dimensions(), (192, 288));
    let (top, bottom) = (image.get_pixel(96, 20), image.get_pixel(96, 268));
    assert!(top[0] > 150 && bottom[2] > 150, "{top:?} {bottom:?}");
    let own = listed(&server, &name);
    assert_eq!(
        (&own["kind"], &own["width"], &own["height"]),
        (&json!("picture"), &json!(192), &json!(288))
    );

    let refused = |name: &str, bytes: &[u8], what: &str| {
        let reply = add(&server, name, bytes);
        let said = told(&reply)["error"]["say"].to_string();
        assert_eq!(reply.status, 422, "{name}: {said}");
        assert!(said.contains(what), "{name}: {said}");
    };
    let png = photo(300, 200, ImageFormat::Png);
    refused("half.png", &png[..png.len() / 2], "damaged");
    refused("half.jpg", &jpeg[..jpeg.len() / 2], "damaged");
    // A part says that it has 4 GB. Nobody may make room for that, also not for one inside another.
    let small = photo(30, 20, ImageFormat::WebP);
    let own = (b"VP8L", &small[20..]);
    let claims = |mut bytes: Vec<u8>, kind: &[u8]| {
        let mut parts = bytes.windows(4).enumerate();
        let at = parts.find(|(_, own)| *own == kind).expect("a part").0;
        bytes[at + 4..at + 8].copy_from_slice(&0xffff_fff0_u32.to_le_bytes());
        bytes
    };
    let camera_says = claims(webp(0x08, (30, 20), &[own, (b"EXIF", &camera(1))]), b"EXIF");
    let colours_say = claims(webp(0x20, (30, 20), &[(b"ICCP", &[0; 40]), own]), b"ICCP");
    let inside = [&[0; 16][..], b"EXIF\x08\0\0\0", &[0; 8]].concat();
    let one_inside = claims(webp(0, (30, 20), &[own, (b"ANMF", &inside)]), b"EXIF");
    refused("camera.webp", &camera_says, "damaged");
    refused("colours.webp", &colours_say, "damaged");
    refused("inside.webp", &one_inside, "Animated pictures");
    fs::write(server.root.join("mine/files/by-hand.webp"), &camera_says).expect("written");
    let reply = server.as_app("GET", "/api/library/by-hand.webp/small", &[], b"");
    assert_eq!(reply.status, 422);
    fs::remove_file(server.root.join("mine/files/by-hand.webp")).expect("removed");
    // Only its header is large: nothing is made ready for the rest.
    let mut huge = png.clone();
    huge[16..24].copy_from_slice(&[0, 0, 0xea, 0x60, 0, 0, 0xea, 0x60]);
    refused("huge.png", &huge, "60000 × 60000");
    refused(
        "page.png",
        b"<html><script>alert(1)</script></html>",
        "Choose PNG",
    );
    refused("run.webp", b"MZ\x90\0", "Choose PNG");
    refused("a.mp4", b"\0\0\0\x18ftypheic\0\0\0\0", "HEIC");
    refused(
        "cut.mp4",
        b"\0\0\0\x10ftypisom\0\0\0\0\0\0\x09\0moov",
        "damaged",
    );
    let svg = |inside: &str| {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10">{inside}<path d="M0 0h10v10z"/></svg>"#
        )
    };
    refused(
        "run.svg",
        svg("<script>alert(1)</script>").as_bytes(),
        "SVG",
    );
    refused(
        "ask.svg",
        svg(r#"<image href="https://example.com/x.png"/>"#).as_bytes(),
        "SVG",
    );
    // What is behind a picture doesn't come along.
    let two = [&png[..], b"<script>alert(1)</script>"].concat();
    let name = added(&server, "two.png", &two);
    assert!(!read(&name).windows(8).any(|part| part == b"<script>"));
    assert_eq!(added(&server, "logo.png", svg("").as_bytes()), "logo.svg");
    assert_eq!(
        fs::read_dir(server.root.join("mine/files"))
            .expect("a folder")
            .count(),
        3
    );
}

#[test]
fn a_picture_loses_nothing_that_can_be_seen() {
    let server = Server::start("library-kept");
    let read = |name: &str| fs::read(server.root.join("mine/files").join(name)).expect("a file");

    // It is as large as it has to be, so its own data stays, byte for byte. Only what was written about it goes.
    let jpeg = photo(192, 60, ImageFormat::Jpeg);
    let whole = [&shot(&jpeg, &camera(1))[..], b"and more"].concat();
    assert!(read(&added(&server, "a.jpg", &whole)) == jpeg);
    let small = photo(192, 60, ImageFormat::WebP);
    let own = (b"VP8L", &small[20..]);
    let mut colours = [0; 200];
    colours[16..20].copy_from_slice(b"RGB ");
    let parts = [(b"ICCP", &colours[..]), own, (b"EXIF", &camera(1))];
    let whole = [&webp(0x28, (192, 60), &parts)[..], b"and more"].concat();
    let clean = webp(0x20, (192, 60), &parts[..2]);
    assert!(read(&added(&server, "b.webp", &whole)) == clean);

    // A colour profile stays, also when the picture is written anew, but not at any size.
    let with_colours = |length: usize| {
        let mut colours = vec![0; length];
        colours[16..20].copy_from_slice(b"RGB ");
        let mut out = Vec::new();
        let mut to = PngEncoder::new(&mut out);
        to.set_icc_profile(colours).expect("a profile");
        let all = vec![length as u8; 192 * 60 * 3];
        to.write_image(&all, 192, 60, image::ExtendedColorType::Rgb8)
            .expect("written");
        out
    };
    for (name, length, stays) in [("c.png", 3_001, true), ("d.png", 9_000_002, false)] {
        let kept = read(&added(&server, name, &with_colours(length)));
        assert_eq!(kept.windows(4).any(|part| part == b"ICCP"), stays, "{name}");
        assert_eq!(kept.len() > length, stays, "{name}");
    }

    // A white disc on nothing, which is black: made smaller, its edge is white too.
    let disc = RgbaImage::from_fn(900, 900, |x, y| {
        let (x, y) = (f64::from(x) - 450.0, f64::from(y) - 450.0);
        Rgba(if x.hypot(y) < 400.0 { [255; 4] } else { [0; 4] })
    });
    let mut png = Cursor::new(Vec::new());
    disc.write_to(&mut png, ImageFormat::Png).expect("written");
    // 600 px is less than half as small, and 192 px more.
    for fills in ["600x600", "192x55"] {
        let path = format!("/api/library?name=disc.png&fills={fills}");
        let made = told(&server.as_app("POST", &path, &[], png.get_ref()));
        let name = made["name"].as_str().expect("a name").to_string();
        let small = format!("/api/library/{name}/small");
        for bytes in [read(&name), server.as_app("GET", &small, &[], b"").body] {
            let image = image::load_from_memory(&bytes)
                .expect("a picture")
                .to_rgba8();
            let seen = image.pixels().filter(|p| p[3] > 0);
            let edge = image.pixels().filter(|p| (1..255).contains(&p[3])).count();
            assert!(edge > 100, "{fills}: it has an edge");
            assert_eq!(
                seen.map(|p| p.0[..3].iter().min().copied()).min(),
                Some(Some(255))
            );
        }
    }
}

#[test]
fn a_display_gets_only_the_files_its_screen_names() {
    let server = Server::start("library-display");
    let folder = server.root.join("mine/files");
    fs::create_dir_all(folder.join("more")).expect("made");
    let png = photo(30, 20, ImageFormat::Png);
    let film = [&b"\x1a\x45\xdf\xa3\x42\x82\x84webm"[..], &[7; 9000]].concat();
    let script = br#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"#;
    for (name, bytes) in [
        ("desk.png", &png[..]),
        ("other.png", &png[..]),
        ("sea.webm", &film[..]),
        ("private.webm", &film[..]),
        ("run.svg", &script[..]),
        ("my notes.txt", b"mine"),
    ] {
        fs::write(folder.join(name), bytes).expect("written");
    }
    // The tags can't be read. They use nothing, so nothing has to be told of them.
    let tags = server.root.join("state/library.json");
    fs::write(&tags, b"{ broken").expect("written");
    assert_eq!(listed(&server, "desk.png")["told"], Value::Null);
    let list = told(&server.as_app("GET", "/api/library", &[], b""));
    assert_eq!(list["unsure"], json!([]));
    fs::remove_file(&tags).expect("removed");
    // By hand it is listed with what is wrong with it, and the same twice is told.
    let same = listed(&server, "desk.png")["same"].clone();
    assert!(same.is_string());
    assert_eq!(listed(&server, "other.png")["same"], same);
    for name in ["run.svg", "my notes.txt", "more"] {
        assert!(listed(&server, name)["problem"].is_string(), "{name}");
    }

    let mut names = screen(&json!({ "background": { "picture": "mine/desk.png" } }));
    names["pages"][0]["background"] = json!({ "picture": "mine/sea.webm" });
    put(&server, "/api/files/screens/desk", &names);
    let more = json!({ "title": "Desk", "screen": "mine/desk" });
    let key = format!("Bearer {}", server.pair_with("displays", &more));
    let ask = |method: &str, path: &str| {
        let headers = [("Authorization", key.as_str()), ("If-Match", "\"1\"")];
        server.ask(method, path, &headers, b"")
    };
    let own = ask("GET", "/api/library/desk.png");
    assert_eq!(
        (own.status, own.header("content-type")),
        (200, Some("image/png"))
    );
    assert_eq!(own.body, png);
    let sea = ask("GET", "/api/library/sea.webm");
    assert_eq!(
        (sea.status, sea.header("content-type")),
        (200, Some("video/webm"))
    );
    assert_eq!(sea.body, film);
    // Who has it already doesn't get all of it again, as long as it is the same one and the screen names it.
    let tag = sea.header("etag").expect("a version").to_string();
    let again = |name: &str| {
        let headers = [("Authorization", key.as_str()), ("If-None-Match", &tag)];
        server.ask("GET", &format!("/api/library/{name}"), &headers, b"")
    };
    let had = again("sea.webm");
    assert_eq!((had.status, had.body.len()), (304, 0));
    // Without these the browser forgets what it has, and gets all of it the next time.
    let kept = (had.header("etag"), had.header("cache-control"));
    assert_eq!(kept, (Some(tag.as_str()), Some("no-cache")));
    assert_eq!(again("private.webm").status, 403);
    let other = [&film[..], b"more"].concat();
    fs::write(folder.join("sea.webm"), &other).expect("written");
    let new = again("sea.webm");
    assert_eq!((new.status, new.body), (200, other));
    // So it is with a file beside a screen.
    let beside = server.root.join("mine/screens/desk/files");
    fs::create_dir_all(&beside).expect("made");
    fs::write(beside.join("desk.png"), &png).expect("written");
    let path = "/api/screens/mine/desk/files/desk.png";
    let first = server.as_app("GET", path, &[], b"");
    let tag = first.header("etag").expect("a version");
    let had = server.as_app("GET", path, &[("If-None-Match", tag)], b"");
    assert_eq!((had.status, had.body.len()), (304, 0));
    for (method, path) in [
        ("GET", "/api/library/other.png"),
        ("GET", "/api/library/run.svg"),
        ("GET", "/api/library/private.webm"),
        ("GET", "/api/programs"),
        ("GET", "/api/library"),
        ("POST", "/api/library?name=a.png"),
        ("DELETE", "/api/library/desk.png"),
        ("GET", "/api/library/desk.png/small"),
        ("POST", "/api/library/desk.png/back"),
    ] {
        assert!(
            matches!(ask(method, path).status, 401 | 403),
            "{method} {path}"
        );
    }
    // Nobody gets one that runs something, or a file from somewhere else.
    let as_app = |path: &str| server.as_app("GET", path, &[], b"").status;
    assert_eq!(as_app("/api/library/run.svg"), 422);
    assert_eq!(as_app("/api/library/..%2F..%2Fstate%2Fsettings.json"), 404);
    assert_eq!(as_app("/api/library/desk.png/small"), 200);
}

#[test]
fn a_font_that_goes_takes_no_file_of_another_one_with_it() {
    const USUAL: &[u8] = include_bytes!("../../../tests/fixtures/fonts/rajdhani-400.ttf");
    const BOLD: &[u8] = include_bytes!("../../../tests/fixtures/fonts/rajdhani-700.ttf");
    // The usual one with other numbers in the table that says how heavy and how wide it is.
    let with = |at: usize, to: u16| {
        let mut font = USUAL.to_vec();
        let row = font.windows(4).position(|own| own == b"OS/2").expect("it");
        let from: [u8; 4] = font[row + 8..row + 12].try_into().expect("four");
        let at = u32::from_be_bytes(from) as usize + at;
        font[at..at + 2].copy_from_slice(&to.to_be_bytes());
        font
    };
    let server = Server::start("library-fonts");
    let add = |name: &str, font: &[u8]| added(&server, name, font);
    add("normal.ttf", USUAL);
    add("normal-bold.ttf", BOLD);
    add("cond.ttf", &with(6, 3));
    let screen = screen(&json!({ "font": "normal" }));
    put(&server, "/api/files/screens/desk", &screen);
    let files = |name: &str| {
        let own = listed(&server, name);
        let all = own["font"]["faces"].as_array().cloned();
        let file = |face: Value| face["file"].as_str().expect("a name").to_string();
        all.map(|all| all.into_iter().map(file).collect::<Vec<_>>())
    };
    let delete = |name: &str| {
        let own = listed(&server, name);
        let version = format!("\"{}\"", own["version"].as_str().expect("one"));
        let told = own["told"].as_str().map(|told| format!("?told={told}"));
        let path = format!("/api/library/{name}{}", told.unwrap_or_default());
        let done = server.as_app("DELETE", &path, &[("If-Match", version.as_str())], b"");
        assert_eq!(done.status, 204, "{}", String::from_utf8_lossy(&done.body));
    };
    assert_eq!(files("cond.woff2").expect("it"), ["cond.woff2"]);
    let both = ["normal.woff2", "normal-bold.woff2"];
    assert_eq!(files("normal.woff2").expect("it"), both);
    delete("cond.woff2");
    assert_eq!(files("normal.woff2").expect("it"), both);

    // Another one of the same name and weight: nobody can say whose the bold is, so each is by itself, and what is drawn with it is said.
    add("a.ttf", &with(8, 4));
    assert_eq!(files("a.woff2").expect("it"), ["a.woff2"]);
    assert_eq!(
        listed(&server, "normal-bold.woff2")["uses"][0]["kind"],
        "screens"
    );
    delete("a.woff2");
    assert_eq!(files("normal.woff2").expect("it"), both);
}
