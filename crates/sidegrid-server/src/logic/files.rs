//! What the logic is made of, from the files: the displays, the alerts, and the screens that are shown, each with what it takes to
//! draw it and what a display that shows it may see. It is read when it was saved, and looked at now and then for a change by hand.
use super::countdowns::{self, Countdown};
use crate::displays::Displays;
use crate::displays::may::May;
use crate::store::{Doc, Kind, Refused, Store, disk};
use crate::themes;
use crate::values::Values;
use serde_json::{Map, Value, json};
use sidegrid_formats::installed::{self, INSTALLED, Use};
use sidegrid_formats::names::only_on_a_page;
use sidegrid_formats::screen::{self, Shown, package_of, part_folder};
use sidegrid_formats::signed::MARKET;
use sidegrid_formats::types::{Alerts, Condition, Island, Rule};
use sidegrid_formats::{Known, LARGEST_SCRIPT};
use sidegrid_logic::names_in;
use sidegrid_sources::Host;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

/// What a display shows that has no screen of its own, when the user has none either.
const STARTER: &str = "sidegrid/starter";

/// What the script of a widget is called.
pub const SCRIPT: &str = "view.js";

pub struct Page {
    pub id: String,
    pub title: String,
    pub island: bool,
}

pub struct Screen {
    pub name: String,
    /// Another one when anything of it is.
    pub version: String,
    pub shown: Shown,
    /// The script of each of its widgets that has one, by the widget's name. None when scripts are switched off.
    pub scripts: Option<BTreeMap<String, String>>,
    /// The version of each theme it wears.
    pub themes: BTreeMap<String, String>,
    /// What the user changed in its themes, by their names.
    pub changes: Map<String, Value>,
    pub may: Arc<May>,
    /// The connections and the commands on it, as `WireOwnScreen` has them.
    pub connections: Value,
    pub commands: Value,
    pub pages: Vec<Page>,
    pub rules: Vec<Rule>,
    pub island: Option<Island>,
    pub countdowns: Vec<Countdown>,
    /// The rules of its pages and its island that ask for what only a page knows. They are off.
    undecided: Vec<String>,
    stamps: Stamps,
}

impl Screen {
    /// When its own file was written, in milliseconds since 1970. None for one that comes with the app.
    pub fn saved_at(&self) -> Option<u64> {
        let own = self
            .stamps
            .iter()
            .find(|(file, _)| file.ends_with("screen.json"));
        let (written, _) = own.and_then(|(_, stamp)| stamp.as_ref())?;
        let since = written.duration_since(SystemTime::UNIX_EPOCH).ok()?;
        Some(since.as_millis() as u64)
    }
}

/// When each file was written and how large it is: another one is another file.
type Stamps = Vec<(PathBuf, Option<(SystemTime, u64)>)>;

fn stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let about = std::fs::metadata(path).ok()?;
    Some((about.modified().ok()?, about.len()))
}

fn stamps(root: &Path, name: &str, shown: &Shown) -> Stamps {
    let part = |name: &str, kind: &str| part_folder(root, name, kind);
    let pieces = root.join("mine/pieces");
    let mut files = vec![root.join("mine/widgets"), root.join("mine/themes")];
    // Any of them can be in a widget here: which ones are is no longer in it.
    let all = std::fs::read_dir(&pieces).into_iter().flatten().flatten();
    files.extend(all.map(|one| one.path().join("piece.json")));
    files.push(pieces);
    // What is gone now can be there again.
    files.extend([root.join(INSTALLED), root.join(MARKET)]);
    files.extend(part(name, "screens").map(|f| f.join("screen.json")));
    let widgets = shown.widgets.keys().filter_map(|n| part(n, "widgets"));
    files.extend(widgets.flat_map(|f| [f.join("widget.json"), f.join(SCRIPT)]));
    let themes = shown.themes.keys();
    files.extend(themes.clone().map(|n| changes_file(root, n)));
    // One of the user's own can be drawn differently without another theme.json.
    files.extend(themes.flat_map(|n| themes::files_of(root, n)));
    let with_stamp = files.into_iter().map(|file| {
        let stamp = stamp(&file);
        (file, stamp)
    });
    with_stamp.collect()
}

fn changes_file(root: &Path, theme: &str) -> PathBuf {
    root.join("mine/changes").join(format!("{theme}.json"))
}

/// The script of a widget. None that comes with Sidegrid has one.
pub fn script(root: &Path, widget: &str) -> Option<String> {
    script_in(root, &part_folder(root, widget, "widgets")?)
}

/// The same of a widget in this folder.
pub fn script_in(root: &Path, folder: &Path) -> Option<String> {
    let file = folder.join(SCRIPT);
    let is_large = std::fs::metadata(&file).ok()?.len() > LARGEST_SCRIPT;
    let bytes = disk::read(root, &file).ok()?.filter(|_| !is_large)?;
    String::from_utf8(bytes).ok()
}

/// The scripts of these widgets. One that isn't there or is no text is left out, and the page says so.
fn scripts(root: &Path, shown: &Shown) -> BTreeMap<String, String> {
    let with = shown.widgets.iter();
    let with = with.filter(|(_, widget)| widget["script"] == SCRIPT);
    let one = |(name, _): (&String, &Value)| Some((name.clone(), script(root, name)?));
    with.filter_map(one).collect()
}

fn text(value: &Value, key: &str) -> String {
    value[key].as_str().unwrap_or_default().to_string()
}

/// What a rule or an alert asks for that nothing can be decided by, as the log says it.
const ONLY_A_PAGE: &str = "something that only a page knows";
const ONLY_A_SCREEN: &str = "a countdown, which each screen has its own of";

/// Whether a condition asks for what only a page knows: the readings that are kept, or what its display does. Those are not looked up
/// here, so nothing can be decided by them.
pub(super) fn is_undecided(condition: &Condition) -> bool {
    names_in(condition).iter().any(|name| only_on_a_page(name))
}

/// Whether it asks for what a screen counts to: that is another on each display, and an alert is of none.
pub(super) fn counts_down(condition: &Condition) -> bool {
    let names = names_in(condition);
    names.iter().any(|name| name.starts_with(countdowns::FRONT))
}

/// Why these packages can't be used, as `WireOwnScreen` has it.
pub fn words(lacks: &BTreeMap<String, Use>) -> Value {
    let words = lacks
        .iter()
        .map(|(id, why)| (id.clone(), why.word().into()));
    Value::Object(words.collect())
}

/// Reads a screen with everything of it. None when there is none.
fn read(store: &Store, name: &str, values: &Values) -> Result<Option<Screen>, Refused> {
    let runs = values.may_run();
    let found = match name.strip_prefix("mine/") {
        Some(id) => {
            let doc = Doc::new(Kind::Screens, Some(id))?;
            let found = match store.read(&doc) {
                Err(Refused::Missing) => return Ok(None),
                found => found?,
            };
            let doc = serde_json::from_slice(&found.json)
                .map_err(|e| Refused::Unusable(e.to_string()))?;
            Some(store.within(|root| screen::shown(root, doc)))
        }
        None => store.within(|root| screen::screen(root, name)),
    };
    let Some(shown) = found else {
        return Ok(None);
    };
    let mut changes = Map::new();
    for theme in shown.themes.keys() {
        let doc = Doc::new(Kind::Changes, Some(theme))?;
        match store.read(&doc) {
            Ok(found) => {
                let found = serde_json::from_slice(&found.json).unwrap_or_default();
                changes.insert(theme.clone(), found);
            }
            Err(Refused::Missing | Refused::Broken(..) | Refused::OfLater(..)) => {}
            Err(why) => return Err(why),
        }
    }
    let doc = &shown.screen;
    // Another version of a package can have the same widget with another picture.
    let parts = shown.widgets.keys().chain(shown.themes.keys());
    let packages = parts.filter_map(|part| Some(part.split_once('/')?.0));
    let packages = store.within(|root| installed::folders(root, packages));
    let worn = shown.themes.keys();
    let worn = store.within(|root| {
        let one = |name: &String| (name.clone(), themes::version(root, name, runs));
        worn.map(one).collect::<BTreeMap<_, _>>()
    });
    let scripts = runs.then(|| store.within(|root| scripts(root, &shown)));
    let may = May::of(&shown, &changes);
    let (connections, commands) = (values.connections_on(&may), values.commands_on(&may));
    let all = json!([
        doc,
        shown.widgets,
        scripts,
        worn,
        changes,
        shown.gone,
        words(&shown.lacks),
        packages,
        values.units(),
        values.names_on(&may),
        connections,
        commands
    ]);
    let pages = doc["pages"].as_array().into_iter().flatten();
    let rules = doc["rules"].as_array().into_iter().flatten();
    let rules = rules.filter_map(|r| serde_json::from_value(r.clone()).ok());
    let mut rules: Vec<Rule> = rules.collect();
    let mut island: Option<Island> = serde_json::from_value(doc["island"].clone()).ok();
    let mut undecided = Vec::new();
    for rule in rules.iter_mut().filter(|r| is_undecided(&r.when)) {
        rule.off = Some(true);
        undecided.push(rule.id.to_string());
    }
    let of_island = island.iter_mut().flat_map(|island| &mut island.rules);
    for rule in of_island.filter(|r| is_undecided(&r.when)) {
        rule.off = Some(true);
        undecided.push(rule.id.to_string());
    }
    let one = |page: &Value| Page {
        id: text(page, "id"),
        title: text(page, "title"),
        island: page["island"] != false,
    };
    Ok(Some(Screen {
        name: name.to_string(),
        version: disk::version(all.to_string().as_bytes()),
        may: Arc::new(may),
        connections,
        commands,
        pages: pages.map(one).collect(),
        rules,
        island,
        countdowns: countdowns::of(&shown),
        undecided,
        stamps: stamps(store.root(), name, &shown),
        scripts,
        themes: worn,
        changes,
        shown,
    }))
}

/// What several fingers do on a display, whichever screen it shows.
pub struct Gestures {
    /// As the display has them.
    given: Value,
    /// Another one when anything of it is.
    pub version: String,
    pub may: May,
    /// As those of a screen.
    pub connections: Value,
    pub commands: Value,
}

impl Gestures {
    /// None when they do nothing.
    fn read(store: &Store, given: &Value, values: &Values) -> Option<Self> {
        let all = given.as_object().into_iter().flatten();
        let all = all.flat_map(|(_, ways)| ways.as_object().into_iter().flatten());
        let keys: Vec<Value> = all.map(|(_, action)| json!({ "tap": action })).collect();
        if keys.is_empty() {
            return None;
        }
        // Read as keys of a rail that the user made: those may do the same.
        let doc = json!({ "pages": [], "pinned": [{ "rail": keys }] });
        let shown = store.within(|root| screen::shown(root, doc));
        let may = May::of(&shown, &Map::new());
        let (connections, commands) = (values.connections_on(&may), values.commands_on(&may));
        let all = json!([connections, commands, may.values(), values.names_on(&may)]);
        Some(Self {
            given: given.clone(),
            version: disk::version(all.to_string().as_bytes()),
            may,
            connections,
            commands,
        })
    }
}

/// Everything the logic goes by, as it is in the files.
#[derive(Clone)]
pub struct Found {
    pub displays: Arc<Vec<Value>>,
    pub alerts: Arc<Alerts>,
    /// What a display without a choice of its own shows.
    pub usual: String,
    pub screens: HashMap<String, Arc<Screen>>,
    /// Of the displays that have any, by their ids.
    pub gestures: HashMap<String, Arc<Gestures>>,
    /// The screens that displays were given and that aren't there, with their package and whether that can be used. Only those of
    /// packages.
    pub gone: BTreeMap<String, (String, Use)>,
}

impl Found {
    /// Whether it is the very same.
    pub fn is(&self, other: &Self) -> bool {
        let same = |(name, screen): (&String, &Arc<Screen>)| {
            let own = other.screens.get(name);
            own.is_some_and(|own| Arc::ptr_eq(own, screen))
        };
        Arc::ptr_eq(&self.displays, &other.displays)
            && Arc::ptr_eq(&self.alerts, &other.alerts)
            && self.usual == other.usual
            && self.gone == other.gone
            && self.screens.len() == other.screens.len()
            && self.screens.iter().all(same)
            && self.gestures.len() == other.gestures.len()
            && self.gestures.iter().all(|(id, own)| {
                let other = other.gestures.get(id);
                other.is_some_and(|other| Arc::ptr_eq(own, other))
            })
    }
}

impl Default for Found {
    fn default() -> Self {
        let alerts = serde_json::from_value(json!({ "format": 1, "alerts": [] }));
        Self {
            displays: Arc::default(),
            alerts: Arc::new(alerts.expect("no alerts have their shape")),
            usual: STARTER.to_string(),
            screens: HashMap::new(),
            gestures: HashMap::new(),
            gone: BTreeMap::new(),
        }
    }
}

/// What a remote can choose from: the name and the title of every screen that can be shown, and the id and the title of every alert, as
/// somebody wrote them.
#[derive(Default, Clone, PartialEq)]
pub struct Choices {
    pub screens: Vec<Value>,
    pub tests: Vec<Value>,
}

#[derive(Clone)]
pub struct Files {
    store: Arc<Store>,
    values: Arc<Values>,
    displays: Arc<Displays>,
    alerts_version: Option<Option<String>>,
    /// The alerts that ask for what only a page knows. They are off.
    undecided: Vec<(String, &'static str)>,
    /// The alerts and rules it has said that of.
    said: BTreeSet<String>,
    /// The user's screens that can be shown, and those that come with Sidegrid and its packages.
    own: Vec<Value>,
    others: Vec<Value>,
    pub found: Found,
}

impl Files {
    pub fn new(store: Arc<Store>, values: Arc<Values>, displays: Arc<Displays>) -> Self {
        Self {
            store,
            values,
            displays,
            alerts_version: None,
            undecided: Vec::new(),
            said: BTreeSet::new(),
            own: Vec::new(),
            others: Vec::new(),
            found: Found::default(),
        }
    }

    /// Looks at the files. `more` are screens that are shown beside those the displays are given. `saved`: something was, so all of it
    /// is read. What can't be read now stays as it was.
    pub fn look(&mut self, more: &BTreeSet<String>, saved: bool) {
        self.displays.read();
        self.found.displays = self.displays.all();
        self.alerts();
        self.values.read_settings();
        self.list(saved);
        self.found.usual = self.usual().unwrap_or_else(|| self.fits());
        let own = self.found.displays.iter();
        let own = own.filter_map(|d| d["screen"].as_str().map(str::to_string));
        let go = self.found.alerts.alerts.iter();
        let go = go.filter_map(|a| Some(a.go.as_ref()?.screen.as_ref()?.to_string()));
        let mut names: BTreeSet<String> = own.chain(go).chain(more.iter().cloned()).collect();
        names.insert(self.found.usual.clone());
        let mut old = std::mem::take(&mut self.found.screens);
        for name in names {
            if let Some(screen) = self.screen(&name, old.remove(&name), saved) {
                self.found.screens.insert(name, screen);
            }
        }
        // The screen the settings say can be gone.
        for name in [self.fits(), STARTER.to_string()] {
            if self.found.screens.contains_key(&self.found.usual) {
                break;
            }
            if let Some(screen) = self.screen(&name, old.remove(&name), saved) {
                self.found.screens.insert(name.clone(), screen);
                self.found.usual = name;
            }
        }
        let own = self.found.displays.iter();
        let own = own.filter_map(|d| d["screen"].as_str());
        let gone = own.filter(|name| !self.found.screens.contains_key(*name));
        let gone = gone.filter_map(|name| {
            let package = self.store.within(|root| package_of(root, name))?;
            Some((name.to_string(), package))
        });
        self.found.gone = gone.collect();
        self.gestures(saved);
        self.say_undecided();
    }

    fn gestures(&mut self, saved: bool) {
        let mut old = std::mem::take(&mut self.found.gestures);
        let one = |display: &Value| {
            let (id, given) = (text(display, "id"), &display["gestures"]);
            let old = old.remove(&id).filter(|old| old.given == *given);
            let is_same =
                |old: &Arc<Gestures>| self.values.connections_on(&old.may) == old.connections;
            if let Some(old) = old.as_ref().filter(|old| !saved && is_same(old)) {
                return Some((id, Arc::clone(old)));
            }
            let new = Gestures::read(&self.store, given, &self.values)?;
            let old = old.filter(|old| old.version == new.version);
            Some((id, old.unwrap_or_else(|| Arc::new(new))))
        };
        self.found.gestures = self.found.displays.iter().filter_map(one).collect();
    }

    /// Looks which screens there are. Packages only come and go by the app, and that says so.
    fn list(&mut self, saved: bool) {
        let one = |name: String, title: &str| json!({ "name": name, "title": title });
        if let Ok(own) = self.store.list(Kind::Screens) {
            let own = own.iter();
            let own = own.filter_map(|s| Some(one(format!("mine/{}", s.id), s.title.as_ref()?)));
            self.own = own.collect();
        }
        if saved {
            let packages = self.store.within(Known::installed);
            let of = |front: &str, known: &Known| {
                let all = known.screens.iter();
                let all = all.map(|(id, doc)| one(format!("{front}/{id}"), &text(doc, "title")));
                all.collect::<Vec<_>>()
            };
            self.others = of("sidegrid", Known::builtin());
            let packages = packages.iter().flat_map(|known| of(&known.id, known));
            self.others.extend(packages);
        }
    }

    pub fn choices(&self) -> Choices {
        let alerts = self.found.alerts.alerts.iter();
        let tests = alerts.map(|a| json!({ "id": a.id.as_str(), "title": a.title.as_str() }));
        Choices {
            screens: self.own.iter().chain(&self.others).cloned().collect(),
            tests: tests.collect(),
        }
    }

    /// Says once of each rule that asks for what the server doesn't know that it never holds.
    fn say_undecided(&mut self) {
        let screens = self.found.screens.values();
        let of_one = |s: &Arc<Screen>| {
            let rules = s.undecided.iter();
            let rules = rules.map(|id| (format!("the rule \"{id}\" of {}", s.name), ONLY_A_PAGE));
            rules.collect::<Vec<_>>()
        };
        let mut all: Vec<_> = screens.flat_map(of_one).collect();
        let alerts = self.undecided.iter();
        all.extend(alerts.map(|(id, why)| (format!("the alert \"{id}\""), *why)));
        for (of, why) in all {
            let line = format!("{of} asks for {why}, so it never holds");
            if self.said.insert(line.clone()) {
                crate::log::say(&line);
            }
        }
    }

    fn screen(&self, name: &str, old: Option<Arc<Screen>>, saved: bool) -> Option<Arc<Screen>> {
        let is_same = |s: &Arc<Screen>| {
            // What another program holds can be free now, and no file says so.
            let waits = s.shown.lacks.values().any(|why| *why == Use::Later);
            let is_named = self.values.connections_on(&s.may) == s.connections;
            !waits && is_named && s.stamps.iter().all(|(file, was)| stamp(file) == *was)
        };
        if !saved && old.as_ref().is_some_and(is_same) {
            return old;
        }
        match read(&self.store, name, &self.values) {
            Ok(Some(new)) => match old {
                // The same with new stamps: nobody has to be told.
                Some(old) if old.version == new.version && old.stamps == new.stamps => Some(old),
                _ => Some(Arc::new(new)),
            },
            Ok(None) | Err(Refused::Name) => None,
            Err(_) => old,
        }
    }

    fn alerts(&mut self) {
        let doc = Doc::new(Kind::Alerts, None).expect("there is one");
        let Ok(found) = self.store.read(&doc) else {
            return;
        };
        if self.alerts_version.as_ref() == Some(&found.version) {
            return;
        }
        if let Ok(mut alerts) = serde_json::from_slice::<Alerts>(&found.json) {
            self.undecided.clear();
            for alert in &mut alerts.alerts {
                let mut asks = alert.when.iter().chain(&alert.until);
                let why = if asks.clone().any(is_undecided) {
                    ONLY_A_PAGE
                } else if asks.any(counts_down) {
                    ONLY_A_SCREEN
                } else {
                    continue;
                };
                alert.off = Some(true);
                self.undecided.push((alert.id.to_string(), why));
            }
            self.found.alerts = Arc::new(alerts);
            self.alerts_version = Some(found.version);
        }
    }

    /// The screen the settings say. None when they say "the one that fits".
    fn usual(&self) -> Option<String> {
        let chosen = self.values.setting("screen")?;
        let chosen = chosen.as_str().filter(|s| *s != "fit")?;
        Some(chosen.to_string())
    }

    /// The first the user has that can be shown.
    fn fits(&self) -> String {
        let first = self.own.first();
        first.map_or(STARTER.to_string(), |own| text(own, "name"))
    }
}
