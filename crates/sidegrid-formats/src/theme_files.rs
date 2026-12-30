//! The files of a theme's folder: its drawings, icons, effects, fonts and pictures, each held to what it has to be.
use crate::contrast;
use crate::drawing::{self, Kind};
use crate::effect;
use crate::finding::{Rule, Sink};
use crate::limit::is_over;
use crate::package::{Entry, Setup, entries, is_classics, is_link};
use crate::theme;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// All the files of a theme together, over this, are a warning.
const LARGEST_THEME: u64 = 5_000_000;
/// A script of an effect or a widget is not read when it is larger than this, in bytes.
pub const LARGEST_SCRIPT: u64 = 256 * 1024;

/// The effects that move. Scan lines, a dark edge and grain lie still.
const MOVING: [&str; 3] = ["glitch", "flicker", "own"];
/// What a lamp may pulse for without the theme being one that moves: it does so only while something is wrong. The guide says so.
const CALLS: [&str; 2] = ["warning", "danger"];

/// Whether something in the theme's file moves without a stop when all is well.
fn moves_by_itself(doc: &Value) -> bool {
    let has_effect = MOVING.iter().any(|name| match &doc["effects"][name] {
        Value::Array(all) => !all.is_empty(),
        one => !one.is_null(),
    });
    let pulses = doc["elements"]["lamp"]["pulse"].as_array();
    has_effect
        || pulses.is_some_and(|all| all.iter().any(|on| !CALLS.iter().any(|call| on == call)))
}

/// `dir` is the theme's folder in the package at `root`. `complete` is whether it must draw everything the app asks a theme for.
/// The findings, and whether the theme has something that moves: a loop in a drawing that isn't Classic's, or an effect
/// that moves.
pub(crate) fn check(
    root: &Path,
    dir: &Path,
    doc: &Value,
    setup: &Setup,
    complete: bool,
) -> (Vec<Sink>, bool) {
    let (used, gauges) = theme::drawings_named(doc);
    let mut run = Files {
        root,
        dir,
        doc,
        setup,
        colours: theme::usable(doc),
        used,
        gauges,
        sinks: Vec::new(),
        moves: moves_by_itself(doc),
        lists: std::collections::HashMap::new(),
    };
    run.drawings(complete);
    run.icons();
    run.effects();
    run.fonts();
    run.images();
    run.size();
    (run.sinks, run.moves)
}

struct Files<'a> {
    root: &'a Path,
    dir: &'a Path,
    doc: &'a Value,
    setup: &'a Setup,
    colours: BTreeSet<String>,
    used: BTreeSet<String>,
    gauges: BTreeSet<String>,
    sinks: Vec<Sink>,
    moves: bool,
    /// What each folder holds, listed once.
    lists: std::collections::HashMap<String, Vec<Entry>>,
}

/// The text of a file, up to a limit: more than that is not read.
pub(crate) fn read_text(path: &Path, most: u64) -> Result<String, String> {
    let mut text = String::new();
    fs::File::open(path)
        .and_then(|f| f.take(most + 1).read_to_string(&mut text))
        .map_err(|e| format!("the file cannot be read as text in UTF-8: {e}"))?;
    Ok(text)
}

/// The first bytes of a file.
fn head(path: &Path, most: u64) -> Vec<u8> {
    let mut bytes = Vec::new();
    if let Ok(file) = fs::File::open(path) {
        let _ = file.take(most).read_to_end(&mut bytes);
    }
    bytes
}

/// A picture is no larger than this on a side.
const MOST_PIXELS: u32 = 8_192;

/// What a picture that is made of pixels says it is by the end of its name, and whether it is that. None for any other name.
pub(crate) fn raster(end: &str, bytes: &[u8]) -> Option<(bool, &'static str)> {
    match end {
        "png" => Some((bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "png")),
        "jpg" | "jpeg" => Some((bytes.starts_with(&[0xff, 0xd8, 0xff]), "jpg")),
        "webp" => Some((
            bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"),
            "webp",
        )),
        _ => None,
    }
}

/// The parts a PNG or a WebP is looked through for: a picture has a few.
const MOST_PARTS: usize = 200;

/// Whether a picture has several pictures in it that are shown one after the other. Only the heads of its parts are read.
pub(crate) fn is_animated(mut file: impl Read + Seek) -> bool {
    let mut head = [0; 21];
    if file.read_exact(&mut head).is_err() {
        return false;
    }
    if head.starts_with(b"RIFF") {
        return head.get(8..16) == Some(b"WEBPVP8X") && head[20] & 2 != 0;
    }
    if !head.starts_with(b"\x89PNG") || file.seek(SeekFrom::Start(8)).is_err() {
        return false;
    }
    for _ in 0..MOST_PARTS {
        let mut part = [0; 8];
        if file.read_exact(&mut part).is_err() || part.ends_with(b"IDAT") {
            return false;
        }
        if part.ends_with(b"acTL") {
            return true;
        }
        let long = u32::from_be_bytes([part[0], part[1], part[2], part[3]]);
        if file.seek(SeekFrom::Current(i64::from(long) + 4)).is_err() {
            return false;
        }
    }
    // Nobody looks further than this for where its picture begins.
    true
}

/// Whether a picture ("png", "jpg" or "webp") says of itself that it is small enough to be drawn: 100 KB can be 2 GB of pixels.
pub fn can_be_drawn(bytes: &[u8], kind: &str) -> bool {
    pixels(bytes, kind).is_some_and(|(width, height)| width.max(height) <= MOST_PIXELS)
}

/// Width and height of a picture, from its header.
pub fn pixels(bytes: &[u8], kind: &str) -> Option<(u32, u32)> {
    let be = |at: usize, n: usize| {
        bytes
            .get(at..at + n)
            .map(|b| b.iter().fold(0u32, |a, x| a << 8 | u32::from(*x)))
    };
    let le = |at: usize, n: usize| {
        bytes
            .get(at..at + n)
            .map(|b| b.iter().rev().fold(0u32, |a, x| a << 8 | u32::from(*x)))
    };
    match kind {
        "png" => Some((be(16, 4)?, be(20, 4)?)),
        "webp" => match bytes.get(12..16)? {
            b"VP8X" => Some((le(24, 3)? + 1, le(27, 3)? + 1)),
            b"VP8L" => {
                let bits = le(21, 4)?;
                Some(((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1))
            }
            b"VP8 " => Some((le(26, 2)? & 0x3fff, le(28, 2)? & 0x3fff)),
            _ => None,
        },
        _ => {
            let mut at = 2;
            while at + 9 < bytes.len() {
                if bytes[at] != 0xff {
                    at += 1;
                    continue;
                }
                let marker = bytes[at + 1];
                if (0xc0..=0xcf).contains(&marker) && !matches!(marker, 0xc4 | 0xc8 | 0xcc) {
                    return Some((be(at + 7, 2)?, be(at + 5, 2)?));
                }
                // These have no length. A browser knows that, and must not be told another size than this.
                if marker == 0xff || marker <= 1 || (0xd0..=0xd9).contains(&marker) {
                    at += 1 + usize::from(marker != 0xff);
                    continue;
                }
                at += 2 + be(at + 2, 2)? as usize;
            }
            None
        }
    }
}

impl Files<'_> {
    fn sink(&self, path: &Path) -> Sink {
        let relative = path.strip_prefix(self.root).unwrap_or(path);
        Sink::new(relative.to_string_lossy().replace('\\', "/"))
    }

    /// What lies in one of the theme's folders, apart from links, which the folder scan says.
    fn files(&mut self, folder: &str) -> Vec<Entry> {
        if let Some(listed) = self.lists.get(folder) {
            return listed.clone();
        }
        let path = self.dir.join(folder);
        let real = fs::symlink_metadata(&path).is_ok_and(|m| m.is_dir() && !is_link(&m));
        let mut files = Vec::new();
        if real {
            match entries(&path) {
                Err(why) => {
                    let mut sink = self.sink(&path);
                    sink.error(
                        Rule::Inside,
                        "",
                        format!("Couldn't check folder. Check read access. Details: {why}"),
                        "check that it can be opened",
                    );
                    self.sinks.push(sink);
                }
                Ok(all) => {
                    for entry in all.into_iter().filter(|e| !e.link) {
                        if entry.folder {
                            let mut sink = self.sink(&entry.path);
                            sink.error(
                                Rule::Inside,
                                "",
                                format!(
                                    "\"{}\" is a folder, and {folder}/ holds files",
                                    entry.name
                                ),
                                "remove it",
                            );
                            self.sinks.push(sink);
                        } else {
                            files.push(entry);
                        }
                    }
                }
            }
        }
        self.lists.insert(folder.to_string(), files.clone());
        files
    }

    fn drawings(&mut self, complete: bool) {
        let files = self.files("drawings");
        for entry in files.iter().take_while(|_| !is_over()) {
            let mut sink = self.sink(&entry.path);
            let Some(stem) = entry.name.strip_suffix(".svg") else {
                sink.error(
                    Rule::Inside,
                    "",
                    format!("\"{}\" is not an .svg file, in small letters", entry.name),
                    "save the drawing as .svg, or remove the file",
                );
                self.sinks.push(sink);
                continue;
            };
            match read_text(&entry.path, drawing::LARGEST as u64) {
                Ok(text) => {
                    let kind = Kind::of(stem, &self.gauges);
                    let has_loop = drawing::check(&text, kind, &self.colours, &mut sink);
                    // A theme without this drawing is drawn with Classic's too, and nothing is said of that one. In a place the theme
                    // gives it, such as the background, it is the theme's.
                    let is_usual = is_classics(&entry.name, &text) && !self.used.contains(stem);
                    self.moves |= has_loop && !is_usual;
                }
                Err(why) => sink.error(Rule::Format, "", why, "save it as UTF-8"),
            }
            if !drawing::known(stem) && !self.used.contains(stem) {
                sink.warning(
                    Rule::Meaning,
                    "",
                    "nothing in theme.json uses this drawing",
                    "use it as an ornament, a fill or the background, or give it the name of an element: gauge, bar, fader, toggle, lamp, card or art-clear",
                );
            }
            self.sinks.push(sink);
        }
        if complete {
            let have: BTreeSet<&str> = files
                .iter()
                .filter_map(|e| e.name.strip_suffix(".svg"))
                .collect();
            let wanted = ["gauge", "bar", "fader", "toggle"]
                .map(str::to_string)
                .into_iter()
                .chain(drawing::WEATHER.iter().map(|w| format!("art-{w}")));
            let mut sink = self.sink(&self.dir.join("drawings"));
            for name in wanted.filter(|n| !have.contains(n.as_str())) {
                sink.error(
                    Rule::Complete,
                    "",
                    format!("drawings/{name}.svg is not there, and this theme has to draw it"),
                    "add the drawing",
                );
            }
            self.sinks.push(sink);
        }
    }

    fn icons(&mut self) {
        let named: Vec<&str> = crate::bundle::definition("IconName")
            .and_then(|d| d.get("enum"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        for entry in self.files("icons").into_iter().take_while(|_| !is_over()) {
            let mut sink = self.sink(&entry.path);
            icon(&entry, &named, &self.colours, &mut sink);
            self.sinks.push(sink);
        }
    }

    fn effects(&mut self) {
        let listed: BTreeSet<&str> = self
            .doc
            .pointer("/effects/own")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|e| e.get("file")?.as_str())
            .collect();
        let mut colours: BTreeMap<String, String> = self
            .colours
            .iter()
            .map(|n| (n.clone(), "#808080".to_string()))
            .collect();
        colours.extend(contrast::standard(self.doc));
        let options: Map<String, Value> = self
            .doc
            .get("options")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|o| {
                Some((
                    o.get("id")?.as_str()?.to_string(),
                    o.get("default")?.clone(),
                ))
            })
            .collect();
        let pictures: BTreeSet<String> = self.files("images").into_iter().map(|e| e.name).collect();
        for entry in self.files("effects").into_iter().take_while(|_| !is_over()) {
            let mut sink = self.sink(&entry.path);
            if !entry.name.ends_with(".js") {
                sink.error(
                    Rule::Inside,
                    "",
                    format!("\"{}\" is not a .js file, in small letters", entry.name),
                    "an effect is a .js file; remove this one",
                );
            } else {
                if !listed.contains(entry.name.as_str()) {
                    sink.warning(
                        Rule::Meaning,
                        "",
                        "no effect under effects.own uses this script",
                        "list it under effects.own with a name, or remove it",
                    );
                }
                match read_text(&entry.path, LARGEST_SCRIPT) {
                    Ok(text) if text.len() as u64 > LARGEST_SCRIPT => sink.error(
                        Rule::Fast,
                        "",
                        format!("the effect is larger than {} KB", LARGEST_SCRIPT / 1024),
                        "make it smaller",
                    ),
                    Ok(text) if self.setup.answers => effect::check(
                        &text,
                        &colours,
                        &options,
                        &pictures,
                        &self.setup.helper,
                        &mut sink,
                    ),
                    Ok(_) => {}
                    Err(why) => sink.error(Rule::Format, "", why, "save it as UTF-8"),
                }
            }
            self.sinks.push(sink);
        }
    }

    fn fonts(&mut self) {
        for entry in self.files("fonts").into_iter().take_while(|_| !is_over()) {
            let mut sink = self.sink(&entry.path);
            if entry.name.ends_with(".woff2") {
                let head = head(&entry.path, 8);
                if !head.starts_with(b"wOF2") {
                    sink.error(
                        Rule::Format,
                        "",
                        "this is not a woff2 font",
                        "convert the font to woff2",
                    );
                } else if head.get(4..8) == Some(b"ttcf") {
                    sink.error(
                        Rule::Format,
                        "",
                        "this woff2 holds a collection of fonts",
                        "make one file for each font",
                    );
                }
            } else if !entry.name.ends_with(".txt") {
                sink.error(
                    Rule::Inside,
                    "",
                    format!(
                        "\"{}\" is not a .woff2 font or the .txt notice of one, in small letters",
                        entry.name
                    ),
                    "fonts are woff2 files; a .txt beside them holds their notice",
                );
            }
            self.sinks.push(sink);
        }
    }

    fn images(&mut self) {
        for entry in self.files("images").into_iter().take_while(|_| !is_over()) {
            let mut sink = self.sink(&entry.path);
            let ext = entry.name.rsplit_once('.').map_or("", |(_, e)| e);
            let bytes = head(&entry.path, 256 * 1024);
            let picture = match ext {
                "png" | "jpg" | "jpeg" | "webp" => raster(ext, &bytes),
                "svg" => {
                    match read_text(&entry.path, drawing::LARGEST as u64) {
                        Ok(text) => {
                            _ = drawing::check(&text, Kind::Picture, &self.colours, &mut sink);
                        }
                        Err(why) => sink.error(Rule::Format, "", why, "save it as UTF-8"),
                    }
                    None
                }
                _ => {
                    sink.error(
                        Rule::Inside,
                        "",
                        format!(
                            "\"{}\" is not a .webp, .png, .jpg or .svg picture, in small letters",
                            entry.name
                        ),
                        "convert it, or remove the file",
                    );
                    None
                }
            };
            match picture {
                Some((false, kind)) => sink.error(
                    Rule::Format,
                    "",
                    format!("the file says it is a {kind} and is not one"),
                    "save it in the format its name says",
                ),
                Some((true, kind)) => match pixels(&bytes, kind) {
                    None => sink.error(
                        Rule::Format,
                        "",
                        format!("the size of the {kind} is not in its first 256 KB, so it cannot be checked"),
                        "save the file with dimensions or convert it to another format",
                    ),
                    Some((w, h)) if w.max(h) > MOST_PIXELS => sink.error(
                        Rule::Fast,
                        "",
                        format!("the picture is {w} by {h} pixels, and {MOST_PIXELS} a side is the most"),
                        "make it smaller",
                    ),
                    Some(_) => still(&entry, &mut sink),
                },
                None => {}
            }
            self.sinks.push(sink);
        }
    }

    /// All the files of the theme together.
    fn size(&mut self) {
        fn total(dir: &Path, depth: usize) -> u64 {
            if depth > 8 {
                return 0;
            }
            entries(dir)
                .into_iter()
                .flatten()
                .filter(|e| !e.link)
                .map(|e| {
                    if e.folder {
                        total(&e.path, depth + 1)
                    } else {
                        fs::metadata(&e.path).map_or(0, |m| m.len())
                    }
                })
                .sum()
        }
        let bytes = total(self.dir, 0);
        if bytes > LARGEST_THEME {
            let mut sink = self.sink(self.dir);
            sink.warning(
                Rule::Fast,
                "",
                format!(
                    "the theme's files are {:.1} MB together",
                    bytes as f64 / 1e6
                ),
                "keep a theme under 5 MB: smaller pictures, fewer fonts",
            );
            self.sinks.push(sink);
        }
    }
}

/// One file of an `icons/` folder.
pub(crate) fn icon(entry: &Entry, named: &[&str], colours: &BTreeSet<String>, sink: &mut Sink) {
    let Some(stem) = entry.name.strip_suffix(".svg") else {
        sink.error(
            Rule::Inside,
            "",
            format!("\"{}\" is not an .svg file, in small letters", entry.name),
            "save the icon as .svg, or remove the file",
        );
        return;
    };
    if !named.contains(&stem) {
        sink.warning(
            Rule::Names,
            "",
            format!("\"{stem}\" is not the name of an icon, so nothing uses it"),
            crate::explain::suggest(stem, named),
        );
    }
    match read_text(&entry.path, drawing::LARGEST as u64) {
        Ok(text) => _ = drawing::check(&text, Kind::Icon, colours, sink),
        Err(why) => sink.error(Rule::Format, "", why, "save it as UTF-8"),
    }
}

/// Refuses a picture that moves by itself.
fn still(entry: &Entry, sink: &mut Sink) {
    if fs::File::open(&entry.path).is_ok_and(is_animated) {
        sink.error(
            Rule::Fast,
            "",
            "the picture is animated, and nobody can say how often it flashes",
            "save one picture of it; what moves is a drawing with data-loop, or an effect",
        );
    }
}

/// A picture outside a theme: the package's icon, or a file of a widget or a screen.
pub(crate) fn picture(entry: &Entry, sink: &mut Sink) {
    if !entry.name.to_ascii_lowercase().ends_with(".svg") {
        return still(entry, sink);
    }
    match read_text(&entry.path, drawing::LARGEST as u64) {
        Ok(text) => _ = drawing::check(&text, Kind::Picture, &BTreeSet::new(), sink),
        Err(why) => sink.error(Rule::Format, "", why, "save it as UTF-8"),
    }
}

#[test]
fn a_jpeg_cannot_say_another_size_than_a_browser_reads() {
    let size = |side: u16| {
        let [high, low] = side.to_be_bytes();
        [0xff, 0xc0, 0, 17, 8, high, low, high, low, 3].to_vec()
    };
    let jpeg = |before: &[u8], side| [&[0xff, 0xd8], before, &size(side), &[0; 20]].concat();
    assert!(can_be_drawn(&jpeg(&[], 8_192), "jpg"));
    assert!(!can_be_drawn(&jpeg(&[], 12_000), "jpg"));
    // A marker without a length, and behind it a comment with a small size in it.
    let lie = [&[0xff, 0x01, 0xff, 0xfe, 0, 32][..], &size(100), &[0; 20]].concat();
    assert_eq!(pixels(&jpeg(&lie, 12_000), "jpg"), Some((12_000, 12_000)));
}
