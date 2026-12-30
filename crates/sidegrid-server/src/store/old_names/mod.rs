//! The user's own documents from an earlier version, by the names the formats have now, and without what did nothing or is gone. It goes out when no beta is left that has the old ones, with the line in `mod.rs` that says it is here and those that call it,
//! one of them in `settings.rs`, one in `backup.rs` and one in `copy.rs`.
//!
//! At a start, and after a backup is put back, each document is read once. One that has a name from before is written again with only
//! its names changed, the way a save does it: a write that is cut off is finished at the next start, and the text as it was is kept in
//! `state/replaced/`, a draft too. What is no JSON, or has nothing old in it, isn't touched. A draft goes before its document, and says which
//! version it is of by then: cut off between the two, the next start comes to the same.
mod scripts;
mod walk;

use super::tree::{Node, read, written};
use super::{Doc, Kind, MadeFrom, Refused, disk, drafts, replaced, text};
use crate::log;
use serde_json::Value;
use sidegrid_formats::foreign::is_gone;
use sidegrid_formats::{Known, names, saved_by_later};
use std::collections::BTreeMap;
use std::path::Path;
use walk::{PLACED, walk};

/// The text by the names of now. None when there is nothing old in it, or it is no JSON.
pub fn renamed(root: &Path, kind: Kind, json: &[u8]) -> Option<Vec<u8>> {
    let json = text::without_mark(json);
    let is_later = is_later(kind, &serde_json::from_slice(json).ok()?);
    let mut doc = read(&mut std::str::from_utf8(json).ok()?);
    (!is_later && rename(root, kind, &mut doc)).then(|| {
        doc.sign();
        written(&doc)
    })
}

/// One of a later version has the names of that, and what it calls by a name from before is something new.
fn is_later(kind: Kind, doc: &Value) -> bool {
    sidegrid_formats::later(kind.format(), doc).is_some() || saved_by_later(doc).is_some()
}

/// Whether this draft, or the document in it, is of a later version.
pub fn is_draft_of_later(kind: Kind, json: &[u8]) -> bool {
    let draft = serde_json::from_slice::<Value>(text::without_mark(json));
    draft.is_ok_and(|draft| is_later(kind, &draft) || is_later(kind, &draft["doc"]))
}

/// A draft by the names of now, and the version it says it was made from.
fn renamed_draft(
    root: &Path,
    kind: Kind,
    json: &[u8],
    doc: Option<&(String, String)>,
) -> Option<Vec<u8>> {
    if is_draft_of_later(kind, json) {
        return None;
    }
    let mut draft = read(&mut std::str::from_utf8(json).ok()?);
    let mut is_old = draft
        .field("doc")
        .is_some_and(|doc| rename(root, kind, doc));
    if let (Some(Node::Plain(from)), Some((before, now))) = (draft.field("from"), doc)
        && *from == format!("\"{before}\"")
    {
        *from = format!("\"{now}\"");
        is_old = true;
    }
    is_old.then(|| {
        draft.sign();
        written(&draft)
    })
}

/// Whether one of these has a name from before.
pub fn any(root: &Path, docs: &[Doc]) -> bool {
    let is_old = |doc: &Doc| {
        let json = disk::read(root, &doc.file(root)).ok().flatten();
        json.is_some_and(|json| renamed(root, doc.kind, &json).is_some())
    };
    docs.iter().any(is_old)
}

/// Writes those that have a name from before by the names of now. What comes back couldn't be written, and is as it was.
pub fn rename_all(root: &Path, docs: &[Doc]) -> Vec<Doc> {
    let (mut many, mut left) = (0, Vec::new());
    // The others have every name they had.
    let same = [Kind::Displays, Kind::Alerts, Kind::Library];
    for doc in docs.iter().filter(|doc| !same.contains(&doc.kind)) {
        match rename_one(root, doc) {
            Ok(is_old) => many += usize::from(is_old),
            Err(why) => {
                log::say(&format!("{} keeps its old names: {why:?}", doc.name()));
                left.push(doc.clone());
            }
        }
    }
    for doc in docs.iter().filter(|doc| doc.kind == Kind::Widgets) {
        let name = format!("mine/{}", doc.id());
        let said = scripts::say(root, &doc.whole(root), &name);
        said.iter().for_each(|said| log::say(said));
    }
    for draft in drafts::docs(root) {
        // Those of a document that was renamed are done.
        many += usize::from(rename_draft(root, &draft, None).unwrap_or_default());
    }
    if many > 0 {
        log::say(&format!(
            "documents written again by the names of now: {many}"
        ));
    }
    left
}

fn rename_one(root: &Path, doc: &Doc) -> Result<bool, Refused> {
    let file = doc.file(root);
    let refused = |e: std::io::Error| disk::refused(&e);
    let Some(old) = disk::read(root, &file).map_err(refused)? else {
        return Ok(false);
    };
    let Some(new) = renamed(root, doc.kind, &old) else {
        return Ok(false);
    };
    let versions = (disk::version(&old), disk::version(&new));
    if doc.kind.many() {
        rename_draft(root, doc, Some(&versions))?;
    }
    let new = disk::make_new(root, &file, &new).map_err(refused)?;
    replaced::put(root, doc, &new, &MadeFrom::Version(versions.0))?;
    Ok(true)
}

fn rename_draft(
    root: &Path,
    doc: &Doc,
    versions: Option<&(String, String)>,
) -> Result<bool, Refused> {
    let old = match drafts::read(root, doc) {
        Err(Refused::Missing) => return Ok(false),
        old => old?,
    };
    match renamed_draft(root, doc.kind, &old, versions) {
        Some(new) => {
            // With no backup this is the only one there is.
            replaced::keep_draft(root, doc, &old).map_err(|e| disk::refused(&e))?;
            drafts::write(root, doc, &new).map(|()| true)
        }
        None => Ok(false),
    }
}

/// What the settings of the widgets that come with Sidegrid were called.
const SETTINGS: [(&str, &str, &str); 17] = [
    ("sidegrid/adapters", "off", "away"),
    ("sidegrid/alerts", "lines", "limit"),
    ("sidegrid/chat-feed", "max", "limit"),
    ("sidegrid/clock", "seconds", "show-seconds"),
    ("sidegrid/countdown", "seconds", "show-seconds"),
    ("sidegrid/frametime", "detail", "shows"),
    ("sidegrid/mix", "hold", "linger"),
    ("sidegrid/mix", "scale", "axis"),
    ("sidegrid/now-playing", "colours", "colors"),
    ("sidegrid/on-air", "seconds", "show-seconds"),
    ("sidegrid/sound-bridge", "hold", "linger"),
    ("sidegrid/sound-bridge", "scale", "axis"),
    ("sidegrid/strip", "seconds", "show-seconds"),
    ("sidegrid/uptime", "seconds", "show-seconds"),
    ("sidegrid/values", "most", "limit"),
    ("sidegrid/volumes", "hold", "linger"),
    ("sidegrid/web-page", "every", "minutes"),
];

/// What did nothing on these elements, and what stands behind a card or a tile, isn't in the format any more.
const GONE: [(&str, &[&str]); 3] = [
    (
        "size",
        &[
            "Blocks",
            "Chart",
            "Clock",
            "Col",
            "Compass",
            "Divider",
            "Draw",
            "Fader",
            "Gauge",
            "Heading",
            "Heat",
            "Meter",
            "PieceElement",
            "Repeat",
            "Rings",
            "Row",
            "Spectrum",
            "Sunpath",
            "Table",
            "Timeline",
            "Trend",
            "Video",
            "Web",
        ],
    ),
    (
        "state",
        &[
            "Art",
            "Blocks",
            "Chart",
            "Clock",
            "Compass",
            "Divider",
            "Draw",
            "Heat",
            "Meter",
            "PieceElement",
            "Share",
            "Spectrum",
            "Sunpath",
            "Swatch",
            "Video",
            "Web",
        ],
    ),
    ("format", &["Blocks", "Heat", "Rings"]),
];
/// So many rows of a list are drawn, and there are so many rings.
const MOST_ROWS: f64 = 100.0;
const MOST_RINGS: usize = 4;

/// Whether anything was old.
fn rename(root: &Path, kind: Kind, doc: &mut Node) -> bool {
    match kind {
        Kind::Widgets => {
            let mut is_old = walk(doc, "Widget", &mut rule);
            let own = settings_of(doc);
            for setting in doc.each("settings") {
                let id = setting.text("id");
                let own = own.iter().find(|own| own["id"].as_str() == id.as_deref());
                if let (Some(own), Some(value)) = (own, setting.field("default")) {
                    is_old |= chosen(value, own);
                }
            }
            for preset in doc.each("presets") {
                is_old |= all_chosen(preset.field("settings"), &own);
            }
            is_old
        }
        Kind::Screens => {
            let mut widgets = BTreeMap::new();
            walk(doc, "Screen", &mut |what, node| {
                let mut is_old = rule(what, node);
                if what == PLACED {
                    let name = node.text("widget").unwrap_or_default();
                    if let Some(settings) = node.field("settings") {
                        for (_, from, to) in SETTINGS.iter().filter(|(of, ..)| *of == name) {
                            is_old |= settings.call(from, to);
                        }
                    }
                    let own = widgets
                        .entry(name)
                        .or_insert_with_key(|name| settings_in(root, name));
                    is_old |= all_chosen(node.field("settings"), own);
                }
                is_old
            })
        }
        Kind::Themes | Kind::Changes => theme(doc),
        Kind::Connections => doc.drop(&["values"]),
        Kind::Settings => {
            // What nothing ever read, and the switch for what scenes did to the wallpaper and the monitors.
            let gone: [&[&str]; 8] = [
                &["start", "server"],
                &["start", "studio"],
                &["look", "language"],
                &["look", "quiet"],
                &["look", "free"],
                &["look", "refresh"],
                &["network", "data", "source"],
                &["safety", "desktop"],
            ];
            let units = doc.field("units");
            let is_old = units.is_some_and(|units| units.call("seconds", "showSeconds"));
            gone.iter().fold(is_old, |old, path| doc.drop(path) | old)
        }
        // A scene that has nothing left stays, and is empty.
        Kind::Scenes => doc.each("scenes").into_iter().fold(false, |old, scene| {
            let Some(Node::List(steps)) = scene.field("steps") else {
                return old;
            };
            let many = steps.len();
            steps.retain(|step| {
                let command = step.get("do").and_then(|action| action.text("do"));
                !command.is_some_and(|command| is_gone(&command))
            });
            old | (many != steps.len())
        }),
        // There were none before the names of now.
        Kind::Displays | Kind::Alerts | Kind::Library | Kind::Pieces => false,
    }
}

/// Takes out what did nothing, by what the schema calls the thing it is in, and brings down what was more than is drawn.
fn without_gone(what: &str, node: &mut Node) -> bool {
    let gone = GONE.iter().filter(|(_, of)| of.contains(&what));
    let is_old = gone.fold(false, |old, (field, _)| node.drop(&[field]) | old);
    let is_more = match what {
        "Widget" | "Col" | "Row" => {
            let had = node.drop(&["backdrop", "video"]);
            // Without a picture there is nothing behind it.
            let backdrop = node.field("backdrop");
            let is_empty = backdrop.is_some_and(|b| b.get("image").is_none());
            had | (is_empty && node.drop(&["backdrop"]))
        }
        "Rings" => match node.field("roles") {
            Some(Node::List(roles)) if roles.len() > MOST_RINGS => {
                roles.truncate(MOST_RINGS);
                true
            }
            _ => false,
        },
        "Repeat" | "Table" => match node.field("limit") {
            Some(Node::Plain(limit)) if limit.parse().is_ok_and(|n: f64| n > MOST_ROWS) => {
                *limit = MOST_ROWS.to_string();
                true
            }
            _ => false,
        },
        _ => false,
    };
    is_old | is_more
}

/// What is old in the thing that the schema calls this.
fn rule(what: &str, node: &mut Node) -> bool {
    without_gone(what, node) | renamed_in(what, node)
}

/// What is called something else now.
fn renamed_in(what: &str, node: &mut Node) -> bool {
    match what {
        "Action" => {
            let is_memory = matches!(node.field("set"), Some(Node::Fields(_)));
            let is_renamed = is_memory && node.has_only("set") && node.call("set", "remember");
            is_renamed | sends(node)
        }
        "Bar" | "Fader" | "Toggle" => sends(node),
        "Meter" => node.call("hold", "linger") | node.call("scale", "axis"),
        "Spectrum" => node.call("hold", "linger"),
        "Clock" => node.call("seconds", "showSeconds"),
        "Web" => node.call("every", "minutes"),
        "Share" => node.call("by", "of"),
        "Preset" => node.call("set", "settings"),
        "Opening" => node.call("for", "seconds"),
        "Island" => {
            node.call("turn", "every")
                | node.call("offset", "inset")
                | node.call("seconds", "showSeconds")
        }
        "Pinned" => {
            matches!(node.field("swipe"), Some(Node::Plain(_))) && node.call("swipe", "drawer")
        }
        "RailItem" => node.call("key", "title"),
        _ => false,
    }
}

/// The command for the brightness has the name of its value.
fn sends(node: &mut Node) -> bool {
    let is_old = node.text("do").as_deref() == Some("screen.dim");
    if let (true, Some(command)) = (is_old, node.field("do")) {
        *command = Node::Plain("\"screen.brightness\"".into());
    }
    is_old
}

/// What can be chosen for the widget of this name, as its file says it. Nothing when it isn't there: what was chosen is left as it is
/// then, and looked at again at the next start.
fn settings_in(root: &Path, name: &str) -> Vec<Value> {
    let Some((package, id)) = name.split_once('/') else {
        return Vec::new();
    };
    let found = match package {
        "sidegrid" => Known::builtin().widgets.get(id).cloned(),
        _ if !names::is_id(id) => None,
        "mine" => read_in(root, &root.join("mine/widgets").join(id)),
        _ if !names::is_package(package) => None,
        _ => read_in(
            root,
            &root.join("packages").join(package).join("widgets").join(id),
        ),
    };
    let settings = found.and_then(|widget| widget.get("settings")?.as_array().cloned());
    settings.unwrap_or_default()
}

fn read_in(root: &Path, folder: &Path) -> Option<Value> {
    let json = disk::read(root, &folder.join("widget.json")).ok()??;
    serde_json::from_slice(text::without_mark(&json)).ok()
}

/// The same of a widget that is read already.
fn settings_of(widget: &mut Node) -> Vec<Value> {
    let settings = widget.field("settings");
    let settings = settings.and_then(|all| serde_json::from_slice(&written(all)).ok());
    settings.unwrap_or_default()
}

/// Looks at what was chosen, each as the setting or the field of a list that it is for. Their own names are whoever's the widget is.
fn all_chosen(values: Option<&mut Node>, own: &[Value]) -> bool {
    let Some(Node::Fields(values)) = values else {
        return false;
    };
    let mut is_old = false;
    for (id, value) in values {
        if let Some(own) = own.iter().find(|own| own["id"] == id.as_str()) {
            is_old |= chosen(value, own);
        }
    }
    is_old
}

fn chosen(value: &mut Node, own: &Value) -> bool {
    match (own["type"].as_str(), value) {
        (Some("action"), value) => walk(value, "Actions", &mut rule),
        (Some("list"), Node::List(rows)) => {
            let fields = own["fields"].as_array().map_or(&[][..], Vec::as_slice);
            let rows = rows.iter_mut();
            rows.fold(false, |old, row| all_chosen(Some(row), fields) | old)
        }
        _ => false,
    }
}

fn theme(theme: &mut Node) -> bool {
    let mut is_old = false;
    if let Some(Node::Fields(styles)) = theme.field("styles") {
        let gone = ["digit", "ghost", "cue", "time", "cell"];
        let many = styles.len();
        styles.retain(|(part, _)| !gone.contains(&part.split(':').next().unwrap_or_default()));
        is_old |= many != styles.len();
    }
    if is_old && matches!(theme.field("styles"), Some(Node::Fields(styles)) if styles.is_empty()) {
        theme.drop(&["styles"]);
    }
    if let Some(lines) = theme
        .field("effects")
        .and_then(|effects| effects.field("scanlines"))
    {
        is_old |= lines.call("every", "pitch");
    }
    let gone: [&[&str]; 14] = [
        &["layouts"],
        &["elements", "fader"],
        &["elements", "toggle"],
        &["elements", "avatar"],
        &["elements", "number"],
        &["motion", "titles"],
        &["motion", "rows"],
        &["motion", "value"],
        &["motion", "arrival", "style"],
        &["motion", "arrival", "ms"],
        &["effects", "vignette", "every"],
        &["effects", "grain", "every"],
        &["effects", "glitch", "size"],
        &["effects", "flicker", "size"],
    ];
    gone.iter().fold(is_old, |old, path| theme.drop(path) | old)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Store, tree};
    use std::fs;
    use std::path::PathBuf;

    const SCREEN: &str = r##"{"format":1,"title":"Desk","size":{"width":800,"height":480},"grid":{"columns":4,"rows":4},"theme":"sidegrid/classic",
        "island":{"edge":"top","turn":8,"offset":12},"pinned":[{"id":"side","edge":"left","swipe":true,"rail":[{"id":"home","key":"Home","icon":"home","tap":{"set":{"set":1}}}]}],
        "pages":[{"id":"one","title":"One","cards":[]}]}"##;
    const SCREEN_NOW: &str = r##"{"format":1,"title":"Desk","size":{"width":800,"height":480},"grid":{"columns":4,"rows":4},"theme":"sidegrid/classic",
        "island":{"edge":"top","every":8,"inset":12},"pinned":[{"id":"side","edge":"left","drawer":true,"rail":[{"id":"home","title":"Home","icon":"home","tap":{"remember":{"set":1}}}]}],
        "pages":[{"id":"one","title":"One","cards":[]}]}"##;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let name = format!("sidegrid-old-names-{name}-{}", std::process::id());
            let root = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&root);
            Self(root)
        }

        fn put(&self, file: &str, text: &str) {
            disk::write(&self.0, &self.0.join(file), text.as_bytes()).expect("written");
        }

        fn text(&self, file: &str) -> String {
            fs::read_to_string(self.0.join(file)).unwrap_or_default()
        }

        fn backups(&self) -> usize {
            disk::names(&self.0, &self.0.join("backups")).map_or(0, |names| names.len())
        }

        /// What the documents that were replaced were like.
        fn replaced(&self) -> usize {
            let folder = self.0.join("state/replaced/screens/desk");
            let names = disk::names(&self.0, &folder).unwrap_or_default();
            names.iter().filter(|name| name.ends_with(".json")).count()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn laid_out(json: &str) -> String {
        String::from_utf8(tree::saved(json.as_bytes())).expect("text")
    }

    #[test]
    fn what_is_old_gets_its_name_and_nothing_else_changes() {
        let cases = [
            (
                Kind::Widgets,
                r#"{"view":{"col":[{"meter":1.50,"hold":true,"scale":true},{"web":"x","every":"{settings.a}"},{"share":1,"by":2},{"text":"a \" {,","every":1}],
                    "tap":[{"set":{"set":1}},{"keys":[{"tap":{"set":{"a":1}}}]}]},"presets":[{"title":"A","set":{"hold":2}}],"details":{"opens":[{"for":10}]}}"#,
                r#"{"view":{"col":[{"meter":1.50,"linger":true,"axis":true},{"web":"x","minutes":"{settings.a}"},{"share":1,"of":2},{"text":"a \" {,","every":1}],
                    "tap":[{"remember":{"set":1}},{"keys":[{"tap":{"remember":{"a":1}}}]}]},"presets":[{"title":"A","settings":{"hold":2}}],"details":{"opens":[{"seconds":10}]}}"#,
            ),
            (Kind::Screens, SCREEN, SCREEN_NOW),
            (
                Kind::Changes,
                r#"{"styles":{"cell:on":{"color":"red"}},"motion":{"arrival":{"ms":1},"value":"count"},"effects":{"scanlines":{"every":3},"grain":{"every":1,"strength":0.10}}}"#,
                r#"{"effects":{"scanlines":{"pitch":3},"grain":{"strength":0.10}}}"#,
            ),
            (
                Kind::Settings,
                r#"{"format":1,"start":{"studio":"window"},"look":{"quiet":true,"zoom":90},"units":{"seconds":false},"network":{"port":4000,"data":{"address":"http://a","source":"other"}}}"#,
                r#"{"format":1,"look":{"zoom":90},"units":{"showSeconds":false},"network":{"port":4000,"data":{"address":"http://a"}}}"#,
            ),
            (
                Kind::Settings,
                r#"{"format":1,"safety":{"desktop":true}}"#,
                r#"{"format":1}"#,
            ),
            (
                Kind::Connections,
                r#"{"format":1,"connections":[{"values":1}],"values":{}}"#,
                r#"{"format":1,"connections":[{"values":1}]}"#,
            ),
        ];
        for (kind, old, now) in cases {
            let new = renamed(Path::new(""), kind, old.as_bytes()).expect("it is old");
            assert_eq!(String::from_utf8_lossy(&new), laid_out(now));
            assert_eq!(
                renamed(Path::new(""), kind, &new),
                None,
                "a second time there is nothing"
            );
        }
        assert_eq!(
            renamed(Path::new(""), Kind::Screens, br#"{"island":{"turn":1}"#),
            None
        );
    }

    /// What each element had that did nothing, and no more than that: the widget is as good as before.
    #[test]
    fn a_widget_from_an_earlier_beta_loses_what_did_nothing_and_is_drawn() {
        let folder = Folder::new("gone");
        let widget = |[video, only, still, size, state, format, more]: [&str; 7],
                      limit: u32,
                      dim: &str| {
            format!(
                r##"{{"format":1,"title":"Own","icon":"home","backdrop":{{"image":"media.cover"{video}}},
                    "settings":[{{"type":"action","id":"tap","title":"A","default":{{"do":"{dim}","with":{{"value":5}}}}}}],
                    "view":{{"col":[{{"row":[{{"text":"a","size":"L","state":"ok"}}]{still}}},{{"col":[{{"text":"c"}}],"box":"tile"{only}{size},"state":"ok"}},
                        {{"gauge":"cpu.load","format":"1","state":"ok"{size}}},
                        {{"blocks":"cpu.load"{size}{state}{format}}},
                        {{"swatch":"#ff0000","size":"M"{state}}},
                        {{"rings":["cpu.load"],"roles":["lit","series-2","series-3","series-4"{more}]{size}{format}}},
                        {{"repeat":"drives","as":{{"text":"b"}},"limit":{limit}}},
                        {{"fader":"screen.brightness","do":"{dim}"}}]}}}}"##
            )
        };
        let old = widget(
            [
                r#","video":"obs.clip""#,
                r#","backdrop":{"video":"obs.clip","drift":true}"#,
                r#","backdrop":{"drift":true}"#,
                r#","size":"M""#,
                r#","state":"danger""#,
                r#","format":"2""#,
                r#","series-5","series-6""#,
            ],
            200,
            "screen.dim",
        );
        let now = widget([""; 7], 100, "screen.brightness");
        let file = "mine/widgets/own/widget.json";
        folder.put(file, &old);
        let store = Store::open(&folder.0, "2");
        assert_eq!(folder.text(file), laid_out(&now));
        assert!(store.aside().is_empty());
        let own = Doc::new(Kind::Widgets, Some("own")).expect("a document");
        assert!(store.read(&own).is_ok(), "it can be used");
        assert_eq!(renamed(&folder.0, Kind::Widgets, now.as_bytes()), None);

        // The list says of every element what its schema says.
        let elements = sidegrid_formats::bundle::definition("Element").expect("elements");
        for element in elements["oneOf"].as_array().expect("each of them") {
            let title = element["$ref"]
                .as_str()
                .and_then(|to| to.split('/').next_back());
            let title = title.expect("a name");
            let schema = sidegrid_formats::bundle::definition(title).expect("a schema");
            for (field, of) in &GONE[..2] {
                let has = schema["properties"].get(field).is_some();
                assert_ne!(has, of.contains(&title), "{title} {field}");
            }
        }
    }

    /// They look like a meter, an action and a preset, and are only names somebody chose.
    #[test]
    fn a_name_of_the_users_is_never_taken_for_one_of_the_formats() {
        let folder = Folder::new("own");
        let widget = r#"{"format":1,"title":"Own","icon":"home",
            "settings":[{"type":"action","id":"set","title":"A","default":{"set":{"set":1}}},
                {"type":"list","id":"keys","title":"B","fields":[{"type":"action","id":"set","title":"C"},{"type":"text","id":"meter","title":"D"}],"default":[{"set":{"set":{"a":1}},"meter":"b"}]}],
            "presets":[{"id":"a","title":"A","set":{"meter":"bar","hold":2,"scale":true,"set":{"set":{"b":1}},"keys":[{"set":{"page":"one"}}]}}],
            "my":{"meter":1,"hold":2,"web":"a","every":3,"set":true},
            "layouts":{"set":{"meter":"a.b","hold":1},"web":{"text":"x"},"every":{"text":"y"}}}"#;
        let now = r#"{"format":1,"title":"Own","icon":"home",
            "settings":[{"type":"action","id":"set","title":"A","default":{"remember":{"set":1}}},
                {"type":"list","id":"keys","title":"B","fields":[{"type":"action","id":"set","title":"C"},{"type":"text","id":"meter","title":"D"}],"default":[{"set":{"remember":{"a":1}},"meter":"b"}]}],
            "presets":[{"id":"a","title":"A","settings":{"meter":"bar","hold":2,"scale":true,"set":{"remember":{"b":1}},"keys":[{"set":{"page":"one"}}]}}],
            "my":{"meter":1,"hold":2,"web":"a","every":3,"set":true},
            "layouts":{"set":{"meter":"a.b","linger":1},"web":{"text":"x"},"every":{"text":"y"}}}"#;
        let only = r#"{"layouts":{"set":{"text":"x"}}}"#;
        assert_eq!(renamed(&folder.0, Kind::Widgets, only.as_bytes()), None);
        let new = renamed(&folder.0, Kind::Widgets, widget.as_bytes()).expect("it is old");
        assert_eq!(String::from_utf8_lossy(&new), laid_out(now));

        // On a screen the file of the widget says what a value is, and without it nothing is touched.
        folder.put("mine/widgets/own/widget.json", now);
        let screen = |set: &str, linger: &str, axis: &str| {
            format!(
                r#"{{"pages":[{{"cards":[
                    {{"widget":"sidegrid/mix","settings":{{"meter":"bar","{linger}":2,"{axis}":true}}}},
                    {{"widget":"mine/own","settings":{{"set":{{"{set}":{{"a":1}}}},"keys":[{{"set":{{"{set}":{{"a":1}}}},"meter":"b"}}]}},"tap":{{"{set}":{{"set":1}}}}}},
                    {{"widget":"mine/gone","settings":{{"set":{{"set":{{"a":1}}}},"meter":1,"hold":2}}}}]}}],
                    "pinned":[{{"widget":"mine/own","settings":{{"set":{{"{set}":{{"a":1}}}}}}}}]}}"#
            )
        };
        let new = renamed(
            &folder.0,
            Kind::Screens,
            screen("set", "hold", "scale").as_bytes(),
        )
        .expect("it is old");
        assert_eq!(
            String::from_utf8_lossy(&new),
            laid_out(&screen("remember", "linger", "axis"))
        );
        assert_eq!(renamed(&folder.0, Kind::Screens, &new), None);
    }

    /// A key and a widget both begin with an id.
    #[test]
    fn the_widgets_in_a_rail_get_their_settings_renamed() {
        let folder = Folder::new("rail");
        let widget = r#"{"format":1,"title":"Own","icon":"home","settings":[{"type":"action","id":"set","title":"A"}],"view":{"text":"x"}}"#;
        folder.put("mine/widgets/own/widget.json", widget);
        let rail = |key: &str, seconds: &str, set: &str| {
            format!(
                r#"{{"format":1,"title":"Desk","size":{{"width":800,"height":480}},"grid":{{"columns":4,"rows":4}},"theme":"sidegrid/classic",
                    "pinned":[{{"id":"side","edge":"left","rail":[{{"pages":true}},{{"id":"home","{key}":"Home","icon":"home","tap":{{"{set}":{{"a":1}}}}}},{{"space":true}},
                        {{"id":"time","widget":"sidegrid/clock","settings":{{"{seconds}":true}}}},
                        {{"id":"own","widget":"mine/own","settings":{{"set":{{"{set}":{{"a":1}}}}}},"tap":{{"{set}":{{"a":1}}}}}}]}}],
                    "pages":[{{"id":"one","title":"One","cards":[]}}]}}"#
            )
        };
        let old = rail("key", "seconds", "set");
        let new = renamed(&folder.0, Kind::Screens, old.as_bytes()).expect("it is old");
        let now = laid_out(&rail("title", "show-seconds", "remember"));
        assert_eq!(String::from_utf8_lossy(&new), now);
        text::usable(&new, Kind::Screens.format()).expect("a screen of this version");
        assert_eq!(renamed(&folder.0, Kind::Screens, &new), None);
    }

    /// Each is one the widget has now, and none of the names from before is.
    #[test]
    fn the_settings_of_the_built_in_widgets_get_the_names_they_have() {
        for (widget, from, to) in SETTINGS {
            let own = settings_in(Path::new(""), widget);
            let has = |id: &str| own.iter().any(|setting| setting["id"] == id);
            assert_eq!((has(from), has(to)), (false, true), "{widget} {from}");
            let of = |id: &str, seconds: &str| {
                format!(
                    r#"{{"pinned":[{{"widget":"{widget}","settings":{{"{id}":1,"other":2}}}}],"island":{{"{seconds}":true,"rules":[{{"seconds":4,"open":{{"clock":"now","{seconds}":true}}}}]}}}}"#
                )
            };
            let old = of(from, "seconds");
            let new = renamed(Path::new(""), Kind::Screens, old.as_bytes()).expect("it is old");
            assert_eq!(
                String::from_utf8_lossy(&new),
                laid_out(&of(to, "showSeconds"))
            );
        }
    }

    #[test]
    fn a_file_of_a_later_version_stays_as_it_is_to_the_byte() {
        for later in [r#""format":2"#, r#""format":1,"savedBy":"9999.1.0""#] {
            stays(&SCREEN.replacen(r#""format":1"#, later, 1));
        }
    }

    fn stays(later: &str) {
        let folder = Folder::new("later");
        let draft = format!(r#"{{"from":"x","doc":{later}}}"#);
        folder.put("state/program.json", r#"{"version":"1"}"#);
        folder.put("mine/screens/desk/screen.json", later);
        folder.put("mine/screens/hall/screen.json", SCREEN);
        folder.put("drafts/screens/desk.json", &draft);
        folder.put("drafts/screens/gone.json", &draft);
        let store = Store::open(&folder.0, "2");
        store.settle(|| {});
        assert_eq!(folder.text("mine/screens/desk/screen.json"), later);
        assert_eq!(folder.text("drafts/screens/desk.json"), draft);
        assert_eq!(folder.text("drafts/screens/gone.json"), draft);
        let hall = folder.text("mine/screens/hall/screen.json");
        assert_eq!(hall, laid_out(SCREEN_NOW));
        assert!(store.aside().is_empty());
    }

    #[test]
    fn a_start_renames_after_a_backup_and_once() {
        let folder = Folder::new("start");
        folder.put("state/program.json", r#"{"version":"1"}"#);
        folder.put("mine/screens/desk/screen.json", SCREEN);
        let before = disk::version(SCREEN.as_bytes());
        folder.put(
            "drafts/screens/desk.json",
            &format!(r#"{{"from":"{before}","doc":{SCREEN}}}"#),
        );
        let settings = r#"{"format":1,"look":{"quiet":true},"network":{"port":4000}}"#;
        folder.put("state/settings.json", settings);
        // The server asks for its port before anything is renamed.
        let port = |root: &Path| {
            let (settings, _) = crate::store::settings(root, std::time::Duration::ZERO);
            settings.network.and_then(|network| network.port)
        };
        assert_eq!(port(&folder.0), Some(4000));
        let store = Store::open(&folder.0, "2");
        assert_eq!(folder.text("mine/screens/desk/screen.json"), SCREEN);
        assert_eq!(folder.text("state/settings.json"), settings);
        store.settle(|| {
            let now = folder.text("mine/screens/desk/screen.json");
            assert_eq!(now, laid_out(SCREEN_NOW), "before anyone reads it");
        });
        assert_eq!((folder.backups(), folder.replaced()), (1, 1));
        let desk = Doc::new(Kind::Screens, Some("desk")).expect("a document");
        let version = store.read(&desk).expect("it can be used").version;
        let draft: Value =
            serde_json::from_str(&folder.text("drafts/screens/desk.json")).expect("a draft");
        assert_eq!(draft["from"].as_str(), version.as_deref());
        let kept = folder.0.join("state/replaced/screens/desk/draft");
        let kept = disk::names(&folder.0, &kept).expect("a folder");
        let kept = folder.text(&format!("state/replaced/screens/desk/draft/{}", kept[0]));
        assert!(kept.contains(SCREEN), "as it was");
        assert_eq!(draft["doc"]["island"]["every"], 8);
        assert!(!folder.text("state/settings.json").contains("quiet"));
        assert_eq!(port(&folder.0), Some(4000));
        drop(store);

        drop(Store::open(&folder.0, "2"));
        assert_eq!((folder.backups(), folder.replaced()), (1, 1));

        // One that comes later is kept beside the others, and the one backup there is stays the only one.
        folder.put("mine/screens/desk/screen.json", SCREEN);
        drop(Store::open(&folder.0, "2"));
        assert_eq!((folder.backups(), folder.replaced()), (1, 2));
    }

    /// The one that is held is old at each start, and each of the backups would push a good one out.
    #[test]
    fn one_that_can_never_be_renamed_makes_one_backup() {
        let folder = Folder::new("never");
        folder.put("mine/screens/desk/screen.json", SCREEN);
        let held = {
            use std::os::windows::fs::OpenOptionsExt;
            let mut file = fs::OpenOptions::new();
            let file = file.read(true).share_mode(1);
            file.open(folder.0.join("mine/screens/desk/screen.json"))
        };
        for _ in 0..3 {
            drop(Store::open(&folder.0, "2"));
        }
        assert_eq!(folder.text("mine/screens/desk/screen.json"), SCREEN);
        assert_eq!(folder.backups(), 1);
        drop(held);
        drop(Store::open(&folder.0, "2"));
        assert_eq!((folder.backups(), folder.replaced()), (1, 1));
    }

    #[test]
    fn a_damaged_one_is_put_aside_a_held_one_waits_and_a_read_only_one_is_written() {
        let folder = Folder::new("held");
        folder.put("mine/screens/desk/screen.json", SCREEN);
        folder.put("mine/screens/hall/screen.json", &SCREEN[..200]);
        folder.put("mine/screens/wall/screen.json", SCREEN);
        let wall = folder.0.join("mine/screens/wall/screen.json");
        let mut about = fs::metadata(&wall).expect("there").permissions();
        about.set_readonly(true);
        fs::set_permissions(&wall, about).expect("set");
        let held = {
            use std::os::windows::fs::OpenOptionsExt;
            let mut file = fs::OpenOptions::new();
            let file = file.read(true).share_mode(1);
            file.open(folder.0.join("mine/screens/desk/screen.json"))
        };
        let store = Store::open(&folder.0, "2");
        assert_eq!(folder.text("mine/screens/desk/screen.json"), SCREEN);
        assert!(store.aside().iter().any(|a| a.file.contains("hall")));
        assert!(!store.aside().iter().any(|a| a.file.contains("desk")));
        let now = folder.text("mine/screens/wall/screen.json");
        assert_eq!(now, laid_out(SCREEN_NOW));
        drop((held, store));

        // Cut off after its draft.
        let new = renamed(Path::new(""), Kind::Screens, SCREEN.as_bytes()).expect("it is old");
        let draft = format!(r#"{{"from":"{}","doc":{{}}}}"#, disk::version(&new));
        folder.put("drafts/screens/desk.json", &draft);
        drop(Store::open(&folder.0, "2"));
        let now = folder.text("mine/screens/desk/screen.json");
        assert_eq!(now, laid_out(SCREEN_NOW));
        assert_eq!(folder.text("drafts/screens/desk.json"), draft);
    }
}
