//! What a drawing, an icon or an SVG picture may hold: a few shapes, colours that are roles, and the marks the app moves it with.
//! Everything that is allowed is said here, exactly (one table of element, attribute and grammar); everything else is an error.
//! The file is read by a real XML parser that has no DTD and so no entities, and held to a size and a depth first. `clean` writes
//! the checked tree again as a plain SVG, which is the only form the app and `sidegrid pack` take.
use crate::explain::suggest;
use crate::finding::{Finding, Level, Rule, Sink};
use crate::names::nearest;
use roxmltree::{Document, Node, NodeId, ParsingOptions};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// A drawing larger than this is not read.
pub const LARGEST: usize = 256 * 1024;
const MOST_ELEMENTS: usize = 5_000;
const DEEPEST: usize = 32;
/// The most a viewBox, or the width and height beside it, may span.
const LARGEST_VIEW: f64 = 20_000.0;
/// No number in a drawing is further from 0 than this.
const FARTHEST: f64 = 100_000.0;
/// A loop takes at least this many seconds for one round, and at most the second.
const SHORTEST_LOOP: f64 = 1.0;
const LONGEST_LOOP: f64 = 600.0;
/// The most loops a drawing has. Each is a layer of its own that the browser moves.
const MOST_LOOPS: usize = 40;
/// The most straight pieces that running dashes run along, each a layer too, and how many a curve is made into.
const MOST_PIECES: usize = 24;
const CURVE: usize = 8;
/// The share of a gauge's height its number needs to be read.
const NUMBER_SHARE: f64 = 0.14;
/// A dash is at least this long (0 is a gap beside one that is).
const SHORTEST_DASH: f64 = 0.5;
/// A dash list has no more numbers than this: each shape it holds for is worked out with all of them.
const MOST_IN_DASH: usize = 16;
/// Masks and clip paths together.
/// An element has no more attributes than this.
const MOST_ATTRIBUTES: usize = 200;
const MOST_CLIPS: usize = 20;
const SVG: &str = "http://www.w3.org/2000/svg";
const XLINK: &str = "http://www.w3.org/1999/xlink";
const XML: &str = "http://www.w3.org/XML/1998/namespace";

const ELEMENTS: [&str; 18] = [
    "svg",
    "g",
    "path",
    "rect",
    "circle",
    "ellipse",
    "line",
    "polyline",
    "polygon",
    "defs",
    "linearGradient",
    "radialGradient",
    "stop",
    "pattern",
    "clipPath",
    "mask",
    "title",
    "desc",
];

/// How the value of an attribute is written.
#[derive(Clone, Copy)]
enum Grammar {
    /// A number.
    Num,
    /// A number, perhaps with px.
    Length,
    /// A number, perhaps with px or a per cent.
    LengthPct,
    NumList,
    PathData,
    Transform,
    /// One of these words.
    Words(&'static [&'static str]),
    /// Some of these words, once each, or `normal`.
    WordSet(&'static [&'static str]),
    /// A colour, a gradient or `none`.
    Paint,
    /// A colour only.
    StopColor,
    /// `none` or a clip path.
    ClipRef,
    /// `none` or a mask.
    MaskRef,
    /// A number from 0 to 1, or a per cent.
    Opacity,
    /// `none`, or lengths that draw something.
    Dashes,
    /// A number from 0 to 1, or a per cent.
    Offset,
    Aspect,
    ViewBox,
    Id,
}
use Grammar::{
    Aspect, ClipRef, Dashes, Id, Length, LengthPct, MaskRef, Num, NumList, Offset, Opacity, Paint,
    PathData, StopColor, Transform, ViewBox, WordSet, Words,
};

const SHAPES: &str = "path,rect,circle,ellipse,line,polyline,polygon";
const DRAWN: &str = "svg,g,path,rect,circle,ellipse,line,polyline,polygon";
const UNITS: &[&str] = &["userSpaceOnUse", "objectBoundingBox"];

/// Every attribute a drawing may have: the elements it is for, its name and how it is written.
const TABLE: &[(&str, &str, Grammar)] = &[
    ("*", "id", Id),
    ("svg", "viewBox", ViewBox),
    ("svg", "preserveAspectRatio", Aspect),
    (
        "g,path,rect,circle,ellipse,line,polyline,polygon",
        "transform",
        Transform,
    ),
    (DRAWN, "fill", Paint),
    (DRAWN, "stroke", Paint),
    (DRAWN, "stroke-width", Length),
    (DRAWN, "stroke-linecap", Words(&["butt", "round", "square"])),
    (
        DRAWN,
        "stroke-linejoin",
        Words(&["miter", "round", "bevel"]),
    ),
    (DRAWN, "stroke-miterlimit", Num),
    (DRAWN, "stroke-dasharray", Dashes),
    (DRAWN, "stroke-dashoffset", Length),
    (DRAWN, "opacity", Opacity),
    (DRAWN, "fill-opacity", Opacity),
    (DRAWN, "stroke-opacity", Opacity),
    (DRAWN, "fill-rule", Words(&["nonzero", "evenodd"])),
    (DRAWN, "clip-rule", Words(&["nonzero", "evenodd"])),
    (DRAWN, "clip-path", ClipRef),
    (DRAWN, "mask", MaskRef),
    (
        DRAWN,
        "paint-order",
        WordSet(&["fill", "stroke", "markers"]),
    ),
    (
        DRAWN,
        "vector-effect",
        Words(&["none", "non-scaling-stroke"]),
    ),
    ("rect", "x", LengthPct),
    ("rect", "y", LengthPct),
    ("rect", "width", LengthPct),
    ("rect", "height", LengthPct),
    ("rect", "rx", LengthPct),
    ("rect", "ry", LengthPct),
    ("circle", "cx", LengthPct),
    ("circle", "cy", LengthPct),
    ("circle", "r", LengthPct),
    ("ellipse", "cx", LengthPct),
    ("ellipse", "cy", LengthPct),
    ("ellipse", "rx", LengthPct),
    ("ellipse", "ry", LengthPct),
    ("line", "x1", LengthPct),
    ("line", "y1", LengthPct),
    ("line", "x2", LengthPct),
    ("line", "y2", LengthPct),
    ("polyline,polygon", "points", NumList),
    ("path", "d", PathData),
    (SHAPES, "pathLength", Num),
    ("linearGradient", "x1", LengthPct),
    ("linearGradient", "y1", LengthPct),
    ("linearGradient", "x2", LengthPct),
    ("linearGradient", "y2", LengthPct),
    ("radialGradient", "cx", LengthPct),
    ("radialGradient", "cy", LengthPct),
    ("radialGradient", "r", LengthPct),
    ("radialGradient", "fx", LengthPct),
    ("radialGradient", "fy", LengthPct),
    ("radialGradient", "fr", LengthPct),
    (
        "linearGradient,radialGradient",
        "gradientUnits",
        Words(UNITS),
    ),
    (
        "linearGradient,radialGradient",
        "gradientTransform",
        Transform,
    ),
    (
        "linearGradient,radialGradient",
        "spreadMethod",
        Words(&["pad", "reflect", "repeat"]),
    ),
    ("stop", "offset", Offset),
    ("stop", "stop-color", StopColor),
    ("stop", "stop-opacity", Opacity),
    ("pattern", "x", LengthPct),
    ("pattern", "y", LengthPct),
    ("pattern", "width", LengthPct),
    ("pattern", "height", LengthPct),
    ("pattern", "patternUnits", Words(UNITS)),
    ("pattern", "patternContentUnits", Words(UNITS)),
    ("pattern", "patternTransform", Transform),
    ("clipPath", "clipPathUnits", Words(UNITS)),
    ("mask", "x", LengthPct),
    ("mask", "y", LengthPct),
    ("mask", "width", LengthPct),
    ("mask", "height", LengthPct),
    ("mask", "maskUnits", Words(UNITS)),
    ("mask", "maskContentUnits", Words(UNITS)),
];

/// What editors write and nothing reads: accepted, and left out of the clean file.
fn dropped(name: &str) -> bool {
    matches!(
        name,
        "role" | "data-name" | "version" | "enable-background" | "baseProfile"
    ) || name.starts_with("aria-")
}

fn grammar(element: &str, attribute: &str) -> Option<Grammar> {
    TABLE
        .iter()
        .find(|(elements, name, _)| {
            *name == attribute && (*elements == "*" || elements.split(',').any(|e| e == element))
        })
        .map(|(_, _, g)| *g)
}

/// The marks that move a drawing.
const MARKS: [&str; 13] = [
    "data-stroke",
    "data-fill",
    "data-rotate",
    "data-at",
    "data-move",
    "data-scale",
    "data-show",
    "data-slot",
    "data-on",
    "data-loop",
    "data-repeat",
    "data-slice",
    "data-sides",
];
const LOOPS: [&str; 9] = [
    "spin", "sway", "bob", "drift", "pulse", "breathe", "stream", "blink", "fall",
];
const SLOTS: [&str; 3] = ["number", "label", "icon"];

/// The weather art of every theme: `art-<word>`.
pub const WEATHER: [&str; 12] = [
    "clear",
    "clear-night",
    "partly",
    "partly-night",
    "cloud",
    "fog",
    "drizzle",
    "rain",
    "sleet",
    "snow",
    "storm",
    "wind",
];

/// What a file is for, which decides what it must have and which marks work in it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Gauge,
    Bar,
    Fader,
    Toggle,
    Lamp,
    Card,
    Art,
    /// Any other drawing: an ornament, a tile or a background.
    Other,
    Icon,
    /// A picture of the theme's that happens to be an SVG: its colours are its own.
    Picture,
}

impl Kind {
    /// What a drawing is for by its name. `gauges` are the names a theme deals out as gauges.
    pub fn of(name: &str, gauges: &BTreeSet<String>) -> Self {
        match name {
            "gauge" => Self::Gauge,
            "bar" => Self::Bar,
            "fader" => Self::Fader,
            "toggle" => Self::Toggle,
            "lamp" => Self::Lamp,
            "card" => Self::Card,
            _ if known(name) => Self::Art,
            _ if gauges.contains(name) => Self::Gauge,
            _ => Self::Other,
        }
    }

    /// The words of `data-show` that mean something here.
    fn shows(self) -> &'static [&'static str] {
        match self {
            Self::Gauge => &["normal", "warning", "danger", "missing", "lit"],
            Self::Bar => &[
                "lit", "part", "unlit", "peak", "normal", "warning", "danger", "missing",
            ],
            Self::Fader => &["normal", "warning", "danger", "missing", "pressed", "idle"],
            Self::Toggle => &["on", "off", "pressed", "idle"],
            Self::Lamp => &["ok", "on", "off", "warning", "danger", "missing"],
            Self::Card => &["normal", "warning", "danger"],
            _ => &[
                "normal", "warning", "danger", "missing", "lit", "part", "unlit", "peak", "on",
                "off", "ok", "pressed", "idle",
            ],
        }
    }
}

/// Whether a drawing of this name is one the app looks for: an element of the guide's list.
pub fn known(name: &str) -> bool {
    matches!(name, "gauge" | "bar" | "fader" | "toggle" | "lamp" | "card")
        || name
            .strip_prefix("art-")
            .is_some_and(|word| WEATHER.contains(&word))
}

fn number(text: &str) -> Option<f64> {
    let text = text.trim();
    let first = text.chars().next()?;
    if !(first.is_ascii_digit() || matches!(first, '-' | '+' | '.')) {
        return None;
    }
    text.parse::<f64>().ok().filter(|n| n.abs() <= FARTHEST)
}

fn numbers(text: &str) -> Option<Vec<f64>> {
    let list: Vec<f64> = text
        .split([' ', ',', '\t', '\n', '\r'])
        .filter(|p| !p.is_empty())
        .map(number)
        .collect::<Option<_>>()?;
    (!list.is_empty()).then_some(list)
}

/// The numbers of a dash list, as long as there aren't too many: that is looked at before any of them is read.
fn dash_list(text: &str) -> Option<Vec<f64>> {
    let separated = text.split([' ', ',', '\t', '\n', '\r']);
    let count = separated.filter(|p| !p.is_empty()).take(MOST_IN_DASH + 1);
    (count.count() <= MOST_IN_DASH)
        .then(|| numbers(text))
        .flatten()
}

/// A number with px or a per cent after it, or without.
fn length(text: &str, percent: bool) -> bool {
    let text = text
        .strip_suffix("px")
        .or_else(|| text.strip_suffix('%').filter(|_| percent))
        .unwrap_or(text);
    number(text).is_some()
}

/// A length on the page an editor drew on: a number with a unit after it, or without.
fn page_length(text: &str) -> Option<f64> {
    let text = text.trim();
    let number_part = ["px", "mm", "cm", "in", "pt", "pc", "em", "ex", "%"]
        .iter()
        .find_map(|u| text.strip_suffix(u))
        .unwrap_or(text);
    number(number_part.trim())
}

fn id_ok(id: &str) -> bool {
    let mut chars = id.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        && id.len() <= 64
}

/// `url(#id)`, `url('#id')` or `url("#id")`: the id.
fn url(value: &str) -> Option<&str> {
    let inner = value.strip_prefix("url(")?.strip_suffix(')')?;
    let inner = inner
        .strip_prefix('\'')
        .and_then(|i| i.strip_suffix('\''))
        .or_else(|| inner.strip_prefix('"').and_then(|i| i.strip_suffix('"')))
        .unwrap_or(inner);
    inner.strip_prefix('#').filter(|id| id_ok(id))
}

/// A scanner over path data.
struct Scan<'a> {
    text: &'a [u8],
    at: usize,
}

impl Scan<'_> {
    fn skip(&mut self) {
        while self.at < self.text.len()
            && matches!(self.text[self.at], b' ' | b',' | b'\t' | b'\n' | b'\r')
        {
            self.at += 1;
        }
    }

    fn done(&mut self) -> bool {
        self.skip();
        self.at >= self.text.len()
    }

    fn digits(&mut self) -> usize {
        let from = self.at;
        while self.at < self.text.len() && self.text[self.at].is_ascii_digit() {
            self.at += 1;
        }
        self.at - from
    }

    fn number(&mut self) -> Option<f64> {
        self.skip();
        let from = self.at;
        if matches!(self.text.get(self.at), Some(b'-' | b'+')) {
            self.at += 1;
        }
        let whole = self.digits();
        let mut fraction = 0;
        if self.text.get(self.at) == Some(&b'.') {
            self.at += 1;
            fraction = self.digits();
        }
        if whole + fraction == 0 {
            return None;
        }
        if matches!(self.text.get(self.at), Some(b'e' | b'E')) {
            self.at += 1;
            if matches!(self.text.get(self.at), Some(b'-' | b'+')) {
                self.at += 1;
            }
            if self.digits() == 0 {
                return None;
            }
        }
        let n: f64 = std::str::from_utf8(&self.text[from..self.at])
            .ok()?
            .parse()
            .ok()?;
        (n.abs() <= FARTHEST).then_some(n)
    }

    fn flag(&mut self) -> Option<()> {
        self.skip();
        let c = *self.text.get(self.at)?;
        (c == b'0' || c == b'1').then(|| self.at += 1)
    }
}

fn path_data(text: &str) -> bool {
    let mut scan = Scan {
        text: text.as_bytes(),
        at: 0,
    };
    let mut first = true;
    while !scan.done() {
        let command = scan.text[scan.at];
        scan.at += 1;
        if first && !matches!(command, b'M' | b'm') {
            return false;
        }
        first = false;
        let arity = match command.to_ascii_lowercase() {
            b'z' => {
                continue;
            }
            b'm' | b'l' | b't' => 2,
            b'h' | b'v' => 1,
            b'c' => 6,
            b's' | b'q' => 4,
            b'a' => 7,
            _ => return false,
        };
        let mut sets = 0;
        loop {
            let before = scan.at;
            for i in 0..arity {
                let ok = if command.eq_ignore_ascii_case(&b'a') && (i == 3 || i == 4) {
                    scan.flag().is_some()
                } else {
                    scan.number().is_some()
                };
                if !ok {
                    if i == 0 && sets > 0 && before == scan.at {
                        break;
                    }
                    return false;
                }
            }
            if scan.at == before {
                return false;
            }
            sets += 1;
            scan.skip();
            if scan.done() || scan.text[scan.at].is_ascii_alphabetic() {
                break;
            }
        }
    }
    !first
}

type Matrix = [f64; 6];
const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

fn times(a: Matrix, b: Matrix) -> Matrix {
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}

/// A transform list: `None` when it is not written right, and inside, `None` when it turns or skews, which is not measured.
fn transform(text: &str) -> Option<Option<Matrix>> {
    let mut total = Some(IDENTITY);
    let mut rest = text.trim();
    if rest.is_empty() {
        return None;
    }
    while !rest.is_empty() {
        let (name, after) = rest.split_once('(')?;
        let (args, next) = after.split_once(')')?;
        let args = numbers(args)?;
        let one = match (name.trim(), args.len()) {
            ("matrix", 6) => Some([args[0], args[1], args[2], args[3], args[4], args[5]]),
            ("translate", 1) => Some([1.0, 0.0, 0.0, 1.0, args[0], 0.0]),
            ("translate", 2) => Some([1.0, 0.0, 0.0, 1.0, args[0], args[1]]),
            ("scale", 1) => Some([args[0], 0.0, 0.0, args[0], 0.0, 0.0]),
            ("scale", 2) => Some([args[0], 0.0, 0.0, args[1], 0.0, 0.0]),
            ("rotate", 1 | 3) | ("skewX" | "skewY", 1) => None,
            _ => return None,
        };
        total = match (total, one) {
            (Some(t), Some(m)) if m[1] == 0.0 && m[2] == 0.0 => Some(times(t, m)),
            _ => None,
        };
        rest = next.trim_start_matches([' ', ',', '\t', '\n', '\r']);
    }
    Some(total)
}

/// What was found in the file that the requirements of its kind are held against.
#[derive(Default)]
struct Seen {
    moves: bool,
    repeats: bool,
    shows: bool,
    moves_by_value: bool,
    number_slot: bool,
    slice: bool,
}

struct Check<'a, 'i> {
    doc: &'a Document<'i>,
    kind: Kind,
    /// The names a colour may be. Without them, any role and any name of your own.
    colours: Option<&'a BTreeSet<String>>,
    roles: BTreeSet<String>,
    sink: &'a mut Sink,
    errors: usize,
    seen: Seen,
    view: Option<[f64; 4]>,
    /// The element each id names.
    ids: BTreeMap<String, String>,
    /// Where each line of the file starts.
    lines: std::cell::OnceCell<Vec<usize>>,
    /// Whether the file holds what an editor made for itself.
    editor: bool,
    /// What it costs to draw: shapes in masks and clip paths by where they are used, and dashes.
    /// The attributes that are kept, by element, as they are written clean.
    kept: HashMap<NodeId, Vec<(String, String)>>,
}

/// `colours` are the names a colour may be: the roles and the theme's own.
pub fn check(text: &str, kind: Kind, colours: &BTreeSet<String>, sink: &mut Sink) -> bool {
    let clean = run(text, kind, Some(colours), sink).unwrap_or_default();
    let is_loop = |n: Node<'_, '_>| n.has_attribute("data-loop");
    Document::parse(&clean).is_ok_and(|doc| doc.descendants().any(is_loop))
}

/// The file written again from what was checked: only what is allowed, escaped, with no comments and no text outside
/// elements. Read again as the same kind of file, it gives no finding and the same text. Gives the findings when there is an error.
pub fn clean(text: &str, kind: Kind) -> Result<String, Vec<Finding>> {
    let mut sink = Sink::new("");
    let out = run(text, kind, None, &mut sink);
    match out {
        Some(out) if sink.findings.iter().all(|f| f.level != Level::Error) => Ok(out),
        _ => Err(sink.findings),
    }
}

fn run(
    text: &str,
    kind: Kind,
    colours: Option<&BTreeSet<String>>,
    sink: &mut Sink,
) -> Option<String> {
    if text.len() > LARGEST {
        sink.error(
            Rule::Format,
            "",
            "the drawing is larger than 256 KB",
            "make it simpler",
        );
        return None;
    }
    if text.contains("<![CDATA[") {
        sink.error(
            Rule::Inside,
            "",
            "the file has a CDATA section, and a drawing has no text to put in one",
            "take it out",
        );
        return None;
    }
    // Reading an element's attributes takes time with the square of their number, so the count is held before it is read.
    if let Some(at) = crowded(text) {
        sink.error(
            Rule::Format,
            "",
            format!("an element near byte {at} has more than {MOST_ATTRIBUTES} attributes"),
            "an element has a few: split what it says into more elements",
        );
        return None;
    }
    let options = ParsingOptions {
        allow_dtd: false,
        nodes_limit: 100_000,
        ..ParsingOptions::default()
    };
    let doc = match Document::parse_with_options(text, options) {
        Ok(doc) => doc,
        Err(roxmltree::Error::DtdDetected) => {
            sink.error(
                Rule::Inside,
                "",
                "the file has a DOCTYPE, and a drawing has no DTD and so no entities",
                "take the DOCTYPE out and write what it defines in the drawing",
            );
            return None;
        }
        Err(roxmltree::Error::NodesLimitReached) => {
            sink.error(
                Rule::Format,
                "",
                format!("the drawing has more than {MOST_ELEMENTS} elements"),
                "make it simpler",
            );
            return None;
        }
        Err(why) => {
            sink.error(
                Rule::Format,
                "",
                format!("this is not an SVG file that can be read: {why}"),
                "fix it where it says",
            );
            return None;
        }
    };
    let mut run = Check {
        doc: &doc,
        kind,
        colours,
        roles: crate::theme::usable(&serde_json::Value::Null),
        sink,
        errors: 0,
        seen: Seen::default(),
        view: None,
        ids: BTreeMap::new(),
        lines: std::cell::OnceCell::new(),
        editor: false,
        kept: HashMap::new(),
    };
    run.everything();
    if run.errors == 0 {
        run.cost();
        run.loops();
    }
    run.requirements();
    (run.errors == 0).then(|| run.write())
}

/// Where an element with too many attributes starts: quoted values are counted, and comments and instructions are skipped.
fn crowded(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let (mut i, mut start, mut count) = (0, 0, 0);
    let mut quote = 0u8;
    let mut inside = false;
    while i < bytes.len() {
        let b = bytes[i];
        if !inside {
            let skipped = [("<!--", "-->"), ("<?", "?>")];
            let skipped = skipped
                .iter()
                .find(|(begin, _)| bytes[i..].starts_with(begin.as_bytes()));
            if let Some((begin, end)) = skipped {
                i += begin.len();
                i += bytes[i..]
                    .windows(end.len())
                    .position(|w| w == end.as_bytes())
                    .map_or(bytes.len() - i, |p| p + end.len());
                continue;
            }
            if b == b'<' {
                (inside, start, count) = (true, i, 0);
            }
        } else if quote != 0 {
            if b == quote {
                quote = 0;
            }
        } else if b == b'"' || b == b'\'' {
            quote = b;
            count += 1;
            if count > MOST_ATTRIBUTES {
                return Some(start);
            }
        } else if b == b'>' {
            inside = false;
        }
        i += 1;
    }
    None
}

fn escape(text: &str) -> String {
    // A line break or another control character is a space.
    text.replace(|c: char| c.is_control(), " ")
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

impl Check<'_, '_> {
    fn place(&self, node: Node<'_, '_>, what: &str) -> String {
        // Where each line starts, made once for the file and only when there is something to say.
        let starts = self.lines.get_or_init(|| {
            let mut at = vec![0];
            at.extend(
                self.doc
                    .input_text()
                    .match_indices('\n')
                    .map(|(i, _)| i + 1),
            );
            at
        });
        let line = starts.partition_point(|&s| s <= node.range().start);
        format!("line {line}: {what}")
    }

    /// An error in an element, or in one of its attributes.
    fn error(
        &mut self,
        node: Node<'_, '_>,
        what: &str,
        rule: Rule,
        problem: impl Into<String>,
        fix: impl Into<String>,
    ) {
        self.errors += 1;
        let at = self.place(node, what);
        self.sink.error(rule, &at, problem, fix);
    }

    fn warn(
        &mut self,
        node: Node<'_, '_>,
        what: &str,
        rule: Rule,
        problem: impl Into<String>,
        fix: impl Into<String>,
    ) {
        let at = self.place(node, what);
        self.sink.warning(rule, &at, problem, fix);
    }

    /// An error about the file as a whole.
    fn whole(&mut self, at: &str, rule: Rule, problem: impl Into<String>, fix: impl Into<String>) {
        self.errors += 1;
        self.sink.error(rule, at, problem, fix);
    }

    fn everything(&mut self) {
        let root = self.doc.root_element();
        if root.tag_name().name() != "svg" {
            let problem = format!(
                "the file starts with <{}>, not <svg>",
                root.tag_name().name()
            );
            self.whole(
                "",
                Rule::Format,
                problem,
                "an SVG file is one <svg> element",
            );
            return;
        }
        if !self.scan() {
            return;
        }
        self.root(root);
        let mut stack = vec![(root, 1usize, false)];
        let mut count = 0usize;
        while let Some((node, depth, special)) = stack.pop() {
            count += 1;
            if count > MOST_ELEMENTS {
                let problem = format!("the drawing has more than {MOST_ELEMENTS} elements");
                self.whole("", Rule::Format, problem, "make it simpler");
                return;
            }
            if depth > DEEPEST {
                let problem = format!("elements lie more than {DEEPEST} deep");
                self.error(
                    node,
                    &format!("<{}>", node.tag_name().name()),
                    Rule::Format,
                    problem,
                    "flatten the groups",
                );
                return;
            }
            let name = node.tag_name().name();
            let special = special || matches!(name, "mask" | "clipPath" | "pattern");
            self.element(node, special);
            for child in node.children() {
                if child.is_element() {
                    stack.push((child, depth + 1, special));
                } else if child.is_text()
                    && !matches!(name, "title" | "desc")
                    && !child.text().unwrap_or_default().trim().is_empty()
                {
                    self.error(
                        child,
                        "text",
                        Rule::Inside,
                        "text in a drawing",
                        "a drawing draws shapes; the app writes the words",
                    );
                }
            }
        }
    }

    /// Everything that can be seen without the attributes: instructions, comments, prefixes, declared namespaces, ids.
    fn scan(&mut self) -> bool {
        let source = self.doc.input_text();
        let (mut elements, mut clips) = (0usize, 0usize);
        for node in self.doc.descendants() {
            if self.sink.stopped() {
                return false;
            }
            if node.is_pi() {
                self.error(
                    node,
                    "<?",
                    Rule::Inside,
                    "a processing instruction",
                    "take it out",
                );
            } else if node.is_comment() {
                let text = node.text().unwrap_or_default();
                if text.starts_with('>')
                    || text.starts_with("->")
                    || text.contains("--!>")
                    || text.contains('<')
                {
                    self.error(
                        node,
                        "<!--",
                        Rule::Inside,
                        "a comment that holds markup or ends oddly",
                        "take the comment out",
                    );
                }
            } else if node.is_element() {
                elements += 1;
                if elements > MOST_ELEMENTS {
                    let problem = format!("the drawing has more than {MOST_ELEMENTS} elements");
                    self.whole("", Rule::Format, problem, "make it simpler");
                    return false;
                }
                let name = node.tag_name().name();
                let start = node.range().start;
                let written = source[start..]
                    .split([' ', '>', '/', '\t', '\n', '\r'])
                    .next()
                    .unwrap_or_default();
                let foreign = node.tag_name().namespace().is_some_and(|n| n != SVG)
                    || node
                        .attributes()
                        .any(|a| a.namespace().is_some_and(|n| n != XML && n != XLINK));
                if foreign {
                    self.editor = true;
                } else if written.contains(':') {
                    self.error(
                        node,
                        &format!("<{written}>"),
                        Rule::Inside,
                        "an element with a prefix",
                        "write it without one: <rect>",
                    );
                }
                if matches!(name, "mask" | "clipPath") {
                    clips += 1;
                }
                if let Some(id) = node.attribute("id") {
                    if !id_ok(id) {
                        self.error(
                            node,
                            "id",
                            Rule::Format,
                            format!("\"{id}\" is not an id"),
                            "start with a letter or _, then letters, digits, _ . -",
                        );
                    } else if self.ids.insert(id.to_string(), name.to_string()).is_some() {
                        self.error(
                            node,
                            "id",
                            Rule::Format,
                            format!("the id \"{id}\" is used twice"),
                            "give each its own",
                        );
                    }
                }
            }
        }
        if self.editor {
            self.whole(
                "",
                Rule::Inside,
                "this is an editor's own format: save it as Plain SVG",
                "in Inkscape, Save As > Plain SVG; in Illustrator, choose SVG 1.1 with no editor data",
            );
        }
        if clips > MOST_CLIPS {
            let problem = format!(
                "the drawing has {clips} masks and clip paths, and {MOST_CLIPS} is the most"
            );
            self.whole("", Rule::Fast, problem, "use fewer");
        }
        true
    }

    fn root(&mut self, root: Node<'_, '_>) {
        let unbounded = |v: &str| -> Option<Vec<f64>> {
            v.split([' ', ',', '\t', '\n', '\r'])
                .filter(|p| !p.is_empty())
                .map(|p| p.parse::<f64>().ok().filter(|n| n.is_finite()))
                .collect()
        };
        match root.attribute("viewBox").map(unbounded) {
            None => self.whole(
                "",
                Rule::Format,
                "no viewBox",
                "add one on <svg>, such as viewBox=\"0 0 100 100\"",
            ),
            Some(Some(v)) if v.len() == 4 && v[2] > 0.0 && v[3] > 0.0 => {
                if v[2] > LARGEST_VIEW || v[3] > LARGEST_VIEW {
                    let problem = format!("the viewBox is larger than {LARGEST_VIEW} units");
                    self.whole(
                        "viewBox",
                        Rule::Format,
                        problem,
                        "draw it smaller: the app scales it to fit",
                    );
                } else {
                    self.view = Some([v[0], v[1], v[2], v[3]]);
                }
            }
            Some(_) => self.whole(
                "viewBox",
                Rule::Format,
                "the viewBox is not four numbers with a width and a height above 0",
                "write it as viewBox=\"0 0 100 100\"",
            ),
        }
        if self.kind == Kind::Icon && self.view.is_some_and(|v| v != [0.0, 0.0, 24.0, 24.0]) {
            self.sink.warning(
                Rule::Complete,
                "viewBox",
                "an icon is drawn on a 24 by 24 grid",
                "use viewBox=\"0 0 24 24\"",
            );
        }
        for key in ["width", "height"] {
            let big = root
                .attribute(key)
                .and_then(page_length)
                .is_some_and(|n| n > LARGEST_VIEW);
            if big {
                let problem = format!("the {key} is larger than {LARGEST_VIEW} units");
                self.whole(
                    key,
                    Rule::Format,
                    problem,
                    "take it away: the viewBox is enough",
                );
            }
        }
        if let Some(slice) = root.attribute("data-slice") {
            self.seen.slice = true;
            if !numbers(slice).is_some_and(|n| n.len() == 1 && n[0] > 0.0 && n[0] <= 1000.0) {
                self.whole(
                    "data-slice",
                    Rule::Format,
                    format!("\"{slice}\" is not a number above 0"),
                    "write how far in from each side the corners reach, such as data-slice=\"24\"",
                );
            }
        }
        if let Some(out) = root.attribute("data-out")
            && !numbers(out).is_some_and(|n| n.len() == 1 && (0.0..=1000.0).contains(&n[0]))
        {
            self.whole(
                "data-out",
                Rule::Format,
                format!("\"{out}\" is not a number from 0 up"),
                "write how far the frame reaches outside the card, such as data-out=\"6\"",
            );
        }
        if let Some(sides) = root.attribute("data-sides")
            && !matches!(sides, "repeat" | "stretch")
        {
            self.whole(
                "data-sides",
                Rule::Format,
                format!("\"{sides}\" is neither repeat nor stretch"),
                "write data-sides=\"repeat\", or leave it out",
            );
        }
        for key in ["data-slice", "data-out", "data-sides"] {
            if root.has_attribute(key) && self.kind != Kind::Card {
                self.sink.warning(
                    Rule::Meaning,
                    key,
                    format!("{key} is for the card's frame, and does nothing here"),
                    "take it away",
                );
            }
        }
    }

    /// One element: its name, then each attribute.
    fn element(&mut self, node: Node<'_, '_>, special: bool) {
        let name = node.tag_name().name();
        let what = format!("<{name}>");
        // What is not SVG's is an editor's own format, which the whole file is told once.
        if node.tag_name().namespace().is_some_and(|n| n != SVG) {
            return;
        }
        if !ELEMENTS.contains(&name) {
            let fix = match name {
                "script" | "foreignObject" | "iframe" | "image" | "use" | "a" | "style"
                | "text" => {
                    "a drawing holds shapes only: no scripts, links, styles, text or pictures"
                        .to_string()
                }
                _ => suggest(name, &ELEMENTS),
            };
            self.error(
                node,
                &what,
                Rule::Inside,
                format!("<{name}> is not allowed in a drawing"),
                fix,
            );
            return;
        }
        if name == "svg" && node != self.doc.root_element() {
            self.error(
                node,
                &what,
                Rule::Inside,
                "an <svg> inside the drawing",
                "a drawing is one <svg>: use <g> to group",
            );
            return;
        }
        if matches!(name, "title" | "desc") && node.children().any(|c| c.is_element()) {
            self.error(
                node,
                &what,
                Rule::Format,
                format!("<{name}> holds text only"),
                "take the elements out",
            );
            return;
        }
        let mut kept = Vec::new();
        for attribute in node.attributes() {
            if self.sink.stopped() {
                break;
            }
            let key = attribute.name();
            let value = attribute.value();
            let at = format!("<{name}> {key}");
            if let Some(space) = attribute.namespace() {
                if (space == XML && matches!(key, "space" | "lang"))
                    || (space != XLINK && space != XML)
                {
                    continue;
                }
                self.error(
                    node,
                    &at,
                    Rule::Inside,
                    "a link or a prefixed attribute: everything is in the theme's folder",
                    "take it away",
                );
            } else if dropped(key) {
            } else if name == "svg" && matches!(key, "x" | "y" | "width" | "height") {
                // Where an editor put the picture on its page, and how big it made it: not a part of the drawing.
                if page_length(value).is_none() {
                    self.error(
                        node,
                        &at,
                        Rule::Format,
                        format!("\"{}\" is not a number", short(value)),
                        "write a number, or take it away",
                    );
                }
            } else if key == "href" {
                self.error(
                    node,
                    &at,
                    Rule::Inside,
                    "a link: everything is in the theme's folder",
                    "take it away",
                );
            } else if key.starts_with("on") {
                self.error(
                    node,
                    &at,
                    Rule::Inside,
                    "this runs something, and a drawing never does",
                    "take it away",
                );
            } else if matches!(key, "style" | "class") {
                self.error(
                    node,
                    &at,
                    Rule::Format,
                    "style and class are not read",
                    "write fill, stroke and the rest on the shape itself",
                );
            } else if key.starts_with("data-") {
                if self.mark(node, key, value, &at, name) {
                    kept.push((key.to_string(), value.to_string()));
                }
            } else if let Some(g) = grammar(name, key) {
                if let Some(clean) = self.value(node, name, key, value, g, special, &at) {
                    kept.push((key.to_string(), clean));
                }
            } else {
                let known: Vec<&str> = TABLE
                    .iter()
                    .filter(|(e, _, _)| *e == "*" || e.split(',').any(|x| x == name))
                    .map(|(_, a, _)| *a)
                    .collect();
                let fix = suggest(key, &known);
                self.error(
                    node,
                    &at,
                    Rule::Format,
                    format!("{key} is not an attribute of <{name}>"),
                    fix,
                );
            }
        }
        match name {
            "pattern" => self.pattern(node),
            "stop" if !kept.iter().any(|(k, _)| k == "offset") => {
                self.error(
                    node,
                    &what,
                    Rule::Complete,
                    "a stop has no offset",
                    "add offset=\"0\" or offset=\"1\"",
                );
            }
            _ => {}
        }
        self.kept.insert(node.id(), kept);
    }

    /// A pattern is drawn over and over, so a tiny one would freeze the page.
    fn pattern(&mut self, node: Node<'_, '_>) {
        let get = |k: &str| {
            node.attribute(k)
                .map(|v| v.trim_end_matches("px").trim_end_matches('%'))
        };
        let (Some(w), Some(h)) = (
            get("width").and_then(number),
            get("height").and_then(number),
        ) else {
            self.error(
                node,
                "<pattern>",
                Rule::Complete,
                "a pattern needs a width and a height",
                "add them",
            );
            return;
        };
        let percent = node.attribute("width").is_some_and(|v| v.ends_with('%'));
        let bounding = node.attribute("patternUnits") != Some("userSpaceOnUse");
        let (vw, vh) = self.view.map_or((100.0, 100.0), |v| (v[2], v[3]));
        let (least_w, least_h) = if bounding || percent {
            (0.005, 0.005)
        } else {
            (1.0f64.max(vw / 200.0), 1.0f64.max(vh / 200.0))
        };
        let (w, h) = if percent {
            (w / 100.0, h / 100.0)
        } else {
            (w, h)
        };
        if w < least_w || h < least_h {
            self.error(
                node,
                "<pattern>",
                Rule::Fast,
                "the pattern's tile is too small: it would be drawn thousands of times",
                "make it at least 1 unit and 1/200 of the drawing across",
            );
        }
    }

    /// One attribute by its grammar. Gives the value as it is written clean.
    #[allow(clippy::too_many_arguments)]
    fn value(
        &mut self,
        node: Node<'_, '_>,
        element: &str,
        key: &str,
        value: &str,
        g: Grammar,
        special: bool,
        at: &str,
    ) -> Option<String> {
        let wrong = |this: &mut Self, what: &str| {
            this.error(
                node,
                at,
                Rule::Format,
                format!("\"{}\" is not {what}", short(value)),
                format!("write {key} as {what}"),
            );
            None::<String>
        };
        let fine = |ok: bool| ok.then(|| value.to_string());
        match g {
            Num => fine(number(value).is_some()).or_else(|| wrong(self, "a number")),
            Length => {
                fine(length(value, false)).or_else(|| wrong(self, "a number, perhaps with px"))
            }
            LengthPct => fine(length(value, true))
                .or_else(|| wrong(self, "a number, with px or % after it if you like")),
            NumList => fine(numbers(value).is_some()).or_else(|| wrong(self, "a list of numbers")),
            PathData => fine(path_data(value)).or_else(|| {
                wrong(
                    self,
                    "path data: M, then drawing commands with their numbers",
                )
            }),
            Transform => fine(transform(value).is_some())
                .or_else(|| wrong(self, "a list like translate(4 2) scale(2)")),
            Words(words) => fine(words.contains(&value)).or_else(|| {
                let fix = suggest(value, words);
                self.error(
                    node,
                    at,
                    Rule::Format,
                    format!("\"{}\" is not a word {key} takes", short(value)),
                    fix,
                );
                None
            }),
            WordSet(words) => {
                let set: Vec<&str> = value.split_whitespace().collect();
                let ok = value == "normal"
                    || (!set.is_empty()
                        && set.iter().all(|w| words.contains(w))
                        && set.iter().collect::<BTreeSet<_>>().len() == set.len());
                fine(ok).or_else(|| {
                    wrong(
                        self,
                        "normal, or fill, stroke and markers in the order you like",
                    )
                })
            }
            Opacity | Offset => {
                let n = value
                    .strip_suffix('%')
                    .and_then(|p| number(p).map(|n| n / 100.0))
                    .or_else(|| number(value));
                fine(n.is_some_and(|n| (0.0..=1.0).contains(&n)))
                    .or_else(|| wrong(self, "a number from 0 to 1, or a per cent"))
            }
            Dashes => {
                let ok = value == "none"
                    || dash_list(value).is_some_and(|n| {
                        n.iter().all(|d| *d == 0.0 || *d >= SHORTEST_DASH)
                            && n.iter().any(|d| *d >= SHORTEST_DASH)
                    });
                fine(ok).or_else(|| {
                    wrong(
                        self,
                        &format!(
                            "none, or up to {MOST_IN_DASH} lengths of at least {SHORTEST_DASH}, with 0 only beside one"
                        ),
                    )
                })
            }
            Aspect => {
                let mut parts = value.split_whitespace();
                let align = parts.next().unwrap_or_default();
                let aligns = [
                    "none", "xMinYMin", "xMidYMin", "xMaxYMin", "xMinYMid", "xMidYMid", "xMaxYMid",
                    "xMinYMax", "xMidYMax", "xMaxYMax",
                ];
                let ok = aligns.contains(&align)
                    && parts.next().is_none_or(|p| matches!(p, "meet" | "slice"))
                    && parts.next().is_none();
                fine(ok)
                    .or_else(|| wrong(self, "an alignment such as xMidYMid, then meet or slice"))
            }
            ViewBox => Some(value.to_string()),
            Id => {
                if id_ok(value) {
                    Some(value.to_string())
                } else {
                    None
                }
            }
            ClipRef | MaskRef => {
                if value == "none" {
                    return Some(value.to_string());
                }
                let want = if matches!(g, ClipRef) {
                    "clipPath"
                } else {
                    "mask"
                };
                if special {
                    self.error(node, at, Rule::Fast, format!("no {key} inside a mask, a clip path or a pattern: it would be drawn again and again"), "take it away");
                    return None;
                }
                self.reference(node, at, value, &[want])
            }
            Paint | StopColor => {
                self.paint(node, element, key, value, matches!(g, Paint), special, at)
            }
        }
    }

    /// `url(#id)` that names an element of the right kind. Gives it written clean.
    fn reference(
        &mut self,
        node: Node<'_, '_>,
        at: &str,
        value: &str,
        kinds: &[&str],
    ) -> Option<String> {
        let Some(id) = url(value) else {
            self.error(
                node,
                at,
                Rule::Inside,
                format!("\"{}\" is not url(#id)", short(value)),
                "a link may only point at an id in the drawing: url(#name)",
            );
            return None;
        };
        match self.ids.get(id) {
            None => {
                self.error(
                    node,
                    at,
                    Rule::Complete,
                    format!("there is no id \"{id}\" in the drawing"),
                    "add it to a gradient, pattern, mask or clip path, or take the link away",
                );
                None
            }
            Some(found) if !kinds.contains(&found.as_str()) => {
                let found = found.clone();
                self.error(
                    node,
                    at,
                    Rule::Format,
                    format!(
                        "\"{id}\" is a <{found}>, and this needs {}",
                        kinds.join(" or ")
                    ),
                    "point at the right kind of element",
                );
                None
            }
            Some(_) => Some(format!("url(#{id})")),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint(
        &mut self,
        node: Node<'_, '_>,
        _element: &str,
        key: &str,
        value: &str,
        may_link: bool,
        special: bool,
        at: &str,
    ) -> Option<String> {
        if self.kind == Kind::Icon {
            if value.starts_with("url(") {
                self.error(
                    node,
                    at,
                    Rule::Format,
                    "an icon has no gradients or patterns: it is drawn in the colour of the text beside it",
                    "take the link away",
                );
                return None;
            }
            if !matches!(value, "none" | "currentColor") {
                self.warn(
                    node,
                    at,
                    Rule::Roles,
                    "an icon has no colours: it is drawn in the colour of the text beside it",
                    "take the colour away",
                );
                return Some("currentColor".to_string());
            }
            return Some(value.to_string());
        }
        if value == "none" {
            return Some(value.to_string());
        }
        if value == "currentColor" {
            self.error(
                node,
                at,
                Rule::Roles,
                "currentColor is for icons only",
                "use a role from colors",
            );
            return None;
        }
        if value.starts_with("url(") {
            if !may_link {
                self.error(
                    node,
                    at,
                    Rule::Format,
                    format!("{key} is a colour, not a link"),
                    "use a role",
                );
                return None;
            }
            let clean = self.reference(
                node,
                at,
                value,
                &["linearGradient", "radialGradient", "pattern"],
            )?;
            let id = url(&clean).unwrap_or_default();
            if special && self.ids.get(id).is_some_and(|k| k == "pattern") {
                self.error(
                    node,
                    at,
                    Rule::Fast,
                    "no pattern fill inside a mask, a clip path or a pattern",
                    "use a plain colour here",
                );
                return None;
            }
            return Some(clean);
        }
        let rgb = value
            .strip_prefix("rgb(")
            .and_then(|v| v.strip_suffix(')'))
            .and_then(numbers)
            .is_some_and(|n| n.len() == 3 && n.iter().all(|c| (0.0..=255.0).contains(c)));
        let hex = value
            .strip_prefix('#')
            .is_some_and(|h| matches!(h.len(), 3 | 6) && h.chars().all(|c| c.is_ascii_hexdigit()));
        // A mask or a clip path is drawn in white and black and greys, which are light and not colours of the theme.
        let masking = Self::in_mask(node) || self.gradient_of_masks(node);
        let named = NAMED.iter().find(|(n, _)| *n == value);
        if masking && (rgb || hex || named.is_some()) {
            return Some(value.to_string());
        }
        if let Some((_, hex)) = named.filter(|_| self.kind != Kind::Picture) {
            self.error(
                node,
                at,
                Rule::Roles,
                format!("\"{value}\" is a named colour, and it is {hex}"),
                "name the colour under colors, such as \"my-brass\", and use the name here",
            );
            return None;
        }
        if named.is_some() {
            return Some(value.to_string());
        }
        if rgb || hex {
            if self.kind != Kind::Picture {
                self.warn(
                    node,
                    at,
                    Rule::Roles,
                    format!(
                        "\"{value}\" is a colour written out, and that belongs under colors only"
                    ),
                    "name it under colors, such as \"my-brass\", and use the name here",
                );
            }
            return Some(value.to_string());
        }
        if self.kind == Kind::Picture {
            self.error(
                node,
                at,
                Rule::Format,
                format!("\"{}\" is not a colour", short(value)),
                "write #rrggbb",
            );
            return None;
        }
        self.name(node, at, value).then(|| value.to_string())
    }

    fn in_mask(node: Node<'_, '_>) -> bool {
        node.ancestors()
            .any(|a| matches!(a.tag_name().name(), "mask" | "clipPath"))
    }

    /// Whether a stop belongs to a gradient that only masks and clip paths use: its colours are lights there too.
    fn gradient_of_masks(&self, node: Node<'_, '_>) -> bool {
        let Some(id) = node
            .ancestors()
            .find(|a| matches!(a.tag_name().name(), "linearGradient" | "radialGradient"))
            .and_then(|g| g.attribute("id"))
        else {
            return false;
        };
        let mut used = false;
        for user in self.doc.descendants().filter(|n| n.is_element()) {
            if ["fill", "stroke"]
                .iter()
                .any(|k| user.attribute(*k).and_then(url) == Some(id))
            {
                if !Self::in_mask(user) {
                    return false;
                }
                used = true;
            }
        }
        used
    }

    /// A role or one of the theme's own colours, perhaps with a share: accent/40. Whether it is one.
    fn name(&mut self, node: Node<'_, '_>, at: &str, value: &str) -> bool {
        let (base, share) = match value.split_once('/') {
            Some((b, s)) => (b, Some(s)),
            None => (value, None),
        };
        if share.is_some_and(|s| !s.parse::<u8>().is_ok_and(|n| n <= 100)) {
            self.error(
                node,
                at,
                Rule::Roles,
                format!(
                    "the share in \"{}\" is not a number from 0 to 100",
                    short(value)
                ),
                "write it as accent/40",
            );
            return false;
        }
        if base.starts_with("my-") && !own_name(base) {
            self.error(
                node,
                at,
                Rule::Roles,
                format!("\"{}\" is not a name of your own", short(base)),
                "write my-, then 1 to 40 small letters, digits and dashes",
            );
            return false;
        }
        let fits = base == "level"
            || match self.colours {
                Some(set) => set.contains(base),
                None => self.roles.contains(base) || base.starts_with("my-"),
            };
        if !fits {
            let fix = match self
                .colours
                .and_then(|set| nearest(base, set.iter().map(String::as_str)))
            {
                Some(near) => format!("did you mean \"{near}\"?"),
                None => {
                    "use a role, or a name of your own that starts with my- and is under colors"
                        .to_string()
                }
            };
            self.error(
                node,
                at,
                Rule::Roles,
                format!("\"{}\" is not a colour", short(base)),
                fix,
            );
        }
        fits
    }

    /// A mark. Whether it is kept.
    fn mark(
        &mut self,
        node: Node<'_, '_>,
        name: &str,
        value: &str,
        at: &str,
        element: &str,
    ) -> bool {
        if matches!(name, "data-slice" | "data-out" | "data-sides") {
            return element == "svg";
        }
        if !MARKS.contains(&name) {
            self.error(
                node,
                at,
                Rule::Format,
                format!("there is no mark called {name}"),
                suggest(name, &MARKS),
            );
            return false;
        }
        if self.kind == Kind::Icon {
            self.error(
                node,
                at,
                Rule::Format,
                "an icon does not move",
                "take the mark away",
            );
            return false;
        }
        if self.kind == Kind::Card && !matches!(name, "data-show" | "data-sides") {
            self.warn(
                node,
                at,
                Rule::Meaning,
                "the card's frame is a still picture, so only data-show works in it",
                "take the mark away",
            );
        }
        let pair = |v: &str| numbers(v).filter(|n| n.len() == 2);
        let bad = |this: &mut Self, problem: String, fix: String| {
            this.error(node, at, Rule::Format, problem, fix);
            false
        };
        match name {
            "data-stroke" if value != "value" => bad(
                self,
                format!("\"{}\" is not what data-stroke draws up to", short(value)),
                "write data-stroke=\"value\"".into(),
            ),
            "data-stroke" => {
                self.seen.moves_by_value = true;
                true
            }
            "data-fill" if !["up", "down", "left", "right"].contains(&value) => bad(
                self,
                format!("\"{}\" is not a way to fill", short(value)),
                "use up, down, left or right".into(),
            ),
            "data-fill" => {
                self.seen.moves_by_value = true;
                true
            }
            "data-rotate" | "data-scale" | "data-move" => {
                self.seen.moves_by_value = true;
                self.seen.moves |= name == "data-move";
                if pair(value).is_none() {
                    return bad(
                        self,
                        format!("\"{}\" is not two numbers", short(value)),
                        format!("write {name}=\"from to\", such as {name}=\"-120 120\""),
                    );
                }
                if name != "data-move" && !node.has_attribute("data-at") {
                    return bad(
                        self,
                        format!("{name} needs data-at beside it"),
                        "add data-at=\"x y\": the point it turns or grows from".into(),
                    );
                }
                true
            }
            "data-at" if pair(value).is_none() => bad(
                self,
                format!("\"{}\" is not two numbers", short(value)),
                "write data-at=\"x y\"".into(),
            ),
            "data-show" => {
                self.seen.shows = true;
                let words: Vec<&str> = value.split_whitespace().collect();
                let allowed = self.kind.shows();
                if words.is_empty() {
                    return bad(self, "data-show has no words".into(), suggest("", allowed));
                }
                let mut fine = true;
                for word in words.into_iter().filter(|w| !allowed.contains(w)) {
                    fine = bad(
                        self,
                        format!("\"{}\" is not a state of this drawing", short(word)),
                        suggest(word, allowed),
                    );
                }
                fine
            }
            "data-slot" => self.slot(node, value, at),
            "data-on" => self.name(node, at, value),
            "data-loop" => {
                let mut words = value.split_whitespace();
                let (kind, seconds) = (words.next().unwrap_or_default(), words.next());
                let seconds = seconds.and_then(|s| s.parse::<f64>().ok());
                let ahead = words.next().map(|s| s.parse::<f64>().ok());
                if !LOOPS.contains(&kind) {
                    bad(
                        self,
                        format!("\"{}\" is not a loop", short(kind)),
                        suggest(kind, &LOOPS),
                    )
                } else if !seconds.is_some_and(|s| (SHORTEST_LOOP..=LONGEST_LOOP).contains(&s))
                    || words.next().is_some()
                {
                    bad(
                        self,
                        format!(
                            "\"{}\" does not say how many seconds one round takes, and a round takes at least {SHORTEST_LOOP}",
                            short(value)
                        ),
                        format!("write data-loop=\"{kind} 4\": the seconds for one round"),
                    )
                } else if ahead
                    .is_some_and(|s| !s.is_some_and(|s| (0.0..=LONGEST_LOOP).contains(&s)))
                {
                    bad(
                        self,
                        format!(
                            "\"{}\" does not say how many seconds it is ahead",
                            short(value)
                        ),
                        format!(
                            "write data-loop=\"{kind} 4 1\": a second ahead of the others that take four"
                        ),
                    )
                } else {
                    true
                }
            }
            "data-repeat" => {
                self.seen.repeats = true;
                if value != "cell" || element != "g" {
                    return bad(
                        self,
                        "data-repeat is data-repeat=\"cell\", on a <g>".into(),
                        "put it on the group that is one cell of the bar".into(),
                    );
                }
                if self.kind != Kind::Bar {
                    self.warn(
                        node,
                        at,
                        Rule::Meaning,
                        "only the bar repeats a cell",
                        "take it away",
                    );
                }
                true
            }
            _ => true,
        }
    }

    fn slot(&mut self, node: Node<'_, '_>, word: &str, at: &str) -> bool {
        if !SLOTS.contains(&word) {
            self.error(
                node,
                at,
                Rule::Format,
                format!("\"{}\" is not a slot", short(word)),
                suggest(word, &SLOTS),
            );
            return false;
        }
        if node.tag_name().name() != "rect" {
            self.error(
                node,
                at,
                Rule::Format,
                "a slot is a <rect>: the place the app writes in",
                "make it a rect with x, y, width and height",
            );
            return false;
        }
        if self.kind != Kind::Gauge {
            self.warn(
                node,
                at,
                Rule::Meaning,
                "only the gauge has slots for the app's text",
                "take it away",
            );
            return true;
        }
        let plain = |key: &str| node.attribute(key).and_then(|v| v.parse::<f64>().ok());
        let (Some(x), Some(y), Some(w), Some(h)) =
            (plain("x"), plain("y"), plain("width"), plain("height"))
        else {
            self.error(
                node,
                at,
                Rule::Format,
                "a slot needs x, y, width and height as plain numbers",
                "write them on the rect",
            );
            return false;
        };
        if word == "number" {
            self.seen.number_slot = true;
        }
        let Some([vx, vy, vw, vh]) = self.view else {
            return true;
        };
        // Where it lies after the groups it is in have moved it. A turn is not measured.
        let Some(m) = self.moved_to(node) else {
            return true;
        };
        let (x0, y0) = (m[0] * x + m[4], m[3] * y + m[5]);
        let (x1, y1) = (m[0] * (x + w) + m[4], m[3] * (y + h) + m[5]);
        let (left, right, top, bottom) = (x0.min(x1), x0.max(x1), y0.min(y1), y0.max(y1));
        if left < vx || top < vy || right > vx + vw || bottom > vy + vh {
            self.warn(
                node,
                at,
                Rule::Visible,
                format!("the {word} slot is outside the drawing"),
                "keep it inside the viewBox",
            );
        }
        if word == "number" && bottom - top < vh * NUMBER_SHARE {
            self.warn(
                node,
                at,
                Rule::Readable,
                "the slot for the number is too small to read",
                "make it at least 15 % of the height",
            );
        }
        true
    }

    /// Where the groups round a node put it: `None` when one of them turns it.
    fn moved_to(&self, node: Node<'_, '_>) -> Option<Matrix> {
        let mut total = IDENTITY;
        let mut chain: Vec<Node<'_, '_>> = node.ancestors().collect();
        chain.reverse();
        for n in chain {
            if let Some(t) = n.attribute("transform") {
                total = times(total, transform(t)??);
            }
        }
        Some(total)
    }

    /// What it costs to draw, worked out from the file and held to a limit: a page that is slow to draw is as bad as one that stops.
    fn cost(&mut self) {
        let view = self.view.unwrap_or([0.0, 0.0, 100.0, 100.0]);
        // What a mask, a clip path or a pattern holds is drawn again for everything that uses it, a command and a point at a time.
        let mut drawn = 0usize;
        for node in self.doc.descendants().filter(|n| n.is_element()) {
            if !matches!(node.tag_name().name(), "mask" | "clipPath" | "pattern") {
                continue;
            }
            let Some(id) = node.attribute("id") else {
                continue;
            };
            let uses = self
                .doc
                .descendants()
                .filter(|u| {
                    ["mask", "clip-path", "fill", "stroke"]
                        .iter()
                        .any(|k| u.attribute(*k).and_then(url) == Some(id))
                })
                .count();
            let held: usize = node.descendants().map(weight).sum();
            drawn = drawn.saturating_add(held.saturating_mul(uses));
        }
        if drawn > MOST_CLIPPED {
            self.whole(
                "",
                Rule::Fast,
                format!(
                    "masks, clip paths and patterns draw {drawn} commands and points in all, and {MOST_CLIPPED} is the most"
                ),
                "use fewer shapes in them, or use them less",
            );
        }
        // A dashed line is drawn dash by dash.
        let mut dashes = 0.0;
        for node in self.doc.descendants().filter(|n| n.is_element()) {
            if !SHAPES.split(',').any(|s| s == node.tag_name().name()) {
                continue;
            }
            let near = |key: &str| node.ancestors().find_map(|a| a.attribute(key));
            let dash = near("stroke-dasharray")
                .and_then(dash_list)
                .and_then(|n| n.into_iter().filter(|d| *d > 0.0).reduce(f64::min));
            if near("stroke").is_none_or(|s| s == "none") {
                continue;
            }
            let Some(dash) = dash else { continue };
            if node.has_attribute("pathLength") {
                self.error(
                    node,
                    "pathLength",
                    Rule::Fast,
                    "pathLength beside a dash changes how many dashes are drawn, and the count can't be held to a limit",
                    "take pathLength away, or the dash",
                );
                continue;
            }
            let scale: f64 = node
                .ancestors()
                .filter_map(|a| a.attribute("transform"))
                .map(scale_of)
                .product();
            dashes += shape_length(node, view) * scale / dash;
        }
        if dashes > MOST_DASHES {
            self.whole(
                "",
                Rule::Fast,
                format!(
                    "the dashed lines make {dashes:.0} dashes in all, and {MOST_DASHES} is the most"
                ),
                "use longer dashes, or shorter lines",
            );
        }
    }

    /// What goes round in it costs a layer each, and the browser moves it by itself only where it is drawn once.
    fn loops(&mut self) {
        let doc = self.doc;
        let (mut count, mut pieces) = (0, 0);
        for node in doc.descendants().filter(|n| n.has_attribute("data-loop")) {
            count += 1;
            let is_held = |a: Node<'_, '_>| {
                let name = a.tag_name().name();
                a.has_attribute("data-repeat")
                    || matches!(name, "mask" | "clipPath" | "pattern" | "defs")
            };
            let in_a_loop = |a: Node<'_, '_>| a.has_attribute("data-loop");
            if node.ancestors().any(is_held) || node.ancestors().skip(1).any(in_a_loop) {
                let problem = "a loop in a loop, a cell, a mask, a clip path or a pattern";
                let fix = "put the loop on what is drawn, and only one";
                self.error(node, "data-loop", Rule::Fast, problem, fix);
            }
            let kind = node.attribute("data-loop").unwrap_or_default().trim_start();
            if kind.starts_with("stream") {
                pieces += node.descendants().map(running).sum::<usize>();
            }
        }
        if count > MOST_LOOPS {
            let problem = format!("the drawing has {count} loops, and {MOST_LOOPS} is the most");
            let fix = "group rotating parts together";
            self.whole("", Rule::Fast, problem, fix);
        }
        if pieces > MOST_PIECES {
            let problem =
                format!("its dashes run along {pieces} pieces, and {MOST_PIECES} is the most");
            let fix = "use fewer lines: a straight one is one piece, and a curve eight";
            self.whole("", Rule::Fast, problem, fix);
        }
    }

    /// What a drawing of this kind has to have to show anything.
    fn requirements(&mut self) {
        if self.errors > 0 {
            return;
        }
        let (kind, seen) = (self.kind, &self.seen);
        let missing: &[(bool, &str)] = match kind {
            Kind::Gauge => &[
                (seen.moves_by_value, "nothing in it moves with the value"),
                (seen.number_slot, "no slot for the number"),
            ],
            Kind::Bar => &[
                (
                    seen.repeats,
                    "no data-repeat group: the bar is one cell, repeated",
                ),
                (
                    seen.shows || seen.moves_by_value,
                    "nothing shows how full it is",
                ),
            ],
            Kind::Fader => &[(seen.moves, "no handle that moves")],
            Kind::Toggle => &[(
                seen.shows || seen.moves || seen.moves_by_value,
                "on and off look the same",
            )],
            Kind::Lamp => &[(seen.shows, "every state looks the same")],
            Kind::Card => &[(seen.slice, "no data-slice: the edges would be stretched")],
            _ => &[],
        };
        for (fine, problem) in missing {
            if !fine {
                self.sink.warning(
                    Rule::Complete,
                    "",
                    *problem,
                    "see \"A drawing of your own\" in the guide to themes",
                );
            }
        }
    }

    /// The checked tree as plain SVG: ids only where something points at them, and nothing that is written in it, which nobody sees and can
    /// say whose it is.
    fn write(&self) -> String {
        let used: BTreeSet<&str> = self
            .kept
            .values()
            .flatten()
            .filter_map(|(_, v)| url(v))
            .collect();
        let mut out = String::new();
        self.write_node(self.doc.root_element(), &used, &mut out);
        out
    }

    fn write_node(&self, node: Node<'_, '_>, used: &BTreeSet<&str>, out: &mut String) {
        let name = node.tag_name().name();
        out.push('<');
        out.push_str(name);
        if node == self.doc.root_element() {
            out.push_str(&format!(" xmlns=\"{SVG}\""));
        }
        for (key, value) in self.kept.get(&node.id()).into_iter().flatten() {
            if key == "id" && !used.contains(value.as_str()) {
                continue;
            }
            out.push_str(&format!(" {key}=\"{}\"", escape(value)));
        }
        let children: Vec<Node<'_, '_>> = node
            .children()
            .filter(|c| c.is_element() && !matches!(c.tag_name().name(), "title" | "desc"))
            .collect();
        if children.is_empty() {
            out.push_str("/>");
            return;
        }
        out.push('>');
        for child in children {
            self.write_node(child, used, out);
        }
        out.push_str(&format!("</{name}>"));
    }
}

/// `my-`, then 1 to 40 small letters, digits and dashes.
fn own_name(name: &str) -> bool {
    name.strip_prefix("my-").is_some_and(|rest| {
        (1..=40).contains(&rest.len())
            && rest
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    })
}

/// The colours CSS has names for that a drawing is likely to use, with what they are.
const NAMED: [(&str, &str); 22] = [
    ("white", "#ffffff"),
    ("black", "#000000"),
    ("red", "#ff0000"),
    ("green", "#008000"),
    ("blue", "#0000ff"),
    ("yellow", "#ffff00"),
    ("orange", "#ffa500"),
    ("purple", "#800080"),
    ("pink", "#ffc0cb"),
    ("brown", "#a52a2a"),
    ("gray", "#808080"),
    ("grey", "#808080"),
    ("silver", "#c0c0c0"),
    ("gold", "#ffd700"),
    ("cyan", "#00ffff"),
    ("magenta", "#ff00ff"),
    ("lime", "#00ff00"),
    ("navy", "#000080"),
    ("teal", "#008080"),
    ("maroon", "#800000"),
    ("olive", "#808000"),
    ("transparent", "#00000000"),
];

/// Commands and points drawn in masks, clip paths and patterns, counted for each use, at most.
const MOST_CLIPPED: usize = 20_000;
/// Dashes in all the dashed lines of a drawing, at most.
///
/// Measured in Chrome (Playwright, a 1280 by 720 page, 2026-12-21, one drawing decoded and painted): 20,000 shapes in one mask used
/// once took 74 ms, 20 clip paths of 1,000 shapes each used once 54 ms, 50,000 dashes in one path 27 ms and in 500 paths 32 ms.
/// Both limits are then well under 0.3 s.
const MOST_DASHES: f64 = 50_000.0;

/// How much a transform list stretches at most.
fn scale_of(text: &str) -> f64 {
    let mut total = 1.0;
    let mut rest = text.trim();
    while let Some((name, after)) = rest.split_once('(') {
        let Some((args, next)) = after.split_once(')') else {
            break;
        };
        let args = numbers(args).unwrap_or_default();
        let at = |i: usize| args.get(i).copied().unwrap_or(1.0);
        total *= match name.trim() {
            "matrix" => f64::hypot(at(0), at(1)).max(f64::hypot(at(2), at(3))),
            "scale" => at(0)
                .abs()
                .max(args.get(1).map_or(at(0).abs(), |v| v.abs())),
            "skewX" | "skewY" => (1.0 + at(0).to_radians().tan().powi(2)).sqrt().min(100.0),
            _ => 1.0,
        };
        rest = next.trim_start_matches([' ', ',', '\t', '\n', '\r']);
    }
    total
}

/// What a browser works through to draw a shape: its commands and points, and one for a rect, a circle, an ellipse or a line.
fn weight(node: Node<'_, '_>) -> usize {
    match node.tag_name().name() {
        "path" => node
            .attribute("d")
            .map_or(1, |d| path_length(d).parts.max(1)),
        "polyline" | "polygon" => node
            .attribute("points")
            .and_then(numbers)
            .map_or(1, |p| (p.len() / 2).max(1)),
        "rect" | "circle" | "ellipse" | "line" => 1,
        _ => 0,
    }
}

/// How many straight pieces the dashes of a shape run along.
fn running(node: Node<'_, '_>) -> usize {
    let near = |key: &str| node.ancestors().find_map(|a| a.attribute(key));
    let has = |key: &str| near(key).is_some_and(|value| value != "none");
    if !has("stroke") || !has("stroke-dasharray") {
        return 0;
    }
    let points = || node.attribute("points").and_then(numbers);
    match node.tag_name().name() {
        "path" => node.attribute("d").map_or(0, |d| path_length(d).pieces),
        "polyline" => points().map_or(0, |p| (p.len() / 2).saturating_sub(1)),
        "polygon" => points().map_or(0, |p| p.len() / 2),
        "line" => 1,
        "rect" => 4,
        "circle" | "ellipse" => 2 * CURVE,
        _ => 0,
    }
}

/// How long the outline of a shape is, at most.
fn shape_length(node: Node<'_, '_>, view: [f64; 4]) -> f64 {
    // A per cent is of the viewBox: across for widths and x, down for heights and y, and for a radius of their mean.
    let n = |key: &str| {
        let text = node.attribute(key).unwrap_or_default().trim();
        let basis = match key {
            "width" | "x1" | "x2" | "rx" => view[2],
            "height" | "y1" | "y2" | "ry" => view[3],
            _ => f64::hypot(view[2], view[3]) / std::f64::consts::SQRT_2,
        };
        match text.strip_suffix('%') {
            Some(p) => number(p).map_or(0.0, |p| p / 100.0 * basis),
            None => number(text.trim_end_matches("px")).unwrap_or(0.0),
        }
    };
    match node.tag_name().name() {
        "rect" => 2.0 * (n("width") + n("height")),
        "circle" => std::f64::consts::TAU * n("r"),
        "ellipse" => std::f64::consts::TAU * n("rx").max(n("ry")),
        "line" => f64::hypot(n("x2") - n("x1"), n("y2") - n("y1")),
        "polyline" | "polygon" => {
            let p = node
                .attribute("points")
                .and_then(numbers)
                .unwrap_or_default();
            let mut total = 0.0;
            for w in p.as_chunks::<2>().0.windows(2) {
                total += f64::hypot(w[1][0] - w[0][0], w[1][1] - w[0][1]);
            }
            total
        }
        "path" => node.attribute("d").map_or(0.0, |d| path_length(d).long),
        _ => 0.0,
    }
}

#[derive(Default)]
struct PathLength {
    /// At most: curves by their control points, arcs by half their circle.
    long: f64,
    /// The commands and points a browser works through.
    parts: usize,
    /// The straight pieces it is made into for dashes that run.
    pieces: usize,
}

fn path_length(text: &str) -> PathLength {
    let mut scan = Scan {
        text: text.as_bytes(),
        at: 0,
    };
    let (mut x, mut y, mut sx, mut sy) = (0.0, 0.0, 0.0, 0.0);
    let mut all = PathLength::default();
    while !scan.done() {
        let command = scan.text[scan.at];
        scan.at += 1;
        let relative = command.is_ascii_lowercase();
        let kind = command.to_ascii_lowercase();
        if kind == b'z' {
            all.parts += 1;
            all.pieces += 1;
            all.long += f64::hypot(sx - x, sy - y);
            (x, y) = (sx, sy);
            continue;
        }
        let arity = match kind {
            b'm' | b'l' | b't' => 2,
            b'h' | b'v' => 1,
            b'c' => 6,
            b's' | b'q' => 4,
            _ => 7,
        };
        let mut first = true;
        loop {
            let mut v = [0.0; 7];
            for (i, slot) in v.iter_mut().enumerate().take(arity) {
                let got = if kind == b'a' && (i == 3 || i == 4) {
                    scan.flag().map(|()| 0.0)
                } else {
                    scan.number()
                };
                let Some(got) = got else {
                    return all;
                };
                *slot = got;
            }
            let (ox, oy) = if relative { (x, y) } else { (0.0, 0.0) };
            let (nx, ny) = match kind {
                b'h' => (v[0] + ox, y),
                b'v' => (x, v[0] + oy),
                b'c' => (v[4] + ox, v[5] + oy),
                b's' | b'q' => (v[2] + ox, v[3] + oy),
                b'a' => (v[5] + ox, v[6] + oy),
                _ => (v[0] + ox, v[1] + oy),
            };
            all.long += match kind {
                b'm' if first => 0.0,
                b'c' => {
                    f64::hypot(v[0] + ox - x, v[1] + oy - y)
                        + f64::hypot(v[2] - v[0], v[3] - v[1])
                        + f64::hypot(nx - (v[2] + ox), ny - (v[3] + oy))
                }
                b's' | b'q' => {
                    f64::hypot(v[0] + ox - x, v[1] + oy - y)
                        + f64::hypot(nx - (v[0] + ox), ny - (v[1] + oy))
                }
                b'a' => (std::f64::consts::PI * v[0].abs().max(v[1].abs()))
                    .max(f64::hypot(nx - x, ny - y)),
                _ => f64::hypot(nx - x, ny - y),
            };
            all.parts += 1;
            all.pieces += match kind {
                b'm' if first => 0,
                b'm' | b'l' | b'h' | b'v' => 1,
                _ => CURVE,
            };
            (x, y) = (nx, ny);
            if kind == b'm' && first {
                (sx, sy) = (x, y);
            }
            first = false;
            scan.skip();
            if scan.done() || scan.text[scan.at].is_ascii_alphabetic() {
                break;
            }
        }
    }
    all
}

/// A value from the file, short enough to say.
fn short(text: &str) -> String {
    text.chars().take(40).collect()
}
