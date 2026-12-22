//! A theme that goes with a screen, or by itself: as it looks here, with what the user changed in it.
use super::super::Not;
use super::super::wrap::{object, short};
use super::{Line, Made, Making, OF_YOURS, text};
use crate::store::{Kind, bare, built_in_files};
use serde_json::{Value, json};
use sidegrid_formats::names::is_package;
use sidegrid_formats::private::{Cleaner, is_given, is_path, is_private_script};
use sidegrid_formats::{LARGEST_IN_PACKAGE, baked};
use std::collections::BTreeSet;

const CLASSIC: &str = "sidegrid/classic";
const FONT: &str = "own-font.woff2";

fn is_called(name: &str, ending: &str) -> bool {
    let own = name.rsplit_once('.').map(|(_, own)| own.to_lowercase());
    own.is_some_and(|own| own == ending || (own == "jpeg" && ending == "jpg"))
}

/// Whether it is a theme of a package that everybody can get, and that is its author's to give.
fn is_of_others(name: &str) -> bool {
    let package = name.split('/').next().unwrap_or_default();
    is_package(package) && !is_given(name)
}

impl Making<'_> {
    /// The user's changes to this theme, when there are any and they can go with it.
    pub fn changes(&self, theme: &str) -> Option<Value> {
        if self.unchanged.contains_key(theme) {
            return None;
        }
        let doc = self.doc(Kind::Changes, theme).ok()?;
        let has_any = object(&doc)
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
            let why = "It isn't there any more, or it can't be read. Classic is in its place.";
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
        let of_font = font.and_then(|font| self.font(made, font));
        // It is Sidegrid's own, as it is.
        if package == "sidegrid" && changes.is_none() && of_font.is_none() && !self.wanted.is_theme
        {
            return None;
        }
        let mut theme = theme.clone();
        let mut changed = changes.clone().unwrap_or_default();
        let mut cleaner = Cleaner::new(&self.own, &self.known, &self.parts);
        if is_given(name) {
            cleaner.clean("Theme", &mut theme);
        }
        cleaner.clean("ThemeChanges", &mut changed);
        let is_told = !cleaner.ids.is_empty() && is_given(name);
        for (what, _) in std::mem::take(&mut cleaner.left) {
            made.left
                .entry(what)
                .or_default()
                .insert(format!("the theme “{title}”"));
        }
        if is_told {
            let why = format!("{OF_YOURS} Classic is in its place.");
            made.say(format!("The theme “{title}”"), &why);
            return Some(CLASSIC.into());
        }
        // What its folder is called was made from what the user calls it.
        let own = format!("theme-{}", made.themes.len() + 1);
        made.themes.insert(key, own.clone());
        let folder = format!("themes/{own}");
        let mut theme = baked(&theme, &changed, of_font.is_some().then_some(FONT));
        if self.wanted.is_theme {
            theme["title"] = self.title.as_str().into();
        }
        self.beside_theme(made, &mut theme, name, &folder, of_font.is_some());
        if let Some(bytes) = of_font {
            made.all
                .files
                .insert(format!("{folder}/fonts/{FONT}"), bytes);
            made.inside.push(Line("Your font".into(), None));
        }
        let changed = if changes.is_some() {
            ", with your changes"
        } else {
            ""
        };
        let what = self.part(made, "theme", name, &title);
        made.inside.push(Line(format!("{what}{changed}"), None));
        made.all.docs.insert(format!("{folder}/theme.json"), theme);
        Some(format!("mine/{own}"))
    }

    fn font(&self, made: &mut Made, font: &str) -> Option<Vec<u8>> {
        let bytes = self.store.of_library(&format!("{font}.woff2")).ok();
        let bytes = bytes
            .and_then(|bytes| bare(&bytes).ok())
            .filter(|(ending, bytes)| {
                *ending == "woff2" && bytes.len() as u64 <= LARGEST_IN_PACKAGE
            });
        if bytes.is_none() {
            let why = "It isn't there any more, or it can't be read, or it is larger than 20 MB.";
            made.say("Your font".into(), why);
        }
        bytes.map(|(_, bytes)| bytes)
    }

    /// Why a file of a theme of the user's own stays here.
    fn why_not(&self, inside: &str, name: &str, bytes: &[u8]) -> Option<&'static str> {
        let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
        if self.own.find(stem, false, &self.parts).is_some() {
            return Some("Its name has something of yours in it.");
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
            "It has something of yours written in it."
        };
        is_private.then_some(why)
    }

    /// What lies in the folder of the theme. A script that isn't to go takes its effect with it.
    fn beside_theme(
        &self,
        made: &mut Made,
        theme: &mut Value,
        name: &str,
        folder: &str,
        has_font: bool,
    ) {
        let (package, id) = name.split_once('/').unwrap_or_default();
        let scripts: BTreeSet<String> = {
            let own = theme.pointer("/effects/own").and_then(Value::as_array);
            let files = own
                .into_iter()
                .flatten()
                .filter_map(|one| one["file"].as_str());
            files.map(str::to_string).collect()
        };
        let is_sure = !scripts.iter().any(|file| file.contains('{'));
        let is_own = is_given(name);
        let all: Vec<(String, Vec<u8>)> = match package {
            "sidegrid" => built_in_files(Kind::Themes, id)
                .map(|(name, bytes)| (name.into(), bytes.to_vec()))
                .collect(),
            _ => self.folder(Kind::Themes, name).unwrap_or_default(),
        };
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
                None if is_own && inside == "images" => match bare(&bytes) {
                    Ok((ending, bytes)) if is_called(own, ending) => Ok(bytes),
                    Ok(_) => Err("It isn't what its name says.".into()),
                    Err(why) => Err(why),
                },
                None => Ok(bytes),
            };
            match taken {
                Ok(bytes) => _ = made.all.files.insert(format!("{folder}/{file}"), bytes),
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

    /// A name for the file that is saved.
    pub fn file_name(&self) -> String {
        short(&self.title, "shared")
    }
}
