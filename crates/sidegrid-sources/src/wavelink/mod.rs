//! Elgato Wave Link: its channels, mixes and inputs, their levels in percent and dB, and their meters while a page looks. It follows Wave
//! Link's local connection as 1.x does. Wave Link not running is not an error: `wavelink.connected` says so, and it is looked for
//! again after a while.
mod link;
mod wire;

use crate::audio::solo::{self, Memories, Turn};
use crate::audio::{Channel, Kind};
use crate::host::{Context, Run, Source};
use crate::just::Just;
use crate::reading::{Asked, Command, Reading, State, finite};
use crate::scale;
use crate::ticker::every;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;
use tokio::sync::Mutex;
use tokio::sync::mpsc;
use tokio::time::{Instant, sleep_until};
use wire::{Incoming, Input, Row};

/// Between looks for Wave Link while it is not there.
const ABSENT: Duration = Duration::from_secs(5);
/// How long Wave Link has to answer a read; a connection that does not is given up.
const ANSWER: Duration = Duration::from_secs(3);
/// Notifications that come together are read once.
const SETTLE: Duration = Duration::from_millis(50);
/// Everything is read again after this long without a notification, in case one was missed.
const REFRESH: Duration = Duration::from_secs(30);
/// How often the meters are published while a page looks: 20 a second.
const METER_EVERY: Duration = Duration::from_millis(50);
/// How often it looks at whether a page wants the meters.
const WANTED_EVERY: Duration = Duration::from_millis(250);
/// How long nobody has to want the meters before they are turned off, so that a page that comes and goes does not start and
/// stop them each time.
const LINGER: Duration = Duration::from_secs(2);
/// What was read this long ago, before the meters were turned off, is too old to be believed.
const QUIET: Duration = Duration::from_secs(1);

/// The two ends of a connection to Wave Link, as text frames.
pub struct Connection {
    pub incoming: mpsc::Receiver<String>,
    pub outgoing: mpsc::Sender<String>,
    /// Kept for as long as the connection is, and ends what runs behind it when it goes.
    pub guard: Box<dyn Send + Sync>,
}

/// Where the connection comes from. Wave Link's websocket is the one that matters; a test has a made-up one.
pub trait Connector: Send + Sync + 'static {
    /// None when Wave Link is not running.
    fn connect(
        &self,
    ) -> Pin<Box<dyn Future<Output = Result<Option<Connection>, String>> + Send + '_>>;
}

pub struct WaveLink<C: Connector = link::Websocket> {
    connector: C,
    /// A solo is kept here, so that it can be given back after Wave Link was away.
    solos: Mutex<Memories>,
}

impl Default for link::Websocket {
    fn default() -> Self {
        Self::new()
    }
}

impl Default for WaveLink {
    fn default() -> Self {
        Self::on(link::Websocket::new())
    }
}

impl<C: Connector> WaveLink<C> {
    pub fn on(connector: C) -> Self {
        Self {
            connector,
            solos: Mutex::default(),
        }
    }

    /// Waits while Wave Link is away. What is asked of it meanwhile is not kept: false when the source is to stop.
    async fn wait_away(context: &Context, delay: Duration) -> bool {
        let end = Instant::now() + delay;
        loop {
            tokio::select! {
                asked = context.asked() => match asked {
                    Some(asked) => {
                        context.log(&format!("{}: Wave Link is not running", asked.command.name));
                        asked.answer(Err("Wave Link is not running.".into()));
                    }
                    None => return false,
                },
                on = context.pause(end.saturating_duration_since(Instant::now())) => return on,
            }
        }
    }
}

impl<C: Connector> Source for WaveLink<C> {
    fn id(&self) -> &'static str {
        "wavelink"
    }

    fn declares(&self) -> &'static [&'static str] {
        &["wavelink"]
    }

    fn answers(&self) -> bool {
        true
    }

    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(async move {
            let mut said = None;
            loop {
                let connected = tokio::select! {
                    connected = self.connector.connect() => connected,
                    on = context.pause(Duration::from_secs(3600)) => {
                        if !on {
                            return Ok(());
                        }
                        continue;
                    }
                };
                match connected {
                    Ok(Some(connection)) => {
                        said = None;
                        let mut solos = self.solos.lock().await;
                        let mut commands = HashMap::new();
                        let ended = session(context, connection, &mut solos, &mut commands).await;
                        // What Wave Link never answered wasn't done, as far as anybody knows.
                        for turn in commands.into_values().filter_map(|c| c.turn) {
                            solo::went(turn, false, &mut solos);
                        }
                        match ended {
                            Ended::Stop => return Ok(()),
                            Ended::Lost(why) => {
                                context.log(&format!("the connection ended: {why}"))
                            }
                        }
                    }
                    Ok(None) => {}
                    Err(why) => {
                        if said.as_ref() != Some(&why) {
                            context.log(&format!(
                                "Unable to connect to Wave Link. Check the app. Details: {why}"
                            ));
                            said = Some(why);
                        }
                    }
                }
                context.publish(vec![
                    Reading::new("wavelink.connected", false),
                    Reading::new("wavelink.channels", Vec::<Value>::new()),
                    Reading::new("wavelink.mixes", Vec::<Value>::new()),
                    Reading::new("wavelink.inputs", Vec::<Value>::new()),
                    Reading::new("wavelink.sends", Vec::<Value>::new()),
                    Reading::empty("wavelink.mix"),
                    Reading::empty("wavelink.muted"),
                    Reading::empty("wavelink.soloed"),
                    Reading::empty("wavelink.silenced"),
                ]);
                context.state(State::Ok { note: None });
                if !Self::wait_away(context, ABSENT).await {
                    return Ok(());
                }
            }
        })
    }
}

enum Ended {
    Stop,
    Lost(String),
}

#[derive(Clone, Copy, PartialEq)]
enum Read {
    Channels,
    Mixes,
    Inputs,
}

/// What a session knows of Wave Link.
#[derive(Default)]
struct Known {
    channels: Option<Vec<Row>>,
    mixes: Option<Vec<Row>>,
    /// Empty until they are read, and for a Wave Link that doesn't give them.
    inputs: Vec<Input>,
    /// What sounds alone, and how many channels are muted for it.
    alone: Option<(String, usize)>,
    /// The loudest each meter was since it was last published.
    peaks: HashMap<String, (f64, f64)>,
    /// What each meter was last said to be, and when: Wave Link sends only the meters that moved.
    held: HashMap<String, (f64, f64, Instant)>,
    news: bool,
    /// Whether a channel, a mix or an input was asked to be muted, until it is read again. Never shown: what shows is what Wave Link last said.
    asked: HashMap<String, bool>,
    /// The channel or mix that was just muted, here or in Wave Link: its id and its name.
    muted: Just<(String, String)>,
}

impl Known {
    /// Whether it is muted, with what was asked for and not answered yet.
    fn is_muted(&self, id: &str, said: Option<bool>) -> Option<bool> {
        said.map(|said| self.asked.get(id).copied().unwrap_or(said))
    }

    /// The channels as a solo sees them: all of one kind.
    fn for_solo(&self) -> Vec<Channel> {
        let one = |row: &Row| Channel {
            id: row.id.clone(),
            name: String::new(),
            kind: Kind::App,
            level: 0,
            muted: self.is_muted(&row.id, row.muted) == Some(true),
            in_use: false,
            for_calls: false,
        };
        self.channels.iter().flatten().map(one).collect()
    }

    fn look_alone(&mut self, solos: &Memories) {
        let alone = solo::alone(&self.for_solo(), solos);
        self.alone = alone.map(|(id, count)| (id.to_string(), count));
    }

    /// Looks at what was muted since the last read. One that isn't any more is no news.
    fn hear(&mut self, before: &[Row], rows: &[Row]) {
        for row in rows {
            let was = before.iter().find(|old| old.id == row.id);
            match (was.and_then(|old| old.muted), row.muted) {
                (Some(false), Some(true)) => {
                    self.muted.put((row.id.clone(), row.name.clone()));
                }
                (_, Some(false)) => self.muted.forget(|(id, _)| *id == row.id),
                _ => {}
            }
        }
    }
}

/// A request that Wave Link has yet to answer.
struct Sent {
    /// The number of the command it is of.
    of: u64,
    row: String,
    at: Instant,
}

/// A command, with how many of its requests aren't answered. Whoever sent it hears that it wasn't done when the session ends first.
struct Waiting {
    asked: Asked,
    left: usize,
    is_refused: bool,
    /// The solo that it begins or ends.
    turn: Option<Turn>,
}

async fn session(
    context: &Context,
    mut connection: Connection,
    solos: &mut Memories,
    commands: &mut HashMap<u64, Waiting>,
) -> Ended {
    let (mut next_id, mut pending) = (0u64, HashMap::<u64, (Read, Instant)>::new());
    let mut sent = HashMap::<u64, Sent>::new();
    let mut known = Known::default();
    let mut subscribed = HashSet::<String>::new();
    let mut meters_wanted = false;
    let mut unwanted_since: Option<Instant> = None;
    let mut due = Some(Instant::now());
    let (mut refresh, mut meter_tick, mut wanted, mut sweep) = (
        every(REFRESH),
        every(METER_EVERY),
        every(WANTED_EVERY),
        every(ANSWER / 3),
    );
    refresh.tick().await;
    while tokio::time::timeout(Duration::ZERO, context.asked())
        .await
        .is_ok_and(|c| c.is_some())
    {}
    macro_rules! send {
        ($text:expr) => {
            if connection.outgoing.try_send($text).is_err() {
                return Ended::Lost("it does not take what is sent".into());
            }
        };
    }
    loop {
        tokio::select! {
            frame = connection.incoming.recv() => {
                let Some(frame) = frame else {
                    return Ended::Lost("Wave Link closed it".into());
                };
                if !meters_wanted && wire::is_meter(&frame) {
                    continue;
                }
                match wire::classify(&frame) {
                    Incoming::Response { id, result } => {
                        if let Some(command) = sent.remove(&id) {
                            // One that took long can have been read too early.
                            due.get_or_insert(Instant::now() + SETTLE);
                            if result.is_err() {
                                known.asked.remove(&command.row);
                            }
                            if let Some(waiting) = commands.get_mut(&command.of) {
                                waiting.left -= 1;
                                waiting.is_refused |= result.is_err();
                            }
                            let is_done = |_: &u64, waiting: &mut Waiting| waiting.left == 0;
                            for (_, Waiting { asked, is_refused, turn, .. }) in commands.extract_if(is_done) {
                                if let Some(turn) = turn {
                                    solo::went(turn, !is_refused, solos);
                                }
                                if is_refused {
                                    context.log(&format!("Wave Link refused {}", asked.command.name));
                                }
                                let why = "Wave Link refused this.".to_string();
                                asked.answer(if is_refused { Err(why) } else { Ok(()) });
                            }
                            continue;
                        }
                        let Some((read, _)) = pending.remove(&id) else { continue };
                        if read == Read::Inputs {
                            if let Some(inputs) = result.ok().as_ref().and_then(wire::inputs_of) {
                                known.asked.retain(|id, _| sent.values().any(|s| s.row == *id) || !inputs.iter().any(|i| wire::key_of_input(&i.id) == *id));
                                known.inputs = inputs;
                            }
                            if known.channels.is_some() && known.mixes.is_some() {
                                publish(context, &known, meters_wanted);
                            }
                            continue;
                        }
                        // A read that is refused, or answered with something else, leaves the rows that there were.
                        let rows = match &result {
                            Ok(value) if read == Read::Channels => wire::channels_of(value),
                            Ok(value) => wire::mixes_of(value),
                            Err(_) => {
                                context.log("Wave Link refused a read");
                                None
                            }
                        };
                        let kept = if read == Read::Channels { &mut known.channels } else { &mut known.mixes };
                        if let Some(rows) = &rows {
                            // What was read says it now, but for what Wave Link hasn't answered yet.
                            known.asked.retain(|id, _| sent.values().any(|s| s.row == *id) || !rows.iter().any(|r| r.is_of(id)));
                        }
                        let before = kept.take();
                        let rows = rows.or_else(|| before.clone()).unwrap_or_default();
                        *kept = Some(rows.clone());
                        known.hear(&before.unwrap_or_default(), &rows);
                        if known.channels.is_some() && known.mixes.is_some() {
                            known.look_alone(solos);
                            publish(context, &known, meters_wanted);
                            context.state(State::Ok { note: None });
                        }
                    }
                    Incoming::Changed => {
                        due.get_or_insert(Instant::now() + SETTLE);
                    }
                    Incoming::Meters(readings) => {
                        for (id, left, right) in readings {
                            let peak = known.peaks.entry(id.clone()).or_default();
                            *peak = (peak.0.max(left), peak.1.max(right));
                            known.held.insert(id, (left, right, Instant::now()));
                        }
                        known.news = true;
                    }
                    Incoming::Other => {}
                }
            }
            asked = context.asked() => {
                let Some(asked) = asked else { return Ended::Stop };
                match requests_of(&asked.command, &mut known, solos, &mut next_id) {
                    Ok((all, turn)) if all.is_empty() => {
                        if let Some(turn) = turn {
                            solo::went(turn, true, solos);
                            due.get_or_insert(Instant::now() + SETTLE);
                        }
                        asked.answer(Ok(()));
                    }
                    Ok((all, turn)) => {
                        if let Some(turn) = &turn {
                            turn.waits(solos);
                        }
                        let (of, left) = (next_id, all.len());
                        commands.insert(of, Waiting { asked, left, is_refused: false, turn });
                        for (id, row, text) in all {
                            sent.insert(id, Sent { of, row, at: Instant::now() });
                            send!(text);
                        }
                        // What is being read can be from before this.
                        pending.clear();
                        due = Some(Instant::now() + SETTLE);
                    }
                    Err(why) => {
                        // It can say so the next time.
                        if why == UNSAID {
                            due.get_or_insert(Instant::now() + SETTLE);
                        }
                        context.log(&format!("{}: {why}", asked.command.name));
                        asked.answer(Err(format!("Wave Link can't do this: {why}.")));
                    }
                }
            }
            () = async { match due { Some(at) => sleep_until(at).await, None => std::future::pending().await } } => {
                due = None;
                for (read, method) in [(Read::Channels, "getChannels"), (Read::Mixes, "getMixes"), (Read::Inputs, "getInputDevices")] {
                    next_id += 1;
                    pending.insert(next_id, (read, Instant::now()));
                    send!(wire::request(next_id, method, None));
                }
            }
            _ = refresh.tick() => {
                due.get_or_insert(Instant::now());
            }
            _ = sweep.tick() => {
                let mut waiting = pending.values().map(|(_, at)| at).chain(sent.values().map(|s| &s.at));
                if waiting.any(|at| at.elapsed() > ANSWER) {
                    return Ended::Lost("Wave Link does not answer".into());
                }
            }
            _ = wanted.tick() => {
                if known.muted.look() && known.channels.is_some() {
                    publish(context, &known, meters_wanted);
                }
                let now = ["wavelink.channels", "wavelink.mixes", "wavelink.inputs"].iter().any(|name| context.wanted(name));
                if now {
                    unwanted_since = None;
                    if !meters_wanted {
                        meters_wanted = true;
                        // Wave Link does not repeat a steady meter, so what was read before they were off is kept; what is
                        // older than QUIET then is too old to be believed, and reads as silence until it says more.
                        for held in known.held.values_mut() {
                            if held.2.elapsed() > QUIET {
                                *held = (0.0, 0.0, Instant::now());
                            }
                        }
                        known.news = true;
                    }
                } else if meters_wanted && unwanted_since.get_or_insert_with(Instant::now).elapsed() >= LINGER {
                    // Off for good: what was held is not shown later, when somebody comes back.
                    meters_wanted = false;
                    unwanted_since = None;
                    known.peaks.clear();
                    for mix in subscribed.drain() {
                        next_id += 1;
                        send!(wire::request(next_id, "setSubscription", Some(wire::mix_meter(&mix, false))));
                    }
                    if known.channels.is_some() {
                        publish(context, &known, false);
                    }
                }
                if meters_wanted {
                    for mix in known.mixes.iter().flatten() {
                        if subscribed.insert(mix.id.clone()) {
                            next_id += 1;
                            send!(wire::request(next_id, "setSubscription", Some(wire::mix_meter(&mix.id, true))));
                        }
                    }
                }
            }
            _ = meter_tick.tick(), if meters_wanted => {
                if std::mem::take(&mut known.news) && known.channels.is_some() {
                    publish(context, &known, true);
                    known.peaks.clear();
                }
            }
            on = context.pause(Duration::from_secs(3600)) => {
                if !on {
                    return Ended::Stop;
                }
            }
        }
    }
}

fn find<'a>(rows: &'a Option<Vec<Row>>, id: &str) -> Option<&'a Row> {
    rows.iter().flatten().find(|r| r.id == id)
}

const UNSAID: &str = "Mute status unavailable from Wave Link";

/// A request: its number, the channel, mix or input it is for, and the frame.
type Request = (u64, String, String);

/// The requests that a command makes, or why it makes none. A solo makes one for each channel that changes. `next` is the number of the
/// last request.
fn requests_of(
    command: &Command,
    known: &mut Known,
    solos: &mut Memories,
    next: &mut u64,
) -> Result<(Vec<Request>, Option<Turn>), String> {
    let row = command
        .with
        .get("channel")
        .and_then(Value::as_str)
        .ok_or("it needs the channel as text")?;
    if command.name == "wavelink.solo" {
        // After it was away they aren't there at once, and then there would be nothing to give back.
        if known.channels.is_none() {
            return Err("its channels aren't read yet".into());
        }
        let channels = known.for_solo();
        // What nobody knows can't be given back as it was.
        let is_known = known.channels.iter().flatten().all(|c| c.muted.is_some());
        let (mutes, turn) = match solo::is_on(row, solos) {
            false if command.on() != Some(false) && !is_known => return Err(UNSAID.into()),
            _ => solo::ask(&channels, row, false, command.on(), solos),
        }
        .ok_or("that channel is gone")?;
        // What is given back can be of a channel that is gone.
        let mutes = mutes.into_iter().filter(|(id, muted)| {
            let own = find(&known.channels, id);
            own.is_some_and(|c| known.is_muted(id, c.muted) != Some(*muted))
        });
        let mutes: Vec<_> = mutes.collect();
        let mut all = Vec::new();
        for (id, muted) in mutes {
            *next += 1;
            known.asked.insert(id.clone(), muted);
            let frame = wire::set_mute(*next, &id, false, muted);
            all.push((*next, id, frame));
        }
        return Ok((all, Some(turn)));
    }
    *next += 1;
    let id = *next;
    let value = || {
        let value = command.with.get("value").and_then(Value::as_f64);
        let value = value.filter(|v| v.is_finite());
        let value = value.ok_or("it needs a number as value")?;
        Ok::<u8, String>(value.round().clamp(0.0, 100.0) as u8)
    };
    let one = |frame: String| Ok((vec![(id, row.to_string(), frame)], None));
    // The channel of a microphone can have the same id, so only the command says which of the two is meant.
    if let Some(what) = command.name.strip_prefix("wavelink.input.") {
        let input = known.inputs.iter().find(|i| i.id == row);
        let input = input.ok_or("that microphone is gone")?;
        let key = wire::key_of_input(row);
        let frame = match what {
            "gain" if input.gain.is_none() => return Err("it has no gain".into()),
            "gain" => wire::set_gain(id, input, value()?),
            "mute" => {
                let turned = || known.is_muted(&key, input.muted).map(|is| !is);
                let muted = command.on().or_else(turned).ok_or(UNSAID)?;
                let frame = wire::mute_input(id, input, muted);
                known.asked.insert(key.clone(), muted);
                frame
            }
            _ => return Err("it is not a command of Wave Link".into()),
        };
        return Ok((vec![(id, key, frame)], None));
    }
    if let Some(what) = command.name.strip_prefix("wavelink.send.") {
        let mix = command.with.get("mix").and_then(Value::as_str);
        let mix = mix.ok_or("it needs the mix as text")?;
        let channel = find(&known.channels, row).ok_or("that channel is gone")?;
        let send = channel.sends.iter().find(|send| send.mix == mix);
        let send = send.ok_or("that channel isn't in this mix")?;
        let key = wire::key_of_send(row, mix);
        let frame = match what {
            "level" => wire::set_send_level(id, row, mix, value()?),
            "mute" => {
                let turned = || known.is_muted(&key, send.muted).map(|is| !is);
                let muted = command.on().or_else(turned).ok_or(UNSAID)?;
                known.asked.insert(key.clone(), muted);
                wire::mute_send(id, row, mix, muted)
            }
            _ => return Err("it is not a command of Wave Link".into()),
        };
        return Ok((vec![(id, key, frame)], None));
    }
    let (own, is_mix) = match (find(&known.channels, row), find(&known.mixes, row)) {
        (Some(channel), _) => (channel, false),
        (_, Some(mix)) => (mix, true),
        _ => return Err("that channel is gone".into()),
    };
    match command.name.as_str() {
        "wavelink.level" => one(wire::set_level(id, row, is_mix, value()?)),
        "wavelink.mute" => {
            // Two presses in a row are two changes, also before Wave Link has said that the first was done.
            let turned = || known.is_muted(row, own.muted).map(|is| !is);
            let muted = command.on().or_else(turned).ok_or(UNSAID)?;
            known.asked.insert(row.into(), muted);
            one(wire::set_mute(id, row, is_mix, muted))
        }
        _ => Err("it is not a command of Wave Link".into()),
    }
}

fn publish(context: &Context, known: &Known, meters: bool) {
    // The loudest of the last moments, else what was last said, and nothing before anything was said.
    let metered = |id: &str, mut row: Value| {
        let held = known.held.get(id).filter(|_| meters);
        let level = held.map(|(l, r, _)| known.peaks.get(id).copied().unwrap_or((*l, *r)));
        row["meter"] = json!(level.map(|(l, r)| {
            json!({ "left": finite(scale::round2(l * 100.0)), "right": finite(scale::round2(r * 100.0)) })
        }));
        let peak = level.and_then(|(l, r)| scale::meter_db(l.max(r)));
        row["peak"] = peak.map_or(Value::Null, finite);
        row
    };
    let rows = |rows: &Option<Vec<Row>>| -> Vec<Value> {
        let one = |r: &Row| {
            let row = json!({
                "id": r.id,
                "name": r.name,
                "level": r.level,
                "db": r.db.map_or(Value::Null, finite),
                "muted": r.muted,
                "apps": (!r.apps.is_empty()).then_some(r.apps.as_str()),
            });
            metered(&r.id, row)
        };
        rows.iter().flatten().map(one).collect()
    };
    let input = |i: &Input| {
        let row = json!({
            "id": i.id,
            "name": i.name,
            "gain": i.gain,
            "db": i.db.map_or(Value::Null, finite),
            "muted": i.muted,
        });
        metered(&wire::key_of_input(&i.id), row)
    };
    let mixes = known.mixes.as_deref().unwrap_or_default();
    // In the order of the mixes, and in each as the channels are. One of a mix that is gone is no more.
    let sends = mixes.iter().flat_map(|mix| {
        known.channels.iter().flatten().filter_map(|channel| {
            let send = channel.sends.iter().find(|send| send.mix == mix.id)?;
            Some(json!({
                "id": wire::key_of_send(&channel.id, &mix.id),
                "channel": channel.id,
                "mix": mix.id,
                "name": channel.name,
                "in": mix.name,
                "level": send.level,
                "db": send.db.map_or(Value::Null, finite),
                "muted": send.muted,
            }))
        })
    });
    let sends: Vec<Value> = sends.collect();
    let inputs: Vec<Value> = known.inputs.iter().map(input).collect();
    let alone = known.alone.as_ref();
    context.publish(vec![
        Reading::new("wavelink.connected", true),
        Reading::new("wavelink.channels", rows(&known.channels)),
        Reading::new("wavelink.mixes", rows(&known.mixes)),
        Reading::new("wavelink.inputs", inputs),
        Reading::new("wavelink.sends", sends),
        Reading::new("wavelink.mix", mixes.first().map(|mix| mix.id.as_str())),
        Reading::new("wavelink.soloed", alone.map(|(id, _)| id.as_str())),
        Reading::new("wavelink.silenced", alone.map(|(_, count)| *count)),
        Reading::new(
            "wavelink.muted",
            json!(known.muted.now().map(|(_, name)| name)),
        ),
    ]);
}

#[cfg(test)]
mod tests;
