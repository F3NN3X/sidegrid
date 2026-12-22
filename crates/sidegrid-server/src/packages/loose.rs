//! A file that somebody opens and that is no package: a screen, a theme or a widget by itself is put into one, and is then looked at, asked
//! about and installed as any other. All else is told what it is.
use super::Not;
use super::offer::wrong;
use super::wrap::{Wrapped, errors, short};
use crate::store::Store;
use serde_json::{Value, json};
use sidegrid_formats::Known;
use sidegrid_formats::private::{Cleaner, Own, Parts};
use std::borrow::Cow;
use std::io::Cursor;

const OLD: &str = "This is from Sidegrid 1.x, and Sidegrid 2.0 can't read it.";
/// Each kind of package it had has one of these.
const OLD_FILES: [&str; 7] = [
    "themely.json",
    "canvas.json",
    "manifest.json",
    "look.json",
    "pack.json",
    "package.json",
    "plugin.json",
];
/// Nobody knows who made it.
const NOBODY: &str = "Unknown";

/// Takes the fonts out that are in no library here. Which: those of whoever made the file have it look otherwise.
fn without_fonts(store: &Store, doc: &mut Value) -> Vec<Value> {
    let mut left = Vec::new();
    let mut look = |own: Option<&mut Value>, what: &str| {
        let Some(own) = own.and_then(Value::as_object_mut) else {
            return;
        };
        let font = own.get("font").and_then(Value::as_str);
        if let Some(font) = font.filter(|font| store.of_library(&format!("{font}.woff2")).is_err())
        {
            let why = "It isn't in the file, and not in your library. The theme's is in its place.";
            left.push(json!({ "say": format!("{what}, {font}"), "more": why }));
            own.remove("font");
        }
    };
    look(Some(&mut *doc), "The font of the screen");
    look(doc.get_mut("island"), "The font of the island");
    left
}

/// The bytes of the package it is, or that was made around it, and what was left out of that, as `WireMay`.
pub fn package<'a>(store: &Store, bytes: &'a [u8]) -> Result<(Cow<'a, [u8]>, Vec<Value>), Not> {
    if bytes.starts_with(b"PK") {
        return if is_old_package(bytes) {
            Err(Not::Say(OLD.into()))
        } else {
            Ok((bytes.into(), Vec::new()))
        };
    }
    let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    if !text.trim_ascii_start().starts_with(b"{") {
        // Whoever looks at packages says what is wrong with it.
        return Ok((bytes.into(), Vec::new()));
    }
    let doc: Value = serde_json::from_slice(text).map_err(|e| {
        Not::Say(format!(
            "This file is damaged, or not all of it is here: it is no JSON (line {}).",
            e.line()
        ))
    })?;
    let (kind, file) = kind_of(&doc)?;
    let title = doc["title"]
        .as_str()
        .filter(|title| !title.trim().is_empty());
    let title: String = title.unwrap_or("Untitled").chars().take(60).collect();
    let mut doc = doc.clone();
    // Which connections it was for is of the PC it is from.
    let own = Own::default();
    let known = [Known::builtin()];
    let parts = Parts::of(&known);
    let mut cleaner = Cleaner::new(&own, &known, &parts);
    cleaner.is_opened = true;
    let format = match kind {
        "screen" => "Screen",
        "theme" => "Theme",
        _ => "Widget",
    };
    cleaner.clean(format, &mut doc);
    if doc.to_string().contains("\"mine/") {
        return Err(Not::Say(format!(
            "This {kind} uses things that aren't in the file, such as a widget, a theme or a picture of whoever made it. Ask them for it as a .sidegrid file: File › Export."
        )));
    }
    let left = match kind {
        "screen" => without_fonts(store, &mut doc),
        _ => Vec::new(),
    };
    let mut wrapped = Wrapped::default();
    wrapped
        .docs
        .insert(format!("{kind}s/{}/{file}", short(&title, kind)), doc);
    match wrapped.pack(store, &title, NOBODY)? {
        Ok((_, bytes)) => Ok((bytes.into(), left)),
        Err(report) => {
            debug_assert!(errors(&report).next().is_some());
            Err(wrong(report))
        }
    }
}

/// What it is by what is in it, whatever the file is called.
fn kind_of(doc: &Value) -> Result<(&'static str, &'static str), Not> {
    let has = |key: &str| doc.get(key).is_some();
    let is_new = doc["format"] == 1;
    if has("profiles") || (has("version") && has("widgets") && !is_new) || (!is_new && has("look"))
    {
        return Err(Not::Say(OLD.into()));
    }
    if is_new && has("pages") && has("grid") {
        return Ok(("screen", "screen.json"));
    }
    if is_new && has("colors") && !has("theme") {
        return Ok(("theme", "theme.json"));
    }
    if is_new && (has("view") || has("layouts") || has("script")) {
        return Ok(("widget", "widget.json"));
    }
    let say = match () {
        () if has("license") && has("author") => {
            "This is only what a package says of itself. Open the .sidegrid file, or type its folder in the Marketplace."
        }
        () if has("asks") || (has("connections") && has("values")) => {
            "This is only one file of a plugin. Open its .sidegrid file, or type its folder in the Marketplace."
        }
        () if is_new => {
            "This is a file of Sidegrid's own settings. A screen, a theme, a widget or a .sidegrid file can be opened."
        }
        () => "This is no screen, theme, widget or package of Sidegrid 2.0.",
    };
    Err(Not::Say(say.into()))
}

/// Packages of 1.x are archives too, and say what they are in other files.
fn is_old_package(bytes: &[u8]) -> bool {
    let Ok(archive) = zip::ZipArchive::new(Cursor::new(bytes)) else {
        return false;
    };
    let is = |own: &str| {
        let mut names = archive.file_names();
        names.any(|name| name.is_ok_and(|name| name.rsplit('/').next() == Some(own)))
    };
    !is("sidegrid.json") && OLD_FILES.into_iter().any(is)
}
