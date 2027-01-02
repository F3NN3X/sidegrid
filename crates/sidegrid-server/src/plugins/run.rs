//! One ask of a plugin: what is listed under `get` is asked for, the script makes values of it, and may ask for what is listed under
//! `then` on the way.
use super::device::Device;
use super::door::{No, repeats};
use super::keys::Repeated;
use super::live::has_cookie;
use super::one::One;
use super::sending::Sends;
use super::worker::SOON;
use crate::values::plugins::Watched;
use serde_json::{Map, Value, json};
use sidegrid_scripts::{Extras, Helper, Limits, Load, Outcome, Script, Trouble};
use sidegrid_sources::asking::Fail;
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::time::Duration;
use tokio::runtime::Handle;
use tokio::time::timeout;

/// All that an ask gets before the script runs has to be there in this time.
const GETTING: Duration = Duration::from_secs(60);
/// The same of a device, which answers in a moment or not at all.
const READING: Duration = Duration::from_secs(30);
const MISTAKE: &str = "Plugin error. Check Sidegrid's log for details.";

const NOT_SHUT_IN: &str =
    "Can't isolate the script on this PC. Sidegrid blocked it. Check the log.";

/// Why an ask came to nothing.
pub struct Wrong {
    pub say: String,
    pub code: &'static str,
    /// The certificate that nobody accepted.
    pub shows: Option<String>,
    /// For the log, when it is the plugin's own mistake.
    pub log: Option<String>,
    /// The server doesn't take the key.
    pub is_refused: bool,
}

impl Wrong {
    fn asked(no: &No) -> Self {
        let log = match no {
            No::Path(why) => Some(why.clone()),
            No::SignIn(Some(name)) => Some(format!(
                "the answer to the sign-in had no cookie \"{name}\", so it counts as refused"
            )),
            _ => None,
        };
        Self {
            say: no.plain(),
            code: if no.certificate().is_some() {
                "certificate"
            } else {
                "asked"
            },
            shows: no.certificate().map(str::to_string),
            log,
            is_refused: no.is_refused(),
        }
    }

    pub fn script(why: &Trouble) -> Self {
        let (say, code) = match why {
            Trouble::NotShutIn(_) => (NOT_SHUT_IN, "shut-in"),
            _ => (MISTAKE, "script"),
        };
        Self {
            say: say.into(),
            code,
            shows: None,
            log: Some(why.to_string()),
            is_refused: false,
        }
    }

    /// Older readings came, and can't be written.
    pub fn unkept(why: &str) -> Self {
        Self {
            say: "Older readings can't be saved now. Sidegrid tries again by itself.".into(),
            code: "asked",
            shows: None,
            log: Some(format!("its older readings can't be saved: {why}")),
            is_refused: false,
        }
    }

    /// Older readings came, and none of them is fit to be kept. Why is in the log already.
    pub fn unusable() -> Self {
        Self {
            say: "The older readings can't be used. Check Sidegrid's log for details.".into(),
            code: "asked",
            shows: None,
            log: None,
            is_refused: false,
        }
    }

    /// Whether the server wasn't there, which costs little to find out again.
    pub fn is_away(&self) -> bool {
        !matches!(self.code, "script" | "shut-in")
    }
}

/// The script of a connection, once it was read, and the way to ask for it.
pub struct Runs<'a> {
    pub one: &'a One,
    pub helper: Helper,
    pub net: Handle,
    pub script: Option<Script>,
    /// An answer was held back since this was looked at last, because it had a key in it.
    pub repeats: RefCell<Option<String>>,
    /// What there is to say of the answers in the log.
    pub cuts: RefCell<Vec<String>>,
    /// A request got a yes since this was looked at last.
    pub yes: Cell<bool>,
}

fn too_much(why: Trouble) -> No {
    match why {
        Trouble::Big => Fail::Error("the answer is too large".into()).into(),
        _ => No::Form,
    }
}

impl<'a> Runs<'a> {
    pub fn new(one: &'a One, helper: Helper, net: Handle) -> Self {
        Self {
            one,
            helper,
            net,
            script: None,
            repeats: RefCell::default(),
            cuts: RefCell::default(),
            yes: Cell::default(),
        }
    }

    /// Asks for one path, with what `sends` along, unless the connection is over first. `load` is what was read before it and is still held.
    async fn path(
        &self,
        (template, sends): (&str, Option<&Sends>),
        from: &Map<String, Value>,
        as_text: bool,
        load: &Load,
    ) -> Result<Value, No> {
        let door = &self.one.door;
        let url = door.url(template, from)?;
        let bytes = tokio::select! {
            () = self.one.ends() => return Err(No::Over),
            bytes = door.send(url, sends) => bytes?,
        };
        self.yes.set(true);
        self.read(&bytes, as_text, load)
    }

    /// What came back, when the script may have it.
    fn read(&self, bytes: &[u8], as_text: bool, load: &Load) -> Result<Value, No> {
        let keys = self.one.door.keys();
        let text = String::from_utf8_lossy(bytes);
        if let Some(what) = keys.found_in(&text) {
            if let Repeated::Cookie(name) = &what {
                self.cuts.borrow_mut().push(has_cookie(name));
            }
            *self.repeats.borrow_mut() = Some(repeats(&what));
            return Err(No::Key(what));
        }
        if as_text {
            return load.plain(text.into_owned()).map_err(too_much);
        }
        if matches!(text, Cow::Owned(_)) {
            return Err(No::Form);
        }
        load.json(&text).map_err(too_much)
    }

    /// The same of a device.
    async fn device(
        &self,
        device: &Device,
        name: &str,
        (request, every): (&Value, f64),
        load: &Load,
    ) -> Result<Value, No> {
        let got = tokio::select! {
            () = self.one.ends() => return Err(No::Over),
            got = device.ask(name, request, every) => got?,
        };
        if let Some(cut) = got.cut {
            self.cuts.borrow_mut().push(format!("{name}: {cut}"));
        }
        self.read(got.value.to_string().as_bytes(), false, load)
    }

    /// The answers of an ask, by the names plugin.json gives them. One that may be missing is null then.
    async fn get(&self, whose: &str, ask: &Value, load: &Load) -> Result<Map<String, Value>, No> {
        let mut got = Map::new();
        let every = ask["every"].as_f64().unwrap_or(SOON.as_secs_f64());
        for (name, request) in ask["get"].as_object().into_iter().flatten() {
            if let Some(device) = &self.one.door.device {
                let own = format!("{whose}.{name}");
                let answer = match self.device(device, &own, (request, every), load).await {
                    Err(no) if request["mayFail"] == true && no.is_only_this() => Value::Null,
                    answer => answer?,
                };
                got.insert(name.clone(), answer);
                continue;
            }
            let path = request.as_str().or_else(|| request["path"].as_str());
            let as_text = request["as"] == "text";
            let fields = &self.one.door.fields;
            let path = path.unwrap_or_default();
            // Only what plugin.json says is sent: a script has no way to.
            let is_sent = request["method"] == "POST";
            let sends = is_sent.then(|| Sends::new("POST", request, fields));
            let asked = (path, sends.as_ref());
            let answer = self.path(asked, fields, as_text, load).await;
            let answer = match answer {
                Err(no) if request["mayFail"] == true && no.is_only_this() => Value::Null,
                answer => answer?,
            };
            got.insert(name.clone(), answer);
        }
        Ok(got)
    }

    /// The script, read when it isn't yet. It goes on with the notes of the last one.
    fn script(&mut self) -> Result<&mut Script, Trouble> {
        if self.script.is_none() {
            let mut script =
                Script::load(&self.one.brought.script, Limits::default(), &self.helper)?;
            if let Some(notes) = self.one.notes() {
                script.go_on_with(notes);
            }
            self.script = Some(script);
        }
        self.script
            .as_mut()
            .ok_or_else(|| Trouble::Missing("the script".into()))
    }

    /// Whether the script has a function for this.
    pub fn has(&mut self, name: &str) -> Result<bool, Wrong> {
        let script = self.script().map_err(|why| Wrong::script(&why))?;
        Ok(script.exports().iter().any(|(own, _)| own == name))
    }

    /// Has the script read what came over a connection that stays open. It can ask for nothing there. `kept` is what it had of it.
    pub fn hear(
        &mut self,
        name: &str,
        messages: Vec<Value>,
        extras: &Extras,
    ) -> Result<Outcome, Trouble> {
        let mut asker =
            |_: &str, _: &Value| Err(Trouble::Refused("a live connection can't ask".into()));
        self.script()?
            .call(name, &json!({ "messages": messages }), extras, &mut asker)
    }

    /// Does one ask, and gives what the script made of it and what it was given. `last` is what came for the others, and `watched` what
    /// pages show of what it watches.
    pub fn ask(
        &mut self,
        name: &str,
        last: &Map<String, Value>,
        watched: &Watched,
    ) -> Result<(Outcome, Value), Wrong> {
        let one = self.one;
        let ask = &one.brought.plugin["asks"][name];
        // Before anything is asked for: without the script nobody would read it.
        self.script().map_err(|why| Wrong::script(&why))?;
        let (net, load) = (self.net.clone(), Load::default());
        let longest = one.door.device.as_ref().map_or(GETTING, |_| READING);
        let got = net.block_on(async { timeout(longest, self.get(name, ask, &load)).await });
        let late = |_| No::Net(Fail::Error("it did not answer in time".into()));
        let got = got.map_err(late).and_then(|got| got);
        let got = Value::Object(got.map_err(|no| Wrong::asked(&no))?);
        let extras = extras(one, last.clone(), watched);
        let mut script = self.script.take();
        let mut failed = None;
        let mut asker = |what: &str, given: &Value| {
            let refused = |why: String| Trouble::Refused(why);
            let path = ask["then"][what].as_str();
            let path = path.ok_or_else(|| refused(format!("\"{what}\" is not listed")))?;
            let none = Map::new();
            let given = given.as_object().unwrap_or(&none);
            // Each of these is let go of before the next one, and what the ask began with isn't.
            let load = load.clone();
            let asked = self.path((path, None), given, false, &load);
            net.block_on(asked).map_err(|no| {
                let why = no.plain();
                failed = Some(no);
                refused(why)
            })
        };
        let done = match script.as_mut() {
            Some(script) => script.call(name, &got, &extras, &mut asker),
            None => Err(Trouble::Missing(name.into())),
        };
        self.script = script;
        // A script that has nothing because it got no answer is told of as that.
        let done = done.map_err(|why| match failed.filter(|_| is_thrown(&why)) {
            Some(no) => Wrong::asked(&no),
            None => Wrong::script(&why),
        });
        Ok((done?, got))
    }
}

/// What a function gets beside what came.
pub fn extras(one: &One, last: Map<String, Value>, watched: &Watched) -> Extras {
    let watched = watched.iter();
    let watched = watched.map(|(name, all)| (name.clone(), all.iter().cloned().collect()));
    Extras {
        last,
        fields: one.door.fields.clone(),
        watched: watched.collect(),
        ..Extras::default()
    }
}

fn is_thrown(why: &Trouble) -> bool {
    matches!(why, Trouble::Thrown { .. })
}
