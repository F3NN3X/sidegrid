//! What is written into the settings of the agents, and how it is known again. The mark is the name of the program that is started. What
//! 1.x wrote has another one: it is never taken for ours, and only goes when somebody asks for that (`of_1x.rs`). What another Sidegrid
//! wrote, which has another data folder, stays.
use super::text::{self, Empty, Node, Twice};
use serde_json::{Value, json};
use sidegrid_agent::{Agent, wrap};
use std::path::{Path, PathBuf};

pub const PROGRAM: &str = "sidegrid-hook.exe";
/// What the programs of 1.x are called.
pub const NAMES_OF_1X: [&str; 3] = ["sidegrid-agent", "ips-agent", "agent-status.mjs"];

const PERMISSION: &str = "PermissionRequest";
/// What an agent tells us of. Only what 1.x asks for too: one that an agent doesn't know can make it drop all of its settings.
const CLAUDE: [&str; 10] = [
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    PERMISSION,
    "Notification",
    "Stop",
    "StopFailure",
    "SessionEnd",
];
const CODEX: [&str; 8] = [
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    PERMISSION,
    "Stop",
    "Interrupt",
    "SessionEnd",
];
pub const LINE: &str = "statusLine";

const LINE_OF_1X: &str = "The line below Claude Code's prompt belongs to InfoPanel Studio and stays as it is. Limits, cost and how full a session is come from that line, so they are not known for Claude Code while InfoPanel Studio has it.";
/// What is said where 1.x wrapped our line in one of its own. Only 1.x can give it back.
pub const LINE_IN_1X: &str = "InfoPanel Studio has Sidegrid's line below Claude Code's prompt inside its own, so switch the coding agents off in InfoPanel Studio first, and then here.";
const LINE_OF_ANOTHER: &str = "The line below Claude Code's prompt belongs to another Sidegrid on this PC, one with a data folder of its own, and stays as it is. Limits, cost and how full a session is are only known there.";
const LINE_OTHER: &str = "The line below Claude Code's prompt is set in a way that Sidegrid doesn't know, so it stays as it is. Limits, cost and how full a session is are not known for Claude Code.";

/// How the program is started.
pub struct Start {
    pub program: PathBuf,
    /// The data folder, where the program finds the server.
    pub data: PathBuf,
    /// The preview's, when everything here came from it: what it wrote is this one's to take out, once somebody switches the agents on here.
    pub before: Option<PathBuf>,
    /// The agents run a line with PowerShell, because there is no Git Bash.
    pub by_powershell: bool,
}

/// One thing that is written: under which name, and what.
#[derive(Clone, PartialEq, Eq)]
pub struct Line {
    pub name: String,
    pub text: String,
}

/// What a file is with our lines in it.
#[derive(Default)]
pub struct Added {
    pub text: String,
    pub lines: Vec<Line>,
    pub empty: Empty,
    /// What isn't written, and why.
    pub note: Option<&'static str>,
}

fn quoted(text: &str) -> String {
    Value::from(text).to_string()
}

impl Start {
    fn at(&self) -> String {
        format!("--at={}", wrap::wrap(&self.data.to_string_lossy()))
    }

    fn forward(&self) -> String {
        self.program.to_string_lossy().replace('\\', "/")
    }

    /// What is in the list of an event. Claude Code starts the program itself, without a shell, and goes on without waiting for it. Only
    /// an answer is waited for, and the end of a session, which nothing outlives.
    fn hook(&self, agent: Agent, event: &str) -> String {
        let is_asked = event == PERMISSION;
        let mode = if is_asked { "permission" } else { "hook" };
        let seconds = match event {
            PERMISSION => 30,
            // Codex takes no more for these two.
            "SessionEnd" | "Interrupt" => 3,
            _ => 5,
        };
        let how = match agent {
            Agent::Claude => {
                let args = json!([mode, agent.id(), self.at()]);
                let program = quoted(&self.forward());
                let goes_on = !is_asked && event != "SessionEnd";
                let goes_on = if goes_on { r#", "async": true"# } else { "" };
                format!(r#""command": {program}, "args": {args}, "timeout": {seconds}{goes_on}"#)
            }
            Agent::Codex => {
                let program = self.program.display();
                let line = format!("\"{program}\" {mode} {} {}", agent.id(), self.at());
                format!(r#""command": {}, "timeout": {seconds}"#, quoted(&line))
            }
        };
        format!(r#"{{"hooks": [{{"type": "command", {how}}}]}}"#)
    }

    /// The line below Claude Code's prompt, which runs the user's own one too. `own` is that as it stands in the file, with its quotes.
    pub fn line(&self, own: Option<&str>) -> String {
        let mut program = self.forward();
        let is_plain = |c: char| c.is_ascii_alphanumeric() || "/:._-".contains(c);
        if !program.chars().all(is_plain) {
            // A shell still reads these two between quotes.
            let (call, escape) = match self.by_powershell {
                true => ("& ", "`"),
                false => ("", "\\"),
            };
            let one = |c: char| match c {
                '$' | '`' => format!("{escape}{c}"),
                c => c.to_string(),
            };
            let escaped: String = program.chars().map(one).collect();
            program = format!("{call}\"{escaped}\"");
        }
        let own = own.map(|own| format!(" --wrap={}", wrap::wrap(own)));
        let own = own.unwrap_or_default();
        quoted(&format!("{program} statusline {}{own}", self.at()))
    }
}

/// Whether a line of our program is one to look at, by the data folder in it. That is empty when none can be read.
pub type Whose<'a> = &'a dyn Fn(&str) -> bool;

/// Every one there is.
pub const ANYBODY: Whose<'static> = &|_| true;

fn is_same_folder(a: &str, b: &Path) -> bool {
    let plain = |path: &str| {
        path.replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase()
    };
    plain(a) == plain(&b.to_string_lossy())
}

impl Start {
    /// Whether it is this server's. One for a data folder that isn't there any more is nobody else's, so it is too.
    pub fn is_mine(&self, data: &str) -> bool {
        is_same_folder(data, &self.data) || self.is_before(data) || !Path::new(data).is_dir()
    }

    fn is_before(&self, data: &str) -> bool {
        let before = self.before.as_deref();
        before.is_some_and(|before| is_same_folder(data, before))
    }

    /// Whether all of ours in a file is what the preview wrote.
    pub fn is_only_before(&self, text: &str) -> bool {
        let none = |whose: Whose| ours(text, whose).is_some_and(|all| all.is_empty());
        !none(&|data| self.is_before(data))
            && none(&|data| self.is_mine(data) && !self.is_before(data))
    }
}

/// The data folder in what our program is started with.
fn data_of<'a>(mut words: impl Iterator<Item = &'a str>) -> String {
    let at = words.find_map(|w| w.strip_prefix("--at="));
    at.and_then(wrap::unwrap).unwrap_or_default()
}

/// Whether a path is our program.
fn is_program(path: &str) -> bool {
    let name = path.rsplit(['/', '\\']).next();
    name.is_some_and(|name| name.eq_ignore_ascii_case(PROGRAM))
}

/// Whether what a shell is given starts our program.
fn is_our_command(command: &str, whose: Whose) -> bool {
    let start = command.trim_start().trim_start_matches("& ");
    let program = match start.strip_prefix('"') {
        Some(rest) => rest.split('"').next(),
        None => start.split_whitespace().next(),
    };
    program.is_some_and(is_program) && whose(&data_of(command.split_whitespace()))
}

fn is_ours(hook: &Value, whose: Whose) -> bool {
    let Some(command) = hook.get("command").and_then(Value::as_str) else {
        return false;
    };
    // With arguments beside it, it is a path and nothing else.
    let Some(args) = hook.get("args") else {
        return is_our_command(command, whose);
    };
    let args = args.as_array().into_iter().flatten();
    is_program(command) && whose(&data_of(args.filter_map(Value::as_str)))
}

/// What a line runs that it is wrapped around, as it is written there.
fn wrapped(command: &str) -> Option<String> {
    let mut words = command.split_whitespace();
    wrap::unwrap(words.find_map(|w| w.strip_prefix("--wrap="))?)
}

/// Whether 1.x took our line below the prompt for the user's own, and runs it from one of its own now. It wraps the command itself, not
/// as it stood in the file.
fn is_line_in_1x(command: &str, whose: Whose) -> bool {
    let is_its = NAMES_OF_1X.iter().any(|name| command.contains(name));
    is_its && wrapped(command).is_some_and(|own| is_our_command(&own, whose))
}

/// The same for a whole file.
pub fn is_in_1x(text: &str, whose: Whose) -> bool {
    let top: Value = serde_json::from_str(text).unwrap_or_default();
    let command = top[LINE]["command"].as_str();
    command.is_some_and(|command| is_line_in_1x(command, whose))
}

/// The user's own line that is wrapped in ours, as it stood in the file. None: there was none.
fn own_line(command: &str) -> Option<String> {
    let own = wrapped(command)?;
    serde_json::from_str::<String>(&own).ok()?;
    Some(own)
}

/// Whether a hook is one to take out.
type IsHook<'a> = &'a dyn Fn(&Value) -> bool;

/// The way to the first of these hooks, or to its whole group when nothing else is in that. Also when a name is there twice.
fn first_hook(text: &str, top: &Node, is_it: IsHook) -> Option<Vec<usize>> {
    let events = top.members().iter().enumerate();
    let events = events.filter(|(_, hooks)| hooks.name == "hooks");
    let groups = events.flat_map(|(h, hooks)| {
        let events = hooks.value.members().iter().enumerate();
        events.flat_map(move |(e, event)| {
            let groups = event.value.list().unwrap_or_default().iter().enumerate();
            groups.map(move |(g, group)| (vec![h, e, g], group))
        })
    });
    groups
        .filter_map(|(mut way, group)| {
            let hooks = group.members().iter().position(|m| m.name == "hooks")?;
            let all = group.members()[hooks].value.list()?;
            let ours: Vec<bool> = {
                let is = |hook: &Node| is_it(&hook.value(text));
                all.iter().map(is).collect()
            };
            let first = ours.iter().position(|is| *is)?;
            if ours.contains(&false) {
                way.extend([hooks, first]);
            }
            Some(way)
        })
        .next()
}

/// What a line below the prompt that is taken out has inside: the user's own one, as it is written in the file, or nothing.
pub enum OwnLine {
    Is(String),
    None,
}

/// Whether a line below the prompt is one to take out, and what is in it then.
type IsLine<'a> = &'a dyn Fn(&str) -> Option<OwnLine>;

/// Where that is: the member, and its command.
fn first_line(
    text: &str,
    top: &Node,
    is_it: IsLine,
) -> Option<(usize, std::ops::Range<usize>, OwnLine)> {
    let mut all = top.members().iter().enumerate();
    all.find_map(|(i, member)| {
        let command = member.value.member("command").ok()??;
        let line = command.value(text);
        let own = is_it(line.as_str().filter(|_| member.name == LINE)?)?;
        Some((i, command.span.clone(), own))
    })
}

/// A file without what was taken out, and that as it stood there.
pub struct Found {
    pub text: String,
    pub lines: Vec<Line>,
}

/// Takes these hooks and this line below the prompt out, and nothing else. None when the file can't be read.
pub fn take_all(text: &str, empty: &Empty, hook: IsHook, line: IsLine) -> Option<Found> {
    let mut left = text.to_string();
    let mut top = text::read(&left)?;
    let mut lines = Vec::new();
    while let Some(way) = first_hook(&left, &top, hook) {
        let event = &top.members().get(way[0])?.value.members().get(way[1])?.name;
        lines.push(Line {
            name: format!("hooks.{event}"),
            text: text::part(&left, &top, &way)?.to_string(),
        });
        left = text::take(&left, &way, empty)?;
        top = text::read(&left)?;
    }
    while let Some((at, place, own)) = first_line(&left, &top, line) {
        lines.push(Line {
            name: format!("{LINE}.command"),
            text: left[place.clone()].to_string(),
        });
        left = match own {
            OwnLine::Is(own) => text::change(&left, place, &own),
            OwnLine::None => text::take(&left, &[at], empty)?,
        };
        top = text::read(&left)?;
    }
    Some(Found { text: left, lines })
}

/// What somebody set beside our line below the prompt where there was no line before. Without a command it is nothing, so it goes with ours.
pub fn beside_ours(text: &str, whose: Whose) -> Option<String> {
    let top: Value = serde_json::from_str(text).ok()?;
    let line = top[LINE].as_object()?;
    let command = line.get("command")?.as_str()?;
    if !is_our_command(command, whose) || own_line(command).is_some() {
        return None;
    }
    let others = line
        .iter()
        .filter(|(name, _)| !["type", "command"].contains(&name.as_str()));
    let others: Vec<_> = others.map(|(name, is)| format!("{name}: {is}")).collect();
    (!others.is_empty()).then(|| others.join(", "))
}

/// The file without anything of ours, and whether something was in it. None when it can't be read.
pub fn without(text: &str, empty: &Empty, whose: Whose) -> Option<(String, bool)> {
    let hook = |hook: &Value| is_ours(hook, whose);
    let line = |line: &str| {
        let own = || own_line(line).map_or(OwnLine::None, OwnLine::Is);
        is_our_command(line, whose).then(own)
    };
    let found = take_all(text, empty, &hook, &line)?;
    let had = !found.lines.is_empty();
    Some((found.text, had))
}

/// All that is ours in a file: under which name, and what. The order of what is in it is no matter, and neither are blanks.
pub fn ours(text: &str, whose: Whose) -> Option<Vec<(String, Value)>> {
    let top: Value = serde_json::from_str(text).ok()?;
    let mut all = Vec::new();
    for (event, groups) in top["hooks"].as_object().into_iter().flatten() {
        for group in groups.as_array().into_iter().flatten() {
            let hooks = group["hooks"].as_array().into_iter().flatten();
            let ours = hooks.filter(|hook| is_ours(hook, whose));
            all.extend(ours.map(|hook| (event.clone(), hook.clone())));
        }
    }
    let line = &top[LINE]["command"];
    let is_it = |line| is_our_command(line, whose);
    if line.as_str().is_some_and(is_it) {
        all.push((LINE.into(), line.clone()));
    }
    all.sort_by(|(a, _), (b, _)| a.cmp(b));
    Some(all)
}

fn place_of(node: &Node, name: &str) -> Result<Option<usize>, Twice> {
    node.member(name)?;
    Ok(node.members().iter().position(|m| m.name == name))
}

impl Added {
    /// Puts it in the list of its event, which is made when it isn't there.
    fn hook(&mut self, event: &str, hook: &str) -> Option<()> {
        let top = text::read(&self.text)?;
        let Some(hooks) = place_of(&top, "hooks").ok()? else {
            self.text = text::put(&self.text, &[], r#""hooks": {}"#, &mut self.empty)?;
            self.hook(event, hook)?;
            // It wasn't there, so it goes with the last that is in it.
            self.empty.remove("/hooks");
            return Some(());
        };
        let all = &top.members()[hooks].value;
        if !matches!(all.kind, text::Kind::Object(_)) {
            return None;
        }
        let (way, what) = match place_of(all, event).ok()? {
            Some(at) => {
                all.members()[at].value.list()?;
                (vec![hooks, at], hook.to_string())
            }
            None => (vec![hooks], format!("{}: [{hook}]", quoted(event))),
        };
        self.text = text::put(&self.text, &way, &what, &mut self.empty)?;
        self.lines.push(Line {
            name: format!("hooks.{event}"),
            text: hook.to_string(),
        });
        Some(())
    }

    /// Where the command is that ours goes in the place of, and what is there now. An error when it is set in another way, and what is
    /// said about it.
    fn there(
        &self,
        top: &Node,
        start: &Start,
    ) -> Result<(std::ops::Range<usize>, OwnLine), &'static str> {
        let line = top.member(LINE).ok().flatten().ok_or(LINE_OTHER)?;
        let command = line.member("command").ok().flatten();
        let command = command.ok_or(LINE_OTHER)?;
        let line = command.value(&self.text);
        let line = line.as_str().ok_or(LINE_OTHER)?;
        if is_line_in_1x(line, &|data| start.is_mine(data)) {
            return Err(LINE_IN_1X);
        }
        if NAMES_OF_1X.iter().any(|name| line.contains(name)) {
            return Err(LINE_OF_1X);
        }
        let place = command.span.clone();
        if is_our_command(line, &|data| start.is_mine(data)) {
            return Ok((place, OwnLine::None));
        }
        if is_our_command(line, ANYBODY) {
            return Err(LINE_OF_ANOTHER);
        }
        let own = self.text[place.clone()].to_string();
        Ok((place, OwnLine::Is(own)))
    }

    fn line(&mut self, start: &Start) -> Option<()> {
        let top = text::read(&self.text)?;
        let line = if place_of(&top, LINE) == Ok(None) {
            let line = start.line(None);
            let what = format!(r#""{LINE}": {{"type": "command", "command": {line}}}"#);
            self.text = text::put(&self.text, &[], &what, &mut self.empty)?;
            line
        } else {
            let (place, own) = match self.there(&top, start) {
                Ok(there) => there,
                Err(note) => {
                    self.note = Some(note);
                    return Some(());
                }
            };
            let line = match &own {
                OwnLine::Is(own) => start.line(Some(own)),
                OwnLine::None => start.line(None),
            };
            self.text = text::change(&self.text, place, &line);
            line
        };
        self.lines.push(Line {
            name: format!("{LINE}.command"),
            text: line,
        });
        Some(())
    }
}

/// A file with our lines in it as they are written now, and whether it had some. Where our line below the prompt has none of the user's in
/// it, only its command changes: what they set beside that stays. `empty` is what is known of it from before. None when it is written in a
/// way that we don't know.
pub fn with(agent: Agent, text: &str, empty: &Empty, start: &Start) -> Option<(Added, bool)> {
    let whose: Whose = &|data| start.is_mine(data);
    let (out, had) = without(text, empty, whose)?;
    // Of two lines it isn't sure which one counts, so ours is not the one that stays.
    let is_one = text::read(text)?.member(LINE).is_ok();
    let hook = |hook: &Value| is_ours(hook, whose);
    let line = |line: &str| {
        let own = own_line(line).map(OwnLine::Is);
        let own = || own.or((!is_one).then_some(OwnLine::None));
        is_our_command(line, whose).then(own)?
    };
    let mut added = Added {
        text: take_all(text, empty, &hook, &line)?.text,
        ..Added::default()
    };
    // What was in the file when it had nothing in it is only seen again when our line is out too.
    let top = empty.get_key_value("");
    added
        .empty
        .extend(top.map(|(way, was)| (way.clone(), was.clone())));
    let events: &[&str] = match agent {
        Agent::Claude => &CLAUDE,
        Agent::Codex => &CODEX,
    };
    for event in events {
        added.hook(event, &start.hook(agent, event))?;
    }
    if agent == Agent::Claude {
        added.line(start)?;
    }
    // Before anything is written it is tried whether all of it comes out again.
    let (back, _) = without(&added.text, &added.empty, whose)?;
    (back == out).then_some((added, had))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start() -> Start {
        Start {
            program: r"C:\Program Files\Sidegrid\sidegrid-hook.exe".into(),
            data: r"C:\Users\someone\data".into(),
            before: None,
            by_powershell: false,
        }
    }

    /// For a file that nothing of ours was in before.
    fn first(agent: Agent, text: &str) -> Option<Added> {
        Some(with(agent, text, &Empty::new(), &start())?.0)
    }

    const MINE: Whose = &|data| data == r"C:\Users\someone\data";

    fn json(text: &str) -> Value {
        serde_json::from_str(text).expect("JSON")
    }

    const PLAIN: &str =
        "{\n  \"model\": \"opus\",\n  \"permissions\": { \"allow\": [\"Bash(ls:*)\"] }\n}\n";
    /// A hook of 1.x, one of the user's own with a name like ours, and the user's own line, with all kinds of blanks.
    const FULL: &str = r#"{
    "env" : {"A":"\u00e6 \\ \" }{ ][", "B": 1.50},
	"hooks": {
        "PreToolUse": [
            { "matcher": "Bash", "hooks": [ { "type": "command", "command": "my-sidegrid-hook.sh" } ] },
            {"hooks":[{"type":"command","command":"\"C:/old/sidegrid-agent.exe\" hook claude","timeout":5,"async":true}]}
        ],
        "Stop": [ ],
        "Notification": []
    },
    "statusLine": { "type": "command", "padding": 0, "command": "node \"C:\/line.mjs\" --x='\u00e6'" } ,
    "last": null
}"#;

    #[test]
    fn what_goes_in_comes_out_and_nothing_else_moves() {
        let files = [
            PLAIN.to_string(),
            PLAIN.replace('\n', "\r\n"),
            FULL.replace('\n', "\r\n"),
            FULL.into(),
            "{}".into(),
            "{ }\n".into(),
            "{\n}\n".into(),
            r#"{"hooks":{}}"#.into(),
            "{\n\t\"hooks\": {\n\t}\n}".into(),
            r#"{"a":[1,2,{"b":[]}],"hooks":{"Stop":[{"hooks":[]}]}}"#.into(),
        ];
        for file in files {
            for agent in Agent::ALL {
                let added = first(agent, &file).expect(&file);
                let now = json(&added.text);
                for line in &added.lines {
                    assert!(added.text.contains(&line.text), "{}", line.name);
                }
                let stops = now["hooks"]["Stop"].as_array().expect("a list");
                assert!(is_ours(&stops.last().expect("one")["hooks"][0], MINE));
                assert_eq!(now["env"], json(&file)["env"]);
                let (back, had) = without(&added.text, &added.empty, MINE).expect("read");
                assert!(had && back == file, "{back}");
                let untouched = without(&file, &Empty::new(), ANYBODY);
                assert_eq!(untouched, Some((file.clone(), false)));
            }
        }
    }

    #[test]
    fn what_somebody_added_later_stays() {
        let added = first(Agent::Claude, FULL).expect("read");
        let mut lines = added.lines.iter();
        let ours = &lines.find(|l| l.name == "hooks.Stop").expect("one").text;
        // One in a group of its own before ours, and one in ours.
        let other = r#"{"type": "command", "command": "bell"}"#;
        let more = ours.replace("}]}", &format!("}}, {other}]}}"));
        let more = format!("{{\"hooks\": [{other}]}}, {more}");
        let more = added.text.replace(ours, &more);
        let (back, _) = without(&more, &added.empty, MINE).expect("read");
        assert_eq!(
            json(&back)["hooks"]["Stop"].as_array().map(Vec::len),
            Some(2)
        );
        assert!(!back.contains(PROGRAM));
        // Written anew by the agent, in its own way.
        let anew = serde_json::to_string_pretty(&json(&added.text)).expect("written");
        let (back, _) = without(&anew, &added.empty, MINE).expect("read");
        assert_eq!(json(&back), json(FULL));
    }

    #[test]
    fn what_1x_wrote_is_never_ours_and_ours_never_its() {
        let line = r#""statusLine":{"type":"command","command":"\"C:/old/sidegrid-agent.exe\" statusline --wrap=aGk"}"#;
        let added = first(Agent::Claude, &format!("{{{line}}}")).expect("read");
        assert_eq!(added.note, Some(LINE_OF_1X));
        assert!(added.text.contains(line), "it stays");
        // Switched on after us it wraps ours, which has the user's own in it.
        let ours = json(&first(Agent::Claude, FULL).expect("read").text);
        let ours = ours[LINE]["command"].as_str().expect("one").to_string();
        let line = format!(
            r#"\"C:/sidegrid-agent.exe\" statusline --wrap={}"#,
            wrap::wrap(&ours)
        );
        let both = format!(r#"{{"{LINE}":{{"type":"command","command":"{line}"}}}}"#);
        assert!(is_in_1x(&both, MINE) && !is_in_1x(&both, &|_| false));
        let added = first(Agent::Claude, &both).expect("read");
        assert_eq!(added.note, Some(LINE_IN_1X));
        assert!(added.text.contains(&line), "it stays");
        // 1.x takes away every command that has one of its names in it.
        for agent in Agent::ALL {
            for line in first(agent, PLAIN).expect("read").lines {
                let is_its = NAMES_OF_1X.iter().any(|name| line.text.contains(name));
                assert!(!is_its, "{}", line.text);
            }
        }
    }

    /// The user's own hooks and line come through both, and out of the second one as they were before the first.
    #[test]
    fn what_the_preview_wrote_is_swapped_and_the_rest_stays_to_the_byte() {
        let there = std::env::temp_dir();
        let preview = Start {
            data: there.clone(),
            ..start()
        };
        let real = Start {
            before: Some(there),
            ..start()
        };
        for agent in Agent::ALL {
            for file in [PLAIN, FULL] {
                let (first, _) = with(agent, file, &Empty::new(), &preview).expect("read");
                assert!(real.is_only_before(&first.text) && !real.is_only_before(file));
                let mine: Whose = &|data| real.is_mine(data);
                let (now, had) = with(agent, &first.text, &first.empty, &real).expect("read");
                assert!(had && !real.is_only_before(&now.text));
                assert!(!now.text.contains(&preview.at()));
                assert!(now.note.is_none());
                let (back, _) = without(&now.text, &now.empty, mine).expect("read");
                assert_eq!(back, file);
                // Another one that is still used isn't touched.
                let other = with(agent, &first.text, &first.empty, &start()).expect("read");
                assert!(!other.1, "somebody else's");
            }
        }
    }

    #[test]
    fn a_file_that_is_written_in_another_way_is_left_alone() {
        for file in [
            "",
            "[]",
            "{,}",
            "// mine\n{}",
            r#"{"hooks":[]}"#,
            r#"{"hooks":{"Stop":{}}}"#,
            r#"{"hooks":{},"hooks":{}}"#,
            r#"{"hooks":{"Stop":[],"Stop":[]}}"#,
        ] {
            assert!(first(Agent::Claude, file).is_none(), "{file}");
        }
    }
}
