//! What is written into the settings of the agents, and how it is known again. The mark is the name of the program that is started. What
//! 1.x wrote has another one: it is never taken for ours, and stays. So does what another Sidegrid 2 wrote, which has another data folder.
use super::text::{self, Empty, Node, Twice};
use serde_json::{Value, json};
use sidegrid_agent::{Agent, wrap};
use std::path::{Path, PathBuf};

pub const PROGRAM: &str = "sidegrid-hook.exe";
/// What the programs of 1.x are called.
const OF_1X: [&str; 3] = ["sidegrid-agent", "ips-agent", "agent-status.mjs"];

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
const LINE: &str = "statusLine";

const LINE_OF_1X: &str = "The line below Claude Code's prompt belongs to Sidegrid 1 and stays as it is. Limits, cost and how full a session is come from that line, so they are not known for Claude Code while Sidegrid 1 has it.";
/// What is said where 1.x wrapped our line in one of its own. Only 1.x can give it back.
pub const LINE_IN_1X: &str = "Sidegrid 1 has the line of this Sidegrid below Claude Code's prompt inside its own, so switch the coding agents off in Sidegrid 1 first, and then here.";
const LINE_OF_ANOTHER: &str = "The line below Claude Code's prompt belongs to another Sidegrid on this PC, one with a data folder of its own, and stays as it is. Limits, cost and how full a session is are only known there.";
const LINE_OTHER: &str = "The line below Claude Code's prompt is set in a way that Sidegrid doesn't know, so it stays as it is. Limits, cost and how full a session is are not known for Claude Code.";

/// How the program is started.
pub struct Start {
    pub program: PathBuf,
    /// The data folder, where the program finds the server.
    pub data: PathBuf,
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
    fn line(&self, own: Option<&str>) -> String {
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

impl Start {
    /// Whether it is this server's. One for a data folder that isn't there any more is nobody else's, so it is too.
    pub fn is_mine(&self, data: &str) -> bool {
        let plain = |path: &str| {
            path.replace('/', "\\")
                .trim_end_matches('\\')
                .to_lowercase()
        };
        plain(data) == plain(&self.data.to_string_lossy()) || !Path::new(data).is_dir()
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
    let is_its = OF_1X.iter().any(|name| command.contains(name));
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

/// The way to the first hook of ours, or to its whole group when nothing else is in that. Also when a name is there twice.
fn first_of_ours(text: &str, top: &Node, whose: Whose) -> Option<Vec<usize>> {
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
                let is = |hook: &Node| is_ours(&hook.value(text), whose);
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

/// Where our line below the prompt is: the member, and its command.
fn our_line(
    text: &str,
    top: &Node,
    whose: Whose,
) -> Option<(usize, std::ops::Range<usize>, String)> {
    let mut all = top.members().iter().enumerate();
    all.find_map(|(i, member)| {
        let command = member.value.member("command").ok()??;
        let line = command.value(text).as_str()?.to_string();
        let is_it = member.name == LINE && is_our_command(&line, whose);
        is_it.then(|| (i, command.span.clone(), line))
    })
}

/// The file without anything of ours, and whether something was in it. None when it can't be read.
pub fn without(text: &str, empty: &Empty, whose: Whose) -> Option<(String, bool)> {
    let mut left = text.to_string();
    let mut top = text::read(&left)?;
    while let Some(way) = first_of_ours(&left, &top, whose) {
        left = text::take(&left, &way, empty)?;
        top = text::read(&left)?;
    }
    while let Some((at, place, line)) = our_line(&left, &top, whose) {
        left = match own_line(&line) {
            Some(own) => text::change(&left, place, &own),
            None => text::take(&left, &[at], empty)?,
        };
        top = text::read(&left)?;
    }
    let had = left != text;
    Some((left, had))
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

    /// Where the user's own line is. None when it is set in another way, and what is said about it.
    fn own_line(&self, top: &Node, start: &Start) -> Result<std::ops::Range<usize>, &'static str> {
        let line = top.member(LINE).ok().flatten().ok_or(LINE_OTHER)?;
        let command = line.member("command").ok().flatten();
        let command = command.ok_or(LINE_OTHER)?;
        let line = command.value(&self.text);
        let line = line.as_str().ok_or(LINE_OTHER)?;
        if is_line_in_1x(line, &|data| start.is_mine(data)) {
            return Err(LINE_IN_1X);
        }
        if OF_1X.iter().any(|name| line.contains(name)) {
            return Err(LINE_OF_1X);
        }
        if is_our_command(line, ANYBODY) {
            return Err(LINE_OF_ANOTHER);
        }
        Ok(command.span.clone())
    }

    fn line(&mut self, start: &Start) -> Option<()> {
        let top = text::read(&self.text)?;
        let line = if place_of(&top, LINE) == Ok(None) {
            let line = start.line(None);
            let what = format!(r#""{LINE}": {{"type": "command", "command": {line}}}"#);
            self.text = text::put(&self.text, &[], &what, &mut self.empty)?;
            line
        } else {
            let own = match self.own_line(&top, start) {
                Ok(own) => own,
                Err(note) => {
                    self.note = Some(note);
                    return Some(());
                }
            };
            let line = start.line(Some(&self.text[own.clone()]));
            self.text = text::change(&self.text, own, &line);
            line
        };
        self.lines.push(Line {
            name: format!("{LINE}.command"),
            text: line,
        });
        Some(())
    }
}

/// A file that has nothing of ours, with our lines in it. None when it is written in a way that we don't know.
pub fn with(agent: Agent, text: &str, start: &Start) -> Option<Added> {
    let mut added = Added {
        text: text.to_string(),
        ..Added::default()
    };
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
    let (back, _) = without(&added.text, &added.empty, &|data| start.is_mine(data))?;
    (back == text).then_some(added)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start() -> Start {
        Start {
            program: r"C:\Program Files\Sidegrid\sidegrid-hook.exe".into(),
            data: r"C:\Users\someone\data".into(),
            by_powershell: false,
        }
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
                let added = with(agent, &file, &start()).expect(&file);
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
        let added = with(Agent::Claude, FULL, &start()).expect("read");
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
        let added = with(Agent::Claude, &format!("{{{line}}}"), &start()).expect("read");
        assert_eq!(added.note, Some(LINE_OF_1X));
        assert!(added.text.contains(line), "it stays");
        // Switched on after us it wraps ours, which has the user's own in it.
        let ours = json(&with(Agent::Claude, FULL, &start()).expect("read").text);
        let ours = ours[LINE]["command"].as_str().expect("one").to_string();
        let line = format!(
            r#"\"C:/sidegrid-agent.exe\" statusline --wrap={}"#,
            wrap::wrap(&ours)
        );
        let both = format!(r#"{{"{LINE}":{{"type":"command","command":"{line}"}}}}"#);
        assert!(is_in_1x(&both, MINE) && !is_in_1x(&both, &|_| false));
        let added = with(Agent::Claude, &both, &start()).expect("read");
        assert_eq!(added.note, Some(LINE_IN_1X));
        assert!(added.text.contains(&line), "it stays");
        // 1.x takes away every command that has one of its names in it.
        for agent in Agent::ALL {
            for line in with(agent, PLAIN, &start()).expect("read").lines {
                let is_its = OF_1X.iter().any(|name| line.text.contains(name));
                assert!(!is_its, "{}", line.text);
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
            assert!(with(Agent::Claude, file, &start()).is_none(), "{file}");
        }
    }
}
