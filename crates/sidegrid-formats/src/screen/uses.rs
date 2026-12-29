//! What a screen shows and does, for whoever may see that screen and nothing else: the values its cards name, the commands a touch on
//! it sends, and the files it is drawn with. What only the server reads, such as the conditions of its rules, is not in it.
use super::{Around, Scene, items, text};
use crate::finding::Sink;
use crate::foreign::{self, is_for_audience, may_read, may_send};
use crate::installed::{self, Use};
use crate::known::{Known, OWN, plugin_of};
use crate::limit;
use crate::names::{PLUGIN, Scope};
use crate::outside;
use crate::package::{embedded_catalog, embedded_known, embedded_screens, read_json};
use crate::used::{Follow, Given, Next, Sent, Used};
use crate::widget;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub struct Uses {
    /// The values, by name. A part that is only known while it runs is a `*`.
    pub values: BTreeSet<String>,
    /// Of a list, the rows that are shown, by their keys. A `*` is any of them.
    pub rows: BTreeSet<(String, String)>,
    /// Those of the values that are shown as they are, and not only a row of them.
    pub wholes: BTreeSet<String>,
    /// Whether any of them is one that is not for everyone.
    pub private: bool,
    pub commands: Vec<Sent>,
    /// The screens a touch can show instead of this one.
    pub screens: BTreeSet<String>,
    /// What is done after one of those is shown, on the same touch.
    pub follows: Vec<Follow>,
    /// The pictures it names, as they are written: `files/desk.webp` beside it, `mine/desk.webp` from the library.
    pub files: BTreeSet<String>,
    /// The pictures from the internet it names, as they are written. Nobody fetches any other.
    pub pictures: BTreeSet<String>,
    /// The fonts it names from the library.
    pub fonts: BTreeSet<String>,
}

/// A screen with everything it takes to draw it.
#[derive(Debug)]
pub struct Shown {
    pub screen: Value,
    pub uses: Uses,
    /// By name, as the screen names them.
    pub widgets: BTreeMap<String, Value>,
    pub themes: BTreeMap<String, Value>,
    /// The widgets and the themes it names that aren't there: their package isn't, or has them no more.
    pub gone: BTreeSet<String>,
    /// The packages of those that can't be used, and why. One that isn't here can be used and has it no more.
    pub lacks: BTreeMap<String, Use>,
}

/// Those of these packages that can't be used, and why. `owner`: the package whose screen needs them.
fn lacks<'a>(
    root: &Path,
    owner: Option<&str>,
    packages: impl Iterator<Item = &'a str>,
) -> BTreeMap<String, Use> {
    let packages: BTreeSet<_> = packages.filter(|package| package.contains('.')).collect();
    let found = packages.into_iter().map(|package| {
        let state = installed::state_for(root, owner, package);
        (package.to_string(), state)
    });
    found.filter(|(_, state)| *state != Use::Yes).collect()
}

/// Whether a screen or another part of a package can be shown. None: it isn't the part of a package that somebody installs.
pub fn package_of(root: &Path, name: &str) -> Option<(String, Use)> {
    let (package, _) = name.split_once('/').filter(|(p, _)| p.contains('.'))?;
    Some((package.to_string(), installed::state(root, package)))
}

/// Where a part of a package lies in a data folder. None for what comes with Sidegrid, and for what is no such name.
pub fn part_folder(root: &Path, name: &str, kind: &str) -> Option<PathBuf> {
    let (package, part) = name.split_once('/')?;
    let is_name = |name: &str| crate::names::is_id(name) && !crate::names::device(name);
    let folder = match package.split_once('.') {
        Some((publisher, short)) if is_name(publisher) && is_name(short) => {
            root.join("packages").join(package)
        }
        None if package == "mine" => root.join("mine"),
        _ => return None,
    };
    is_name(part).then(|| folder.join(kind).join(part))
}

/// The screen with this name, as the data folder has it now. None when there is none, or when it can't be read. That of a package uses
/// other packages only as they were when the user said yes to what it does with them.
pub fn screen(root: &Path, name: &str) -> Option<Shown> {
    let mut owner = None;
    let doc = match name.strip_prefix("sidegrid/") {
        Some(own) => embedded_screens().get(own).cloned()?,
        None => {
            let file = part_folder(root, name, "screens")?.join("screen.json");
            let (package, _) = name.split_once('/')?;
            if package != "mine" && installed::state(root, package) != Use::Yes {
                return None;
            }
            owner = Some(package).filter(|package| *package != "mine");
            read_json(&file, &mut Sink::new(""))?
        }
    };
    Some(shown_of(root, owner, doc))
}

/// The same for a screen of the user's own that has been read already.
pub fn shown(root: &Path, doc: Value) -> Shown {
    shown_of(root, None, doc)
}

fn shown_of(root: &Path, owner: Option<&str>, mut doc: Value) -> Shown {
    let mine = Known::read(&root.join("mine"), "mine");
    // Only those it names are looked at.
    let all = doc.to_string();
    let is_named =
        |id: &str| all.contains(&format!("{id}/")) || all.contains(&format!("pkg.{id}."));
    // And those that a widget of the user's own on it was made from.
    let own = mine.widgets.iter();
    let own = own.filter(|(id, _)| all.contains(&format!("mine/{id}")));
    let made_from: BTreeSet<_> = own.filter_map(|(_, widget)| plugin_of(widget)).collect();
    let can_use = |id: &str| installed::state_for(root, owner, id) == Use::Yes;
    let installed = Known::installed_of(root, |id| {
        (is_named(id) || made_from.contains(id)) && can_use(id)
    });
    // Those of a package can be made from a widget of another one too, which its user said yes to with that.
    let mut plugins = Agreed::new();
    for known in &installed {
        for from in known.widgets.values().filter_map(plugin_of) {
            let is_so = installed::state_for(root, Some(&known.id), from) == Use::Yes;
            if is_so && can_use(from) {
                plugins.insert((known.id.clone(), from.to_string()));
            }
        }
    }
    let is_there = |id: &str| installed.iter().any(|known| known.id == id);
    let more = Known::installed_of(root, |id| {
        !is_there(id) && plugins.iter().any(|(_, from)| from == id)
    });
    let mut packages = vec![&mine, embedded_known()];
    packages.extend(installed.iter().chain(&more));
    foreign::of_screen(owner.unwrap_or("mine"), &mut doc, &packages);
    let around = Around {
        packages,
        own: "mine",
        in_package: false,
        needs: None,
        is_all: owner.is_some(),
    };
    let pages = items(doc.get("pages")).iter();
    let pages = pages.map(|p| text(p, "id").to_string()).collect();
    let scene = Scene::new(&around, pages);
    let mut walk = Walk {
        scope: &Scope::new(embedded_catalog()),
        scene: &scene,
        is_listing: false,
        agreed: plugins,
        whose: owner.unwrap_or("mine"),
        used: Used::default(),
        widgets: BTreeMap::new(),
        themes: BTreeMap::new(),
        gone: BTreeSet::new(),
        unread: BTreeSet::new(),
        lent: BTreeSet::new(),
    };
    walk.screen(&doc);
    let mut uses = Uses {
        rows: walk.used.rows,
        wholes: walk.used.wholes,
        private: !walk.used.private.is_empty(),
        values: walk.used.names,
        commands: walk.used.sent,
        screens: walk.used.screens,
        follows: walk.used.follows,
        pictures: walk.used.pictures,
        ..Uses::default()
    };
    files(&doc, &mut uses);
    let (widgets, themes, gone) = (walk.widgets, walk.themes, walk.gone);
    // Only a widget of the user's own can name a picture of the user's library, and a theme none: its fonts and pictures are in its
    // own folder.
    let mine = widgets.iter().filter(|(name, _)| name.starts_with("mine/"));
    for (_, widget) in mine {
        let mut named = Uses::default();
        files(widget, &mut named);
        // What it has in `files/` is beside the widget, and not beside the screen.
        let of_library = named.files.into_iter().filter(|f| f.starts_with("mine/"));
        uses.files.extend(of_library);
    }
    if owner.is_some() {
        // The user's library is not for a package, whatever it names.
        uses.files.retain(|file| !file.starts_with("mine/"));
    }
    Shown {
        screen: doc,
        uses,
        widgets,
        themes,
        lacks: lacks(root, owner, {
            let of_gone = gone.iter().filter_map(|name| Some(name.split_once('/')?.0));
            of_gone.chain(walk.unread.iter().map(String::as_str))
        }),
        gone,
    }
}

/// Notes in `used` all that a display would be told and may do by a screen of a package, for what the user is asked: also what it does
/// with the widgets of Sidegrid and of other packages, and what is switched off, because the user can switch it on.
pub(super) fn reach(doc: &Value, scope: &Scope<'_>, around: &Around<'_>, used: &mut Used) {
    let mut doc = all_on(doc);
    foreign::of_screen(around.own, &mut doc, &around.packages);
    let pages = items(doc.get("pages")).iter();
    let pages = pages.map(|p| text(p, "id").to_string()).collect();
    let scene = Scene::new(around, pages);
    let mut walk = Walk {
        scope,
        scene: &scene,
        is_listing: true,
        agreed: Agreed::new(),
        whose: around.own,
        used: Used::default(),
        widgets: BTreeMap::new(),
        themes: BTreeMap::new(),
        gone: BTreeSet::new(),
        unread: BTreeSet::new(),
        lent: BTreeSet::new(),
    };
    walk.screen(&doc);
    used.lent.extend(walk.used.commands.keys().cloned());
    used.take_in(walk.used, |name| vec![name.to_string()]);
}

/// The screen with nothing in it switched off. A setting can be called "off" too, and stays as it is.
fn all_on(value: &Value) -> Value {
    match value {
        Value::Array(all) => all.iter().map(all_on).collect(),
        Value::Object(map) => {
            let kept = map.iter().filter(|(key, _)| *key != "off");
            let one = |(key, value): (&String, &Value)| {
                let value = if key == "settings" {
                    value.clone()
                } else {
                    all_on(value)
                };
                (key.clone(), value)
            };
            Value::Object(kept.map(one).collect())
        }
        other => other.clone(),
    }
}

/// Whether an action with just this stands in the card itself.
fn says(card: &Value, sent: &Sent) -> bool {
    let is_it = |with: &Map<String, Value>| {
        let mut all = sent.with.iter();
        with.len() == sent.with.len()
            && all.all(|(key, given)| match given {
                Given::This(wanted) => with.get(key) == Some(wanted),
                Given::Any => false,
            })
    };
    match card {
        Value::Array(all) => all.iter().any(|one| says(one, sent)),
        Value::Object(map) => {
            let with = map.get("with").and_then(Value::as_object);
            (map.contains_key("do") && with.is_some_and(is_it))
                || map.values().any(|one| says(one, sent))
        }
        _ => false,
    }
}

/// A card with nothing it is to do: only the settings that are a word, a number or a switch.
fn plain(card: &Value) -> Value {
    let settings = card.get("settings").and_then(Value::as_object);
    let settings = settings.into_iter().flatten();
    let settings = settings.filter(|(_, value)| !value.is_object() && !value.is_array());
    let settings: Map<_, _> = settings
        .map(|(id, value)| (id.clone(), value.clone()))
        .collect();
    serde_json::json!({ "settings": settings })
}

/// What the island reads for its next appointment.
const NEXT: [&str; 2] = ["calendar.next", "calendar.next.at"];

/// Which packages have widgets that read the plugin of another one, and of which.
type Agreed = BTreeSet<(String, String)>;

struct Walk<'a> {
    scope: &'a Scope<'a>,
    scene: &'a Scene<'a>,
    /// It is for what the user is asked about a package, and not for a display.
    is_listing: bool,
    agreed: Agreed,
    /// The package the screen is of, or `mine`.
    whose: &'a str,
    used: Used,
    widgets: BTreeMap<String, Value>,
    themes: BTreeMap<String, Value>,
    gone: BTreeSet<String>,
    /// The packages whose plugin a widget of the user's own reads, and that can't be read.
    unread: BTreeSet<String>,
    /// The values that a card may show and the screen by itself may not.
    lent: BTreeSet<String>,
}

/// Takes out every value that isn't kept, by its name.
fn hold_values(used: &mut Used, is_kept: impl Fn(&str) -> bool) {
    used.names.retain(|name| is_kept(name));
    used.wholes.retain(|name| is_kept(name));
    used.rows.retain(|(list, _)| is_kept(list));
    used.private.retain(|name, _| is_kept(name));
}

impl Walk<'_> {
    fn screen(&mut self, doc: &Value) {
        self.all_of(doc);
        let whose = self.whose;
        let is_kept = |sent: &Sent| sent.card.is_some() || may_send(whose, &sent.command);
        self.used.sent.retain(is_kept);
        self.hold(0, is_kept);
        let lent = std::mem::take(&mut self.lent);
        let is_kept = |name: &str| may_read(whose, name) || lent.contains(name);
        hold_values(&mut self.used, is_kept);
    }

    /// Does what a card needs, and takes in the values it may show: those of the user's calls only when a widget of Sidegrid or of the
    /// user shows them. On a screen of a package that widget shows what it does by itself, and nothing that is said to it there.
    fn values_of(&mut self, card: &Value, package: &str, work: impl FnOnce(&mut Self, &Value)) {
        let before = Used {
            names: std::mem::take(&mut self.used.names),
            wholes: std::mem::take(&mut self.used.wholes),
            rows: std::mem::take(&mut self.used.rows),
            private: std::mem::take(&mut self.used.private),
            ..Used::default()
        };
        work(self, card);
        let is_ok = |name: &str| may_read(self.whose, name) && may_read(package, name);
        if !self.used.names.iter().all(|name| is_ok(name)) {
            let mut own = Used::default();
            let id = text(card, "widget").split_once('/').map(|(_, id)| id);
            let known = self
                .scene
                .uses(package)
                .filter(|_| foreign::is_ours(package));
            if let Some(found) = known.zip(id).and_then(|(known, id)| known.widgets.get(id)) {
                let alone = serde_json::json!({});
                widget::uses(found, &alone, None, self.scope, self.scene, &mut own);
            }
            hold_values(&mut self.used, |name| {
                is_ok(name) || own.names.contains(name)
            });
            self.lent.extend(own.names);
        }
        self.used.names.extend(before.names);
        self.used.wholes.extend(before.wholes);
        self.used.rows.extend(before.rows);
        self.used.private.extend(before.private);
    }

    /// Of what still follows once another screen is there, from this one on, only what is kept.
    fn hold(&mut self, from: usize, is_kept: impl Fn(&Sent) -> bool) {
        for follow in &mut self.used.follows[from..] {
            follow.then.retain_mut(|next| match next {
                Next::Sent(all) => {
                    all.retain(&is_kept);
                    !all.is_empty()
                }
                Next::Screen(_) => true,
            });
        }
    }

    /// What a card sends is noted as of that card, and held to who made the card and who made its widget. What isn't theirs to send was
    /// taken out of their files before: this is for a way to write it that nobody thought of there.
    fn card(&mut self, card: &Value) {
        let (before, followed) = (self.used.sent.len(), self.used.follows.len());
        let name = text(card, "widget");
        let package = name.split('/').next().unwrap_or_default();
        self.values_of(card, package, Self::all_of_card);
        let sent = self.used.sent.split_off(before);
        let is_kept = |sent: &Sent| match (
            may_send(self.whose, &sent.command),
            may_send(package, &sent.command),
        ) {
            (true, true) => true,
            // What the user chose for the card.
            (true, false) => says(card, sent),
            // What the widget does without what the card says it is to do.
            (false, true) if is_for_audience(&sent.command) => false,
            (false, true) => self.widgets.get(name).is_some_and(|found| {
                let mut used = Used::default();
                widget::uses(found, &plain(card), None, self.scope, self.scene, &mut used);
                used.sent.contains(sent)
            }),
            (false, false) => false,
        };
        let mut sent: Vec<_> = sent.into_iter().filter(is_kept).collect();
        self.hold(followed, |one| sent.contains(one));
        let own = Some(text(card, "id").to_string());
        let then = self.used.follows[followed..].iter_mut();
        let then = then.flat_map(|follow| &mut follow.then);
        let then = then.filter_map(|next| match next {
            Next::Sent(all) => Some(all),
            Next::Screen(_) => None,
        });
        for one in then.flatten().chain(&mut sent) {
            one.card.clone_from(&own);
        }
        self.used.sent.extend(sent);
    }

    fn all_of(&mut self, doc: &Value) {
        self.theme(doc.get("theme"));
        self.pictures(doc, true);
        for page in items(doc.get("pages")) {
            self.theme(page.get("theme"));
            self.condition(page, "badge");
            for card in items(page.get("cards")) {
                self.card(card);
                self.condition(card, "when");
            }
        }
        for item in items(doc.get("pinned")).iter().filter(|p| is_shown(p)) {
            self.card(item);
            for item in items(item.get("rail")) {
                self.condition(item, "badge");
                self.touches(item);
                self.card(item);
            }
        }
        let Some(island) = doc.get("island").filter(|i| is_shown(i)) else {
            return;
        };
        for value in items(island.get("values")) {
            let (scope, scene, used) = (self.scope, self.scene, &mut self.used);
            let name = text(value, "value");
            widget::island_value(name, scope, scene, "", used, &mut Sink::new(""));
        }
        if items(island.get("idle")).iter().any(|what| what == "next") {
            NEXT.iter().for_each(|name| self.name(name));
        }
        for rule in items(island.get("rules")).iter().filter(|r| is_shown(r)) {
            self.touches(rule);
            if let Some(open) = rule.get("open") {
                let (scope, scene, used) = (self.scope, self.scene, &mut self.used);
                widget::element(open, scope, scene, "", used, &mut Sink::new(""));
            }
        }
    }

    fn all_of_card(&mut self, card: &Value) {
        let name = text(card, "widget");
        let Some((package, id)) = name.split_once('/').filter(|_| is_shown(card)) else {
            return;
        };
        if limit::is_over() {
            return;
        }
        let known = self.scene.uses(package);
        let found = known.and_then(|k| k.widgets.get(id));
        if self.is_listing {
            self.list(card, package, known, found);
            return;
        }
        let Some(found) = found else {
            self.gone.insert(name.to_string());
            return;
        };
        // Only what is the user's own reads the plugin of another package as its own, and what the user said yes to with that.
        let is_agreed = |from: &str| {
            package == "mine"
                || self
                    .agreed
                    .contains(&(package.to_string(), from.to_string()))
        };
        let plugin = plugin_of(found).filter(|from| is_agreed(from));
        let known = plugin.map_or(known, |id| self.scene.uses(id));
        if let Some(id) = plugin.filter(|_| known.is_none()) {
            self.unread.insert(id.to_string());
        }
        match known.filter(|known| known.plugin.is_some()) {
            Some(known) if plugin.is_some() => {
                let mut own = found.clone();
                own.as_object_mut().map(|own| own.remove("source"));
                self.of_plugin(card, known, &own);
            }
            Some(known) => self.of_plugin(card, known, found),
            None => self.of_source(card, found),
        }
        self.widgets.insert(name.to_string(), found.clone());
    }

    /// What a card shows and does with the source its widget reads: of the place the card names, and of no other.
    fn of_source(&mut self, card: &Value, found: &Value) {
        let source = text(found, "source");
        let is_named = |place: &&Value| !source.is_empty() && !place.is_null() && *place != "";
        let place = card.get("connection").filter(is_named);
        let Some(place) = place.map(|place| place.as_str().unwrap_or_default()) else {
            widget::uses(found, card, None, self.scope, self.scene, &mut self.used);
            return;
        };
        let mut used = Used::default();
        let scope = self.scope.keeping_this();
        widget::uses(found, card, None, &scope, self.scene, &mut used);
        self.used
            .take_in(used, |name| match name.strip_prefix("this.") {
                // What can't be a place is none, and the general one isn't on this card.
                Some(_) if !crate::names::is_id(place) => Vec::new(),
                Some(own) => vec![format!("{source}.{place}.{own}")],
                None => vec![name.to_string()],
            });
    }

    /// What a card shows and does with the plugin of its widget's package: with the connections the card names, and no other.
    fn of_plugin(&mut self, card: &Value, known: &Known, found: &Value) {
        let mut used = Used::default();
        let scope = Scope::new(known.shown());
        widget::uses(found, card, Some(OWN), &scope, self.scene, &mut used);
        let connections = connections(card);
        let named = |name: &str| {
            // The end of a scale is written as the widget would read it.
            let own = name.strip_prefix(OWN).and_then(|n| n.strip_prefix('.'));
            let Some(own) = own.or_else(|| name.strip_prefix("this.")) else {
                return vec![name.to_string()];
            };
            let one = |connection: &&str| format!("pkg.{}.{connection}.{own}", known.id);
            connections.iter().map(one).collect()
        };
        self.used.take_in(used, named);
    }

    /// What a card does, for the user to say yes to: with its settings, and all else it gives a widget that isn't the package's own.
    fn list(&mut self, card: &Value, package: &str, known: Option<&Known>, found: Option<&Value>) {
        let is_own = package == self.scene.around.own;
        if !is_own {
            let (scope, scene) = (self.scope, self.scene);
            widget::given(card, found.is_some(), scope, scene, &mut self.used);
        }
        let Some((known, found)) = known.zip(found) else {
            return;
        };
        let brings = known.plugin.is_some();
        // A widget can be made from that of another package, and does what that one's plugin does.
        let from = plugin_of(found).filter(|from| *from != known.id);
        let from = from.and_then(|id| match is_own {
            true => self.scene.uses(id),
            false => self.scene.behind(id),
        });
        let of_other = from.map(|known| Scope::new(known.whole()));
        if is_own {
            // Its own plugin is known here already, and what that does is listed from its own file. That of another package isn't.
            let scope = of_other.as_ref().unwrap_or(self.scope);
            let plugin = brings.then_some(PLUGIN);
            widget::uses(found, card, plugin, scope, self.scene, &mut self.used);
        } else {
            let source = known.source();
            let plugin = brings.then_some(source.as_str());
            let scope = of_other.unwrap_or_else(|| Scope::new(known.whole()));
            widget::uses(found, card, plugin, &scope, self.scene, &mut self.used);
        }
    }

    fn theme(&mut self, choice: Option<&Value>) {
        let name = choice.and_then(|c| c.as_str().or_else(|| c.get("use")?.as_str()));
        let Some((package, id)) = name.and_then(|name| name.split_once('/')) else {
            return;
        };
        let name = format!("{package}/{id}");
        match self.scene.uses(package).and_then(|k| k.themes.get(id)) {
            Some(theme) => _ = self.themes.insert(name, theme.clone()),
            None => _ = self.gone.insert(name),
        }
    }

    fn condition(&mut self, item: &Value, key: &str) {
        if let Some(when) = item.get(key).filter(|_| is_shown(item)) {
            let (scope, scene, used) = (self.scope, self.scene, &mut self.used);
            widget::condition(when, scope, scene, "", used, &mut Sink::new(""));
        }
    }

    fn touches(&mut self, item: &Value) {
        for action in ["tap", "hold"].iter().filter_map(|key| item.get(*key)) {
            let (scope, scene, used) = (self.scope, self.scene, &mut self.used);
            widget::action(action, scope, scene, "", used, &mut Sink::new(""));
        }
    }

    fn name(&mut self, name: &str) {
        let (scope, scene, used) = (self.scope, self.scene, &mut self.used);
        widget::value_name(name, scope, scene, "", used, &mut Sink::new(""));
    }

    /// The pictures from the internet, and the values that pictures and icons follow, wherever in the screen they are. What is switched off is not drawn.
    fn pictures(&mut self, value: &Value, is_set_here: bool) {
        match value {
            Value::Array(all) => all.iter().for_each(|v| self.pictures(v, is_set_here)),
            Value::Object(map) if is_shown(value) => {
                for (key, item) in map {
                    let follows = item.as_str().filter(|_| key == "picture" || key == "icon");
                    match follows {
                        Some(picture) => {
                            followed(picture).for_each(|name| self.name(name));
                            if is_set_here && outside::picture(picture).is_ok() {
                                self.used.pictures.insert(picture.to_string());
                            }
                        }
                        // What a card's settings hold is what its widget says it is: see `widget::uses`.
                        None => self.pictures(item, is_set_here && key != "settings"),
                    }
                }
            }
            _ => {}
        }
    }
}

/// The values that a picture follows, as in `{media.cover}.png`.
pub(super) fn followed(picture: &str) -> impl Iterator<Item = &str> {
    let parts = picture.split('{').skip(1);
    parts.filter_map(|part| Some(part.split_once('}')?.0))
}

/// The connections a card shows: those it names, or a `*` for all of them, also later ones. None when it names none.
fn connections(card: &Value) -> Vec<&str> {
    let one = card.get("connection").and_then(Value::as_str);
    let several = card.get("connections");
    if several.and_then(Value::as_str) == Some("all") {
        return vec!["*"];
    }
    let several = items(several).iter().filter_map(Value::as_str);
    one.into_iter()
        .chain(several)
        .filter(|id| crate::names::is_id(id))
        .collect()
}

fn is_shown(item: &Value) -> bool {
    item.get("off") != Some(&Value::Bool(true))
}

/// The files that are named anywhere in the screen, and the fonts.
fn files(value: &Value, uses: &mut Uses) {
    match value {
        Value::String(text) if text.starts_with("files/") || text.starts_with("mine/") => {
            uses.files.insert(text.clone());
        }
        Value::Array(all) => all.iter().for_each(|v| files(v, uses)),
        Value::Object(map) if is_shown(value) => {
            for (key, item) in map {
                match item.as_str().filter(|_| key == "font") {
                    Some(font) => _ = uses.fonts.insert(font.to_string()),
                    None => files(item, uses),
                }
            }
        }
        _ => {}
    }
}
