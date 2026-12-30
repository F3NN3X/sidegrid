//! Names of values: the catalog they are looked up in, how a close miss is found, and what a template holds.
use crate::foreign::{has_bound, is_bound, is_of_scene, is_personal};
use serde_json::Value;
use std::collections::BTreeMap;

/// A word longer than this is nothing anyone meant to be a typo of.
const LONGEST_WORD: usize = 64;

/// How far apart two words may be and still be taken for a typo.
pub fn nearest<'a>(word: &str, candidates: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    closest(word, candidates).map(|(_, c)| c)
}

/// The same, with how far apart they are.
pub fn closest<'a>(
    word: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Option<(usize, &'a str)> {
    let length = word.chars().count();
    if length > LONGEST_WORD {
        return None;
    }
    let allowed = 2.max(length / 4);
    candidates
        .into_iter()
        .map(|c| (distance(word, c), c))
        .filter(|(d, _)| *d <= allowed)
        .min_by_key(|(d, _)| *d)
}

fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (above + 1)
                .min(row[j] + 1)
                .min(diagonal + usize::from(ca != *cb));
            diagonal = above;
        }
    }
    row[b.len()]
}

/// A word as one part of a name, such as the key of a row: small letters and digits, and one dash for all that is between them. Empty when
/// it has none of those. As `safe` in names.ts (`tests/cases/parts.json`).
pub fn safe(word: &str) -> String {
    let word = word.to_lowercase();
    let parts = word.split(|c: char| !c.is_ascii_lowercase() && !c.is_ascii_digit());
    let parts: Vec<&str> = parts.filter(|part| !part.is_empty()).collect();
    parts.join("-")
}

/// `a, b and c` as the text of a fix.
pub fn list<'a>(words: impl IntoIterator<Item = &'a str>) -> String {
    let words: Vec<&str> = words.into_iter().collect();
    /// All icons and all widgets fit. A longer list, such as that of all values, is read in the guide.
    const SHOWN: usize = 100;
    let mut text = words
        .iter()
        .take(SHOWN)
        .copied()
        .collect::<Vec<_>>()
        .join(", ");
    if words.len() > SHOWN {
        let more = words.len() - SHOWN;
        text.push_str(&format!(" and {more} more: the guide has them all"));
    }
    text
}

/// What the plugin of a package is called among the sources. It has a space, so no name a person writes can reach it: a widget
/// reads the plugin's values as `this.` only.
pub const PLUGIN: &str = "the plugin";

/// A value or command found: the source it is from, the name it is declared under, and what it declares.
pub type Found<'a> = (&'a str, &'a str, &'a Value);

fn found<'a>((key, entry): (&'a String, &'a Entry)) -> Found<'a> {
    (entry.source.as_str(), key.as_str(), &entry.def)
}

/// What one source brings: where it is from, and what it declares.
struct Entry {
    source: String,
    def: Value,
}

/// The values or the commands, and which of their names have a `*` in them.
type Names<'a> = (&'a BTreeMap<String, Entry>, &'a [String]);

/// Every value and command Sidegrid itself brings, by name.
#[derive(Default)]
pub struct Catalog {
    values: BTreeMap<String, Entry>,
    commands: BTreeMap<String, Entry>,
    /// The values and the commands with a `*` in their names, in the same order. Every other name is only itself.
    open_values: Vec<String>,
    open_commands: Vec<String>,
    /// The sources that can be read for several places, such as weather.
    places: Vec<String>,
    /// What each source is called.
    titles: BTreeMap<String, String>,
}

impl Catalog {
    /// From the parsed `source.json` files, each with the name of its folder. A file without values adds nothing.
    pub fn from_sources<'a>(sources: impl IntoIterator<Item = (&'a str, &'a Value)>) -> Self {
        let mut catalog = Self::default();
        for (id, source) in sources {
            if let Some(title) = source.get("title").and_then(Value::as_str) {
                catalog.titles.insert(id.to_string(), title.to_string());
            }
            if source.get("places").is_some() {
                catalog.places.push(id.to_string());
            }
            for (key, into) in [
                ("values", &mut catalog.values),
                ("commands", &mut catalog.commands),
            ] {
                if let Some(found) = source.get(key).and_then(Value::as_object) {
                    into.extend(found.iter().map(|(k, v)| {
                        let entry = Entry {
                            source: id.to_string(),
                            def: v.clone(),
                        };
                        (k.clone(), entry)
                    }));
                }
            }
        }
        let open = |map: &BTreeMap<String, Entry>| {
            let open = map.keys().filter(|name| name.contains('*'));
            open.cloned().collect()
        };
        catalog.open_values = open(&catalog.values);
        catalog.open_commands = open(&catalog.commands);
        catalog
    }

    fn all_values(&self) -> Names<'_> {
        (&self.values, &self.open_values)
    }

    fn all_commands(&self) -> Names<'_> {
        (&self.commands, &self.open_commands)
    }

    /// A name with `*` for one part of it stands for any name that fits. `owner` limits it to one source. It comes with the
    /// name it is declared under.
    fn find_entry<'a>(
        (map, open): Names<'a>,
        name: &str,
        owner: Option<&str>,
    ) -> Option<(&'a String, &'a Entry)> {
        let owned = |name: &str| {
            let found = map.get_key_value(name);
            found.filter(|(_, e)| owner.is_none_or(|o| e.source == o))
        };
        owned(name).or_else(|| {
            let parts: Vec<&str> = name.split('.').collect();
            open.iter().find_map(|pattern| {
                let p: Vec<&str> = pattern.split('.').collect();
                let fits = p.len() == parts.len()
                    && p.iter().zip(&parts).all(|(a, b)| *a == "*" || a == b);
                fits.then(|| owned(pattern)).flatten()
            })
        })
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.values
            .iter()
            .filter(|(_, e)| e.source != PLUGIN)
            .map(|(k, _)| k.as_str())
    }

    /// What a value of a source is, by the name it is read as in that source.
    pub fn value_of(&self, name: &str, owner: Option<&str>) -> Option<Found<'_>> {
        Self::find_entry(self.all_values(), name, owner)
            .or_else(|| self.place(name, owner))
            .map(found)
    }

    /// With a place in the middle: weather.berlin.temp is weather.temp, read for Berlin. Any word will do for the place.
    fn place(&self, name: &str, owner: Option<&str>) -> Option<(&String, &Entry)> {
        let (source, rest) = name.split_once('.')?;
        let (_, tail) = rest.split_once('.')?;
        if !self.places.iter().any(|p| p == source) {
            return None;
        }
        Self::find_entry(
            self.all_values(),
            &format!("{source}.{tail}"),
            owner.or(Some(source)),
        )
    }

    /// The name without the place it is read for: weather.temp of weather.berlin.temp. None when it has none.
    pub(crate) fn without_place(&self, name: &str) -> Option<String> {
        if Self::find_entry(self.all_values(), name, None).is_some() {
            return None;
        }
        self.place(name, None)?;
        let (source, rest) = name.split_once('.')?;
        Some(format!("{source}.{}", rest.split_once('.')?.1))
    }

    /// The source that brings a command, and what it is.
    pub fn command_of(&self, name: &str) -> Option<Found<'_>> {
        Self::find_entry(self.all_commands(), name, None).map(found)
    }

    /// Whether a value of this name is declared by any source.
    pub fn knows(&self, name: &str) -> bool {
        self.value_of(name, None).is_some()
    }

    pub fn has_source(&self, id: &str) -> bool {
        self.values
            .values()
            .chain(self.commands.values())
            .any(|e| e.source == id)
    }
}

/// Where a name is looked up. Names with a scope in front each have their own place: `this.` is the values of the
/// widget's source, and `set.`, `my.`, `item.`, `up.` and `n` belong to the widget itself (see `widget`).
#[derive(Clone, Copy)]
pub struct Scope<'a> {
    catalog: &'a Catalog,
    source: Option<&'a str>,
    /// A package that can't be read now.
    absent: Option<&'a str>,
    /// Whether a value of the source is told by the `this.` it was read as, for who puts a connection in there.
    keeps_this: bool,
    /// It is for a file of a package, which can't have what is of the user's calls.
    is_foreign: bool,
    /// It is for the steps of a scene.
    is_scene: bool,
}

impl<'a> Scope<'a> {
    pub fn new(catalog: &'a Catalog) -> Self {
        Self {
            catalog,
            source: None,
            absent: None,
            keeps_this: false,
            is_foreign: false,
            is_scene: false,
        }
    }

    /// The same for the steps of a scene, which do more than a button.
    pub fn of_scene(self) -> Self {
        Self {
            is_scene: true,
            ..self
        }
    }

    /// The same, while this package can't be read: to name its plugin is no mistake then.
    pub fn without(self, package: &'a str) -> Self {
        Self {
            absent: Some(package),
            ..self
        }
    }

    /// The same, for the widgets and the screens of a package.
    pub fn of_package(self) -> Self {
        Self {
            is_foreign: true,
            ..self
        }
    }

    /// Whether this is the name of a value or a command that is there, and not for the file it stands in.
    pub fn is_kept_back(&self, name: &str) -> bool {
        // One item of a list by its key and then a field.
        let list = || {
            name.rsplitn(3, '.')
                .nth(2)
                .and_then(|list| self.entry(list))
        };
        let found = || self.entry(name).or_else(list);
        let found = || found().or_else(|| self.command_entry(name));
        self.is_foreign && found().is_some_and(|(_, declared, _)| is_personal(declared))
    }

    /// Whether this source is the plugin of the package that can't be read now.
    pub fn is_absent(&self, source: &str) -> bool {
        self.absent.is_some() && source.strip_prefix("pkg.") == self.absent
    }

    /// The same, for a widget that reads the values of this source as `this.`.
    pub fn with_source(&self, source: Option<&'a str>) -> Self {
        Self { source, ..*self }
    }

    /// The same, for a card with a connection of the source: what it reads as `this.` is noted as that.
    pub(crate) fn keeping_this(&self) -> Self {
        Self {
            keeps_this: true,
            ..*self
        }
    }

    /// Whether Sidegrid brings a source of this name.
    pub fn has_source(&self, id: &str) -> bool {
        self.catalog.has_source(id)
    }

    /// What `this.` stands for: weather.temp is this.temp for a widget whose source is weather. A source with values
    /// under other names has those as they are.
    fn own(names: Names<'a>, rest: &str, source: &str) -> Option<Found<'a>> {
        Catalog::find_entry(names, &format!("{source}.{rest}"), Some(source))
            .or_else(|| Catalog::find_entry(names, rest, Some(source)))
            .map(found)
    }

    /// What is known about the value, or none when there is no such value.
    pub fn resolve(&self, name: &str) -> Option<&'a Value> {
        self.entry(name).map(|(_, _, def)| def)
    }

    /// The same, with the source it is from and the name it is declared under.
    pub fn entry(&self, name: &str) -> Option<Found<'a>> {
        match first_of(name) {
            "this" => {
                let rest = name.strip_prefix("this.")?;
                let source = self.source?;
                Self::own(self.catalog.all_values(), rest, source)
                    .filter(|(_, declared, _)| !is_microphone(declared))
            }
            "set" | "my" | "item" | "up" | "n" | "pkg" | "pages" | "connections" => None,
            _ => self
                .catalog
                .value_of(name, None)
                .filter(|(_, declared, _)| !is_bound(declared)),
        }
    }

    /// The same without the source, for what stands on a card and not in the file of its widget. Only where that makes a difference.
    pub(crate) fn of_card(&self) -> Self {
        let source = self.source.filter(|source| !has_bound(Some(source)));
        Self { source, ..*self }
    }

    /// The command of a source, or none when there is no such command.
    pub fn command(&self, name: &str) -> Option<&'a Value> {
        self.command_entry(name).map(|(_, _, def)| def)
    }

    /// The same, with the source it is from and the name it is declared under.
    pub fn command_entry(&self, name: &str) -> Option<Found<'a>> {
        match name.split_once('.') {
            Some(("this", rest)) => self
                .source
                .and_then(|s| Self::own(self.catalog.all_commands(), rest, s))
                .filter(|(_, declared, _)| !is_of_scene(declared)),
            Some(("pkg", _)) => None,
            _ => Catalog::find_entry(self.catalog.all_commands(), name, None)
                .map(found)
                .filter(|(_, declared, _)| !is_bound(declared))
                .filter(|(_, declared, _)| self.is_scene || !is_of_scene(declared)),
        }
    }

    /// Whether a declared name fits one with `*` in it, as in `this.games.*` or `games.*.score`.
    pub fn declared(&self, pattern: &str) -> bool {
        !self.matching(pattern).is_empty()
    }

    /// Every declared value that fits a name with `*` in it.
    pub fn matching(&self, pattern: &str) -> Vec<Found<'a>> {
        let (owner, rest) = match pattern.split_once('.') {
            Some(("this", rest)) => (self.source, rest),
            _ => (None, pattern),
        };
        if pattern.starts_with("this.") && owner.is_none() {
            return Vec::new();
        }
        let parts: Vec<&str> = rest.split('.').collect();
        let front = rest.split('*').next().unwrap_or_default();
        self.catalog
            .values
            .iter()
            .filter(|(declared, entry)| {
                if (is_microphone(declared) && !is_microphone(pattern))
                    || (self.is_foreign && is_personal(declared))
                    || (owner.is_none() && is_bound(declared))
                {
                    return false;
                }
                let short = owner.and_then(|o| declared.strip_prefix(o)?.strip_prefix('.'));
                let short = short.unwrap_or(declared);
                // Most begin with something else, which is seen at once.
                if !short.starts_with(front) && !declared.contains('*') {
                    return false;
                }
                let d: Vec<&str> = short.split('.').collect();
                owner.map_or(entry.source != PLUGIN, |o| entry.source == o)
                    && d.len() == parts.len()
                    && d.iter().zip(&parts).all(|(d, p)| part_fits(p, d))
            })
            .map(found)
            .collect()
    }

    /// The name a value goes by outside the widget: what `this.` stands for is written out. None when there is no such value, or
    /// when only the package's plugin has it.
    pub(crate) fn real(&self, name: &str) -> Option<String> {
        let (source, key, _) = self.entry(name)?;
        if source == PLUGIN {
            return None;
        }
        let Some(rest) = name.strip_prefix("this.") else {
            return Some(name.to_string());
        };
        let full = format!("{source}.{rest}");
        let is_full = key.split('.').count() == full.split('.').count();
        Some(if is_full && key.starts_with(&format!("{source}.")) {
            if self.keeps_this {
                return Some(name.to_string());
            }
            full
        } else {
            rest.to_string()
        })
    }

    /// The same for a name with `*` in it: every way it can come out, each part as exact as either side has it. `matching`: what fits it.
    pub(crate) fn real_matching(&self, pattern: &str, matching: &[Found<'_>]) -> Vec<String> {
        let own = pattern.strip_prefix("this.");
        let mine = own.unwrap_or(pattern);
        let mine: Vec<&str> = mine.split('.').collect();
        let found = matching.iter();
        let found = found.filter(|(source, _, _)| *source != PLUGIN);
        let one = |(source, key, _): &Found<'_>| {
            let declared: Vec<&str> = key.split('.').collect();
            let front = declared.len() - mine.len();
            let parts = declared.iter().enumerate().map(|(i, part)| {
                let own = i.checked_sub(front).map(|i| mine[i]);
                match own.filter(|own| *part == "*" && !own.contains('*')) {
                    Some(own) => own,
                    None => part,
                }
            });
            let real = parts.collect::<Vec<_>>().join(".");
            let rest = real.strip_prefix(source).filter(|r| r.starts_with('.'));
            match rest.filter(|_| self.keeps_this && own.is_some()) {
                Some(rest) => format!("this{rest}"),
                None => real,
            }
        };
        found.map(one).collect()
    }

    pub fn nearest(&self, name: &str) -> Option<&'a str> {
        nearest(name, self.catalog.names())
    }

    pub fn names(&self) -> impl Iterator<Item = &'a str> {
        self.catalog.names()
    }

    /// Every name a widget with this source can read as `this.`, without the `this.`.
    pub fn this_names(&self) -> Vec<&'a str> {
        let Some(source) = self.source else {
            return Vec::new();
        };
        let values = &self.catalog.values;
        values
            .iter()
            .filter(|(k, e)| e.source == source && !is_microphone(k))
            .map(|(k, _)| {
                let short = k.strip_prefix(source).and_then(|r| r.strip_prefix('.'));
                short.unwrap_or(k)
            })
            .collect()
    }

    /// What a source is called, or its id when it has no title.
    pub fn source_title(&self, id: &str) -> String {
        self.catalog
            .titles
            .get(id)
            .cloned()
            .unwrap_or_else(|| id.to_string())
    }

    pub fn command_names(&self) -> impl Iterator<Item = &'a str> {
        self.catalog
            .commands
            .iter()
            .filter(|(_, e)| e.source != PLUGIN)
            .map(|(k, _)| k.as_str())
    }
}

/// What the sound of a microphone begins with. Such a name counts only where a file has it like that, before anything is filled in: what a
/// setting, a row or the memory makes of a name never stands for it. So whoever reads a file sees whether it can open a microphone.
pub const MICROPHONE: &str = "audio.microphone.";

pub fn is_microphone(name: &str) -> bool {
    name.starts_with(MICROPHONE)
}

/// Whether only a page can say what this is: a summary of the readings that are kept, or what its own display does. The server decides
/// by neither.
pub fn only_on_a_page(name: &str) -> bool {
    name.contains('@') || first_of(name) == "screen"
}

fn first_of(name: &str) -> &str {
    name.split('.').next().unwrap_or_default()
}

/// One part of a name of mine, which may hold a `*` for something filled in, against one that is declared.
fn part_fits(mine: &str, declared: &str) -> bool {
    declared == "*"
        || mine == declared
        || mine == "*"
        || mine
            .split_once('*')
            .is_some_and(|(a, b)| declared.starts_with(a) && declared.ends_with(b))
}

/// One thing in braces in a template.
#[derive(Debug, PartialEq, Eq)]
pub enum Slot {
    /// `{name}` or `{name:format}`.
    Value {
        name: String,
        format: Option<String>,
    },
    /// `{a of b}`.
    Of(String, String),
}

/// The slots of a template, or what is wrong with its braces.
pub fn slots(template: &str) -> Result<Vec<Slot>, String> {
    let mut found = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (i, c) in template.char_indices() {
        match c {
            '{' => {
                if depth == 0 {
                    start = i + 1;
                }
                depth += 1;
            }
            '}' => {
                depth = depth.checked_sub(1).ok_or("a } without a { before it")?;
                if depth == 0 {
                    found.push(slot(&template[start..i])?);
                }
            }
            _ => {}
        }
    }
    if depth > 0 {
        return Err("a { that is never closed".to_string());
    }
    Ok(found)
}

fn slot(inner: &str) -> Result<Slot, String> {
    let bad = || format!("{{{inner}}} is not {{name}}, {{name:format}} or {{a of b}}");
    if let Some((a, b)) = inner.split_once(" of ") {
        return if is_name(a) && is_name(b) {
            Ok(Slot::Of(a.into(), b.into()))
        } else {
            Err(bad())
        };
    }
    let (name, format) = match inner.split_once(':') {
        Some((n, f)) => (n, Some(f.to_string())),
        None => (inner, None),
    };
    if is_name(name) && format.as_deref() != Some("") {
        Ok(Slot::Value {
            name: name.into(),
            format,
        })
    } else {
        Err(bad())
    }
}

fn is_name(text: &str) -> bool {
    !text.is_empty() && !text.contains(char::is_whitespace)
}

/// Names a device in Windows, which no file or folder may be called.
const DEVICES: [&str; 6] = ["con", "prn", "aux", "nul", "conin$", "conout$"];

/// Small letters, digits and dashes, at most 48, not starting with a dash: the `Id` schema.
pub fn is_id(text: &str) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && text.len() <= 48
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// A name Windows gives a device, which no file or folder may be called.
pub fn device(segment: &str) -> bool {
    let numbered = |prefix: &str| {
        segment.strip_prefix(prefix).is_some_and(|n| {
            matches!(
                n.chars().collect::<Vec<_>>()[..],
                ['1'..='9' | '¹' | '²' | '³']
            )
        })
    };
    DEVICES.contains(&segment) || numbered("com") || numbered("lpt")
}

/// A name Sidegrid keeps for itself.
pub fn reserved(segment: &str) -> bool {
    matches!(segment, "sidegrid" | "mine" | "pkg")
}

/// Whether a folder with a name that ends like this looks like a file.
pub fn is_file_end(short: &str) -> bool {
    matches!(short, "json" | "sidegrid")
}

/// Whether a package can be called this: a publisher and a name, neither of them kept by Windows or by Sidegrid.
pub fn is_package(name: &str) -> bool {
    let fits = |part: &str| is_id(part) && !device(part) && !reserved(part);
    name.split_once('.')
        .is_some_and(|(publisher, short)| fits(publisher) && fits(short) && !is_file_end(short))
}

/// A letter as the one it can be taken for, in small letters. One that has several twins is always the same one of them.
fn plain_letter(c: char) -> char {
    let c = match u32::from(c) {
        // The wide letters, and the letters for formulas: the same alphabet again and again.
        n @ 0xff01..=0xff5e => char::from_u32(n - 0xfee0).unwrap_or(c),
        n @ 0x1d400..=0x1d6a3 => {
            let at = ((n - 0x1d400) % 52) as u8;
            char::from(if at < 26 { b'a' + at } else { b'a' + at - 26 })
        }
        _ => c,
    };
    match c.to_lowercase().next().unwrap_or(c) {
        'l' | '1' | '|' | '!' | 'í' | 'ì' | 'î' | 'ï' | 'ī' | 'ĩ' | 'ĭ' | 'į' | 'ǐ' | 'ı' | 'і'
        | 'ї' | 'ӏ' | 'ι' | 'ί' | 'ł' | 'ĺ' | 'ľ' | 'ļ' | 'ⅰ' | 'ⅼ' | 'ɩ' | 'ɪ' => {
            'i'
        }
        '5' | '$' | 'ś' | 'š' | 'ş' | 'ș' | 'ŝ' | 'ſ' | 'ѕ' | 'ꜱ' => 's',
        'đ' | 'ď' | 'ɗ' | 'ḍ' | 'ԁ' | 'ⅾ' | 'ð' => 'd',
        '3' | 'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' | 'е' | 'ё' | 'ѐ' | 'є' | 'ε'
        | 'έ' | '℮' | 'ҽ' => 'e',
        '9' | 'ğ' | 'ģ' | 'ġ' | 'ĝ' | 'ǧ' | 'ɡ' | 'ց' | 'ɢ' => 'g',
        'ř' | 'ŕ' | 'ŗ' | 'г' | 'ɾ' | 'ʀ' | 'ᴦ' => 'r',
        '7' | '+' | 'ť' | 'ţ' | 'ț' | 'ŧ' | 'т' | 'τ' => 't',
        'ħ' | 'ĥ' | 'һ' | 'н' | 'ʜ' => 'h',
        'м' | 'ⅿ' | 'ᴍ' => 'm',
        'ý' | 'ÿ' | 'ŷ' | 'у' | 'ү' | 'γ' | 'ʏ' => 'y',
        c => c,
    }
}

/// Whether a name says it is Sidegrid or Themely, in whatever letters, also with something before or after it.
pub fn is_ours(name: &str) -> bool {
    let plain = |text: &str| -> String {
        let letters = text.chars().map(plain_letter);
        // Two that look like one.
        let text: String = letters.filter(|c| c.is_alphanumeric()).collect();
        text.replace("rn", "m")
    };
    let name = plain(name);
    ["sidegrid", "themely"]
        .iter()
        .any(|ours| name.contains(&plain(ours)))
}

/// The first word of a value's name says where it comes from, and these are taken.
pub const SCOPES: [&str; 11] = [
    "this",
    "set",
    "my",
    "item",
    "up",
    "n",
    "pkg",
    "pages",
    "connections",
    "alert",
    "notice",
];
