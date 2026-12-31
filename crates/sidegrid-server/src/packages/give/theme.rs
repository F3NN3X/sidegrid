//! A theme that goes with a screen, or by itself: as it looks here, with what the user changed in it.
use super::super::Not;
use super::super::sent;
use super::{Line, Made, Making, OF_YOURS, READ_IT, text, together};
use crate::store::{Face, Kind, bare, built_in_files};
use serde_json::{Value, json};
use sidegrid_formats::names::is_package;
use sidegrid_formats::private::{is_given, is_path, is_private_script};
use sidegrid_formats::{LARGEST_IN_PACKAGE, MOST_FONTS, baked};
use std::collections::{BTreeMap, BTreeSet};

const CLASSIC: &str = "sidegrid/classic";
/// So long a line about a font in what a package says of itself can be.
const LONGEST_CREDIT: usize = 200;
/// The weights that a theme needs most, when there isn't room for all.
const WANTED: [u16; 5] = [400, 700, 300, 600, 500];

/// Only what is seen of a picture, when it is what its name says.
pub(super) fn bare_as(name: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
    let (ending, bytes) = bare(bytes)?;
    let own = name.rsplit_once('.').map(|(_, own)| own.to_lowercase());
    let is_called = own.is_some_and(|own| own == ending || (own == "jpeg" && ending == "jpg"));
    let bytes = is_called.then_some(bytes);
    bytes.ok_or_else(|| "File contents don't match the file type.".into())
}

/// Whether it is a theme of a package that everybody can get, and that is its author's to give.
fn is_of_others(name: &str) -> bool {
    let package = name.split('/').next().unwrap_or_default();
    is_package(package) && !is_given(name)
}

/// A font as it goes along: its files, by their names in the theme's `fonts/`, and those as a theme lists them.
#[derive(Default)]
struct Given {
    files: Vec<(String, Vec<u8>)>,
    listed: Vec<Value>,
    /// What is said of it, when there is any of it.
    line: Option<Line>,
    /// What the package says of whose it is.
    credits: BTreeSet<String>,
}

fn called(faces: &[Face], font: &str) -> String {
    let family = faces.first().map(|face| face.about.family.as_str());
    let name = family.filter(|name| !name.is_empty()).unwrap_or(font);
    format!("Your font “{name}”")
}

/// Such as `weights 400, 700`.
fn weights(faces: &[Face]) -> String {
    let one = |face: &Face| {
        let slant = if face.about.slant { " slanted" } else { "" };
        format!("{}{slant}", face.about.weights().replace(' ', " to "))
    };
    let all: Vec<_> = faces.iter().map(one).collect();
    let word = if all.len() == 1 { "weight" } else { "weights" };
    format!("{word} {}", all.join(", "))
}

/// How many files of each font there is room for. Each has one before any has another. `wants`: how many places one file of it takes, and how
/// many files it has.
fn shares(mut room: usize, wants: &[(usize, usize)]) -> Vec<usize> {
    let mut all = vec![0; wants.len()];
    loop {
        let before = room;
        for (own, (places, has)) in all.iter_mut().zip(wants) {
            if *own < *has && *places <= room {
                *own += 1;
                room -= places;
            }
        }
        if room == before {
            return all;
        }
    }
}

/// The fonts of the library that parts of the theme were given.
fn fonts_of(changes: &Value) -> BTreeSet<String> {
    let all = changes["styles"]
        .as_object()
        .into_iter()
        .flat_map(|all| all.values());
    let own = all.filter_map(|style| style["text"]["font"].as_str()?.strip_prefix("mine/"));
    own.map(str::to_string).collect()
}

/// Has the parts name a font as the theme does from now on. What isn't in it is taken away.
fn rename(changes: &mut Value, names: &BTreeMap<String, String>) {
    let all = changes.get_mut("styles").and_then(Value::as_object_mut);
    for style in all.into_iter().flat_map(|all| all.values_mut()) {
        let Some(text) = style.get_mut("text").and_then(Value::as_object_mut) else {
            continue;
        };
        let own = text.get("font").and_then(Value::as_str);
        let Some(own) = own.and_then(|font| font.strip_prefix("mine/")) else {
            continue;
        };
        match names.get(own) {
            Some(name) => _ = text.insert("font".into(), name.as_str().into()),
            None => _ = text.remove("font"),
        }
    }
}

/// How the names of the user's fonts begin in this theme. One that was exported before has such names already, and keeps its own files.
fn unused(fonts: &[Value]) -> String {
    let is_taken = |mark: &String| {
        let begins = |key: &str| {
            let mut names = fonts.iter().filter_map(|one| one[key].as_str());
            names.any(|name| name.starts_with(&format!("{mark}-")))
        };
        begins("name") || begins("file")
    };
    let mut marks = (2..).map(|n| format!("own{n}"));
    let mut mark = "own".to_string();
    while is_taken(&mark) {
        mark = marks.next().unwrap_or_default();
    }
    mark
}

impl Making<'_> {
    /// The user's changes to this theme, when there are any and they can go with it.
    pub fn changes(&self, theme: &str) -> Option<Value> {
        if self.unchanged.contains_key(theme) {
            return None;
        }
        let doc = self.doc(Kind::Changes, theme).ok()?;
        let has_any = doc
            .as_object()?
            .keys()
            .any(|key| !matches!(key.as_str(), "format" | "theme" | "version"));
        has_any.then_some(doc)
    }

    /// The theme by itself.
    pub fn only_theme(&self, made: &mut Made) -> Result<(), Not> {
        let name = &self.wanted.name;
        if is_of_others(name) {
            let say = "This theme is from a package, and that is its author's to give. Save it as a theme of your own first.";
            return Err(Not::Say(say.into()));
        }
        if self.theme(name).is_none() {
            return Err(Not::Missing);
        }
        self.wear(made, name, None);
        if made.themes.is_empty() {
            return Err(Not::Say(format!(
                "Nothing was exported: {OF_YOURS} Give those parts other names in its theme.json first."
            )));
        }
        Ok(())
    }

    /// Has it name the theme that goes with it, when that isn't one everybody has.
    pub fn dress(&self, made: &mut Made, choice: &mut Value, font: Option<&str>) {
        let name = choice
            .as_str()
            .or(choice["use"].as_str())
            .map(str::to_string);
        let Some(name) = name else { return };
        let Some(new) = self.wear(made, &name, font) else {
            return;
        };
        match choice {
            // Another one has neither its palettes nor its options.
            Value::Object(_) if new == CLASSIC => *choice = new.into(),
            Value::Object(choice) => _ = choice.insert("use".into(), new.into()),
            _ => *choice = new.into(),
        }
    }

    /// Puts the theme into the package, as it looks here. None: it is one of Sidegrid's or of a package, as it is.
    fn wear(&self, made: &mut Made, name: &str, font: Option<&str>) -> Option<String> {
        let (package, id) = name.split_once('/')?;
        let changes = self.changes(name);
        let theme = self.theme(name);
        if is_of_others(name) {
            if changes.is_some() {
                let title = theme.and_then(|theme| text(theme, "title")).unwrap_or(name);
                let why = "It is from a package, and that is its author's to give. Save it as a theme of your own, and it goes with the screen.";
                made.say(format!("Your changes to the theme “{title}”"), why);
            }
            if font.is_some() {
                made.say("Your font".into(), "A theme of a package has its own.");
            }
            return None;
        }
        let Some(theme) = theme else {
            let why = "Missing or unreadable. Using Classic.";
            made.say(format!("The theme {name}"), why);
            return Some(CLASSIC.into());
        };
        let font = font.or(changes
            .as_ref()
            .and_then(|changes| changes["font"].as_str()));
        let title = text(theme, "title").unwrap_or(id).to_string();
        if let Some(why) = self.unchanged.get(name) {
            made.say(format!("Your changes to the theme “{title}”"), why);
        }
        let key = (name.to_string(), font.map(str::to_string));
        if let Some(own) = made.themes.get(&key) {
            return Some(format!("mine/{own}"));
        }
        let mut changed = changes.clone().unwrap_or_default();
        let whole = font.map(|font| self.free(made, font)).unwrap_or_default();
        let of_parts: Vec<_> = fonts_of(&changed)
            .into_iter()
            .map(|font| (self.free(made, &font), font))
            .collect();
        let own = theme["fonts"].as_array().map_or(&[][..], Vec::as_slice);
        // The font of all text is listed once for each name that the theme has for one, and those are body and mono at least.
        let places: BTreeSet<&str> = own
            .iter()
            .filter_map(|one| one["name"].as_str())
            .chain(["body", "mono"])
            .collect();
        let taken = if whole.is_empty() { own.len() } else { 0 };
        let mut wants = vec![(places.len().min(MOST_FONTS), whole.len())];
        wants.extend(of_parts.iter().map(|(faces, _)| (1, faces.len())));
        let shares = shares(MOST_FONTS.saturating_sub(taken), &wants);
        let mark = unused(own);
        let whole = self.font(
            made,
            font.unwrap_or_default(),
            whole,
            (&format!("{mark}-font"), shares[0]),
        );
        let has_font = !whole.listed.is_empty();
        let mut parts = Vec::new();
        let mut names = BTreeMap::new();
        let mut inside: Vec<_> = whole.line.into_iter().collect();
        let (mut files, mut credits) = (whole.files, whole.credits);
        for (at, (faces, name)) in of_parts.into_iter().enumerate() {
            let id = format!("{mark}-{}", at + 1);
            let file = format!("{mark}-font-{}", at + 2);
            let mut given = self.font(made, &name, faces, (&file, shares[at + 1]));
            if given.listed.is_empty() {
                continue;
            }
            given
                .listed
                .iter_mut()
                .for_each(|one| one["name"] = id.as_str().into());
            parts.append(&mut given.listed);
            files.append(&mut given.files);
            credits.append(&mut given.credits);
            inside.extend(given.line);
            names.insert(name, id);
        }
        rename(&mut changed, &names);
        let is_alone = self.wanted.kind == Kind::Themes;
        // It is Sidegrid's own, as it is.
        if package == "sidegrid" && changes.is_none() && !has_font && !is_alone {
            return None;
        }
        let mut theme = theme.clone();
        let place = format!("the theme “{title}”");
        let docs = &mut [("ThemeChanges", &mut changed), ("Theme", &mut theme)];
        let whose = if is_given(name) { 2 } else { 1 };
        let (left, ids) = self.clean(made, &place, None, &mut docs[..whose]);
        let is_told = !ids.is_empty() && is_given(name);
        for (what, _) in left {
            made.left.entry(what).or_default().insert(place.clone());
        }
        if is_told {
            let why = format!("{OF_YOURS} Classic is in its place.");
            made.say(format!("The theme “{title}”"), &why);
            return Some(CLASSIC.into());
        }
        // What its folder is called was made from what the user calls it.
        let mut own = format!("theme-{}", made.themes.len() + 1);
        if self.names.is_some() {
            // On a screen the same theme with another font is another one. Alone it is itself, whatever is changed about it.
            let font = key.1.iter().filter(|_| !is_alone);
            let name = font.fold(name.to_string(), |all, font| format!("{all} {font}"));
            let title = if is_alone { &self.title } else { &title };
            own = sent::name(&mut made.names.themes, &name, &self.wish(title, "theme"));
        }
        made.themes.insert(key, own.clone());
        let folder = format!("themes/{own}");
        let mut theme = baked(&theme, &changed, &whole.listed, &parts);
        if is_alone {
            theme["title"] = self.title.as_str().into();
        }
        let has_script = self.beside_theme(made, &mut theme, name, (&folder, &place), has_font);
        for (file, bytes) in files {
            let file = format!("{folder}/fonts/{file}");
            made.all.files.insert(file, bytes);
        }
        made.inside.append(&mut inside);
        made.all.credits.append(&mut credits);
        let changed = if changes.is_some() {
            ", with your changes"
        } else {
            ""
        };
        let what = self.part(
            made,
            "theme",
            name,
            if is_alone { &self.title } else { &title },
        );
        let read = (has_script && self.wanted.chosen.is_some()).then_some(READ_IT);
        let more = together([self.seen_as(&own).as_deref(), read]);
        made.inside.push(Line(format!("{what}{changed}"), more));
        made.all.docs.insert(format!("{folder}/theme.json"), theme);
        Some(format!("mine/{own}"))
    }

    /// The files of a font of the user's library that others may have, those first that are needed most. What stays here is said.
    fn free(&self, made: &mut Made, font: &str) -> Vec<Face> {
        const WHY: &str = "No redistribution permission found.";
        let all = self.store.font(font).unwrap_or_default();
        let called = called(&all, font);
        if all.is_empty() {
            made.say(called, "It isn't there any more, or it can't be read.");
            return all;
        }
        let (mut free, held): (Vec<_>, Vec<_>) =
            all.into_iter().partition(|face| face.about.is_free);
        if free.is_empty() {
            let why = format!("{WHY} The theme's own is in its place.");
            made.say(called, &why);
        } else if !held.is_empty() {
            made.say(format!("{called}, {}", weights(&held)), WHY);
        }
        let far = |face: &Face| {
            let (from, to) = face.about.weight;
            let near = |weight: &u16| (from..=to).contains(weight);
            WANTED.iter().position(near).unwrap_or(WANTED.len())
        };
        // One that leans is made by the browser when it isn't there.
        free.sort_by_key(|face| (face.about.slant, far(face)));
        free
    }

    /// These files as they go along, each with its licence beside it. `font`: what it is named by. `file`: what its files are called.
    /// `most`: so many of them there is room for.
    fn font(
        &self,
        made: &mut Made,
        font: &str,
        mut faces: Vec<Face>,
        (file, most): (&str, usize),
    ) -> Given {
        let called = called(&faces, font);
        let over = faces.split_off(most.min(faces.len()));
        if !over.is_empty() {
            let why = "Theme font file limit reached.";
            made.say(format!("{called}, {}", weights(&over)), why);
        }
        let mut given = Given::default();
        let (mut notices, mut licences) = (BTreeSet::new(), BTreeSet::new());
        for face in faces {
            let about = &face.about;
            let slant = if about.slant { "-slant" } else { "" };
            let own = match given.listed.is_empty() {
                true => file.to_string(),
                false => format!("{file}-w{}{slant}", about.weights().replace(' ', "-")),
            };
            let bytes = self.store.of_library(&face.name).ok();
            let bytes = bytes.filter(|bytes| bytes.len() as u64 <= LARGEST_IN_PACKAGE);
            let (Some(bytes), Some(notice)) = (bytes, about.notice()) else {
                let why = "It can't be read, or it is larger than 20 MB.";
                made.say(format!("{called}, {}", weights(&[face])), why);
                continue;
            };
            let mut one = json!({ "file": format!("{own}.woff2"), "weight": about.weights() });
            if about.slant {
                one["slant"] = true.into();
            }
            given.listed.push(one);
            given.files.push((format!("{own}.woff2"), bytes));
            // Most often it is the same for all of them.
            if notices.insert(notice.clone()) {
                given
                    .files
                    .push((format!("{own}.txt"), notice.into_bytes()));
            }
            let licence = about.licence.as_deref().unwrap_or_default();
            let by = about.by.as_deref().unwrap_or_default();
            let credit = format!("{}, {licence}. {by}", about.family);
            let credit = credit.trim().chars().take(LONGEST_CREDIT).collect();
            given.credits.insert(credit);
            licences.insert(licence.to_string());
        }
        given.line = (!given.listed.is_empty()).then(|| {
            let licences: Vec<_> = licences.into_iter().collect();
            let about = format!("With its licence: {}.", licences.join(", "));
            Line(called, Some(about))
        });
        given
    }

    /// Why a file of a theme of the user's own stays here.
    pub(super) fn why_not(&self, inside: &str, name: &str, bytes: &[u8]) -> Option<&'static str> {
        let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
        if self.own.find(stem, false, &self.parts).is_some() {
            return Some("File name may contain personal data.");
        }
        let text = String::from_utf8_lossy(bytes);
        let is_private = match name.rsplit('.').next() {
            Some("js") => is_private_script(&text, &self.own, &self.parts),
            // What is written between its tags. The rest is shapes, and nothing else may be in it.
            Some("svg") => {
                let mut said = text
                    .split('<')
                    .filter_map(|part| Some(part.split_once('>')?.1));
                self.own.is_in_code(&text, &self.parts)
                    || said.any(|said| self.own.find(said, false, &self.parts).is_some())
            }
            // The licence of a font has addresses in it, which are its author's.
            Some("txt") => self.own.is_in_code(&text, &self.parts) || is_path(&text),
            _ => false,
        };
        let why = if inside == "effects" {
            "Its script has an address, a key or something else of yours in it."
        } else {
            "File contents may include personal data."
        };
        is_private.then_some(why)
    }

    /// What lies in the folder of the theme. A script that isn't to go takes its effect with it. Whether one of the user's goes.
    fn beside_theme(
        &self,
        made: &mut Made,
        theme: &mut Value,
        name: &str,
        (folder, place): (&str, &str),
        has_font: bool,
    ) -> bool {
        let (package, id) = name.split_once('/').unwrap_or_default();
        let is_own = is_given(name);
        let mut all: Vec<(String, Vec<u8>)> = match package {
            "sidegrid" => built_in_files(Kind::Themes, id)
                .map(|(name, bytes)| (name.into(), bytes.to_vec()))
                .collect(),
            _ => self.folder(Kind::Themes, name).unwrap_or_default(),
        };
        // Everybody gets it, so each picture needs a yes.
        if is_own && self.wanted.chosen.is_some() {
            all = self.pictures_worn(made, theme, name, (folder, place), all);
        }
        let mut has_script = false;
        let scripts: BTreeSet<String> = {
            let own = theme.pointer("/effects/own").and_then(Value::as_array);
            let files = own
                .into_iter()
                .flatten()
                .filter_map(|one| one["file"].as_str());
            files.map(str::to_string).collect()
        };
        let is_sure = !scripts.iter().any(|file| file.contains('{'));
        for (file, bytes) in all {
            let (inside, own) = file.split_once('/').unwrap_or_default();
            if (inside == "fonts" && has_font)
                || (inside == "effects" && is_sure && !scripts.contains(own))
            {
                continue;
            }
            let what = match inside {
                "effects" => "effect",
                "fonts" => "font",
                _ => "picture",
            };
            let taken = match self.why_not(inside, own, &bytes).filter(|_| is_own) {
                Some(why) => Err(why.to_string()),
                None if is_own && inside == "images" => bare_as(own, &bytes),
                None => Ok(bytes),
            };
            match taken {
                Ok(bytes) => {
                    has_script |= is_own && inside == "effects";
                    made.all.files.insert(format!("{folder}/{file}"), bytes);
                }
                Err(why) => {
                    let effects = theme
                        .pointer_mut("/effects/own")
                        .and_then(Value::as_array_mut);
                    if let Some(effects) = effects.filter(|_| inside == "effects") {
                        effects.retain(|one| one["file"] != own);
                    }
                    made.say(format!("The {what} {own}"), &why);
                }
            }
        }
        let is_empty = |value: &Value| value.as_array().is_some_and(Vec::is_empty);
        if let Some(effects) = theme.get_mut("effects").and_then(Value::as_object_mut)
            && effects.get("own").is_some_and(is_empty)
        {
            effects.remove("own");
        }
        if theme["effects"] == json!({}) {
            theme.as_object_mut().map(|theme| theme.remove("effects"));
        }
        has_script
    }

    /// Takes the changes to a theme away that isn't right with them. Whether there was one of that name.
    pub fn without_changes(&mut self, made: &Made, own: &str, problem: &str) -> bool {
        let theme = made.themes.iter().find(|(_, theme)| *theme == own);
        let Some(((name, _), _)) = theme.filter(|((name, _), _)| self.changes(name).is_some())
        else {
            return false;
        };
        self.unchanged.insert(name.clone(), format!("{problem}."));
        true
    }
}

#[test]
fn a_theme_that_was_exported_before_keeps_its_own_fonts() {
    let mine = |name: &str, file: &str| serde_json::json!({ "name": name, "file": file });
    assert_eq!(unused(&[mine("body", "geist.woff2")]), "own");
    assert_eq!(unused(&[mine("body", "own-font-2.woff2")]), "own2");
    let twice = [mine("own-1", "a.woff2"), mine("mono", "own2-font.woff2")];
    assert_eq!(unused(&twice), "own3");
}
