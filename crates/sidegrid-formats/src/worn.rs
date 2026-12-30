//! A theme as a page wears it: its document with the options filled in and held against the format once more, and its files, each only
//! when it is what its name says. A drawing is never given as it was written, only as the checker writes it again.
use crate::drawing::{self, Kind};
use crate::explain;
use crate::finding::{Level, Rule, Sink};
use crate::package::{entries, real_folder};
use crate::theme::{self, Candidates, Listing};
use crate::theme_files::{LARGEST_SCRIPT, is_animated, raster};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, Cursor, Read, Seek};
use std::path::PathBuf;

/// No font and no picture is larger than this.
const LARGEST: u64 = 16 * 1024 * 1024;
/// A theme.json is not read when it is larger than this.
const LARGEST_THEME: u64 = 4 * 1024 * 1024;
/// All drawings, icons and scripts of a theme together: those that come after so much are left out.
const LARGEST_TEXTS: usize = 32 * 1024 * 1024;
/// So many bytes of a font or a picture say what it is.
const HEAD: usize = 16;
/// What a theme has beside its theme.json.
pub const FOLDERS: [&str; 5] = ["drawings", "icons", "effects", "fonts", "images"];

/// Where the files of a theme are.
pub enum Files {
    Folder(PathBuf),
    /// In the program itself, each by its name in the theme's folder.
    BuiltIn(Vec<(&'static str, &'static [u8])>),
}

/// The files of a theme that comes with Sidegrid, by their names in its folder. None for one that doesn't.
pub fn builtin_files(own: &str) -> impl Iterator<Item = (&'static str, &'static [u8])> {
    crate::package::BUILTIN_THEME_FILES
        .iter()
        .filter_map(move |(file, bytes)| {
            let file = file.strip_prefix(own)?.strip_prefix('/')?;
            Some((file, *bytes))
        })
}

impl Files {
    /// The names in one of its folders, exactly as they are written there. A link is not one of them, and one in the place of the folder
    /// is as good as none.
    pub fn names(&self, folder: &str) -> Vec<String> {
        match self {
            Self::Folder(dir) => Some(dir.join(folder))
                .filter(|path| real_folder(path))
                .and_then(|path| entries(&path).ok())
                .into_iter()
                .flatten()
                .filter(|e| !e.folder && !e.link)
                .map(|e| e.name)
                .collect(),
            Self::BuiltIn(all) => all
                .iter()
                .filter_map(|(name, _)| name.strip_prefix(folder)?.strip_prefix('/'))
                .map(str::to_string)
                .collect(),
        }
    }

    /// None when it is larger than `most`, or isn't in the program. It fails when it can't be read now: another program can hold it for a
    /// moment.
    fn try_read(&self, name: &str, most: u64) -> io::Result<Option<Vec<u8>>> {
        match self {
            Self::Folder(dir) => {
                let mut bytes = Vec::new();
                let file = fs::File::open(dir.join(name))?;
                file.take(most + 1).read_to_end(&mut bytes)?;
                Ok((bytes.len() as u64 <= most).then_some(bytes))
            }
            Self::BuiltIn(all) => {
                let found = all.iter().find(|(own, _)| *own == name);
                Ok(found.map(|(_, bytes)| bytes.to_vec()))
            }
        }
    }

    fn read(&self, name: &str, most: u64) -> Option<Vec<u8>> {
        self.try_read(name, most).ok().flatten()
    }

    /// How it begins. None when it is larger than a font or a picture may be, or has several pictures in it. It fails as `try_read` does.
    fn head(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        match self {
            Self::Folder(dir) => {
                let mut bytes = Vec::new();
                let mut file = fs::File::open(dir.join(name))?;
                if file.metadata()?.len() > LARGEST || is_animated(&mut file) {
                    return Ok(None);
                }
                file.rewind()?;
                file.take(HEAD as u64).read_to_end(&mut bytes)?;
                Ok(Some(bytes))
            }
            Self::BuiltIn(all) => {
                let found = all.iter().find(|(own, _)| *own == name);
                Ok(found.map(|(_, bytes)| bytes[..bytes.len().min(HEAD)].to_vec()))
            }
        }
    }

    fn text(&self, name: &str, most: u64) -> Option<String> {
        String::from_utf8(self.read(name, most)?).ok()
    }

    /// Its theme.json. None when there is none that can be read.
    pub fn theme(&self) -> Option<Value> {
        if let Self::Folder(dir) = self
            && !crate::package::exact_file(dir, "theme.json")
        {
            return None;
        }
        let text = self.text("theme.json", LARGEST_THEME)?;
        let text = text.trim_start_matches('\u{feff}');
        if crate::dups::first(text).is_some() {
            return None;
        }
        serde_json::from_str(text).ok()
    }

    /// A file a page draws with, by its name in the theme's folder: a font, a picture, or a drawing. None when it isn't what its name says.
    pub fn drawn(&self, name: &str, doc: &Value) -> Option<Vec<u8>> {
        let (folder, own) = name.split_once('/')?;
        if !self.names(folder).iter().any(|n| n == own) {
            return None;
        }
        match folder {
            "fonts" => self.read(name, LARGEST).filter(|b| is_font(own, b)),
            "images" if own.ends_with(".svg") => {
                let text = self.text(name, drawing::LARGEST as u64)?;
                let clean = drawing::clean(&text, Kind::Picture).ok()?;
                Some(clean.into_bytes())
            }
            "images" => self.read(name, LARGEST).filter(|b| is_picture(own, b)),
            "drawings" => {
                let text = self.text(name, drawing::LARGEST as u64)?;
                let kind = Kind::of(own.strip_suffix(".svg")?, &theme::drawings_named(doc).1);
                Some(drawing::clean(&text, kind).ok()?.into_bytes())
            }
            _ => None,
        }
    }
}

fn is_font(name: &str, bytes: &[u8]) -> bool {
    name.ends_with(".woff2") && bytes.starts_with(b"wOF2") && bytes.get(4..8) != Some(b"ttcf")
}

fn is_picture(name: &str, bytes: &[u8]) -> bool {
    let end = name.rsplit_once('.').map_or("", |(_, end)| end);
    raster(end, bytes).is_some_and(|(is_it, _)| is_it) && !is_animated(Cursor::new(bytes))
}

/// Everything of a theme that a page draws with.
pub struct Worn {
    pub theme: Value,
    /// What each option is.
    pub options: BTreeMap<String, Value>,
    pub drawings: BTreeMap<String, String>,
    pub icons: BTreeMap<String, String>,
    /// The scripts of its effects, by file.
    pub effects: BTreeMap<String, String>,
    pub fonts: Vec<String>,
    pub images: Vec<String>,
    /// What was left out, in a sentence each.
    pub left: Vec<String>,
}

impl Worn {
    /// As a page gets it: a `WireTheme`.
    pub fn told(self, version: &str) -> Value {
        json!({
            "version": version, "theme": self.theme, "options": self.options, "drawings": self.drawings, "icons": self.icons,
            "effects": self.effects, "fonts": self.fonts, "images": self.images, "left": self.left,
        })
    }
}

/// The theme in these files with each of its palettes, as a page gets it, for pictures that are drawn without a server. The standard one
/// has no name.
pub fn palettes(files: &Files) -> Result<Map<String, Value>, String> {
    let whole = |palette: Option<&str>| {
        let held = Held::read(files).ok_or("there is no theme.json that can be read")?;
        Ok::<_, String>(worn(held, palette, &Map::new())?.told("1"))
    };
    let first = whole(None)?;
    let named = first["theme"]["palettes"].as_array().into_iter().flatten();
    let mut all = Map::new();
    for name in named.filter_map(|p| p["id"].as_str()) {
        all.insert(name.to_string(), whole(Some(name))?);
    }
    all.insert(String::new(), first);
    Ok(all)
}

/// A theme as it was read, so that nothing of its folder is needed while it is worked out.
pub struct Held {
    doc: Value,
    names: BTreeMap<&'static str, Vec<String>>,
    /// Its drawings, icons and scripts, by their names in the theme's folder.
    texts: BTreeMap<String, String>,
    fonts: Vec<String>,
    images: Vec<String>,
    /// What was left out, in a sentence each.
    left: Vec<String>,
    /// Whether each of its files could be read. If not, it can be another theme in a moment.
    pub is_all: bool,
}

impl Held {
    /// None when there is no theme.json that can be read.
    pub fn read(files: &Files) -> Option<Self> {
        let doc = files.theme()?;
        let names: BTreeMap<_, _> = FOLDERS.map(|f| (f, files.names(f))).into();
        let mut left = Vec::new();
        let mut texts = BTreeMap::new();
        let (mut size, mut is_all) = (0, true);
        for (folder, end, most) in [
            ("drawings", ".svg", drawing::LARGEST as u64),
            ("icons", ".svg", drawing::LARGEST as u64),
            ("effects", ".js", LARGEST_SCRIPT),
        ] {
            for name in names[folder].iter().filter(|n| n.ends_with(end)) {
                let file = format!("{folder}/{name}");
                let room = (LARGEST_TEXTS - size) as u64;
                let read = files.try_read(&file, most.min(room));
                is_all &= read.is_ok();
                let bytes = read.ok().flatten();
                match bytes.and_then(|bytes| String::from_utf8(bytes).ok()) {
                    Some(text) => {
                        size += text.len();
                        texts.insert(file, text);
                    }
                    None => left.push(format!("{file} can't be read")),
                }
            }
        }
        let mut good = |folder: &str, what: &str, is_it: fn(&str, &[u8]) -> bool| {
            let mut good = names[folder].clone();
            good.retain(|name| {
                let is_notice = name.ends_with(".txt");
                let file = format!("{folder}/{name}");
                let read = files.head(&file);
                is_all &= read.is_ok();
                let is_good = !is_notice
                    && read.ok().flatten().is_some_and(|bytes| {
                        name.ends_with(".svg") && folder == "images" || is_it(name, &bytes)
                    });
                if !is_good && !is_notice {
                    left.push(format!("{file} is no {what}"));
                }
                is_good
            });
            good
        };
        let fonts = good("fonts", "woff2 font", is_font);
        let images = good("images", "picture", is_picture);
        Some(Self {
            doc,
            names,
            texts,
            fonts,
            images,
            left,
            is_all,
        })
    }

    fn listing(&self) -> Listing {
        let folders = self.names.iter().map(|(folder, names)| {
            let names = names.iter().map(|name| (name.clone(), true));
            (folder.to_string(), names.collect())
        });
        folders.collect()
    }
}

/// This theme with this palette and these options; or why no page can wear it, which is the first thing the checker has against it.
pub fn worn(
    held: Held,
    palette: Option<&str>,
    chosen: &Map<String, Value>,
) -> Result<Worn, String> {
    // Before anything is filled in: only what the format allows is known to stay small.
    refuse(format_errors(&held.doc))?;
    let mut left = held.left.clone();
    let (theme, options) = filled(&held, palette, chosen, &mut left)?;
    let gauges = theme::drawings_named(&theme).1;
    let mut clean = |folder: &str, kind: &dyn Fn(&str) -> Kind| {
        let mut all = BTreeMap::new();
        for (file, text) in &held.texts {
            let own = file.strip_prefix(folder).and_then(|f| f.strip_prefix('/'));
            let Some(stem) = own.and_then(|own| own.strip_suffix(".svg")) else {
                continue;
            };
            match drawing::clean(text, kind(stem)) {
                Ok(clean) => _ = all.insert(stem.to_string(), clean),
                Err(findings) => {
                    let first = findings.iter().find(|f| f.level == Level::Error);
                    let why = first.map_or(String::new(), |f| format!(": {}", f.problem));
                    left.push(format!("{file} isn't drawn{why}"));
                }
            }
        }
        all
    };
    let drawings = clean("drawings", &|stem| Kind::of(stem, &gauges));
    let icons = clean("icons", &|_| Kind::Icon);
    let named = theme.pointer("/effects/own").and_then(Value::as_array);
    let named = named.into_iter().flatten();
    // One that can't be read is said already.
    let effects = named.filter_map(|effect| {
        let file = effect["file"].as_str()?;
        let text = held.texts.get(&format!("effects/{file}"))?;
        Some((file.to_string(), text.clone()))
    });
    let effects = effects.collect();
    Ok(Worn {
        theme,
        options,
        drawings,
        icons,
        effects,
        fonts: held.fonts,
        images: held.images,
        left,
    })
}

/// Where something is wrong, and what.
type Errors = BTreeSet<(String, String)>;

fn errors_of(sink: &Sink) -> Errors {
    let errors = sink.findings.iter().filter(|f| f.level == Level::Error);
    errors.map(|f| (f.at.clone(), f.problem.clone())).collect()
}

fn format_errors(doc: &Value) -> Errors {
    let mut sink = Sink::new("");
    explain::check("Theme", doc, &mut sink);
    errors_of(&sink)
}

/// Everything that is wrong with a theme whose options are filled in, and apart from that the files it names that aren't there.
fn errors(doc: &Value, held: &Held) -> (Errors, Errors) {
    let mut sink = Sink::new("");
    explain::check("Theme", doc, &mut sink);
    theme::check_filled(doc, held.listing(), &mut sink);
    let missing = sink.findings.iter();
    let missing = missing.filter(|f| f.level == Level::Warning && f.rule == Rule::Complete);
    let missing = missing.map(|f| (f.at.clone(), f.problem.clone())).collect();
    (errors_of(&sink), missing)
}

fn refuse(errors: Errors) -> Result<(), String> {
    match errors.into_iter().next() {
        Some((at, problem)) if at.is_empty() => Err(format!("The theme has a mistake: {problem}.")),
        Some((at, problem)) => Err(format!("The theme has a mistake at {at}: {problem}.")),
        None => Ok(()),
    }
}

/// The theme with a value for each option: what was chosen, else what the palette says, else its own. The checker tries the options of a
/// theme one at a time, so what comes out of all of them is held against the format again. One that makes something wrong stays as the
/// theme has it, and that is said.
fn filled(
    held: &Held,
    palette: Option<&str>,
    chosen: &Map<String, Value>,
    left: &mut Vec<String>,
) -> Result<(Value, BTreeMap<String, Value>), String> {
    let doc = &held.doc;
    let mut values = theme::option_values(doc);
    let palettes = doc["palettes"].as_array().into_iter().flatten();
    let of_palette = palettes
        .filter(|p| palette.is_some() && p["id"].as_str() == palette)
        .find_map(|p| p["values"].as_object());
    // The palette's come first: where a choice doesn't fit, what the palette says stays.
    let mut wanted: Vec<(&String, &Value)> = of_palette.into_iter().flatten().collect();
    for (id, value) in chosen {
        let has_braces = value.as_str().is_some_and(|t| t.contains(['{', '}']));
        match values.get(id) {
            None => left.push(format!("The theme has no option \"{id}\"")),
            Some(option) if has_braces || !option.takes(value) => {
                left.push(format!("The option \"{id}\" can't be {}", short(value)));
            }
            Some(_) => wanted.push((id, value)),
        }
    }
    let with = |values: &BTreeMap<String, Candidates>| {
        if values.is_empty() {
            return doc.clone();
        }
        theme::filled(doc, "", &Value::Null, values)
    };
    let (wrong, missing) = errors(&with(&values), held);
    refuse(wrong)?;
    if !wanted.is_empty() {
        // A choice may not name a file that isn't there either.
        let is_right = |values: &BTreeMap<String, Candidates>| {
            let (wrong, other) = errors(&with(values), held);
            wrong.is_empty() && other.is_subset(&missing)
        };
        let mut all = values.clone();
        for (id, value) in &wanted {
            all.entry((*id).clone()).or_default().default = Some((*value).clone());
        }
        if is_right(&all) {
            values = all;
        } else {
            for (id, value) in wanted {
                let mut next = values.clone();
                next.entry(id.clone()).or_default().default = Some(value.clone());
                if is_right(&next) {
                    values = next;
                } else {
                    left.push(format!(
                        "The option \"{id}\" can't be {} here",
                        short(value)
                    ));
                }
            }
        }
    }
    let theme = with(&values);
    // The same file can be named in several places.
    let problems: BTreeSet<String> = missing.into_iter().map(|(_, problem)| problem).collect();
    left.extend(problems);
    let options = values
        .into_iter()
        .filter_map(|(id, option)| Some((id, option.default?)));
    Ok((theme, options.collect()))
}

/// As much of a value as is worth saying.
fn short(value: &Value) -> String {
    let text = value.to_string();
    match text.char_indices().nth(40) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}
