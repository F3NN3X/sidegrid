//! The colours of a theme as the app works them out, and what the checker says about them: whether text can be read and
//! whether the colours that mean something look different. The rules of `resolve` and `read_on` are the ones the page uses to draw
//! (`tests/cases/colors.json` holds the cases both have to give the same answer to).
use crate::finding::{Rule, Sink};
use crate::package::embedded_known;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Roles the app nudges toward black or white when the text in them cannot be read on a card.
const NUDGED: [&str; 10] = [
    "text", "title", "label", "lit", "accent", "ok", "warning", "danger", "info", "dim",
];
/// Roles read on a box: the same, and the text on a strong colour.
const READ: [&str; 11] = [
    "text", "title", "label", "lit", "accent", "ok", "warning", "danger", "info", "dim", "ink",
];
/// Text that has to be read on a card.
const TEXTS: [&str; 6] = ["text", "label", "title", "ok", "warning", "danger"];
/// The six lines of a graph, and how far each turns the accent's hue.
const SERIES: [f64; 6] = [0.0, 45.0, -45.0, 110.0, 180.0, -100.0];
/// How far apart, as a distance between two colours, those that mean something must be.
const APART: f64 = 60.0;
/// The same for two lines of a graph, which are told apart by more than colour.
const SERIES_APART: f64 = 40.0;
/// Parts whose state "on" may be written with the accent.
const ON_PARTS: [&str; 4] = ["button:on", "toggle:on", "tab:current", "row:current"];
/// How far each step moves a colour toward black or white.
const STEP: f64 = 0.04;

type Rgb = [f64; 3];

fn parse(hex: &str) -> Option<Rgb> {
    let digits = hex.strip_prefix('#')?;
    if !digits.is_ascii() {
        return None;
    }
    let full: String = match digits.len() {
        3 => digits.chars().flat_map(|c| [c, c]).collect(),
        6 => digits.to_string(),
        _ => return None,
    };
    let part = |i: usize| u8::from_str_radix(&full[i..i + 2], 16).ok().map(f64::from);
    Some([part(0)?, part(2)?, part(4)?])
}

fn hex(rgb: Rgb) -> String {
    let byte = |v: f64| v.clamp(0.0, 255.0).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        byte(rgb[0]),
        byte(rgb[1]),
        byte(rgb[2])
    )
}

fn parsed(hex: &str) -> Rgb {
    parse(hex).unwrap_or([0.0; 3])
}

/// `by` of the way from `a` to `b`, as a colour.
pub fn mix(a: &str, b: &str, by: f64) -> String {
    let (a, b) = (parsed(a), parsed(b));
    hex([0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * by))
}

/// How much light a colour gives, from 0 to 1.
pub fn luminance(color: &str) -> f64 {
    let [r, g, b] = parsed(color).map(|v| {
        let v = v / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// The contrast between two colours, from 1 to 21.
pub fn contrast(a: &str, b: &str) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// How far apart two colours are, as a distance between their red, green and blue.
fn apart(a: &str, b: &str) -> f64 {
    let (a, b) = (parsed(a), parsed(b));
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>().sqrt()
}

/// A colour with its hue turned by `degrees`.
fn turn(color: &str, degrees: f64) -> String {
    let [r, g, b] = parsed(color).map(|v| v / 255.0);
    let (high, low) = (r.max(g).max(b), r.min(g).min(b));
    let (light, delta) = ((high + low) / 2.0, high - low);
    let saturation = if delta == 0.0 {
        0.0
    } else {
        delta / (1.0 - (2.0 * light - 1.0).abs())
    };
    let mut angle = 0.0;
    if delta != 0.0 {
        angle = if high == r {
            ((g - b) / delta) % 6.0
        } else if high == g {
            (b - r) / delta + 2.0
        } else {
            (r - g) / delta + 4.0
        };
    }
    angle = (angle * 60.0 + degrees + 360.0) % 360.0;
    let channel = |n: f64| {
        let k = (n + angle / 30.0) % 12.0;
        255.0
            * (light
                - saturation * light.min(1.0 - light) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0))
    };
    hex([channel(0.0), channel(8.0), channel(4.0)])
}

/// One role whose text colour had to move to be read on a card.
#[derive(Debug, Clone, PartialEq)]
pub struct Nudge {
    pub role: String,
    pub was: String,
    pub now: String,
    /// The contrast it had on the card.
    pub had: f64,
}

/// Every role of a palette as a colour, and what had to be done to get there.
#[derive(Debug, Clone, Default)]
pub struct Resolved {
    pub colors: BTreeMap<String, String>,
    pub nudges: Vec<Nudge>,
    /// Whether the card is light.
    pub light: bool,
}

/// What was worked out so far for each name: its colour and how many steps it takes to get there. And the first name that takes
/// more than `LONGEST_CHAIN`.
#[derive(Default)]
struct Worked {
    done: BTreeMap<String, (Option<String>, usize)>,
    visiting: BTreeSet<String>,
    too_deep: Option<String>,
}

/// A colour goes no further than this many steps: another name is one, and so is a mix.
const LONGEST_CHAIN: usize = 24;

/// The colour a name stands for in what a theme wrote: `#rrggbb`, another name, or a mix of two. Each is worked out once.
/// Gives it with the steps it took.
fn written(name: &str, raw: &Map<String, Value>, worked: &mut Worked) -> (Option<String>, usize) {
    if let Some(known) = worked.done.get(name) {
        return known.clone();
    }
    // A name that points back at itself is a circle, which the theme's own check says.
    if worked.visiting.contains(name) {
        return (None, 0);
    }
    if worked.visiting.len() > LONGEST_CHAIN {
        worked.too_deep.get_or_insert_with(|| name.to_string());
        return (None, 0);
    }
    worked.visiting.insert(name.to_string());
    let mut steps = 0;
    let found = match raw.get(name) {
        Some(Value::String(text)) if text.starts_with('#') => parse(text).map(hex),
        Some(Value::String(other)) => {
            let (found, n) = written(other, raw, worked);
            steps = n + 1;
            found
        }
        Some(Value::Object(mix_of)) => (|| {
            let mut one = |key: &str| {
                let color = mix_of.get(key)?.as_str()?;
                Some(if color.starts_with('#') {
                    (parse(color).map(hex), 0)
                } else {
                    written(color, raw, worked)
                })
            };
            let ((from, n), (toward, m)) = (one("from")?, one("toward")?);
            steps = n.max(m) + 1;
            Some(mix(&from?, &toward?, mix_of.get("by")?.as_f64()? / 100.0))
        })(),
        _ => None,
    };
    worked.visiting.remove(name);
    if steps > LONGEST_CHAIN {
        worked.too_deep.get_or_insert_with(|| name.to_string());
    }
    worked.done.insert(name.to_string(), (found.clone(), steps));
    (found, steps)
}

/// A name that lies more than 24 steps from a colour written out, if there is one. It stops at the first.
pub fn too_deep(raw: &Map<String, Value>) -> Option<String> {
    let mut worked = Worked::default();
    for key in raw.keys() {
        written(key, raw, &mut worked);
        if worked.too_deep.is_some() {
            break;
        }
    }
    worked.too_deep
}

/// The names in `over` that stand for no colour when it lies over `under`: each names one that is nobody's, or ends up at itself. The page
/// keeps what is below for these (`tests/cases/recolored.json`). A role that `under` leaves out has a colour too, worked out of the others.
pub fn lost(under: &Map<String, Value>, over: &Map<String, Value>) -> Vec<String> {
    // Those of these names that are a colour over `below`, and those that aren't.
    let split = |below: &Map<String, Value>, names: Vec<String>| -> (Vec<String>, Vec<String>) {
        let mut all = below.clone();
        all.extend(names.iter().map(|name| (name.clone(), over[name].clone())));
        let mut worked = Worked::default();
        names
            .into_iter()
            .partition(|name| written(name, &all, &mut worked).0.is_some())
    };
    let (found, rest) = split(under, over.keys().cloned().collect());
    if rest.is_empty() {
        return Vec::new();
    }
    let mut all = under.clone();
    all.extend(
        found
            .into_iter()
            .map(|name| (name.clone(), over[&name].clone())),
    );
    let base = resolve(&all).map(|r| r.colors).unwrap_or_default();
    let base = base.into_iter().map(|(k, v)| (k, v.into())).collect();
    split(&base, rest).1
}

/// The colours of `over` laid over `under`, as a page does it (`recolored` in web/engine/theme/whole.ts, and the same cases hold both): each
/// written out, and where one was the accent it goes along with another accent.
pub fn laid(under: &Map<String, Value>, over: &Map<String, Value>) -> Map<String, Value> {
    let written_in = |all: &Map<String, Value>, names: &mut dyn Iterator<Item = &String>| {
        let mut worked = Worked::default();
        let one = |name: &String| Some((name.clone(), written(name, all, &mut worked).0?.into()));
        names.filter_map(one).collect::<Map<String, Value>>()
    };
    let mut all = under.clone();
    all.extend(over.clone());
    let mut found = written_in(&all, &mut over.keys());
    let base = resolve(&along(under, &found)).map(|r| r.colors);
    let mut all: Map<String, Value> = base
        .unwrap_or_default()
        .into_iter()
        .map(|(name, color)| (name, color.into()))
        .collect();
    let rest = over.iter().filter(|(name, _)| !found.contains_key(*name));
    let rest: Map<String, Value> = rest.map(|(k, v)| (k.clone(), v.clone())).collect();
    all.extend(rest.clone());
    found.extend(written_in(&all, &mut rest.keys()));
    along(under, &found)
}

fn along(under: &Map<String, Value>, over: &Map<String, Value>) -> Map<String, Value> {
    let is_like_accent =
        |name: &str| matches!(name, "lit" | "on" | "info" | "series-1") || name.starts_with("my-");
    let mut colors = under.clone();
    colors.extend(over.clone());
    let was = under.get("accent").and_then(Value::as_str);
    if let (Some(was), Some(now)) = (was.filter(|was| was.starts_with('#')), over.get("accent")) {
        for (name, color) in under {
            let is_it = color.as_str().is_some_and(|c| c.eq_ignore_ascii_case(was));
            if is_it && is_like_accent(name) && !over.contains_key(name) {
                colors.insert(name.clone(), now.clone());
            }
        }
    }
    colors
}

/// What a card or a change can name in a theme, with this palette: all it wrote, and what Classic lends to every theme.
pub(crate) fn nameable(theme: &Value, palette: Option<&str>) -> Map<String, Value> {
    let classic = embedded_known().themes.get("classic");
    let classic = classic.and_then(|c| c.get("colors")?.as_object());
    let lent = classic
        .into_iter()
        .flatten()
        .filter(|(k, _)| k.starts_with("my-"));
    let mut all: Map<String, Value> = lent.map(|(k, v)| (k.clone(), v.clone())).collect();
    let palettes = theme.get("palettes").and_then(Value::as_array);
    let chosen = palettes
        .into_iter()
        .flatten()
        .find(|p| palette.is_some() && p.get("id").and_then(Value::as_str) == palette);
    all.extend(written_colors(theme, chosen));
    all
}

/// The full set of roles from what a theme wrote, which must hold the four it needs. What is left out is worked out from those.
/// `None` when one of the four is missing or is not a colour: the format check says so.
pub fn resolve(raw: &Map<String, Value>) -> Option<Resolved> {
    let mut worked = Worked::default();
    let mut c: BTreeMap<String, String> = raw
        .keys()
        .filter_map(|k| Some((k.clone(), written(k, raw, &mut worked).0?)))
        .collect();
    let (text, card, accent) = (
        c.get("text")?.clone(),
        c.get("card")?.clone(),
        c.get("accent")?.clone(),
    );
    c.get("screen")?;
    let mut fill = |role: &str, color: String| {
        c.entry(role.to_string()).or_insert(color);
    };
    fill("title", text.clone());
    fill("label", mix(&text, &card, 0.3));
    fill("line", mix(&card, &text, 0.2));
    fill("lit", accent.clone());
    fill("on", accent.clone());
    fill("dim", mix(&text, &card, 0.45));
    fill("off", mix(&card, &text, 0.3));
    fill("track", mix(&card, &text, 0.14));
    fill("info", accent.clone());
    fill("shadow", "#000000".to_string());
    let light = luminance(&card) > 0.3;
    let pick = |dark: &str, bright: &str| (if light { bright } else { dark }).to_string();
    fill("ok", pick("#3ddc84", "#1d7a46"));
    fill("warning", pick("#ffc53d", "#8f5a00"));
    fill("danger", pick("#ff6b5e", "#b3261e"));
    fill(
        "ink",
        (if luminance(&accent) > 0.35 {
            "#111111"
        } else {
            "#ffffff"
        })
        .to_string(),
    );
    for (i, degrees) in SERIES.iter().enumerate() {
        fill(&format!("series-{}", i + 1), turn(&accent, *degrees));
    }

    let to = if light { "#000000" } else { "#ffffff" };
    let mut nudges = Vec::new();
    for role in NUDGED {
        let was = c[role].clone();
        let need = if role == "dim" { 3.0 } else { 4.5 };
        let (mut now, mut by) = (was.clone(), 0.0);
        while contrast(&now, &card) < need && by < 1.0 {
            by += STEP;
            now = mix(&was, to, by);
        }
        if by > 0.0 {
            nudges.push(Nudge {
                role: role.to_string(),
                had: (contrast(&was, &card) * 100.0).round() / 100.0,
                was,
                now,
            });
        }
    }
    Some(Resolved {
        colors: c,
        nudges,
        light,
    })
}

/// The text colours that have to move to be read on `background`, and where to. Shapes in the theme's own colour only need 1.4:1
/// when `need` is 3, since the number is always written beside them.
pub fn read_on(
    colors: &BTreeMap<String, String>,
    background: &str,
    need: f64,
) -> BTreeMap<String, String> {
    let to = if luminance(background) > 0.18 {
        "#000000"
    } else {
        "#ffffff"
    };
    let mut moved = BTreeMap::new();
    for role in READ {
        let Some(own) = colors.get(role) else {
            continue;
        };
        let wanted = if need == 3.0 && matches!(role, "lit" | "accent") {
            1.4
        } else if role == "dim" {
            need.min(3.0)
        } else {
            need
        };
        let (mut now, mut by) = (own.clone(), 0.0);
        while contrast(&now, background) < wanted && by < 1.0 {
            by += STEP;
            now = mix(own, to, by);
        }
        if &now != own {
            moved.insert(role.to_string(), now);
        }
    }
    moved
}

/// What the theme wrote under `colors`, with a palette's own on top.
pub(crate) fn written_colors(doc: &Value, palette: Option<&Value>) -> Map<String, Value> {
    let mut all = doc
        .get("colors")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    for (k, v) in palette
        .and_then(|p| p.get("colors"))
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        all.insert(k.clone(), v.clone());
    }
    all
}

/// The colours of the standard palette by name, for what has to know how light each one is. Empty when the theme's own do not read.
pub fn standard(doc: &Value) -> BTreeMap<String, String> {
    resolve(&written_colors(doc, None))
        .map(|r| r.colors)
        .unwrap_or_default()
}

/// Where a colour is written, whatever the part of the theme: a box's name or an ornament's is not one.
const COLOUR_KEYS: [&str; 6] = ["fill", "line", "color", "off", "gradient", "stops"];

/// Whether a style writes `warning` or `danger` as a colour somewhere inside it.
fn uses_alarm(value: &Value, colour: bool) -> bool {
    match value {
        Value::String(s) => {
            let name = s.split('/').next().unwrap_or_default();
            colour && (name == "warning" || name == "danger")
        }
        Value::Array(items) => items.iter().any(|i| uses_alarm(i, colour)),
        Value::Object(map) => map.iter().any(|(k, v)| {
            uses_alarm(
                v,
                COLOUR_KEYS.contains(&k.as_str())
                    || (colour
                        && !matches!(k.as_str(), "name" | "use" | "text" | "font" | "drawing")),
            )
        }),
        _ => false,
    }
}

/// Whether a style fills with the accent itself.
fn fills_with_accent(style: Option<&Value>) -> bool {
    style
        .and_then(|s| s.pointer("/box/fill"))
        .is_some_and(|f| f.to_string().contains("\"accent\""))
}

/// `readable` and `meaning`, for every palette, and once for the styles.
pub fn check(doc: &Value, sink: &mut Sink) {
    let palettes: Vec<&Value> = doc
        .get("palettes")
        .and_then(Value::as_array)
        .map(|p| p.iter().collect())
        .unwrap_or_default();
    let mut told = BTreeSet::new();
    let each = std::iter::once((None, "colors".to_string())).chain(
        palettes
            .iter()
            .enumerate()
            .map(|(i, p)| (Some(*p), format!("palettes[{i}].colors"))),
    );
    for (palette, at) in each {
        let raw = written_colors(doc, palette);
        if let Some(name) = too_deep(&raw) {
            sink.error(
                Rule::Meaning,
                &format!("{at}.{name}"),
                format!("\"{name}\" is more than {LONGEST_CHAIN} steps deep: names of names, or mixes of mixes"),
                "write a colour out partway, so the chain is shorter",
            );
            continue;
        }
        let Some(resolved) = resolve(&raw) else {
            continue;
        };
        let named = palette
            .and_then(|p| p.get("id")?.as_str())
            .or_else(|| doc.get("palette").and_then(Value::as_str))
            .unwrap_or("standard");
        for n in &resolved.nudges {
            if told.insert(format!("{}{}", n.role, n.was)) {
                sink.add(
                    crate::finding::Level::Note,
                    Rule::Readable,
                    &format!("{at}.{}", n.role),
                    format!(
                        "{} has {}:1 on the card, so text in it is drawn {}. Boxes and shapes keep the colour",
                        n.was, n.had, n.now
                    ),
                    "choose a colour with more contrast to decide it yourself",
                );
            }
        }
        let mut c = resolved.colors.clone();
        let card = c["card"].clone();
        c.extend(read_on(&c, &card, 4.5));
        for role in TEXTS {
            let ratio = contrast(&c[role], &card);
            if ratio < 4.5 {
                sink.warning(
                    Rule::Readable,
                    &format!("{at}.{role}"),
                    format!("{role} has {ratio:.1}:1 on the card, and needs 4.5 ({named})"),
                    "a card in the middle of the scale leaves no room: make it lighter or darker",
                );
            }
        }
        let alike = |sink: &mut Sink, a: &str, b: &str, limit: f64, why: &str| {
            if apart(&c[a], &c[b]) < limit {
                sink.warning(
                    Rule::Meaning,
                    &at,
                    format!("{a} and {b} look almost the same ({named}): {why}"),
                    "choose colours further apart",
                );
            }
        };
        for (a, b) in [("ok", "warning"), ("ok", "danger"), ("warning", "danger")] {
            alike(sink, a, b, APART, "what they say is not told apart");
        }
        alike(
            sink,
            "on",
            "off",
            APART,
            "a switch that is on looks like one that is off",
        );
        alike(
            sink,
            "lit",
            "danger",
            APART,
            "a healthy card looks alarming",
        );
        for i in 1..=6 {
            for j in i + 1..=6 {
                let (a, b) = (format!("series-{i}"), format!("series-{j}"));
                alike(
                    sink,
                    &a,
                    &b,
                    SERIES_APART,
                    "two lines of a graph are not told apart",
                );
            }
        }
        let styles = doc.get("styles");
        if apart(&c["accent"], &c["danger"]) < APART
            && ON_PARTS
                .iter()
                .any(|k| fills_with_accent(styles.and_then(|s| s.get(*k))))
        {
            sink.warning(
                Rule::Meaning,
                &at,
                format!("accent and danger are almost the same colour ({named}), so something that is on can look like something wrong"),
                "fill what is on with lit or on, which you can choose apart from the accent",
            );
        }
    }
    for (key, style) in doc
        .get("styles")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        let mut parts = key.split(':');
        let part = parts.next().unwrap_or_default();
        if part != "alert"
            && !parts.any(|s| matches!(s, "warning" | "danger" | "down"))
            && uses_alarm(style, false)
        {
            sink.warning(
                Rule::Meaning,
                &format!("styles.{key}"),
                "uses a warning colour where nothing is wrong",
                "use the accent or a colour of your own: those colours are for trouble only",
            );
        }
    }
}
