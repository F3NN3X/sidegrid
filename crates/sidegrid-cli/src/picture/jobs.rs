//! What is drawn of a package: a picture for each theme, each widget and each page of a screen, and what the page has to be given for it.
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde::Serialize;
use serde_json::{Map, Value, json};
use sidegrid_formats::Known;
use sidegrid_formats::worn::{Files, Held, palettes, worn};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// The heights and gaps of web/picture/picture.css, in px.
const CAPTION: u32 = 20;
const GAP: u32 = 12;
/// What a widget is drawn in when it says nothing, as the page has it for the tests.
const USUAL: (u32, u32) = (420, 240);
/// The page with every element, for a theme.
const BOARD: (u32, u32) = (1520, 1170);
const CLASSIC: &str = "sidegrid/classic";
const SAMPLES: [&str; 5] = ["usual", "trouble", "missing", "long", "largest"];
/// So large is a page on which the details of a widget open over it at their largest.
const DETAILS: (u32, u32) = (840, 520);
/// How many widths and heights a sweep has, and where it ends.
const SWEPT: (u32, u32) = (12, 8);
const LARGEST: (u32, u32) = (1920, 1080);
/// The least a widget has when it says nothing.
const LEAST: (u32, u32) = (120, 80);
/// So many presets are swept in one go: more of them would keep the others waiting at the end.
const PRESETS: usize = 3;
/// The files of a widget or a screen that are given to the page, in bytes: all together, and one of them.
const MOST_FILES: u64 = 64 * 1024 * 1024;
const LARGEST_FILE: u64 = 16 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Theme,
    Widget,
    Screen,
}

impl Kind {
    pub fn folder(self) -> &'static str {
        match self {
            Self::Theme => "themes",
            Self::Widget => "widgets",
            Self::Screen => "screens",
        }
    }
    fn word(self) -> &'static str {
        match self {
            Self::Theme => "theme",
            Self::Widget => "widget",
            Self::Screen => "screen",
        }
    }
}

/// One of the pictures beside each other in a file.
#[derive(Serialize)]
pub struct Frame {
    /// What stands above it, and where a mistake on it is said to be.
    pub title: String,
    width: u32,
    height: u32,
    pub sample: &'static str,
    effects: bool,
    #[serde(skip_serializing_if = "Value::is_null")]
    theme: Value,
    #[serde(flatten)]
    of: Map<String, Value>,
}

/// One file to draw.
pub struct Job {
    pub kind: Kind,
    pub name: String,
    /// The picture's file.
    pub file: String,
    pub rows: Vec<Vec<Frame>>,
    /// It is measured at many sizes, and there is no picture of it.
    pub swept: bool,
    /// The layouts that have to be on one of them.
    pub layouts: Vec<String>,
    given: Map<String, Value>,
}

impl Job {
    /// Where it lies in the package.
    pub fn place(&self) -> String {
        format!("{}/{}", self.kind.folder(), self.name)
    }

    /// Whether something on it is to be seen moving.
    pub fn moves(&self) -> bool {
        self.rows.iter().flatten().any(|frame| frame.effects)
    }

    pub fn size(&self) -> (u32, u32) {
        if self.swept {
            return USUAL;
        }
        let gaps = |count: usize| GAP * (count as u32 + 1);
        let wide = |row: &Vec<Frame>| row.iter().map(|f| f.width).sum::<u32>() + gaps(row.len());
        let high = |row: &Vec<Frame>| row.iter().map(|f| f.height).max().unwrap_or(0) + CAPTION;
        (
            self.rows.iter().map(wide).max().unwrap_or(0),
            self.rows.iter().map(high).sum::<u32>() + gaps(self.rows.len()),
        )
    }

    /// The page with what it draws in it.
    pub fn page(&self, page: &str) -> String {
        let mut given = self.given.clone();
        given.insert("rows".to_string(), json!(self.rows));
        // Nothing in it can end the script it stands in.
        let given = Value::from(given).to_string().replace('<', "\\u003c");
        page.replacen(">GIVEN<", &format!(">{given}<"), 1)
    }
}

type Named = Map<String, Value>;

/// A theme from another folder, to see widgets in.
pub struct Guest {
    pub name: String,
    /// With the package it lies in, as a screen names it.
    whole: String,
    themes: Named,
    files: Named,
}

impl Guest {
    pub fn read(folder: &Path) -> Result<Self, String> {
        let real = folder
            .canonicalize()
            .map_err(|e| format!("{}: {e}", folder.display()))?;
        let named = |path: Option<&Path>| {
            let name = path.and_then(Path::file_name);
            name.map(|name| name.to_string_lossy().to_string())
        };
        let name = named(Some(&real)).unwrap_or_default();
        let package = named(real.parent().and_then(Path::parent)).unwrap_or_default();
        if !real.join("theme.json").is_file() {
            return Err(format!(
                "{} has no theme.json: give the folder of one theme, such as acme.demo/themes/night",
                folder.display()
            ));
        }
        let whole = format!("{package}/{name}");
        let (themes, files) = dressed(&whole, real)?;
        Ok(Self {
            name,
            whole,
            themes,
            files,
        })
    }
}

/// A theme as the page is given it, in each of its palettes, and its fonts and pictures.
fn dressed(whole: &str, folder: PathBuf) -> Result<(Named, Named), String> {
    let all = palettes(&folder)?;
    let source = Files::Folder(folder);
    let first = &all[""];
    let mut files = Map::new();
    for inside in ["fonts", "images"] {
        let names = first[inside].as_array().into_iter().flatten();
        for name in names.filter_map(Value::as_str) {
            let file = format!("{inside}/{name}");
            if let Some(bytes) = source.drawn(&file, &first["theme"]) {
                files.insert(format!("{whole}/{file}"), data(&file, &bytes).into());
            }
        }
    }
    Ok((all, files))
}

/// Puts them into what the page is given.
fn put_on(job: &mut Job, whole: &str, themes: Named, files: Named) {
    for (name, file) in files {
        job.given["files"][name] = file;
    }
    job.given["themes"][whole] = themes.into();
}

/// A package that was checked.
pub struct Package<'a> {
    pub root: &'a Path,
    pub id: &'a str,
    known: Known,
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

impl<'a> Package<'a> {
    pub fn read(root: &'a Path, id: &'a str) -> Self {
        Self {
            root,
            id,
            known: Known::read(root, id),
        }
    }

    fn folder(&self, kind: Kind, name: &str) -> PathBuf {
        self.root.join(kind.folder()).join(name)
    }

    /// Everything it has that can be drawn.
    pub fn names(&self) -> Vec<(Kind, String)> {
        let themes = self.known.themes.keys().map(|name| (Kind::Theme, name));
        let widgets = self.known.widgets.keys().map(|name| (Kind::Widget, name));
        let screens = self.known.screens.keys().map(|name| (Kind::Screen, name));
        let all = themes.chain(widgets).chain(screens);
        all.map(|(kind, name)| (kind, name.clone())).collect()
    }

    /// The theme its widgets are drawn in beside Classic: its own, and the first of several.
    pub fn own_theme(&self) -> Option<&String> {
        let mut themes = self.known.themes.keys();
        themes.find(|name| !(self.id == "sidegrid" && *name == "classic"))
    }

    /// The files it takes to draw this one. For a widget: in this theme as well as in Classic.
    pub fn jobs(&self, kind: Kind, name: &str, theme: Option<&String>) -> Result<Vec<Job>, String> {
        match kind {
            Kind::Theme => self.theme(name).map(|job| vec![job]),
            Kind::Widget => self.widget(name, theme).map(|job| vec![job]),
            Kind::Screen => self.screen(name),
        }
    }

    fn job(&self, kind: Kind, name: &str, rows: Vec<Vec<Frame>>) -> Job {
        // A widget needs none of the others, and there are many jobs.
        let is_drawn = |one: &str| kind != Kind::Widget || one == name;
        let widgets = self.known.widgets.iter().filter(|(one, _)| is_drawn(one));
        let widgets: Map<_, _> = widgets
            .map(|(name, doc)| (format!("{}/{name}", self.id), doc.clone()))
            .collect();
        let names = self.known.widgets.keys().filter(|one| is_drawn(one));
        let scripts = names.filter_map(|name| {
            let file = self.folder(Kind::Widget, name).join("view.js");
            Some((
                format!("{}/{name}", self.id),
                fs::read_to_string(file).ok()?.into(),
            ))
        });
        let given = json!({
            "widgets": widgets, "scripts": scripts.collect::<Map<_, _>>(), "sources": self.sources(&BTreeSet::new()), "own": self.own_sources(), "themes": {}, "chosen": [], "files": {},
        });
        Job {
            kind,
            name: name.to_string(),
            file: format!("{}-{name}.png", kind.word()),
            rows,
            swept: false,
            layouts: Vec::new(),
            given: given.as_object().cloned().unwrap_or_default(),
        }
    }

    /// The files of Sidegrid's own sources as they are now, and not as they were when the page that draws was built: a value that came since
    /// then would be missing, and its widget empty. As they are written, since the order of their words decides which one is on a picture.
    fn own_sources(&self) -> Vec<String> {
        // Only the built-in folder has such files: a folder of that name in another package is none of ours.
        if self.id != "sidegrid" {
            return Vec::new();
        }
        let all = fs::read_dir(self.root.join("sources"));
        let all = all.into_iter().flatten().flatten();
        all.filter_map(|one| fs::read_to_string(one.path().join("source.json")).ok())
            .collect()
    }

    /// The values of its plugin: those of no connection, and those of each one that is named.
    fn sources(&self, connections: &BTreeSet<String>) -> Value {
        let file = self.root.join("plugin/plugin.json");
        let plugin = fs::read_to_string(file).ok();
        let plugin =
            plugin.and_then(|t| serde_json::from_str(t.trim_start_matches('\u{feff}')).ok());
        let plugin: Value = plugin.unwrap_or_default();
        let Some(values) = plugin["values"].as_object() else {
            return json!([]);
        };
        let of = |source: String| {
            let named = values.iter().map(|(name, value)| {
                let mut value = value.clone();
                for end in ["min", "max"] {
                    if let Some(other) = value[end].as_str().and_then(|n| n.strip_prefix("this.")) {
                        value[end] = format!("{source}.{other}").into();
                    }
                }
                (format!("{source}.{name}"), value)
            });
            json!({ "values": named.collect::<Map<_, _>>() })
        };
        let own = format!("pkg.{}", self.id);
        let all = connections.iter().map(|one| of(format!("{own}.{one}")));
        all.chain([of(own.clone())]).collect()
    }

    /// Puts a theme of the package into what the page is given.
    fn wear(&self, job: &mut Job, name: &str) -> Result<(), String> {
        let (whole, folder) = (
            format!("{}/{name}", self.id),
            self.folder(Kind::Theme, name),
        );
        let (themes, files) = dressed(&whole, folder)?;
        put_on(job, &whole, themes, files);
        Ok(())
    }

    /// The files beside a widget or a screen.
    fn files(&self, job: &mut Job, folder: &Path) {
        let mut left = MOST_FILES;
        for entry in fs::read_dir(folder.join("files"))
            .into_iter()
            .flatten()
            .flatten()
        {
            let about = entry.metadata().ok().filter(|about| about.is_file());
            let size = about.map_or(u64::MAX, |about| about.len());
            if size > left.min(LARGEST_FILE) {
                continue;
            }
            let name = format!("files/{}", entry.file_name().to_string_lossy());
            if let Ok(bytes) = fs::read(entry.path()) {
                left -= size;
                job.given["files"][&name] = data(&name, &bytes).into();
            }
        }
    }

    /// Every element and every state, with effects and without, with each kind of values, and in each of its palettes.
    fn theme(&self, name: &str) -> Result<Job, String> {
        let whole = format!("{}/{name}", self.id);
        let frame = |title: &str, sample, effects, palette: Option<&str>| Frame {
            title: title.to_string(),
            width: BOARD.0,
            height: BOARD.1,
            sample,
            effects,
            theme: match palette {
                Some(palette) => json!({ "use": whole, "palette": palette }),
                None => json!(whole),
            },
            of: Map::new(),
        };
        let mut all = vec![
            frame("With effects", "usual", true, None),
            frame("Without effects", "usual", false, None),
            frame("In trouble", "trouble", false, None),
            frame("Nothing is known", "missing", false, None),
        ];
        let doc = &self.known.themes[name];
        let palettes = doc["palettes"].as_array().into_iter().flatten();
        for palette in palettes.map(|p| text(p, "id")) {
            let title = format!("The palette {palette}");
            all.push(frame(&title, "usual", false, Some(palette)));
        }
        let mut rows: Vec<Vec<Frame>> = Vec::new();
        for frame in all {
            match rows.last_mut().filter(|row| row.len() < 2) {
                Some(row) => row.push(frame),
                None => rows.push(vec![frame]),
            }
        }
        let mut job = self.job(Kind::Theme, name, rows);
        if whole != "sidegrid/classic" {
            self.wear(&mut job, name)?;
        }
        job.given.insert("about".to_string(), whole.into());
        Ok(job)
    }

    /// Its least and its usual size.
    fn sizes(&self, name: &str) -> Vec<(u32, u32)> {
        let size = &self.known.widgets[name]["size"];
        let of = |which: &str| {
            let side = |side: &str| Some(size[which][side].as_f64()?.ceil() as u32);
            Some((side("width")?, side("height")?))
        };
        let mut sizes: Vec<_> = of("min").into_iter().collect();
        sizes.push(of("usual").unwrap_or(USUAL));
        sizes.dedup();
        sizes
    }

    /// The widget with the details of its first item open: in its usual size, and where they have all the room they take.
    fn details(&self, name: &str, theme: &str, called: &str) -> Vec<Vec<Frame>> {
        if !self.known.widgets[name]["details"].is_object() {
            return Vec::new();
        }
        let usual = self.sizes(name).last().copied().unwrap_or(USUAL);
        let of = |size| self.row(name, size, theme, &format!("{called}, details"), &json!({}));
        let mut rows: Vec<_> = [usual, DETAILS].map(of).into();
        for frame in rows.iter_mut().flatten() {
            frame.of.insert("open".to_string(), true.into());
        }
        rows
    }

    /// One size of a widget with each kind of values. `called` is what stands behind that.
    fn row(
        &self,
        name: &str,
        (width, height): (u32, u32),
        theme: &str,
        called: &str,
        set: &Value,
    ) -> Vec<Frame> {
        let row = SAMPLES.map(|sample| Frame {
            title: format!("{width}x{height} {sample}, {called}"),
            width,
            height,
            sample,
            effects: false,
            theme: json!(theme),
            of: Map::from_iter([
                ("widget".to_string(), json!(format!("{}/{name}", self.id))),
                ("settings".to_string(), set.clone()),
            ]),
        });
        row.into()
    }

    /// As it is and each of its presets: its name and what it sets.
    fn choices(&self, name: &str) -> Vec<(String, Value)> {
        let presets = self.known.widgets[name]["presets"].as_array();
        let chosen = presets.into_iter().flatten();
        let chosen = chosen.map(|one| (text(one, "title").to_string(), one["settings"].clone()));
        [(String::new(), json!({}))]
            .into_iter()
            .chain(chosen)
            .collect()
    }

    /// A widget in one theme at many sizes, from its least to a whole screen, and in its usual one: in parts, each with a few presets.
    pub fn sweep(&self, name: &str, guest: Option<&Guest>) -> Vec<Job> {
        let sizes = self.sizes(name);
        let usual = sizes.last().copied().unwrap_or(USUAL);
        let least = if sizes.len() > 1 {
            sizes[0]
        } else {
            (LEAST.0.min(usual.0), LEAST.1.min(usual.1))
        };
        let named = |(title, set): &(String, Value)| {
            let title = if title.is_empty() { "as it is" } else { title };
            json!({ "title": title, "settings": set })
        };
        let part = |presets: &[(String, Value)]| {
            let mut job = self.job(Kind::Widget, name, Vec::new());
            job.swept = true;
            let sweep = json!({
                "widget": format!("{}/{name}", self.id),
                "theme": guest.map_or(CLASSIC, |guest| &guest.whole),
                "presets": presets.iter().map(named).collect::<Vec<_>>(),
                "widths": evenly(least.0, LARGEST.0, SWEPT.0),
                "heights": evenly(least.1, LARGEST.1, SWEPT.1),
                "usual": usual,
            });
            job.given.insert("sweep".to_string(), sweep);
            job.file = guest.map_or("classic", |guest| &guest.name).to_string();
            self.dress(&mut job, name, guest);
            job
        };
        self.choices(name).chunks(PRESETS).map(part).collect()
    }

    /// Gives it the theme it wears, and the files of the widget.
    fn dress(&self, job: &mut Job, name: &str, guest: Option<&Guest>) {
        if let Some(guest) = guest {
            put_on(job, &guest.whole, guest.themes.clone(), guest.files.clone());
        }
        self.files(job, &self.folder(Kind::Widget, name));
    }

    /// The same as it is and with each of its presets, in one theme: Classic without one.
    pub fn presets(&self, name: &str, guest: Option<&Guest>) -> Job {
        let theme = guest.map_or(CLASSIC, |guest| &guest.whole);
        let called = guest.map_or("classic", |guest| &guest.name);
        let mut rows = Vec::new();
        for (preset, set) in self.choices(name) {
            let called = if preset.is_empty() {
                called.to_string()
            } else {
                format!("{called}, {preset}")
            };
            for size in self.sizes(name) {
                rows.push(self.row(name, size, theme, &called, &set));
            }
        }
        rows.extend(self.details(name, theme, called));
        let mut job = self.job(Kind::Widget, name, rows);
        job.file = format!("widget-{name}.{called}.png");
        // Once is enough: which layout there is doesn't depend on the theme.
        let layouts = self.known.widgets[name]["layouts"].as_object();
        let layouts = layouts.filter(|_| guest.is_none());
        job.layouts = layouts.into_iter().flat_map(Map::keys).cloned().collect();
        self.dress(&mut job, name, guest);
        job
    }

    /// In its least and its usual size, in Classic and in the package's theme, with each kind of values.
    fn widget(&self, name: &str, theme: Option<&String>) -> Result<Job, String> {
        let own = theme.map(|theme| (format!("{}/{theme}", self.id), theme.as_str()));
        let mut rows = Vec::new();
        for (worn, called) in [(CLASSIC.to_string(), "Classic")].into_iter().chain(own) {
            for size in self.sizes(name) {
                rows.push(self.row(name, size, &worn, called, &json!({})));
            }
            rows.extend(self.details(name, &worn, called));
        }
        let mut job = self.job(Kind::Widget, name, rows);
        if let Some(theme) = theme {
            self.wear(&mut job, theme)?;
        }
        self.files(&mut job, &self.folder(Kind::Widget, name));
        Ok(job)
    }

    /// A picture for each page, as it usually is and with long names.
    fn screen(&self, name: &str) -> Result<Vec<Job>, String> {
        let folder = self.folder(Kind::Screen, name);
        let read = fs::read_to_string(folder.join("screen.json")).map_err(|e| e.to_string())?;
        let doc: Value =
            serde_json::from_str(read.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
        let side = |side: &str| doc["size"][side].as_f64().unwrap_or(0.0).ceil() as u32;
        let (width, height) = (side("width"), side("height"));
        let pages = || doc["pages"].as_array().into_iter().flatten();
        let choices = pages().chain([&doc]).map(|one| &one["theme"]);
        let choices: Vec<&Value> = choices.filter(|choice| !choice.is_null()).collect();
        let mut connections = BTreeSet::new();
        for card in pages().flat_map(|p| p["cards"].as_array().into_iter().flatten()) {
            let several = card["connections"].as_array().into_iter().flatten();
            let named = several
                .chain([&card["connection"]])
                .filter_map(Value::as_str);
            connections.extend(named.map(str::to_string));
        }
        let one = |page: &Value| {
            let id = text(page, "id");
            let frame = |sample| Frame {
                title: format!("page {id} {sample}"),
                width,
                height,
                sample,
                effects: false,
                theme: Value::Null,
                of: Map::from_iter([
                    ("screen".to_string(), doc.clone()),
                    ("page".to_string(), id.into()),
                ]),
            };
            let rows = vec![vec![frame("usual")], vec![frame("long")]];
            let mut job = self.job(Kind::Screen, name, rows);
            // A name can't have a dot, so no two pages get the same file.
            job.file = format!("screen-{name}.{id}.png");
            job.given
                .insert("sources".to_string(), self.sources(&connections));
            self.files(&mut job, &folder);
            for choice in &choices {
                self.choose(&mut job, choice)?;
            }
            Ok(job)
        };
        pages().map(one).collect()
    }

    /// The theme that a screen or a page of it says, when it is one of the package's.
    fn choose(&self, job: &mut Job, choice: &Value) -> Result<(), String> {
        let named = choice.as_str().unwrap_or_else(|| text(choice, "use"));
        let own = named.split_once('/').filter(|(from, _)| *from == self.id);
        let Some((_, name)) = own.filter(|(_, name)| self.known.themes.contains_key(*name)) else {
            return Ok(());
        };
        if named == "sidegrid/classic" {
            return Ok(());
        }
        if job.given["themes"][named].is_null() {
            self.wear(job, name)?;
        }
        let Some(options) = choice["options"].as_object().filter(|all| !all.is_empty()) else {
            return Ok(());
        };
        let held = Held::read(&Files::Folder(self.folder(Kind::Theme, name)));
        let held = held.ok_or("the theme can't be read")?;
        let theme = worn(held, choice["palette"].as_str(), options)?.told("1");
        if let Some(chosen) = job.given["chosen"].as_array_mut() {
            chosen.push(json!({ "asked": choice, "theme": theme }));
        }
        Ok(())
    }
}

/// So many sizes from the least to the largest, each larger than the one before by the same share.
fn evenly(least: u32, largest: u32, count: u32) -> Vec<u32> {
    let (from, to) = (f64::from(least), f64::from(largest.max(least)));
    let at = |i| (from * (to / from).powf(f64::from(i) / f64::from(count - 1))).round() as u32;
    let mut sizes: Vec<_> = (0..count).map(at).collect();
    sizes.dedup();
    sizes
}

/// A file as an address that holds all of it.
fn data(name: &str, bytes: &[u8]) -> String {
    let end = name.rsplit_once('.').map_or("", |(_, end)| end);
    let kind = match end.to_ascii_lowercase().as_str() {
        "woff2" => "font/woff2",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        _ => "application/octet-stream",
    };
    format!("data:{kind};base64,{}", BASE64_STANDARD.encode(bytes))
}
