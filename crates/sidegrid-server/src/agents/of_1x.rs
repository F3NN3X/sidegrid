//! What InfoPanel Studio (1.x) wrote into the settings of the agents, from its first version to its last, and taking exactly that out. A
//! line counts only when the whole of it is as 1.x wrote it. One that only names a program of 1.x is somebody's own, and stays.
use super::lines::{self, Found, Line, NAMES_OF_1X, OwnLine};
use super::text::Empty;
use serde_json::Value;
use sidegrid_agent::wrap;
use std::path::Path;

/// A command of 1.x, taken apart.
#[derive(Debug, PartialEq, Eq)]
struct Its {
    /// What it starts, or has Node run.
    program: String,
    /// For the line below the prompt: the user's own one that it runs too.
    own: Option<String>,
}

/// What is between the quotes that a text begins with, and the rest.
fn in_quotes(text: &str) -> Option<(&str, &str)> {
    text.strip_prefix('"')?.split_once('"')
}

fn is_named(path: &str, names: &[&str]) -> bool {
    let name = path.rsplit(['/', '\\']).next().unwrap_or_default();
    names.iter().any(|one| name.eq_ignore_ascii_case(one))
}

/// The program, as 1.x started it: its own, or before that a script with Node.
fn program(command: &str) -> Option<(&str, &str)> {
    let of_node = |rest: &str| rest.starts_with(" \"");
    let script = match command.strip_prefix("node") {
        Some(rest) if of_node(rest) => rest,
        _ => {
            let (first, rest) = in_quotes(command)?;
            if is_named(first, &["sidegrid-agent.exe", "ips-agent.exe"]) {
                return Some((first, rest));
            }
            if !is_named(first, &["node.exe", "node"]) || !of_node(rest) {
                return None;
            }
            rest
        }
    };
    let (script, rest) = in_quotes(&script[1..])?;
    is_named(script, &["agent-status.mjs"]).then_some((script, rest))
}

/// Takes ` --name=` with what may stand behind it off the front, when it is there.
fn option<'a>(rest: &mut &'a str, name: &str, may: fn(char) -> bool) -> Option<&'a str> {
    let given = rest.strip_prefix(name)?;
    let end = given.find(' ').unwrap_or(given.len());
    let (value, left) = given.split_at(end);
    value.chars().all(may).then(|| {
        *rest = left;
        value
    })
}

fn in_a_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || "-_".contains(c)
}

fn in_an_address(c: char) -> bool {
    c.is_ascii_alphanumeric() || "-.:/[]".contains(c)
}

/// The command of a hook.
fn hook(command: &str) -> Option<Its> {
    let (program, rest) = program(command)?;
    let does = [
        " hook claude",
        " hook codex",
        " permission claude",
        " permission codex",
    ];
    let mut rest = does.iter().find_map(|does| rest.strip_prefix(does))?;
    option(&mut rest, " --url=", in_an_address);
    if command.contains(" permission ") {
        option(&mut rest, " --key=", in_a_word);
    }
    rest.is_empty().then(|| Its {
        program: program.into(),
        own: None,
    })
}

/// The line below the prompt. When what it runs can't be read, it isn't one, so that nobody's own line is lost.
fn line(command: &str) -> Option<Its> {
    let (program, rest) = program(command)?;
    let mut rest = rest.strip_prefix(" statusline")?;
    let own = match option(&mut rest, " --wrap=", in_a_word) {
        Some(own) => Some(wrap::unwrap(own)?),
        None => None,
    };
    option(&mut rest, " --url=", in_an_address);
    rest.is_empty().then(|| Its {
        program: program.into(),
        own,
    })
}

fn of_hook(hook_there: &Value) -> Option<Its> {
    let is_command = hook_there["type"] == "command" && hook_there.get("args").is_none();
    hook(hook_there["command"].as_str().filter(|_| is_command)?)
}

/// What a file has of 1.x.
pub struct Taken {
    /// The file without it.
    pub text: String,
    pub lines: Vec<Line>,
    /// None of the programs that these lines start is there any more.
    pub is_gone: bool,
    /// The user's own line below the prompt, which 1.x runs inside its own.
    pub own: Option<String>,
}

/// Whether a program isn't there, or is only what is left of 1.x in a folder that Sidegrid was put into: its server is beside it then. Only
/// one on a drive is looked for: nothing is asked of another PC because a file names it.
fn is_gone(program: &str) -> bool {
    let is_on_a_drive = program.as_bytes().get(1) == Some(&b':');
    let program = Path::new(program);
    is_on_a_drive && !(program.is_file() && !program.with_file_name("sidegrid-server.exe").exists())
}

/// The same file with this command where 1.x has a line below the prompt that runs none of the user's. Only that one is swapped: what
/// somebody set beside it stays.
pub fn swapped(text: &str, empty: &Empty, ours: &str) -> Option<String> {
    Some(take(text, empty, || OwnLine::Is(ours.into()))?.text)
}

fn take(text: &str, empty: &Empty, none: impl Fn() -> OwnLine) -> Option<Found> {
    let is_its = |one: &Value| of_hook(one).is_some();
    let own_line = |command: &str| {
        Some(match line(command)?.own {
            // As it stood there is no longer known: only what it said.
            Some(own) => OwnLine::Is(Value::from(own).to_string()),
            None => none(),
        })
    };
    lines::take_all(text, empty, &is_its, &own_line)
}

/// None: there is nothing of 1.x in it, or it can't be read.
pub fn without(text: &str, empty: &Empty) -> Option<Taken> {
    let Found { text: left, lines } = take(text, empty, || OwnLine::None)?;
    if lines.is_empty() {
        return None;
    }
    let all = commands(text);
    let its = |(is_line, command): &(bool, String)| match is_line {
        true => line(command),
        false => hook(command),
    };
    let its: Vec<Its> = all.iter().filter_map(its).collect();
    Some(Taken {
        text: left,
        lines,
        is_gone: its.iter().all(|one| is_gone(&one.program)),
        own: its.into_iter().find_map(|one| one.own),
    })
}

/// Every command in a file, and whether it is the line below the prompt.
fn commands(text: &str) -> Vec<(bool, String)> {
    let top: Value = serde_json::from_str(text).unwrap_or_default();
    let events = top["hooks"].as_object().into_iter().flatten();
    let groups = events.flat_map(|(_, groups)| groups.as_array().into_iter().flatten());
    let hooks = groups.flat_map(|group| group["hooks"].as_array().into_iter().flatten());
    let hooks = hooks.filter_map(|hook| Some((false, hook["command"].as_str()?.to_string())));
    let line = top[lines::LINE]["command"].as_str();
    hooks
        .chain(line.map(|line| (true, line.to_string())))
        .collect()
}

/// Whether a hook names a program of 1.x in a way that 1.x never wrote it.
pub fn is_like_it(text: &str) -> bool {
    commands(text).iter().any(|(is_line, command)| {
        let is_named = NAMES_OF_1X.iter().any(|name| command.contains(name));
        !is_line && is_named && hook(command).is_none()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_1x_wrote_is_known_as_its() {
        let programs = [
            r#""C:/Users/me too/AppData/Local/Sidegrid/sidegrid-agent.exe""#,
            r#""C:/Users/me/AppData/Local/InfoPanel Studio/ips-agent.exe""#,
            r#""C:/n/node.exe" "E:\app\tools\agent-status.mjs""#,
            r#"node "E:/app/tools/agent-status.mjs""#,
        ];
        let url = "--url=http://127.0.0.1:3922";
        for program in programs {
            for rest in [
                "hook claude".to_string(),
                format!("hook codex {url}"),
                format!("permission claude {url} --key=QzovYQ"),
                "permission codex --key=QzovYQ".into(),
            ] {
                let command = format!("{program} {rest}");
                assert!(hook(&command).is_some(), "{command}");
                assert!(line(&command).is_none());
                // Something more, before or behind it, is somebody's own.
                for other in [
                    format!("{command} && bell"),
                    format!("{command}; bell"),
                    format!("{command} "),
                    format!("bell | {command}"),
                    format!("{command} --url=http://x&bell"),
                    format!("{command} --more"),
                ] {
                    assert_eq!(hook(&other), None, "{other}");
                }
            }
            let own = |rest: &str| line(&format!("{program} statusline{rest}")).map(|its| its.own);
            assert_eq!(own(""), Some(None));
            assert_eq!(own(&format!(" {url}")), Some(None));
            let wrapped = format!(" --wrap={}", wrap::wrap("echo 'æ' \"b\""));
            assert_eq!(own(&wrapped), Some(Some("echo 'æ' \"b\"".into())));
            assert_eq!(
                own(&format!("{wrapped} {url}")),
                Some(Some("echo 'æ' \"b\"".into()))
            );
            assert_eq!(own(" --wrap=a"), None, "what it runs can't be read");
            assert_eq!(own(" --wrap=_w"), None, "nor can this");
            assert_eq!(own(&format!("{wrapped} | more")), None);
        }
        for other in [
            r#""C:/mine/my-sidegrid-agent.exe" hook claude"#,
            r#""C:/mine/sidegrid-agent.exe.cmd" hook claude"#,
            r#""C:/sidegrid-agent.exe/mine.exe" hook claude"#,
            r#"C:/old/sidegrid-agent.exe hook claude"#,
            r#""C:/old/sidegrid-agent.exe" hook claude2"#,
            r#""C:/old/sidegrid-agent.exe" remove-hooks"#,
            r#""C:/old/other.exe" "C:/old/agent-status.mjs" hook claude"#,
            r#"node "C:/mine/other.mjs" "agent-status.mjs" hook claude"#,
            r#"nodemon "C:/old/agent-status.mjs" hook claude"#,
        ] {
            assert_eq!(hook(other), None, "{other}");
        }
    }
}
