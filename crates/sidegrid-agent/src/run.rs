//! What the program does each time an agent starts it:
//!
//!   sidegrid-hook hook claude|codex --at=<data folder>        tells what the agent did, and prints nothing
//!   sidegrid-hook permission claude|codex --at=<data folder>  the same, and prints a person's answer when a display may give one
//!   sidegrid-hook statusline --at=<data folder> [--wrap=<command>]
//!                                                             tells the numbers, and runs the user's own command as before
use crate::ask::{self, Request, Wanted};
use crate::signed::{For, Key, is_signed, nonce, print, proof};
use crate::wrap::given;
use crate::{Agent, Said, event, http, input, key, numbers, shell};
use serde::Deserialize;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const SAY: &str = "/api/agents/said";
pub const ASK: &str = "/api/agents/asked";
/// The program never tries longer to tell something.
const POST: Duration = Duration::from_secs(1);
/// Codex waits for it each time, whatever happened. Claude Code goes on.
const POST_CODEX: Duration = Duration::from_millis(300);
/// How long it waits for a person. The server is done sooner, and the agent ends the program later.
const ANSWER: Duration = Duration::from_secs(28);

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |d| d.as_millis() as u64)
}

/// The server that runs on a data folder.
struct Server {
    port: u16,
    key: Key,
}

/// Of `state/run.json`. The token that is in it is the app's, and is never read here.
#[derive(Deserialize)]
struct Run {
    port: u16,
}

impl Server {
    /// None when there is none. The app takes the file away when it stops, so then nothing is waited for.
    fn find(args: &[String]) -> Option<Self> {
        let data = PathBuf::from(given(args, "--at=")?);
        let run = std::fs::read(data.join("state").join("run.json")).ok()?;
        let Run { port } = serde_json::from_slice(&run).ok()?;
        let key = key::open(&std::fs::read(key::file(&data)).ok()?)?;
        Some(Self { port, key })
    }

    fn ask(&self, path: &str, nonce: &str, body: &[u8], within: Duration) -> Option<Vec<u8>> {
        let proof = proof(&self.key, path, nonce, now());
        http::ask(self.port, path, &proof, body, within)
    }

    fn say(&self, nonce: &str, said: &Said, within: Duration) -> Option<Vec<u8>> {
        self.ask(SAY, nonce, &serde_json::to_vec(said).ok()?, within)
    }

    /// A person's answer. First the server only hears that something is asked. What it is goes to one that has a display for it, and that
    /// proves it is ours. When it doesn't, the agent has lost no time.
    fn permission(&self, agent: Agent, said: &[u8], at: u64) -> Option<String> {
        let event = event::event(agent, said, at)?;
        let (session, project) = (event.session.clone(), event.project.clone());
        let asked = nonce()?;
        let answer = self.say(&asked, &Said::Event(event), POST)?;
        let Wanted { wanted } = serde_json::from_slice(&answer).ok()?;
        if !is_signed(&self.key, For::Wanted, &[&asked], &wanted?) {
            return None;
        }
        let (tool, fields) = ask::asked(said)?;
        let request = Request {
            agent,
            session,
            project,
            tool,
            fields,
        };
        let nonce = nonce()?;
        let body = serde_json::to_vec(&request).ok()?;
        let answer = self.ask(ASK, &nonce, &body, ANSWER)?;
        ask::decision(&self.key, &nonce, &print(&body), &answer)
    }
}

/// Tells the numbers beside the user's own command, so neither waits for the other.
fn statusline(args: &[String], said: &[u8], at: u64) {
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let numbers = numbers::numbers(said, at)?;
            Server::find(args)?.say(&nonce()?, &Said::Numbers(numbers), POST)
        });
        // It is wrapped as it stood in the settings, with its quotes.
        let own = given(args, "--wrap=").and_then(|own| serde_json::from_str::<String>(&own).ok());
        if let Some(own) = own.filter(|own| !own.trim().is_empty()) {
            shell::run(&own, said);
        }
    });
}

pub fn run(args: &[String]) {
    let at = now();
    // Read before anything else: an agent takes it for an error when nobody hears what it says.
    let said = input::all();
    let Some((mode, rest)) = args.split_first() else {
        return;
    };
    let agent = rest.first().and_then(|id| Agent::of(id));
    match (mode.as_str(), agent) {
        ("hook", Some(agent)) => {
            let told = || {
                let event = event::event(agent, &said, at)?;
                let within = match agent {
                    Agent::Claude => POST,
                    Agent::Codex => POST_CODEX,
                };
                Server::find(rest)?.say(&nonce()?, &Said::Event(event), within)
            };
            told();
        }
        ("permission", Some(agent)) => {
            let decided = Server::find(rest).and_then(|s| s.permission(agent, &said, at));
            if let Some(decision) = decided {
                println!("{decision}");
            }
        }
        ("statusline", _) => statusline(rest, &said, at),
        _ => {}
    }
}
