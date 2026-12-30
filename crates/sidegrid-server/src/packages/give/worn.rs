//! The pictures in a theme of the user's own that goes to everybody. Each is asked about as those of a screen are, under a name that says
//! nothing where that can be, and what the theme doesn't use stays here.
use super::theme::is_called;
use super::{Line, Made, Making, NOBODY, count};
use crate::store::{Kind, bare};
use serde_json::Value;
use sidegrid_formats::{drawing, theme};
use std::collections::{BTreeMap, BTreeSet};

const IMAGES: &str = "images/";

/// The pictures that something in the theme names, as it does: with an option in braces one name is several.
fn named(value: &Value, found: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                match value {
                    Value::String(name) if key == "image" => _ = found.insert(name.clone()),
                    value => named(value, found),
                }
            }
        }
        Value::Array(all) => all.iter().for_each(|one| named(one, found)),
        _ => {}
    }
}

fn rename(value: &mut Value, names: &BTreeMap<String, String>) {
    match value {
        Value::Object(map) => {
            for (key, value) in map {
                match value {
                    Value::String(name) if key == "image" => {
                        if let Some(new) = names.get(name) {
                            name.clone_from(new);
                        }
                    }
                    value => rename(value, names),
                }
            }
        }
        Value::Array(all) => all.iter_mut().for_each(|one| rename(one, names)),
        _ => {}
    }
}

/// Takes the layers away whose picture isn't there. Whether this one stays: a list that has none left goes too.
fn stays(value: &mut Value, is_there: &dyn Fn(&str) -> bool) -> bool {
    match value {
        Value::Object(map) => {
            if map
                .get("image")
                .and_then(Value::as_str)
                .is_some_and(|name| !is_there(name))
            {
                return false;
            }
            map.retain(|_, value| stays(value, is_there));
            true
        }
        Value::Array(all) => {
            let had = all.len();
            all.retain_mut(|one| stays(one, is_there));
            had == 0 || !all.is_empty()
        }
        _ => true,
    }
}

/// An effect of the theme, by its file, and what is written in it.
struct Effect {
    file: String,
    code: String,
}

impl Effect {
    /// Whether it draws this picture, as far as anybody can say. One that puts a name together can mean any.
    fn draws(&self, picture: &str) -> bool {
        let is_put_together = |rest: &str| {
            let rest = rest.trim_start();
            let Some(name) = rest.strip_prefix('(').map(str::trim_start) else {
                return false;
            };
            let end = |mark: char| {
                let name = name.strip_prefix(mark)?;
                let (_, after) = name.split_once(mark)?;
                Some(after.trim_start().starts_with([',', ')']))
            };
            !['"', '\''].into_iter().find_map(end).unwrap_or(false)
        };
        self.code.contains(picture) || self.code.split("image").skip(1).any(is_put_together)
    }
}

/// What somebody wrote in a drawing: between its tags, and what is said about it.
fn written(svg: &str) -> impl Iterator<Item = String> {
    let texts = svg
        .split('<')
        .filter_map(|part| match part.strip_prefix("!--") {
            Some(said) => said.split("-->").next(),
            None => Some(part.split_once('>')?.1),
        });
    let texts = texts.map(|text| text.split_whitespace().collect::<Vec<_>>().join(" "));
    texts.filter(|text| text.contains(char::is_alphanumeric))
}

impl Making<'_> {
    /// What of these files can go with the theme: without the pictures, which are in the package then, and without what nothing uses. The
    /// theme is as it is without those that stay here.
    pub(super) fn pictures_worn(
        &self,
        made: &mut Made,
        worn: &mut Value,
        name: &str,
        (folder, place): (&str, &str),
        all: Vec<(String, Vec<u8>)>,
    ) -> Vec<(String, Vec<u8>)> {
        let chosen = self.wanted.chosen.clone().unwrap_or_default();
        let whole = worn.clone();
        let every = |name: &str| match name.contains('{') {
            true => theme::every_name(&whole, name),
            false => vec![name.to_string()],
        };
        let mut names = BTreeSet::new();
        named(worn, &mut names);
        let filled: BTreeSet<String> = names
            .iter()
            .filter(|name| name.contains('{'))
            .flat_map(|name| every(name))
            .collect();
        let used = theme::drawings_used(worn);
        let effects = effects_of(worn, &all);
        let (mut unused, mut bytes) = (0, BTreeMap::new());
        let (mut new_names, mut gone) = (BTreeMap::new(), BTreeSet::new());
        let mut others = Vec::new();
        let all_there: BTreeSet<String> = all
            .iter()
            .filter_map(|(file, _)| file.strip_prefix(IMAGES))
            .map(str::to_string)
            .collect();
        for (file, own) in all {
            if let Some(stem) = file
                .strip_prefix("drawings/")
                .and_then(|file| file.strip_suffix(".svg"))
                && !drawing::known(stem)
                && !used.contains(stem)
            {
                unused += 1;
                continue;
            }
            let Some(picture) = file.strip_prefix(IMAGES) else {
                if file.ends_with(".svg") {
                    let text = String::from_utf8_lossy(&own);
                    written(&text).for_each(|text| made.reads(text, place));
                }
                others.push((file, own));
                continue;
            };
            let is_drawn = effects.iter().any(|effect| effect.draws(picture));
            if !is_drawn && !filled.contains(picture) && !names.contains(picture) {
                unused += 1;
                continue;
            }
            // An option or a script has its name in it, and nobody can say where.
            let keeps = is_drawn || filled.contains(picture);
            let ending = picture.rsplit('.').next().unwrap_or_default();
            let mut free = (new_names.len() + 1..).map(|n| format!("picture-{n}.{ending}"));
            // Neither what another has or had here, nor what another got.
            let is_free = |name: &String| {
                !names.contains(name)
                    && !filled.contains(name)
                    && !all_there.contains(name)
                    && !new_names.values().any(|given| given == name)
            };
            let neutral = free.find(is_free).unwrap_or_default();
            let new = if keeps { picture } else { neutral.as_str() };
            let clean = match self.why_not("images", new, &own) {
                Some(why) => Err(why.to_string()),
                None => match bare(&own) {
                    Ok((ending, bytes)) if is_called(picture, ending) => Ok(bytes),
                    Ok(_) => Err("File contents don't match the file type.".into()),
                    Err(why) => Err(why),
                },
            };
            let clean = match clean {
                Ok(clean) => clean,
                Err(why) => {
                    gone.insert(picture.to_string());
                    made.say(format!("The picture {picture}"), &why);
                    continue;
                }
            };
            let at = match keeps {
                true => format!("{place}, where it keeps its name {picture}"),
                false => place.to_string(),
            };
            let of = (Kind::Themes, name);
            let id = format!("{IMAGES}{picture}");
            let by = made.choices.picture(&chosen, of, &id, (new, &at));
            let Some(by) = by else {
                gone.insert(picture.to_string());
                continue;
            };
            if picture.ends_with(".svg") {
                let text = String::from_utf8_lossy(&clean);
                written(&text).for_each(|text| made.reads(text, place));
            }
            new_names.insert(picture.to_string(), new.to_string());
            bytes.insert(new.to_string(), (clean, by.trim().to_string()));
        }
        rename(worn, &new_names);
        stays(worn, &|name| {
            every(name).iter().all(|name| bytes.contains_key(name))
        });
        let dead = |effect: &&Effect| gone.iter().any(|picture| effect.draws(picture));
        let (dead, live): (Vec<_>, Vec<_>) = effects.iter().partition(dead);
        for effect in &dead {
            let own = worn
                .pointer_mut("/effects/own")
                .and_then(Value::as_array_mut);
            if let Some(all) = own {
                all.retain(|one| one["file"] != effect.file.as_str());
            }
            let why = "It draws a picture that was left out.";
            made.say(format!("The effect {}", effect.file), why);
        }
        others.retain(|(file, _)| {
            !dead
                .iter()
                .any(|own| *file == format!("effects/{}", own.file))
        });
        // Without a layer or an effect, another picture of it can be of no use any more.
        let mut names = BTreeSet::new();
        named(worn, &mut names);
        let names: BTreeSet<String> = names.iter().flat_map(|name| every(name)).collect();
        bytes
            .retain(|name, _| names.contains(name) || live.iter().any(|effect| effect.draws(name)));
        if !bytes.is_empty() {
            let why = "Stripped of camera metadata.";
            let line = format!("{} in {place}", count(bytes.len(), "picture"));
            made.inside.push(Line(line, Some(why.into())));
        }
        for (name, (bytes, by)) in bytes {
            // The checker wants to know of every theme whose its pictures are.
            let author = self.wanted.author.as_deref().unwrap_or(NOBODY);
            let by = if by.is_empty() { author } else { &by };
            made.all.credits.insert(format!("{IMAGES}{name}: {by}"));
            made.all
                .files
                .insert(format!("{folder}/{IMAGES}{name}"), bytes);
        }
        if unused > 0 {
            let line = format!("{} in the folder of {place}", count(unused, "picture"));
            made.say(line, "Nothing in the theme uses it.");
        }
        others
    }
}

fn effects_of(worn: &Value, all: &[(String, Vec<u8>)]) -> Vec<Effect> {
    let listed = worn.pointer("/effects/own").and_then(Value::as_array);
    let listed = listed.into_iter().flatten();
    let listed: Vec<&str> = listed.filter_map(|one| one["file"].as_str()).collect();
    // One whose name has an option in it can be any of them.
    let is_any = listed.iter().any(|file| file.contains('{'));
    let effect = |(file, bytes): &(String, Vec<u8>)| {
        let file = file.strip_prefix("effects/")?;
        (is_any || listed.contains(&file)).then(|| Effect {
            file: file.to_string(),
            code: String::from_utf8_lossy(bytes).into_owned(),
        })
    };
    all.iter().filter_map(effect).collect()
}

#[test]
fn an_effect_draws_what_it_names_and_whatever_nobody_can_tell() {
    let draws = |code: &str| {
        let (file, code) = ("a.js".into(), code.into());
        Effect { file, code }.draws("wall.png")
    };
    assert!(draws("g.image('wall.png', 0, 0)") && draws("const a = \"wall.png\""));
    assert!(draws("g.image(`${name}.png`)") && draws("g.image('wall-' + n)"));
    assert!(draws("g.image(name, 0)"));
    assert!(!draws(
        "g.image(\"other.png\", 0, 0); g.rect(0, 0, 1, 1) // no image"
    ));
    let svg = "<svg><!-- Emma's\n lamp --><title>Attic</title><path d='M0 0'/> </svg>";
    assert_eq!(written(svg).collect::<Vec<_>>(), ["Emma's lamp", "Attic"]);
}
