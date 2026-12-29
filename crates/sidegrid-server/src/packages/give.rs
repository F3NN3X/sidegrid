//! What the user gives away: a page, a screen, a widget or a theme of theirs as a package, with everything of theirs it uses. What is only theirs
//! stays here, and they are told what that is before anything is saved.
mod alerts;
mod choose;
mod own;
mod pictures;
mod search;
mod theme;
mod worn;

pub use alerts::Which;
pub use choose::Chosen;
pub use search::{Search, cleaned};

use super::Not;
use super::sent::{self, Names};
use super::wrap::{Cover, Packed, Wrapped, errors, short, texts};
use crate::store::{Doc, Kind, Refused, Store, beside, disk};
use choose::Choices;
use pictures::Pictures;
use serde_json::{Value, json};
use sidegrid_formats::names::is_ours;
use sidegrid_formats::private::{
    Asks, Cleaner, Left, LeftOut, Own, Parts, Take, is_given, is_private_script, neutral_ids,
};
use sidegrid_formats::screen::part_folder;
use sidegrid_formats::{EXTENSION, Finding, Known, Level, Report};
use std::collections::{BTreeMap, BTreeSet};

/// Said of who made it when they don't want to say.
const NOBODY: &str = "Somebody";
/// A widget that can't be given is left out and all is made again, so often at most.
const MOST_TRIES: usize = 60;
/// So many places are named for one thing that is left out.
const MOST_PLACES: usize = 6;
/// So many things that are wrong are told.
const MOST_WRONG: usize = 50;
const OF_YOURS: &str =
    "Parts of it are called something that is yours, such as a place or an account.";
/// Said of a script that goes to everybody.
const READ_IT: &str = "Read its script yourself: Sidegrid doesn't list the texts in it.";
const GONE: &str = "It isn't there any more, or it can't be read.";

/// What is to be given away.
#[derive(Clone)]
pub struct Wanted {
    /// Of a screen only this page.
    pub page: Option<String>,
    /// `mine/desk`, or the name of any theme.
    pub name: String,
    /// A screen, a theme or a widget.
    pub kind: Kind,
    /// The alerts that go with a screen. None: none do.
    pub alerts: Option<Which>,
    pub title: Option<String>,
    pub author: Option<String>,
    /// It goes to everybody, with only what the user said yes to. None: nobody is asked.
    pub chosen: Option<Chosen>,
}

/// It is ready to be saved.
pub struct Given {
    pub file: String,
    pub bytes: Vec<u8>,
    /// As `WireExport` has it, without what to fetch it by.
    pub told: Value,
}

/// It can be sent, or saved.
pub struct Ready {
    pub id: String,
    pub bytes: Vec<u8>,
    /// What is in it and what was left out, each as `WireMay`.
    pub inside: Vec<Value>,
    pub left: Vec<Value>,
    /// What is still in it that looks like the user's own.
    pub own: Vec<Value>,
    /// The files in it, from its folder down.
    pub files: Vec<String>,
    pub manifest: Value,
    pub names: Names,
    pub report: Report,
    /// What the user can say yes to, and whether they did, each as `WireSendChoice`.
    pub choices: Vec<Value>,
    /// Every text in it that somebody typed, each as `WireMay`.
    pub texts: Vec<Value>,
    /// It isn't right without something that nobody said yes to. This is how it would be with all of that, and it can't be sent.
    pub waits: bool,
}

/// One line about something, and what is small under it.
pub struct Line(String, Option<String>);

struct Making<'a> {
    store: &'a Store,
    wanted: &'a Wanted,
    title: String,
    /// It is for Themely, so what is in it keeps its names. None: they are numbers.
    names: Option<Names>,
    own: Own,
    known: Vec<&'a Known>,
    /// What the shared files are called that somebody else gave the user, by the ids of their packages.
    shared: BTreeMap<String, String>,
    /// What the names of values are made of.
    parts: Parts,
    /// The widgets that stay here, by their whole names, and why.
    without: BTreeMap<String, String>,
    /// The themes whose changes can't be given with them, and why.
    unchanged: BTreeMap<String, String>,
}

/// What it comes to in one try.
#[derive(Default)]
struct Made {
    all: Wrapped,
    left: LeftOut,
    inside: Vec<Line>,
    /// What else is left out.
    more: Vec<Line>,
    /// By the theme it is and the font that all its text has.
    themes: BTreeMap<(String, Option<String>), String>,
    /// What the widgets are called in the package, by their whole names here: those say what the user calls them.
    widgets: BTreeMap<String, String>,
    /// What everything in it is called from now on.
    names: Names,
    choices: Choices,
    /// What somebody typed, and where.
    typed: BTreeMap<String, BTreeSet<String>>,
    /// The widgets that can't go, found on the way.
    without: BTreeMap<String, String>,
}

/// Something for others, simply to be given to them.
pub fn give(store: &Store, wanted: &Wanted, pc: &str) -> Result<Given, Not> {
    let ready = ready(store, wanted, None, pc)?;
    let title = ready.manifest["title"].as_str().unwrap_or_default();
    let file = format!("{}.{EXTENSION}", short(title, "shared"));
    let told = json!({
        "file": file, "id": ready.id, "title": title, "bytes": ready.bytes.len(),
        "inside": ready.inside, "left": ready.left,
    });
    Ok(Given {
        file,
        bytes: ready.bytes,
        told,
    })
}

/// Puts it together and checks it. `cover`: as what it goes to Themely.
pub fn ready(store: &Store, wanted: &Wanted, cover: Option<Cover>, pc: &str) -> Result<Ready, Not> {
    let mut left = BTreeSet::new();
    let mut whole = wanted.clone();
    loop {
        // What it is about can be what isn't said yes to, such as the touch of a widget with one button. That has to be asked about then.
        let mut asked = Choices::default();
        let made = tried(store, &whole, cover.clone(), pc, &mut asked);
        let more = asked.unsaid();
        let chosen = whole.chosen.as_mut();
        match (made, chosen.filter(|_| !more.is_empty())) {
            (Err(Not::Export(..)), Some(chosen)) => {
                chosen.extend(more.iter().map(|id| (id.clone(), String::new())));
                left.extend(more);
            }
            (made, _) => {
                let mut ready = made?;
                ready.waits = !left.is_empty();
                for one in &mut ready.choices {
                    if one["id"].as_str().is_some_and(|id| left.contains(id)) {
                        one["goes"] = false.into();
                    }
                }
                return Ok(ready);
            }
        }
    }
}

/// Puts it together with what was said yes to, and leaves what is asked about in `asked` when that is wrong.
fn tried(
    store: &Store,
    wanted: &Wanted,
    cover: Option<Cover>,
    pc: &str,
    asked: &mut Choices,
) -> Result<Ready, Not> {
    let (mine, installed) = store.within(|root| {
        (
            Known::read(&root.join("mine"), "mine"),
            Known::installed(root),
        )
    });
    let mut known = vec![Known::builtin(), &mine];
    known.extend(&installed);
    let parts = Parts::of(&known);
    let author = wanted
        .author
        .as_deref()
        .map(str::trim)
        .filter(|author| !author.is_empty());
    let author = author.unwrap_or(NOBODY);
    let packages = store.within(super::list::read)?.packages.into_iter();
    let shared = packages.filter(|(id, _)| id.starts_with("shared."));
    let mut making = Making {
        store,
        wanted,
        title: String::new(),
        names: cover.as_ref().map(|cover| cover.names.clone()),
        own: own::words(store, pc, &known, true)?,
        known,
        shared: shared.map(|(id, own)| (id, own.title)).collect(),
        parts,
        without: BTreeMap::new(),
        unchanged: BTreeMap::new(),
    };
    making.title = making.called(&own::words(store, pc, &making.known, false)?)?;
    for name in [&making.title, author] {
        if is_ours(name) {
            let say = format!(
                "“{name}” says it is Sidegrid's, so nobody could open it. Give it another name."
            );
            return Err(Not::Say(say));
        }
    }
    let cover = cover.unwrap_or_else(|| Cover::shared(&making.title, author));
    // A widget can stay here only because something in it wasn't said yes to, so that is asked about all the same.
    for _ in 0..MOST_TRIES {
        let mut made = making.made()?;
        if !made.without.is_empty() {
            making.without.extend(made.without);
            asked.append(&mut made.choices);
            continue;
        }
        let report = match made.all.pack(store, &cover)? {
            Ok(packed) => {
                made.choices.append(asked);
                return making.done(made, packed);
            }
            Err(report) => report,
        };
        asked.append(&mut made.choices);
        // Whatever is wrong with a widget is no reason to give nothing.
        let mut is_other = false;
        for (file, problem) in errors(&report) {
            let mut place = file.split('/');
            let (kind, id) = (
                place.next().unwrap_or_default(),
                place.next().unwrap_or_default(),
            );
            let widget = made.widgets.iter().find(|(_, own)| *own == id);
            if let Some((name, _)) = widget.filter(|_| kind == "widgets")
                && !making.without.contains_key(name)
            {
                let why = format!("It isn't right without what was left out: {problem}.");
                making.without.insert(name.clone(), why);
                is_other = true;
            }
            is_other |= kind == "themes" && making.without_changes(&made, id, problem);
        }
        if !is_other {
            return Err(refused(report));
        }
    }
    Err(Refused::Failed("it can't be put together".into()).into())
}

/// Why it can't be given as it is.
fn refused(report: Report) -> Not {
    let errors = report.findings.into_iter();
    let mut errors: Vec<Finding> = errors.filter(|f| f.level == Level::Error).collect();
    let more = errors.len().saturating_sub(MOST_WRONG);
    errors.truncate(MOST_WRONG);
    Not::Export(errors, more)
}

fn text<'a>(doc: &'a Value, key: &str) -> Option<&'a str> {
    doc[key].as_str().filter(|text| !text.trim().is_empty())
}

fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

/// Takes the cards of these widgets away, wherever they are.
fn take_away(doc: &mut Value, is_gone: &dyn Fn(&str) -> bool) {
    let stays = |one: &Value| !one["widget"].as_str().is_some_and(is_gone);
    for (list, inside) in [("pages", "cards"), ("pinned", "rail")] {
        let Some(all) = doc.get_mut(list).and_then(Value::as_array_mut) else {
            continue;
        };
        all.retain(stays);
        for one in all.iter_mut() {
            if let Some(inside) = one.get_mut(inside).and_then(Value::as_array_mut) {
                inside.retain(stays);
            }
        }
    }
}

impl Making<'_> {
    fn doc(&self, kind: Kind, id: &str) -> Result<Value, Not> {
        self.parsed(&Doc::new(kind, Some(id))?)
    }

    fn parsed(&self, doc: &Doc) -> Result<Value, Not> {
        let read = self.store.read(doc)?;
        let json = read
            .json
            .strip_prefix(b"\xef\xbb\xbf")
            .unwrap_or(&read.json);
        serde_json::from_slice(json).map_err(|_| Refused::Failed("it can't be read".into()).into())
    }

    fn theme(&self, name: &str) -> Option<&Value> {
        let (package, id) = name.split_once('/')?;
        let known = self.known.iter().find(|known| known.id == package)?;
        known.themes.get(id)
    }

    fn widget_of(&self, name: &str) -> Option<&Value> {
        let (package, id) = name.split_once('/')?;
        let known = self.known.iter().find(|known| known.id == package)?;
        known.widgets.get(id)
    }

    /// What the user calls a widget or a theme that goes with it, and from whom it is when it isn't theirs.
    fn part(&self, made: &mut Made, kind: &str, name: &str, title: &str) -> String {
        let Some(from) = self.shared.get(name.split('/').next().unwrap_or_default()) else {
            let whose = if kind == "widget" { "Your" } else { "The" };
            return format!("{whose} {kind} “{title}”");
        };
        // What somebody else called their file can have a word of the user's in it, and this is written in the new one.
        let is_private = self.own.find(from, false, &self.parts).is_some();
        made.all
            .from
            .extend((!is_private).then(|| from.to_string()));
        format!("The {kind} “{title}” from the shared file “{from}”")
    }

    fn own_id(&self) -> Result<&str, Not> {
        self.wanted.name.strip_prefix("mine/").ok_or(Not::Missing)
    }

    /// What it is called: as the user says, or as it is called here. `own`: the user sees it before it is saved, so what they call a
    /// connection or a display is no reason to call it something else.
    fn called(&self, own: &Own) -> Result<String, Not> {
        let said = self.wanted.title.as_deref().map(str::trim);
        if let Some(title) = said.filter(|title| !title.is_empty()) {
            return Ok(title.to_string());
        }
        let name = &self.wanted.name;
        let doc = match self.wanted.kind {
            Kind::Themes => self.theme(name).cloned().ok_or(Not::Missing)?,
            Kind::Widgets => self.widget_of(name).cloned().ok_or(Not::Missing)?,
            _ => self.doc(Kind::Screens, self.own_id()?)?,
        };
        let page = self.wanted.page.as_deref().and_then(|page| {
            let mut pages = doc["pages"].as_array()?.iter();
            pages.find(|own| own["id"] == page)
        });
        let title = page
            .and_then(|page| text(page, "title"))
            .or(text(&doc, "title"));
        // One that the user says is theirs to say.
        let title = title.filter(|title| own.find(title, false, &self.parts).is_none());
        Ok(title.unwrap_or("Untitled").to_string())
    }

    fn made(&self) -> Result<Made, Not> {
        let mut made = Made {
            names: self.names.clone().unwrap_or_default(),
            ..Made::default()
        };
        match self.wanted.kind {
            Kind::Themes => self.only_theme(&mut made)?,
            Kind::Widgets => self.only_widget(&mut made)?,
            _ => self.screen(&mut made)?,
        }
        // It is of the file here, and says nothing about the package.
        for doc in made.all.docs.values_mut().filter_map(Value::as_object_mut) {
            doc.remove("savedBy");
        }
        Ok(made)
    }

    /// What it is called in the package from now on, by its title. One with something of the user's in it isn't used, as it is left out of the
    /// title too, and later versions keep the name.
    fn wish(&self, title: &str, otherwise: &str) -> String {
        let is_private = self.own.find(title, false, &self.parts).is_some()
            || self.own.is_in_code(title, &self.parts);
        match is_private {
            true => otherwise.into(),
            false => short(title, otherwise),
        }
    }

    /// What everybody can see it is called, when that isn't a number.
    fn seen_as(&self, new: &str) -> Option<String> {
        let is_seen = self.names.is_some();
        is_seen.then(|| format!("Everybody sees it is called {new} in the file."))
    }

    /// Takes out of these what is only the user's, each by its format. What of it needs a yes is asked about, and every text in them is
    /// told. What was left out, and the names of parts that can't go.
    fn clean(
        &self,
        made: &mut Made,
        place: &str,
        mut take: Option<Take<'_>>,
        docs: &mut [(&str, &mut Value)],
    ) -> (LeftOut, BTreeSet<String>) {
        let chosen = self.wanted.chosen.as_ref();
        let mut ask = |what, named: (&str, &str), _: &str| {
            chosen.is_none_or(|chosen| made.choices.ask(chosen, what, named, place))
        };
        let has_files = take.is_some();
        let mut take_one = |name: &str| take.as_mut().and_then(|take| take(name));
        let mut cleaner = Cleaner::new(&self.own, &self.known, &self.parts);
        cleaner.take = has_files.then_some(&mut take_one);
        cleaner.asks = chosen.is_some().then(|| Asks {
            ask: &mut ask,
            texts: BTreeMap::new(),
        });
        for (title, doc) in docs {
            cleaner.clean(title, doc);
        }
        let texts = cleaner.asks.take().map(|asks| asks.texts);
        let found = (cleaner.left, cleaner.ids);
        for text in texts.into_iter().flatten().map(|(text, _)| text) {
            made.reads(text, place);
        }
        found
    }

    /// The widget by itself. One that somebody else gave the user is theirs to give.
    fn only_widget(&self, made: &mut Made) -> Result<(), Not> {
        self.own_id()?;
        let name = &self.wanted.name;
        let new = match &self.names {
            Some(_) => sent::name(
                &mut made.names.widgets,
                name,
                &self.wish(&self.title, "widget"),
            ),
            None => "widget-1".into(),
        };
        let done = self.widget(made, name, &new);
        done.map_err(|why| Not::Say(format!("Nothing was exported: {why}")))
    }

    /// Leaves only this page, and what is pinned to it.
    fn only(&self, made: &mut Made, doc: &mut Value, page: &str) -> Result<(), Not> {
        let pages = doc["pages"].as_array_mut().ok_or(Not::Missing)?;
        pages.retain(|own| own["id"] == page);
        if pages.is_empty() {
            return Err(Not::Missing);
        }
        // The page it belongs to stays behind.
        for own in pages.iter_mut().filter_map(Value::as_object_mut) {
            own.remove("under");
        }
        let is_on_it = |item: &Value| {
            let on = item["pages"].as_array();
            on.is_none_or(|on| on.iter().any(|own| own == page))
        };
        if let Some(pinned) = doc.get_mut("pinned").and_then(Value::as_array_mut) {
            pinned.retain(is_on_it);
            for item in pinned.iter_mut().filter_map(Value::as_object_mut) {
                item.remove("pages");
            }
        }
        // They say which of the pages is shown.
        let rules = doc.as_object_mut().and_then(|doc| doc.remove("rules"));
        if rules.is_some_and(|rules| rules != json!([])) {
            let why = "Page navigation excluded from single-page export.";
            made.say("Page rules".into(), why);
        }
        Ok(())
    }

    fn screen(&self, made: &mut Made) -> Result<(), Not> {
        let mut doc = self.doc(Kind::Screens, self.own_id()?)?;
        if let Some(only) = &self.wanted.page {
            self.only(made, &mut doc, only)?;
        }
        doc.as_object_mut().map(|doc| doc.remove("template"));
        texts(&mut doc, "", &mut |key, name| {
            let is_gone = key == "widget" && is_given(name) && self.widget_of(name).is_none();
            if is_gone && !self.without.contains_key(name.as_str()) {
                made.without.insert(name.clone(), GONE.into());
            }
        });
        take_away(&mut doc, &|widget| self.without.contains_key(widget));
        self.bring_alerts(made, &mut doc)?;
        neutral_ids(&mut doc, &self.own, &self.parts);
        let only = self.wanted.page.as_ref();
        let only = only.and_then(|_| Some(doc["pages"][0]["id"].as_str()?.to_string()));
        let font = self.fonts(made, &mut doc);

        let mut id = self.wish(&self.title, "screen");
        if self.names.is_some() {
            id = sent::name(&mut made.names.screens, &self.wanted.name, &id);
        }
        let folder = format!("screens/{id}");
        let new = format!("mine/{id}");
        let mut pictures = Pictures::new(self, (Kind::Screens, &self.wanted.name), &folder, 0);
        let mut take = |name: &str| pictures.take(name);
        let mut cleaner = Cleaner::new(&self.own, &self.known, &self.parts);
        cleaner.itself = (&self.wanted.name, &new);
        cleaner.only_page = only.as_deref();
        cleaner.take = Some(&mut take);
        let mut ask = |what, named: (&str, &str), at: &str| {
            let chosen = self.wanted.chosen.as_ref();
            chosen.is_none_or(|chosen| made.choices.ask(chosen, what, named, at))
        };
        cleaner.asks = self.wanted.chosen.is_some().then(|| Asks {
            ask: &mut ask,
            texts: BTreeMap::new(),
        });
        cleaner.clean("Screen", &mut doc);
        let left = std::mem::take(&mut cleaner.left);
        let typed = cleaner.asks.take().map(|asks| asks.texts);
        made.left = left;
        made.typed = typed.unwrap_or_default();
        doc["title"] = self.title.as_str().into();
        made.more.append(&mut pictures.left);
        made.choices.append(&mut pictures.choices);
        made.all.credits.append(&mut pictures.credits);
        if !pictures.files.is_empty() {
            let why = "Renamed and stripped of camera metadata.";
            let line = Line(
                format!("{} of yours", count(pictures.files.len(), "picture")),
                Some(why.into()),
            );
            made.inside.push(line);
        }
        made.all.files.append(&mut pictures.files);

        self.dress(made, &mut doc["theme"], font.as_deref());
        let pages = doc["pages"].as_array_mut();
        for page in pages.into_iter().flatten() {
            if let Some(theme) = page.get_mut("theme") {
                self.dress(made, theme, font.as_deref());
            }
        }
        let mut widgets = BTreeSet::new();
        let is_one = |key: &str, name: &str| key == "widget" && is_given(name);
        texts(&mut doc, "", &mut |key, name| {
            if is_one(key, name) {
                widgets.insert(name.clone());
            }
        });
        let numbered = widgets.into_iter().enumerate();
        made.widgets = numbered
            .map(|(at, name)| {
                let mut new = format!("widget-{}", at + 1);
                if self.names.is_some() {
                    let title = self.widget_of(&name).and_then(|doc| text(doc, "title"));
                    let wish = self.wish(title.unwrap_or("widget"), "widget");
                    new = sent::name(&mut made.names.widgets, &name, &wish);
                }
                (name, new)
            })
            .collect();
        texts(&mut doc, "", &mut |key, name| {
            if is_one(key, name) {
                *name = format!("mine/{}", made.widgets[name.as_str()]);
            }
        });
        for (name, new) in made.widgets.clone() {
            if let Err(why) = self.widget(made, &name, &new) {
                made.without.insert(name, why);
            }
        }
        let pages = doc["pages"].as_array().map_or(&[][..], Vec::as_slice);
        let cards = pages
            .iter()
            .filter_map(|page| page["cards"].as_array())
            .map(Vec::len)
            .sum();
        let what = if self.wanted.page.is_some() {
            "page"
        } else {
            "screen"
        };
        let line = match pages.len() {
            1 => format!(
                "The {what} “{}” with {}",
                self.title,
                count(cards, "widget")
            ),
            n => format!(
                "The {what} “{}”: {} with {}",
                self.title,
                count(n, "page"),
                count(cards, "widget")
            ),
        };
        made.inside.insert(0, Line(line, self.seen_as(&id)));
        self.tell_alerts(made, &mut doc, &new);
        made.all.docs.insert(format!("{folder}/screen.json"), doc);
        Ok(())
    }

    /// Takes the fonts of the user's own out: that of the screen, which goes with its theme, and the island's, which can't.
    fn fonts(&self, made: &mut Made, doc: &mut Value) -> Option<String> {
        let take = |value: Option<&mut Value>| {
            let font = value?.as_object_mut()?.remove("font")?;
            font.as_str().map(str::to_string)
        };
        let font = take(Some(&mut *doc));
        if let Some(own) = take(doc.get_mut("island"))
            && font.as_ref() != Some(&own)
        {
            made.say("Island font".into(), "Uses the theme font.");
        }
        font
    }

    /// Everything in the folder of one of the user's own, with its bytes.
    fn folder(&self, kind: Kind, name: &str) -> Result<Vec<(String, Vec<u8>)>, Refused> {
        self.store.within(|root| {
            let folder = part_folder(root, name, kind.word()).ok_or(Refused::Missing)?;
            let failed = |e: std::io::Error| disk::refused(&e);
            let all = beside(root, &folder, kind).map_err(failed)?.into_iter();
            let read = |own: crate::store::Beside| {
                let bytes = disk::read(root, &own.path).map_err(failed)?;
                Ok(bytes.map(|bytes| (own.name, bytes)))
            };
            all.filter_map(|own| read(own).transpose()).collect()
        })
    }

    /// The bytes of one file there.
    fn beside(&self, (kind, of): (Kind, &str), name: &str) -> Result<Vec<u8>, Refused> {
        self.store.within(|root| {
            let folder = part_folder(root, of, kind.word()).ok_or(Refused::Missing)?;
            let failed = |e: std::io::Error| disk::refused(&e);
            let all = beside(root, &folder, kind).map_err(failed)?;
            let own = all.into_iter().find(|own| own.name == name);
            let own = own.ok_or(Refused::Missing)?;
            disk::read(root, &own.path)
                .map_err(failed)?
                .ok_or(Refused::Missing)
        })
    }

    /// A widget of the user's own, with its script and its pictures. Or why it stays here.
    fn widget(&self, made: &mut Made, name: &str, new: &str) -> Result<(), String> {
        let mut doc = self.widget_of(name).cloned().ok_or(GONE)?;
        let mut title = text(&doc, "title").unwrap_or(name).to_string();
        let folder = format!("widgets/{new}");
        let had = made.all.files.values().map(Vec::len).sum();
        let mut pictures = Pictures::new(self, (Kind::Widgets, name), &folder, had);
        let place = format!("the widget “{title}”");
        pictures.at.clone_from(&place);
        let mut take = |name: &str| pictures.take(name);
        let docs = &mut [("Widget", &mut doc)];
        let (left, ids) = self.clean(made, &place, Some(&mut take), docs);
        if !ids.is_empty() {
            return Err(OF_YOURS.into());
        }
        for (what, _) in left {
            made.left.entry(what).or_default().insert(place.clone());
        }
        // What was left out is said of it as it is called here, whatever the user calls the file: another name is no other content.
        if self.wanted.kind == Kind::Widgets {
            title = self.title.clone();
            doc["title"] = title.as_str().into();
        }
        let has_script = doc.get("script").is_some();
        if has_script {
            let code = self.beside((Kind::Widgets, name), "view.js");
            let code = code.map_err(|_| "Its script can't be read.")?;
            let code = String::from_utf8(code).map_err(|_| "Its script can't be read.")?;
            if is_private_script(&code, &self.own, &self.parts) {
                return Err("Script may contain personal data, an address or a key.".into());
            }
            made.all
                .files
                .insert(format!("{folder}/view.js"), code.into_bytes());
        }
        made.more.append(&mut pictures.left);
        made.choices.append(&mut pictures.choices);
        made.all.credits.append(&mut pictures.credits);
        made.all.files.append(&mut pictures.files);
        made.all.docs.insert(format!("{folder}/widget.json"), doc);
        let script = if has_script { ", with its script" } else { "" };
        let line = format!("{}{script}", self.part(made, "widget", name, &title));
        let read = (has_script && self.wanted.chosen.is_some()).then_some(READ_IT);
        let more = together([self.seen_as(new).as_deref(), read]);
        made.inside.push(Line(line, more));
        Ok(())
    }

    fn done(&self, mut made: Made, packed: Packed) -> Result<Ready, Not> {
        if self.wanted.chosen.is_some() {
            self.is_all_theirs(&made)?;
        }
        for (widget, why) in &self.without {
            let doc = self.widget_of(widget);
            let title = doc.and_then(|doc| text(doc, "title")).unwrap_or(widget);
            let what = self.part(&mut Made::default(), "widget", widget, title);
            made.say(format!("{what}, and the cards with it"), why);
        }
        let list = self.store.within(super::list::read)?;
        for package in made.all.needs(self.store)?.keys() {
            let title = list.packages.get(package).map_or(package, |own| &own.title);
            let why = "The recipient must install this package separately.";
            made.say(format!("The package {title}"), why);
        }
        let of_left = made
            .left
            .iter()
            .map(|(what, places)| Line(say(*what).into(), where_(places)));
        let left: Vec<Line> = of_left.chain(made.more).collect();
        let lines = |all: &[Line]| -> Vec<Value> {
            let one = |Line(say, more): &Line| match more {
                Some(more) => json!({ "say": say, "more": more }),
                None => json!({ "say": say }),
            };
            all.iter().map(one).collect()
        };
        Ok(Ready {
            id: packed.id,
            bytes: packed.bytes,
            inside: lines(&made.inside),
            left: lines(&left),
            own: Vec::new(),
            files: made
                .all
                .docs
                .keys()
                .chain(made.all.files.keys())
                .cloned()
                .collect(),
            manifest: packed.manifest,
            names: made.names,
            report: packed.report,
            choices: made.choices.told(),
            texts: choose::lines(made.typed),
            waits: false,
        })
    }
}

/// These sentences in one text.
fn together<const N: usize>(all: [Option<&str>; N]) -> Option<String> {
    let all: Vec<&str> = all.into_iter().flatten().collect();
    (!all.is_empty()).then(|| all.join(" "))
}

impl Made {
    /// Tells a text that somebody typed, and where.
    fn reads(&mut self, text: String, place: &str) {
        self.typed.entry(text).or_default().insert(place.into());
    }

    fn say(&mut self, what: String, why: &str) {
        if !self.more.iter().any(|Line(other, _)| *other == what) {
            self.more.push(Line(what, Some(why.into())));
        }
    }
}

/// What was left out, in the user's words.
fn say(what: Left) -> &'static str {
    match what {
        Left::Connection => {
            "Connection selection. The recipient chooses a connection when opening."
        }
        Left::Address => "Addresses",
        Left::Key => "Possible access keys",
        Left::Path => "File paths",
        Left::Word => {
            "Texts with an account, a place, this PC, or your name of a connection, a display or a value in them"
        }
        Left::Name => "Custom value names",
        Left::Thing => "Local selections such as drives, channels or scenes",
        Left::Value => "PC-specific values",
        Left::Touch => "Touch actions for local devices",
        Left::Screen => "Touch actions that open other screens",
        Left::Page => "Touch actions that open other pages",
        Left::RailKey => "Rail buttons with excluded actions",
        Left::Rule => "Rules with excluded dependencies",
        Left::Alert => "Alerts with excluded dependencies",
        Left::Waits => {
            "Conditions of widgets that are shown only at times. These widgets are always shown."
        }
    }
}

fn where_(places: &BTreeSet<String>) -> Option<String> {
    let named: Vec<&str> = places
        .iter()
        .map(String::as_str)
        .filter(|place| !place.is_empty())
        .collect();
    if named.is_empty() {
        return None;
    }
    let more = named.len().saturating_sub(MOST_PLACES);
    let shown = named[..named.len() - more].join(", ");
    Some(if more > 0 {
        format!("On {shown} and {more} more.")
    } else {
        format!("On {shown}.")
    })
}
