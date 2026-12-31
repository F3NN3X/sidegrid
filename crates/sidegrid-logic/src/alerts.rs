//! Alerts: one machine for all of them. A level alert (`when`) starts after it has held for its `for` seconds, ends when `until` holds
//! (or `when` stops), and may come again `again` seconds after. A one-off (`when` with `changes`, a notification, a test) shows once.
//! One that was seen stays quiet until its `when` was over once, or until something else is wrong of the several values it is about. The
//! machine ends an alert when it is over or seen: how long a sign is shown is the stage's (`stage.rs`), so after its `seconds` an alert
//! stays in the list of what is wrong now, with its highlight, until it is over. A one-off, which is never over, leaves the list 60 seconds
//! after its `seconds`.
use crate::cause::{self, Cause, Said, plain};
use crate::condition::{holds, names_in, reads_changes};
use crate::text::{self, Text};
use crate::values::{Seen, Values, known};
use serde::Serialize;
use sidegrid_formats::types::{
    Alert, AlertHighlight, AlertLook, Alerts, Condition, NoticeFilter, Severity,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// How many alerts the history keeps, and how many beside them that were only tried out: those never push out a real one.
const HISTORY: usize = 200;
const TESTS: usize = 10;
/// Seconds an alert stays when nothing says.
const SECONDS: f64 = 8.0;
/// Milliseconds a one-off stays in the list after its seconds, whether a display showed it or not.
const LINGER: u64 = 60_000;
/// Milliseconds an alert without `until` waits for a value that is not known any more, before it is over.
pub const UNKNOWN: u64 = 60_000;
/// Milliseconds a one-off that a stage has not finished with is kept, after its time, whatever the stage says.
const WAITED: u64 = 600_000;
/// Milliseconds between two changes of what an open alert says, at least.
const FOLLOWS: u64 = 1000;

/// The clock of one call. `now` is milliseconds on a steady clock that never goes back, whatever happens to the PC's clock (the caller
/// gives it; it is also what the history is written in). `minute` is the local time of day, in minutes since midnight (0 to 1439), for
/// quiet hours: it follows the PC's clock, so it jumps with the clock change.
#[derive(Debug, Clone, Copy)]
pub struct Clock {
    pub now: u64,
    pub minute: u32,
}

impl Clock {
    pub fn new(now: u64, minute: u32) -> Self {
        Self {
            now,
            minute: minute % 1440,
        }
    }
}

/// A Windows notification.
#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    pub app: String,
    pub title: String,
    pub text: String,
}

/// How it is shown, with the usual look filled in where the alert says nothing.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Look {
    pub style: String,
    pub at: String,
    pub behind: String,
    pub size: String,
    /// Seconds until it leaves by itself. 0: until somebody has seen it.
    pub seconds: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Highlight {
    None,
    /// The cards that show these values.
    Auto(Vec<String>),
    /// These cards.
    Cards(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Go {
    pub page: String,
    pub screen: Option<String>,
    pub back: bool,
}

/// An alert that is open and to be shown.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Shown {
    /// This time of the alert: its id and a number.
    pub id: String,
    pub alert: String,
    pub title: String,
    pub severity: Severity,
    /// What stands under its title. While it is open it follows what is wrong, and the numbers of that.
    pub text: Text,
    /// The same for the island, where its title isn't.
    pub brief: Text,
    /// The icon of what it is about, when that has one.
    pub icon: Option<String>,
    /// What is wrong without any number, when it is about several values and says itself which.
    pub names: Option<String>,
    /// The values that something is wrong with.
    pub causes: Vec<String>,
    pub look: Look,
    pub highlight: Highlight,
    pub go: Option<Go>,
    /// Only on these screens. Empty: on all.
    pub screens: Vec<String>,
    pub started: u64,
    /// When it leaves the list by itself: a one-off, 60 s after its `look.seconds` (none when they are 0). A level alert has none: it
    /// is over, or seen.
    pub expires: Option<u64>,
    pub test: bool,
    /// How many of its kind it stands for: those of this alert, and of the same program when it is a notification, that came while the
    /// one before was still open.
    pub count: u32,
}

/// Why an alert would be quiet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Quiet {
    Hours,
    Muted,
}

/// How an alert stands now.
#[derive(Debug, Clone, PartialEq)]
pub struct Stand {
    pub alert: String,
    /// Since when its `when` holds.
    pub since: Option<u64>,
    /// It holds, and comes then.
    pub waits: Option<u64>,
    /// It is open: shown, quiet or seen.
    pub on: bool,
    pub seen: bool,
    /// It would be quiet if it came now.
    pub quiet: Option<Quiet>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum End {
    /// Its condition is over.
    Over,
    /// A one-off stayed in the list as long as it does.
    Expired,
    /// A value it needs wasn't known for 60 s.
    Unknown,
    /// A test, or the same alert again, took its place.
    Replaced,
    /// Muted.
    Quiet,
    /// The alert, or all alerts, were switched off.
    Off,
    /// The alert is not in the file any more.
    Removed,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Began(Shown),
    /// Its look, its page or its highlight differs after the file was saved.
    Changed(Shown),
    Ended {
        id: String,
        alert: String,
        why: End,
    },
    Seen {
        id: String,
        alert: String,
    },
}

/// One line of the history.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    pub id: String,
    pub alert: String,
    pub title: String,
    pub severity: Severity,
    /// What it said when it began.
    pub text: Text,
    pub names: Option<String>,
    pub started: u64,
    pub ended: Option<u64>,
    pub seen: Option<u64>,
    /// How it ended; none when it was seen, or has not.
    pub why: Option<End>,
    /// It came in quiet hours or while muted: only here.
    pub quiet: bool,
    pub test: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Out {
    pub events: Vec<Event>,
    /// When to be asked again, in milliseconds. None: when a value changes.
    pub next: Option<u64>,
}

#[derive(Debug, Default)]
struct Run {
    level: bool,
    since: Option<u64>,
    /// The time of the alert that is open: shown, or quiet.
    instance: Option<String>,
    /// Seen: no new one until its `when` was over once.
    spent: bool,
    /// Since when a value its `when` needs isn't known, while it is open.
    unknown_since: Option<u64>,
    last_end: Option<u64>,
    /// When it may start, as the last look saw it.
    ready: Option<u64>,
    /// What is wrong, as long as it is open: the last that was, while only its `until` keeps it open.
    causes: Vec<Cause>,
    /// All that was wrong since this time of the alert began.
    had: BTreeSet<String>,
    /// The same of each time that somebody has seen since it was over: none of these brings it again.
    met: BTreeSet<String>,
    seen_at: u64,
    /// What else is wrong since, and since when.
    fresh: BTreeMap<String, u64>,
    /// When what it says was made last, and when it is made again because something is another one by now.
    said: u64,
    says: Option<u64>,
}

pub struct Machine {
    config: Arc<Alerts>,
    runs: BTreeMap<String, Run>,
    showing: Vec<Shown>,
    /// Level alerts that began in quiet hours or while muted, and still hold: shown when those end.
    hidden: Vec<Shown>,
    /// The notification an open alert shows.
    notices: BTreeMap<String, Notice>,
    history: Vec<Row>,
    seq: u64,
    last: Seen,
    muted_until: Option<u64>,
    /// The alerts that the stages have not finished (`Machine::waiting`).
    waiting: BTreeSet<String>,
    /// The clock of the last call.
    clock: Clock,
}

fn rank(severity: Severity) -> u8 {
    match severity.to_string().as_str() {
        "info" => 0,
        "warning" => 1,
        _ => 2,
    }
}

fn minutes(time: &str) -> Option<u32> {
    let (hours, minutes) = time.split_once(':')?;
    Some(hours.parse::<u32>().ok()? * 60 + minutes.parse::<u32>().ok()?)
}

fn pick<T>(
    own: Option<&AlertLook>,
    usual: Option<&AlertLook>,
    get: impl Fn(&AlertLook) -> Option<T>,
    default: T,
) -> T {
    own.and_then(&get)
        .or_else(|| usual.and_then(&get))
        .unwrap_or(default)
}

fn look_of(config: &Alerts, alert: &Alert) -> Look {
    let (own, usual) = (alert.look.as_ref(), config.look.as_ref());
    Look {
        style: pick(
            own,
            usual,
            |l| l.style.map(|v| v.to_string()),
            "auto".into(),
        ),
        at: pick(own, usual, |l| l.at.map(|v| v.to_string()), "t".into()),
        behind: pick(
            own,
            usual,
            |l| l.behind.map(|v| v.to_string()),
            "nothing".into(),
        ),
        size: pick(own, usual, |l| l.size.map(|v| v.to_string()), "M".into()),
        seconds: pick(own, usual, |l| l.seconds, SECONDS),
    }
}

fn highlight_of(alert: &Alert) -> Highlight {
    match &alert.highlight {
        None => Highlight::None,
        Some(AlertHighlight::Variant0(_)) => {
            Highlight::Auto(alert.when.as_ref().map(names_in).unwrap_or_default())
        }
        Some(AlertHighlight::Variant1(cards)) => {
            Highlight::Cards(cards.iter().map(|id| id.to_string()).collect())
        }
    }
}

fn go_of(alert: &Alert) -> Option<Go> {
    alert.go.as_ref().map(|go| Go {
        page: go.page.to_string(),
        screen: go.screen.as_ref().map(|screen| screen.to_string()),
        back: go.back == Some(true),
    })
}

/// A level alert: one that holds, as against a one-off.
fn is_level(alert: &Alert) -> bool {
    alert.when.as_ref().is_some_and(|when| !reads_changes(when))
}

fn seconds_ms(seconds: Option<f64>) -> u64 {
    (seconds.unwrap_or(0.0).max(0.0) * 1000.0) as u64
}

fn passes(filter: &NoticeFilter, notice: &Notice) -> bool {
    let app = notice.app.to_lowercase();
    let listed = |apps: &[&str]| apps.iter().any(|known| known.to_lowercase() == app);
    let apps: Vec<&str> = filter.apps.iter().map(|app| app.as_str()).collect();
    let without: Vec<&str> = filter.without.iter().map(|app| app.as_str()).collect();
    if (!apps.is_empty() && !listed(&apps)) || listed(&without) {
        return false;
    }
    filter.has.as_ref().is_none_or(|has| {
        format!("{} {}", notice.title, notice.text)
            .to_lowercase()
            .contains(&has.to_lowercase())
    })
}

/// Leaves of a history, the newest first, as many as it keeps.
pub fn trim<T>(rows: &mut Vec<T>, is_test: impl Fn(&T) -> bool) {
    let (mut tests, mut real) = (0, 0);
    rows.retain(|row| {
        let (count, most) = if is_test(row) {
            (&mut tests, TESTS)
        } else {
            (&mut real, HISTORY)
        };
        *count += 1;
        *count <= most
    });
}

impl Machine {
    pub fn new(config: Alerts) -> Self {
        Self {
            config: Arc::new(config),
            runs: BTreeMap::new(),
            showing: Vec::new(),
            hidden: Vec::new(),
            notices: BTreeMap::new(),
            history: Vec::new(),
            seq: 0,
            last: Seen::default(),
            muted_until: None,
            waiting: BTreeSet::new(),
            clock: Clock::new(0, 0),
        }
    }

    /// The alerts that are open and not quiet: what is wrong now, in the order they began. Which of them a display shows, and for how
    /// long, is the stage's.
    pub fn showing(&self) -> &[Shown] {
        &self.showing
    }

    /// The ids of everything that is open, also what is quiet: what a stage keeps its knowledge of.
    pub fn open(&self) -> Vec<String> {
        self.showing
            .iter()
            .chain(&self.hidden)
            .map(|shown| shown.id.clone())
            .collect()
    }

    /// What the stages have not finished: the caller hands the `Stage::waiting()` of every display here before each look. A one-off
    /// that is waiting its turn on a display is not dropped from the list when its time is over, for 10 minutes at most after that,
    /// whatever a stage says.
    pub fn waiting(&mut self, ids: impl IntoIterator<Item = String>) {
        self.waiting = ids.into_iter().collect();
    }

    /// When a one-off leaves the list: its time, or 10 minutes after it while a stage has not finished with it.
    fn leaves(&self, shown: &Shown, now: u64) -> Option<u64> {
        let at = shown.expires?;
        Some(if at <= now && self.waiting.contains(&shown.id) {
            at + WAITED
        } else {
            at
        })
    }

    /// The last 200 and the last 10 tests, the newest first.
    pub fn history(&self) -> &[Row] {
        &self.history
    }

    /// The names the alerts read, for asking again only when one of them changed.
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for alert in self
            .config
            .alerts
            .iter()
            .filter(|alert| alert.off != Some(true))
        {
            for condition in [&alert.when, &alert.until].into_iter().flatten() {
                for name in names_in(condition) {
                    if !names.contains(&name) {
                        names.push(name);
                    }
                }
            }
        }
        names
    }

    fn muted(&self, now: u64) -> bool {
        self.muted_until.is_some_and(|until| until > now)
    }

    /// How each alert stands, in the order of the file.
    pub fn stands(&self, clock: Clock) -> Vec<Stand> {
        let none = Run::default();
        let one = |alert: &Alert| {
            let run = self.runs.get(alert.id.as_str()).unwrap_or(&none);
            let on = run.instance.is_some();
            Stand {
                alert: alert.id.to_string(),
                since: run.since,
                waits: run.ready.filter(|at| !on && *at > clock.now),
                on,
                seen: on && run.spent,
                quiet: self.quiet(alert.severity, clock),
            }
        };
        self.config.alerts.iter().map(one).collect()
    }

    /// Whether the hours, or the mute, keep an alert of this severity quiet.
    fn quiet(&self, severity: Severity, clock: Clock) -> Option<Quiet> {
        if self.muted(clock.now) {
            return Some(Quiet::Muted);
        }
        let hours = self.config.quiet.as_ref()?;
        let (from, to) = (minutes(&hours.from)?, minutes(&hours.to)?);
        let at = clock.minute;
        let inside = match from.cmp(&to) {
            std::cmp::Ordering::Equal => false,
            std::cmp::Ordering::Less => at >= from && at < to,
            std::cmp::Ordering::Greater => at >= from || at < to,
        };
        let least = hours.severity.map_or(2, rank);
        (inside && rank(severity) < least).then_some(Quiet::Hours)
    }

    /// What it says, as templates: of a notification, or of what is wrong now.
    fn said(alert: &Alert, notice: Option<&Notice>, causes: &[Cause], values: &dyn Values) -> Said {
        let (title, own) = (
            alert.title.as_str(),
            alert.text.as_ref().map(|t| t.as_str()),
        );
        if let Some(when) = &alert.when {
            return cause::say((title, own), when, causes, values);
        }
        let of = |pick: fn(&Notice) -> &str| notice.map(|n| plain(pick(n))).unwrap_or_default();
        let (app, head) = (of(|n| &n.app), of(|n| &n.title));
        let text = match own {
            Some(own) => text::fill(own, |word, _| match word {
                "alert.title" => Some(title.to_string()),
                "alert.value" | "alert.cause" => Some(String::new()),
                "notice.app" => Some(app.clone()),
                "notice.title" => Some(head.clone()),
                "notice.text" => Some(of(|n| &n.text)),
                _ => None,
            }),
            None => {
                let both = [app, head].into_iter().filter(|part| !part.is_empty());
                let both = both.collect::<Vec<_>>().join(": ");
                if both.is_empty() {
                    title.to_string()
                } else {
                    both
                }
            }
        };
        Said {
            brief: text.clone(),
            text,
            ..Said::default()
        }
    }

    /// Puts what it says into an alert that is shown.
    fn say(
        shown: &mut Shown,
        alert: &Alert,
        notice: Option<&Notice>,
        causes: &[Cause],
        values: &dyn Values,
    ) {
        let said = Self::said(alert, notice, causes, values);
        shown.text = text::text(&said.text, values);
        shown.brief = text::text(&said.brief, values);
        (shown.icon, shown.names) = (said.icon, said.names);
        shown.causes = cause::names_of(causes).map(str::to_string).collect();
    }

    /// What makes it true now.
    fn causes(&self, alert: &Alert, values: &dyn Values) -> Vec<Cause> {
        let when = alert.when.as_ref();
        when.map_or_else(Vec::new, |when| {
            cause::causes(when, values, Some(&self.last))
        })
    }

    /// An open alert says what is wrong now: another value, or another number of the same. It is the same alert, so it is no event and no
    /// line in the history. While what is wrong isn't known it stays as it is.
    fn follow(&mut self, alert: &Alert, run: &mut Run, now: u64, values: &dyn Values) {
        run.says = None;
        let Some(id) = &run.instance else { return };
        let open = self.showing.iter_mut().chain(&mut self.hidden);
        let Some(shown) = open.into_iter().find(|shown| shown.id == *id) else {
            return;
        };
        let mut next = shown.clone();
        Self::say(&mut next, alert, None, &run.causes, values);
        let is_lost = |new: &text::Named| {
            let was = |old: &text::Named| old.name == new.name && old.value.is_some();
            let is_cause = run.causes.iter().any(|cause| cause.name == new.name);
            is_cause && new.value.is_none() && shown.text.values.iter().any(was)
        };
        if next == *shown || next.text.values.iter().any(is_lost) {
            return;
        }
        if now < run.said + FOLLOWS {
            run.says = Some(run.said + FOLLOWS);
            return;
        }
        *shown = next;
        run.said = now;
    }

    /// When a one-off leaves the list: 60 s after its seconds. A level alert is over, or seen.
    fn expires(look: &Look, level: bool, started: u64) -> Option<u64> {
        (!level && look.seconds > 0.0).then(|| started + seconds_ms(Some(look.seconds)) + LINGER)
    }

    /// Opens an alert: a line in the history, and, unless it is quiet, an alert to show. A level alert that is quiet waits, hidden, for
    /// the quiet to end; a one-off that is quiet is in the history only.
    fn begin(
        &mut self,
        alert: &Alert,
        clock: Clock,
        values: &dyn Values,
        (notice, causes): (Option<&Notice>, &[Cause]),
        test: bool,
        events: &mut Vec<Event>,
    ) -> Begun {
        self.seq += 1;
        let id = format!("{}-{}", alert.id, self.seq);
        let level = !test && is_level(alert);
        let quiet = !test && self.quiet(alert.severity, clock).is_some();
        let look = look_of(&self.config, alert);
        let mut shown = Shown {
            id: id.clone(),
            alert: alert.id.to_string(),
            title: alert.title.to_string(),
            severity: alert.severity,
            text: Text::default(),
            brief: Text::default(),
            icon: None,
            names: None,
            causes: Vec::new(),
            expires: Self::expires(&look, level, clock.now),
            look,
            highlight: highlight_of(alert),
            go: go_of(alert),
            screens: alert
                .screens
                .iter()
                .map(|screen| screen.to_string())
                .collect(),
            started: clock.now,
            test,
            count: 1,
        };
        Self::say(&mut shown, alert, notice, causes, values);
        let kept = !quiet || level;
        self.history.insert(
            0,
            Row {
                id: id.clone(),
                alert: shown.alert.clone(),
                title: shown.title.clone(),
                severity: shown.severity,
                text: shown.text.clone(),
                names: shown.names.clone(),
                started: clock.now,
                // One that isn't kept is over as soon as it is written down.
                ended: (!kept).then_some(clock.now),
                seen: None,
                why: (!kept).then_some(End::Quiet),
                quiet,
                test,
            },
        );
        trim(&mut self.history, |row| row.test);
        if kept && let Some(notice) = notice {
            self.notices.insert(id.clone(), notice.clone());
        }
        if !quiet {
            self.showing.push(shown.clone());
            events.push(Event::Began(shown));
        } else if level {
            self.hidden.push(shown);
        }
        Begun { id, kept }
    }

    /// What was hidden by quiet hours or a mute comes when they are over, if it still holds.
    fn release(&mut self, clock: Clock, events: &mut Vec<Event>) {
        let (ready, hidden): (Vec<Shown>, Vec<Shown>) = std::mem::take(&mut self.hidden)
            .into_iter()
            .partition(|shown| self.quiet(shown.severity, clock).is_none());
        self.hidden = hidden;
        for shown in ready {
            self.showing.push(shown.clone());
            events.push(Event::Began(shown));
        }
    }

    /// Takes an alert off the display, if it is on it, and closes its line in the history.
    fn finish(&mut self, id: &str, now: u64, why: Option<End>, events: &mut Vec<Event>) {
        if let Some(at) = self.showing.iter().position(|shown| shown.id == id) {
            let shown = self.showing.remove(at);
            events.push(match why {
                Some(why) => Event::Ended {
                    id: shown.id,
                    alert: shown.alert,
                    why,
                },
                None => Event::Seen {
                    id: shown.id,
                    alert: shown.alert,
                },
            });
        }
        self.hidden.retain(|shown| shown.id != id);
        self.notices.remove(id);
        for row in self.history.iter_mut().filter(|row| row.id == id) {
            row.ended.get_or_insert(now);
            if why.is_none() {
                row.seen = Some(now);
            }
            row.why = row.why.or(why);
        }
    }

    /// An alert left the list while its condition may still hold: a level one that was seen waits for its condition to be over once.
    fn left(&mut self, alert: &str, id: &str, now: u64) {
        if let Some(run) = self
            .runs
            .get_mut(alert)
            .filter(|run| run.instance.as_deref() == Some(id))
        {
            if run.level {
                run.spent = true;
                run.seen_at = now;
                run.met.append(&mut run.had);
                run.fresh.clear();
            } else {
                run.instance = None;
                run.last_end = Some(now);
            }
        }
    }

    /// The alerts were saved. Those that are gone or off end at once, and an open alert that differs gets its new look, page, highlight,
    /// text and seconds, and says so.
    pub fn set(&mut self, config: Alerts, clock: Clock, values: &dyn Values) -> Out {
        self.clock = clock;
        let now = clock.now;
        let old = std::mem::replace(&mut self.config, Arc::new(config));
        let config = Arc::clone(&self.config);
        let mut events = Vec::new();
        let open: Vec<Shown> = self.showing.iter().chain(&self.hidden).cloned().collect();
        for shown in open {
            let alert = config
                .alerts
                .iter()
                .find(|alert| alert.id.as_str() == shown.alert);
            let Some(alert) =
                alert.filter(|alert| config.off != Some(true) && alert.off != Some(true))
            else {
                let why = if alert.is_none() {
                    End::Removed
                } else {
                    End::Off
                };
                self.finish(&shown.id, now, Some(why), &mut events);
                continue;
            };
            let level = !shown.test && is_level(alert);
            let before = old.alerts.iter().find(|known| known.id == alert.id);
            if !shown.test
                && before.is_some_and(|prev| prev.when != alert.when || prev.notice != alert.notice)
            {
                self.finish(&shown.id, now, Some(End::Replaced), &mut events);
                continue;
            }
            let look = look_of(&config, alert);
            let mut next = Shown {
                title: alert.title.to_string(),
                severity: alert.severity,
                expires: Self::expires(&look, level, shown.started),
                look,
                highlight: highlight_of(alert),
                go: go_of(alert),
                screens: alert
                    .screens
                    .iter()
                    .map(|screen| screen.to_string())
                    .collect(),
                ..shown.clone()
            };
            if before.is_none_or(|before| before.text != alert.text || before.title != alert.title)
            {
                let run = self.runs.get(&shown.alert);
                let run = run.filter(|run| run.instance.as_ref() == Some(&shown.id));
                let causes = match (run.filter(|run| run.level), &alert.when) {
                    (Some(run), _) => run.causes.clone(),
                    (None, Some(when)) => cause::named(when, &shown.causes),
                    (None, None) => Vec::new(),
                };
                let notice = self.notices.get(&shown.id);
                Self::say(&mut next, alert, notice, &causes, values);
            }
            if next != shown {
                for slot in self.showing.iter_mut().chain(&mut self.hidden) {
                    if slot.id == shown.id {
                        *slot = next.clone();
                    }
                }
                if self.showing.iter().any(|slot| slot.id == shown.id) {
                    events.push(Event::Changed(next));
                }
            }
        }
        self.runs
            .retain(|id, _| config.alerts.iter().any(|alert| alert.id.as_str() == id));
        for alert in &config.alerts {
            let same = old
                .alerts
                .iter()
                .find(|known| known.id == alert.id)
                .is_some_and(|known| known.when == alert.when && known.notice == alert.notice);
            let off = config.off == Some(true) || alert.off == Some(true);
            if (off || !same)
                && let Some(run) = self.runs.get_mut(alert.id.as_str())
            {
                *run = Run::default();
            }
        }
        Out {
            events,
            next: self.next(),
        }
    }

    /// One look at the values. `values` is what is known now; what it was at the last look is kept, for `changes`.
    pub fn look(&mut self, clock: Clock, values: &dyn Values) -> Out {
        self.clock = clock;
        let config = Arc::clone(&self.config);
        let now = clock.now;
        let mut events = Vec::new();
        let before = self.last.clone();

        let gone: Vec<Shown> = self
            .showing
            .iter()
            .filter(|shown| self.leaves(shown, now).is_some_and(|at| at <= now))
            .cloned()
            .collect();
        for shown in gone {
            self.finish(&shown.id, now, Some(End::Expired), &mut events);
            self.left(&shown.alert, &shown.id, now);
        }

        for alert in &config.alerts {
            let id = alert.id.to_string();
            let mut run = self.runs.remove(&id).unwrap_or_default();
            run.level = is_level(alert);
            run.ready = None;
            let off = config.off == Some(true) || alert.off == Some(true);
            if off || (alert.when.is_none() && alert.notice.is_none()) {
                if let Some(instance) = run.instance.take() {
                    self.finish(&instance, now, Some(End::Off), &mut events);
                }
                run = Run {
                    level: run.level,
                    last_end: run.last_end,
                    ..Run::default()
                };
            } else if let Some(when) = &alert.when {
                if run.level {
                    self.level(alert, when, &mut run, clock, values, &before, &mut events);
                    self.follow(alert, &mut run, now, values);
                } else if holds(when, values, Some(&before)) {
                    self.one_off(alert, &mut run, clock, values, None, &mut events);
                }
            }
            // An alert with a notification filter is ended by its expiry, `off` and the file: never by a look.
            self.runs.insert(id, run);
        }
        // A hidden alert may have cleared on the very look that ends quiet hours.
        self.release(clock, &mut events);
        self.last = Seen::of(&self.names(), values);
        Out {
            events,
            next: self.next(),
        }
    }

    /// A level alert at one look.
    #[allow(clippy::too_many_arguments)]
    fn level(
        &mut self,
        alert: &Alert,
        when: &Condition,
        run: &mut Run,
        clock: Clock,
        values: &dyn Values,
        before: &Seen,
        events: &mut Vec<Event>,
    ) {
        let now = clock.now;
        let on = holds(when, values, Some(before));
        let until = alert
            .until
            .as_ref()
            .map(|until| holds(until, values, Some(before)));
        let Some(instance) = run.instance.clone() else {
            // No alert begins while its `until` holds.
            let on = on && until != Some(true);
            run.since = if on { run.since.or(Some(now)) } else { None };
            let wait = run.last_end.map_or(0, |end| end + seconds_ms(alert.again));
            run.ready = run
                .since
                .map(|since| (since + seconds_ms(alert.for_)).max(wait));
            if on && run.ready.is_some_and(|ready| now >= ready) {
                run.causes = self.causes(alert, values);
                run.had = cause::names_of(&run.causes).map(str::to_string).collect();
                let about = (None, &run.causes[..]);
                let begun = self.begin(alert, clock, values, about, false, events);
                (run.instance, run.said) = (Some(begun.id), now);
            }
            return;
        };
        let mut causes = self.causes(alert, values);
        cause::go_on(&mut causes, &run.causes);
        if on {
            run.causes = causes.clone();
            if !run.spent {
                run.had.extend(cause::names_of(&causes).map(str::to_string));
            }
        }
        let over = until.unwrap_or(!on);
        let unknown = over
            && until.is_none()
            && names_in(when)
                .iter()
                .any(|name| known(values.get(name)).is_none());
        let mut end = None;
        if unknown {
            // A value that is not known any more in the middle: the alert waits, and is over when it is still not known.
            let since = *run.unknown_since.get_or_insert(now);
            if now >= since + UNKNOWN {
                end = Some(End::Unknown);
            } else {
                run.ready = Some(since + UNKNOWN);
            }
        } else {
            run.unknown_since = None;
            if over {
                end = Some(End::Over);
            }
        }
        if let Some(why) = end {
            self.finish(&instance, now, Some(why), events);
            run.instance = None;
            run.spent = false;
            run.since = None;
            run.unknown_since = None;
            run.last_end = Some(now);
            (run.met, run.fresh) = Default::default();
        } else if run.spent && cause::is_of_several(when) {
            self.anew(alert, run, clock, values, &causes, events);
        }
    }

    /// Somebody has seen it and it still holds. When something goes wrong that wasn't at any time before it was seen, and stays so for its
    /// `for` seconds, it comes again, `again` seconds after it was seen at the soonest. What was wrong already doesn't bring it by coming
    /// back.
    fn anew(
        &mut self,
        alert: &Alert,
        run: &mut Run,
        clock: Clock,
        values: &dyn Values,
        causes: &[Cause],
        events: &mut Vec<Event>,
    ) {
        let new = |name: &&str| !run.met.contains(*name);
        let since = |name: &str| (name.to_string(), *run.fresh.get(name).unwrap_or(&clock.now));
        run.fresh = cause::names_of(causes).filter(new).map(since).collect();
        let Some(first) = run.fresh.values().min() else {
            return;
        };
        let ready = (first + seconds_ms(alert.for_)).max(run.seen_at + seconds_ms(alert.again));
        if clock.now < ready {
            run.ready = Some(run.ready.map_or(ready, |at| at.min(ready)));
            return;
        }
        run.fresh.clear();
        run.spent = false;
        run.had = cause::names_of(causes).map(str::to_string).collect();
        let begun = self.begin(alert, clock, values, (None, causes), false, events);
        (run.instance, run.said) = (Some(begun.id), clock.now);
    }

    /// A one-off comes: it replaces the same alert that still shows, unless it has to wait to come again.
    fn one_off(
        &mut self,
        alert: &Alert,
        run: &mut Run,
        clock: Clock,
        values: &dyn Values,
        notice: Option<&Notice>,
        events: &mut Vec<Event>,
    ) {
        let again = seconds_ms(alert.again);
        let waited = run.last_end.is_none_or(|end| clock.now >= end + again);
        let showing = run.instance.is_some();
        if !waited || (showing && again > 0) {
            return;
        }
        let mut count = 1;
        if let Some(old) = run.instance.take() {
            let is_kind = self.notices.get(&old).map(|n| &n.app) == notice.map(|n| &n.app);
            let before = self.showing.iter().find(|shown| shown.id == old);
            count += before.filter(|_| is_kind).map_or(0, |shown| shown.count);
            self.finish(&old, clock.now, Some(End::Replaced), events);
        }
        let causes = self.causes(alert, values);
        let about = (notice, &causes[..]);
        let begun = self.begin(alert, clock, values, about, false, events);
        for shown in self.showing.iter_mut().filter(|s| s.id == begun.id) {
            shown.count = count;
        }
        if begun.kept {
            run.instance = Some(begun.id);
        } else {
            // Quiet: in the history only.
            run.last_end = Some(clock.now);
        }
    }

    /// A Windows notification: every alert whose filter lets it through shows it.
    pub fn notice(&mut self, clock: Clock, notice: &Notice, values: &dyn Values) -> Out {
        self.clock = clock;
        let config = Arc::clone(&self.config);
        let mut events = Vec::new();
        for alert in &config.alerts {
            let Some(filter) = &alert.notice else {
                continue;
            };
            if config.off == Some(true) || alert.off == Some(true) || !passes(filter, notice) {
                continue;
            }
            let mut run = self.runs.remove(alert.id.as_str()).unwrap_or_default();
            self.one_off(alert, &mut run, clock, values, Some(notice), &mut events);
            self.runs.insert(alert.id.to_string(), run);
        }
        Out {
            events,
            next: self.next(),
        }
    }

    /// A test: the alert comes once, marked as a test, whatever it holds, whether it is off, and in quiet hours. A test takes the place
    /// of the test before it.
    pub fn test(&mut self, clock: Clock, alert: &str, values: &dyn Values) -> Out {
        self.clock = clock;
        let config = Arc::clone(&self.config);
        let mut events = Vec::new();
        if let Some(alert) = config
            .alerts
            .iter()
            .find(|known| known.id.as_str() == alert)
        {
            let earlier: Vec<String> = self
                .showing
                .iter()
                .filter(|shown| shown.test && shown.alert == alert.id.as_str())
                .map(|shown| shown.id.clone())
                .collect();
            for id in earlier {
                self.finish(&id, clock.now, Some(End::Replaced), &mut events);
            }
            let sample = Notice {
                app: "Test".into(),
                title: "Test notification".into(),
                text: String::new(),
            };
            let causes = self.causes(alert, values);
            self.begin(
                alert,
                clock,
                values,
                (alert.notice.as_ref().map(|_| &sample), &causes),
                true,
                &mut events,
            );
        }
        Out {
            events,
            next: self.next(),
        }
    }

    /// Somebody has seen it, on any display: it leaves them all, and doesn't come again until its condition was over once.
    pub fn seen(&mut self, now: u64, id: &str) -> Out {
        self.clock.now = now;
        let mut events = Vec::new();
        if let Some(alert) = self
            .showing
            .iter()
            .find(|shown| shown.id == id)
            .map(|shown| shown.alert.clone())
        {
            self.finish(id, now, None, &mut events);
            self.left(&alert, id, now);
        }
        Out {
            events,
            next: self.next(),
        }
    }

    /// Muted until then (None: not muted). What shows now goes quiet: the displays drop it, a level alert that still holds comes back
    /// when the mute is over, and a one-off is in the history only.
    pub fn mute(&mut self, now: u64, until: Option<u64>) -> Out {
        self.clock.now = now;
        self.muted_until = until;
        let mut events = Vec::new();
        if self.muted(now) {
            for shown in self.showing.clone().into_iter().filter(|shown| !shown.test) {
                let level = self.runs.get(&shown.alert).is_some_and(|run| {
                    run.level && run.instance.as_deref() == Some(shown.id.as_str())
                });
                if level {
                    self.showing.retain(|known| known.id != shown.id);
                    self.hidden.push(shown.clone());
                    events.push(Event::Ended {
                        id: shown.id.clone(),
                        alert: shown.alert.clone(),
                        why: End::Quiet,
                    });
                } else {
                    self.finish(&shown.id, now, Some(End::Quiet), &mut events);
                    self.left(&shown.alert, &shown.id, now);
                }
                for row in self.history.iter_mut().filter(|row| row.id == shown.id) {
                    row.quiet = true;
                }
            }
        }
        self.release(self.clock, &mut events);
        Out {
            events,
            next: self.next(),
        }
    }

    fn next(&self) -> Option<u64> {
        let now = self.clock.now;
        let mut times: Vec<u64> = self
            .showing
            .iter()
            .filter_map(|shown| self.leaves(shown, now))
            .chain(
                self.runs
                    .values()
                    .flat_map(|run| [run.ready, run.says])
                    .flatten(),
            )
            .collect();
        if !self.hidden.is_empty() {
            times.extend(self.muted_until);
            if let Some(hours) = &self.config.quiet
                && let (Some(from), Some(to)) = (minutes(&hours.from), minutes(&hours.to))
                && from != to
            {
                // When the hours are over, as far as the minute of the day tells.
                let left = (to + 1440 - self.clock.minute) % 1440;
                times.push(now + u64::from(left.max(1)) * 60_000);
            }
        }
        times.into_iter().filter(|at| *at > now).min()
    }
}

/// An alert that was opened: its id, and whether it is kept (shown, or a level alert that waits hidden) as against a one-off that
/// came in quiet and is in the history only.
struct Begun {
    id: String,
    kept: bool,
}
