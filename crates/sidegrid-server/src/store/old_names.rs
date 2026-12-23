//! The user's own documents from before 2.0, by the names the formats have now. It goes out with 2.1, with the line in `mod.rs` that
//! says it is here and those that call it, one of them in `settings.rs` and one in `backup.rs`.
//!
//! At a start, and after a backup is put back, each document is read once. One that has a name from before is written again with only
//! its names changed, the way a save does it: a write that is cut off is finished at the next start, and the text as it was is kept in
//! `state/replaced/`. What is no JSON, or has nothing old in it, isn't touched. A draft goes before its document, and says which
//! version it is of by then: cut off between the two, the next start comes to the same.
use super::{Doc, Kind, MadeFrom, Refused, disk, drafts, replaced, text};
use crate::log;
use serde_json::Value;
use std::path::Path;

/// JSON in the order it was written in, with every value that is neither an object nor a list as it was written.
enum Node {
    Fields(Vec<(String, Node)>),
    List(Vec<Node>),
    Plain(String),
}

/// The text by the names of now. None when there is nothing old in it, or it is no JSON.
pub fn renamed(kind: Kind, json: &[u8]) -> Option<Vec<u8>> {
    let json = text::without_mark(json);
    serde_json::from_slice::<Value>(json).ok()?;
    let mut doc = read(&mut std::str::from_utf8(json).ok()?);
    rename(kind, &mut doc).then(|| written(&doc))
}

/// The same for a draft, and for the version it says it was made from.
fn renamed_draft(kind: Kind, json: &[u8], doc: Option<&(String, String)>) -> Option<Vec<u8>> {
    serde_json::from_slice::<Value>(json).ok()?;
    let mut draft = read(&mut std::str::from_utf8(json).ok()?);
    let mut is_old = draft.field("doc").is_some_and(|doc| rename(kind, doc));
    if let (Some(Node::Plain(from)), Some((before, now))) = (draft.field("from"), doc)
        && *from == format!("\"{before}\"")
    {
        *from = format!("\"{now}\"");
        is_old = true;
    }
    is_old.then(|| written(&draft))
}

/// Whether one of these has a name from before.
pub fn any(root: &Path, docs: &[Doc]) -> bool {
    let is_old = |doc: &Doc| {
        let json = disk::read(root, &doc.file(root)).ok().flatten();
        json.is_some_and(|json| renamed(doc.kind, &json).is_some())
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
    for draft in drafts::docs(root) {
        // Those of a document that was renamed are done.
        many += usize::from(rename_draft(root, &draft, None).unwrap_or_default());
    }
    if many > 0 {
        log::say(&format!(
            "documents written again by the names of 2.0: {many}"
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
    let Some(new) = renamed(doc.kind, &old) else {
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
    match renamed_draft(doc.kind, &old, versions) {
        Some(new) => drafts::write(root, doc, &new).map(|()| true),
        None => Ok(false),
    }
}

/// Whether anything was old.
fn rename(kind: Kind, doc: &mut Node) -> bool {
    let mut is_old = false;
    match kind {
        Kind::Widgets => {
            is_old |= inside(doc);
            for preset in doc.each("presets") {
                is_old |= preset.call("set", "settings");
            }
            if let Some(details) = doc.field("details") {
                for opens in details.each("opens") {
                    is_old |= opens.call("for", "seconds");
                }
            }
        }
        Kind::Screens => {
            is_old |= inside(doc);
            if let Some(island) = doc.field("island") {
                is_old |= island.call("turn", "every") | island.call("offset", "inset");
            }
            for pinned in doc.each("pinned") {
                if matches!(pinned.field("swipe"), Some(Node::Plain(_))) {
                    is_old |= pinned.call("swipe", "drawer");
                }
                for key in pinned.each("rail") {
                    is_old |= key.call("key", "title");
                }
            }
        }
        Kind::Themes | Kind::Changes => is_old |= theme(doc),
        Kind::Connections => is_old |= doc.drop(&["values"]),
        Kind::Settings => {
            // What nothing ever read.
            let gone: [&[&str]; 7] = [
                &["start", "server"],
                &["start", "studio"],
                &["look", "language"],
                &["look", "quiet"],
                &["look", "free"],
                &["look", "refresh"],
                &["network", "data", "source"],
            ];
            for path in gone {
                is_old |= doc.drop(path);
            }
        }
        Kind::Displays | Kind::Alerts | Kind::Library => {}
    }
    is_old
}

/// Elements and actions, wherever they are. What an action gives on is the user's, and so is what it remembers.
fn inside(node: &mut Node) -> bool {
    let fields = match node {
        Node::Plain(_) => return false,
        Node::List(items) => return items.iter_mut().fold(false, |old, item| inside(item) | old),
        Node::Fields(fields) => fields,
    };
    let is_set = matches!(fields.as_slice(), [(name, Node::Fields(_))] if name == "set");
    let has = |name: &str| fields.iter().any(|(n, _)| n == name);
    let names = [
        (is_set, "set", "remember"),
        (has("meter") || has("spectrum"), "hold", "peak"),
        (has("meter"), "scale", "axis"),
        (has("web"), "every", "minutes"),
        (has("share"), "by", "of"),
    ];
    let mut is_old = false;
    for (_, from, to) in names.into_iter().filter(|(is_it, ..)| *is_it) {
        is_old |= node.call(from, to);
    }
    if let Node::Fields(fields) = node {
        for (name, value) in fields {
            is_old |= !matches!(name.as_str(), "with" | "remember") && inside(value);
        }
    }
    is_old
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

impl Node {
    fn field(&mut self, name: &str) -> Option<&mut Self> {
        let Self::Fields(fields) = self else {
            return None;
        };
        let found = fields.iter_mut().find(|(n, _)| n == name);
        found.map(|(_, value)| value)
    }

    /// What is in a list, or in an object by its names.
    fn each(&mut self, name: &str) -> Vec<&mut Self> {
        match self.field(name) {
            Some(Self::List(items)) => items.iter_mut().collect(),
            Some(Self::Fields(fields)) => fields.iter_mut().map(|(_, value)| value).collect(),
            _ => Vec::new(),
        }
    }

    /// Calls a field something else, unless there is one of that name.
    fn call(&mut self, from: &str, to: &str) -> bool {
        let is_new = self.field(to).is_some();
        let Self::Fields(fields) = self else {
            return false;
        };
        let old = fields.iter_mut().find(|(n, _)| n == from && !is_new);
        old.is_some_and(|(name, _)| {
            *name = to.to_string();
            true
        })
    }

    /// Takes a field out, and what has nothing in it any more without it.
    fn drop(&mut self, path: &[&str]) -> bool {
        let [name, rest @ ..] = path else {
            return false;
        };
        let is_gone = match self.field(name) {
            None => return false,
            Some(_) if rest.is_empty() => true,
            Some(inner) => {
                if !inner.drop(rest) {
                    return false;
                }
                matches!(inner, Self::Fields(fields) if fields.is_empty())
            }
        };
        if let (true, Self::Fields(fields)) = (is_gone, self) {
            fields.retain(|(n, _)| n != name);
        }
        true
    }
}

/// Reads one value from the front. Only for what is known to be JSON.
fn read(json: &mut &str) -> Node {
    skip(json, "");
    match json.as_bytes().first() {
        Some(b'{') => {
            *json = &json[1..];
            let mut fields = Vec::new();
            while !ends(json, '}') {
                let name = plain(json);
                skip(json, ":");
                let name = serde_json::from_str(&name).unwrap_or(name);
                fields.push((name, read(json)));
                skip(json, ",");
            }
            Node::Fields(fields)
        }
        Some(b'[') => {
            *json = &json[1..];
            let mut items = Vec::new();
            while !ends(json, ']') {
                items.push(read(json));
                skip(json, ",");
            }
            Node::List(items)
        }
        _ => Node::Plain(plain(json)),
    }
}

/// Goes past the space, and past one of these with the space after it.
fn skip(json: &mut &str, mark: &str) {
    let rest = json.trim_ascii_start();
    let rest = rest.strip_prefix(mark).unwrap_or(rest);
    *json = rest.trim_ascii_start();
}

fn ends(json: &mut &str, mark: char) -> bool {
    skip(json, "");
    let rest = json.strip_prefix(mark);
    let is_over = rest.is_some() || json.is_empty();
    *json = rest.unwrap_or(json);
    is_over
}

/// A text, a number or a word, as it is written.
fn plain(json: &mut &str) -> String {
    let mut is_escaped = false;
    let is_text = json.starts_with('"');
    let end = json.char_indices().skip(1).find(|(_, c)| {
        if !is_text {
            return matches!(c, ',' | ':' | ']' | '}') || c.is_ascii_whitespace();
        }
        let is_end = *c == '"' && !is_escaped;
        is_escaped = *c == '\\' && !is_escaped;
        is_end
    });
    let end = end.map_or(json.len(), |(at, _)| at + usize::from(is_text));
    let (plain, rest) = json.split_at(end);
    *json = rest;
    plain.to_string()
}

fn written(node: &Node) -> Vec<u8> {
    fn put(node: &Node, out: &mut String) {
        match node {
            Node::Plain(plain) => out.push_str(plain),
            Node::List(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    out.push_str(if i == 0 { "" } else { "," });
                    put(item, out);
                }
                out.push(']');
            }
            Node::Fields(fields) => {
                out.push('{');
                for (i, (name, value)) in fields.iter().enumerate() {
                    out.push_str(if i == 0 { "" } else { "," });
                    out.push_str(&Value::from(name.as_str()).to_string());
                    out.push(':');
                    put(value, out);
                }
                out.push('}');
            }
        }
    }
    let mut out = String::new();
    put(node, &mut out);
    text::tidy(out.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;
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
            disk::names(&self.0, &folder).map_or(0, |names| names.len())
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn laid_out(json: &str) -> String {
        String::from_utf8(text::tidy(json.as_bytes())).expect("text")
    }

    #[test]
    fn what_is_old_gets_its_name_and_nothing_else_changes() {
        let cases = [
            (
                Kind::Widgets,
                r#"{"b":[{"meter":1.50,"hold":true,"scale":true},{"web":"x","every":"{settings.a}"},{"share":1,"by":2},{"text":"a \" {,","every":1}],
                    "tap":{"set":{"set":{"set":1}}},"presets":[{"title":"A","set":{"hold":2}}],"details":{"opens":[{"for":10}]}}"#,
                r#"{"b":[{"meter":1.50,"peak":true,"axis":true},{"web":"x","minutes":"{settings.a}"},{"share":1,"of":2},{"text":"a \" {,","every":1}],
                    "tap":{"remember":{"set":{"set":1}}},"presets":[{"title":"A","settings":{"hold":2}}],"details":{"opens":[{"seconds":10}]}}"#,
            ),
            (Kind::Screens, SCREEN, SCREEN_NOW),
            (
                Kind::Changes,
                r#"{"styles":{"cell:on":{"color":"red"}},"motion":{"arrival":{"ms":1},"value":"count"},"effects":{"scanlines":{"every":3},"grain":{"every":1,"strength":0.10}}}"#,
                r#"{"effects":{"scanlines":{"pitch":3},"grain":{"strength":0.10}}}"#,
            ),
            (
                Kind::Settings,
                r#"{"format":1,"start":{"studio":"window"},"look":{"quiet":true,"zoom":90},"network":{"port":4000,"data":{"address":"http://a","source":"other"}}}"#,
                r#"{"format":1,"look":{"zoom":90},"network":{"port":4000,"data":{"address":"http://a"}}}"#,
            ),
            (
                Kind::Connections,
                r#"{"format":1,"connections":[{"values":1}],"values":{}}"#,
                r#"{"format":1,"connections":[{"values":1}]}"#,
            ),
        ];
        for (kind, old, now) in cases {
            let new = renamed(kind, old.as_bytes()).expect("it is old");
            assert_eq!(String::from_utf8_lossy(&new), laid_out(now));
            assert_eq!(renamed(kind, &new), None, "a second time there is nothing");
        }
        assert_eq!(renamed(Kind::Screens, br#"{"island":{"turn":1}"#), None);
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
        assert_eq!(draft["doc"]["island"]["every"], 8);
        assert!(!folder.text("state/settings.json").contains("quiet"));
        assert_eq!(port(&folder.0), Some(4000));
        drop(store);

        drop(Store::open(&folder.0, "2"));
        assert_eq!((folder.backups(), folder.replaced()), (1, 1));

        // One that comes later, with nothing else to make a backup for.
        folder.put("mine/screens/desk/screen.json", SCREEN);
        drop(Store::open(&folder.0, "2"));
        assert_eq!((folder.backups(), folder.replaced()), (2, 2));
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
        let new = renamed(Kind::Screens, SCREEN.as_bytes()).expect("it is old");
        let draft = format!(r#"{{"from":"{}","doc":{{}}}}"#, disk::version(&new));
        folder.put("drafts/screens/desk.json", &draft);
        drop(Store::open(&folder.0, "2"));
        let now = folder.text("mine/screens/desk/screen.json");
        assert_eq!(now, laid_out(SCREEN_NOW));
        assert_eq!(folder.text("drafts/screens/desk.json"), draft);
    }
}
