//! A server that runs already: whether it is this app's, and what is asked of it.
use crate::sites::{Site, Spot};
use serde::Deserialize;
use serde_json::{Value, json};
use sidegrid_server::folder::{self, Taken};
use sidegrid_server::http::own::Me;
use sidegrid_server::pc::{port, process::Process};
use sidegrid_server::run_file::{self, Run};
use sidegrid_server::{client, log};
use std::collections::HashMap;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

pub const PROGRAM: &str = "sidegrid-server.exe";
const ANSWER: Duration = Duration::from_secs(5);
/// For what is said every few seconds, and holds up the windows until it is.
const SAYS: Duration = Duration::from_secs(2);
static SAID: AtomicU64 = AtomicU64::new(0);
/// A library can be large.
const BACKUP: Duration = Duration::from_secs(20 * 60);
/// How long the server gets to stop by itself. It can wait 10 s for a new token of a sign-in, which would be lost.
pub const STOP: Duration = Duration::from_secs(15);
/// An answer that didn't come this often in a row won't come.
pub const MISSES: u32 = 3;
/// How often one that turns the app away is asked again.
const TRIES: u32 = 20;
const AGAIN: Duration = Duration::from_millis(500);

/// The server that lies beside the app.
pub fn program() -> io::Result<PathBuf> {
    Ok(std::env::current_exe()?.with_file_name(PROGRAM))
}

/// The server that has this folder. What the file says may be long gone, and the number another process's by now: it is only believed
/// when someone has the folder, and the process is a server of Sidegrid and has the port. It can be one that lies somewhere else, of
/// a version that was moved.
pub fn server(root: &Path) -> Option<(Process, Run)> {
    if !matches!(folder::hold(root), Err(Taken::Running)) {
        return None;
    }
    let run = run_file::read(root)?;
    let process = Process::open(run.pid)?;
    let ours = is_server(&process.program()?) && port::owns(run.port, run.pid);
    ours.then_some((process, run))
}

/// Whether the server of another folder has this port. Nothing is touched there.
pub fn has_port(root: &Path, port: u16) -> bool {
    run_file::read(root).is_some_and(|run| run.port == port && port::owns(port, run.pid))
}

fn is_server(program: &Path) -> bool {
    let name = program.file_name();
    name.is_some_and(|name| name.eq_ignore_ascii_case(PROGRAM))
}

/// Whether the server is alive: it answers, whatever it says, or it closes the connection because it has too many. One that hangs does
/// neither.
pub fn answers(run: &Run) -> bool {
    match client::ask(run.port, "GET", "/api/status", &[], b"", ANSWER) {
        Ok(_) => true,
        Err(e) => !is_silence(&e) && port::owns(run.port, run.pid),
    }
}

fn is_silence(e: &io::Error) -> bool {
    matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock)
}

fn ask(run: &Run, path: &str, body: &[u8]) -> io::Result<u16> {
    let token = format!("Bearer {}", run.token);
    let headers = [("Authorization", token.as_str())];
    client::ask(run.port, "POST", path, &headers, body, ANSWER).map(|reply| reply.status)
}

/// What changes outside the app when it closes, and what to do first. None: nothing, or the server doesn't say.
pub fn before_quit(run: &Run) -> Option<String> {
    let token = format!("Bearer {}", run.token);
    let headers = [("Authorization", token.as_str())];
    let reply = client::ask(run.port, "GET", "/api/before-quit", &headers, b"", SAYS);
    let reply = reply.ok().filter(|reply| reply.status == 200)?;
    let said: Value = serde_json::from_slice(&reply.body).ok()?;
    said["say"].as_str().map(str::to_string)
}

/// How long the server can wait for a question (`http/arrange.rs`), and some more.
const QUESTION: Duration = Duration::from_secs(30);

/// Which question about the monitors there is now, and how many seconds are left. It waits for one, or until `known` is over.
pub fn question(run: &Run, known: u64) -> io::Result<Option<(u64, u64)>> {
    let token = format!("Bearer {}", run.token);
    let headers = [("Authorization", token.as_str())];
    let path = format!("/api/monitors/question?known={known}");
    let reply = client::ask(run.port, "GET", &path, &headers, b"", QUESTION)?;
    if reply.status != 200 {
        return Err(io::Error::other("the server doesn't say"));
    }
    let said: Value = serde_json::from_slice(&reply.body)?;
    let of = |key: &str| said["question"][key].as_u64();
    Ok(of("id").zip(of("seconds")))
}

/// What somebody chose. None: the question can be seen.
pub fn answer(run: &Run, id: u64, keep: Option<bool>) {
    let mut body = json!({ "id": id });
    if let Some(keep) = keep {
        body["keep"] = keep.into();
    }
    let token = format!("Bearer {}", run.token);
    let headers = [
        ("Authorization", token.as_str()),
        ("Content-Type", "application/json"),
    ];
    let (path, body) = ("/api/monitors/question", body.to_string());
    // Without it the monitors go back.
    let _ = client::ask(run.port, "PUT", path, &headers, body.as_bytes(), ANSWER);
}

/// Has the server make the backup before an update. When it can't, it says why.
pub fn back_up(run: &Run) -> Result<(), String> {
    let token = format!("Bearer {}", run.token);
    let headers = [("Authorization", token.as_str())];
    let (path, body) = ("/api/backups", br#"{"update":true}"#);
    let reply = client::ask(run.port, "POST", path, &headers, body, BACKUP);
    let reply = reply.map_err(|e| format!("the server doesn't answer: {e}."))?;
    if reply.status == 201 {
        return Ok(());
    }
    let said: Option<serde_json::Value> = serde_json::from_slice(&reply.body).ok();
    let say = said.as_ref().and_then(|said| said["error"]["say"].as_str());
    Err(say.unwrap_or("the server doesn't say why.").to_string())
}

/// Another key for the window of this display. What went wrong is said without anything of the answer.
pub fn window_key(run: &Run, id: &str) -> Result<String, String> {
    let token = format!("Bearer {}", run.token);
    let headers = [("Authorization", token.as_str())];
    let path = format!("/api/displays/{id}/window");
    let reply = client::ask(run.port, "POST", &path, &headers, b"", ANSWER);
    let reply = reply.map_err(|e| format!("the server doesn't answer: {e}"))?;
    let said: Option<serde_json::Value> = serde_json::from_slice(&reply.body).ok();
    let key = said.as_ref().and_then(|said| said["key"].as_str());
    let key = key.filter(|_| reply.status == 201).map(str::to_string);
    key.ok_or_else(|| format!("the server gives it no key ({})", reply.status))
}

/// What each card shows that may keep the user signed in.
pub type May = HashMap<Spot, Site>;

/// Those on the user's own network that web pages may be from, and those that may keep the user signed in.
#[derive(Clone)]
pub struct Origins {
    pub pages: Vec<String>,
    pub allowed: Vec<String>,
}

/// What the server says of the sites of a display.
#[derive(Default)]
pub struct Told {
    /// The name of the screen that it shows. None: it shows none.
    pub screen: Option<String>,
    /// The cards that may keep the user signed in, each with its address.
    pub may: May,
    /// None for a display that shows no screen: they aren't told then.
    pub origins: Option<Origins>,
}

/// None when the server doesn't say.
pub fn sites(run: &Run, id: &str) -> Option<Told> {
    #[derive(Deserialize)]
    struct One {
        #[serde(flatten)]
        spot: Spot,
        #[serde(flatten)]
        site: Site,
    }
    #[derive(Deserialize)]
    struct All {
        screen: Option<String>,
        sites: Vec<One>,
        pages: Vec<String>,
        allowed: Vec<String>,
    }
    let token = format!("Bearer {}", run.token);
    let headers = [("Authorization", token.as_str())];
    let path = format!("/api/displays/{id}/sites");
    let reply = client::ask(run.port, "GET", &path, &headers, b"", SAYS).ok()?;
    if reply.status == 404 {
        // It shows no screen any more.
        return Some(Default::default());
    }
    let All {
        screen,
        sites,
        pages,
        allowed,
    } = serde_json::from_slice(&reply.body)
        .ok()
        .filter(|_| reply.status == 200)?;
    let all = sites.into_iter().map(|one| (one.spot, one.site));
    Some(Told {
        screen,
        may: all.collect(),
        origins: Some(Origins { pages, allowed }),
    })
}

/// Says which displays have a window, and whether each is on its monitor. Which of them may have none now. None when the server doesn't say,
/// and then it gives no key either.
pub fn windows(run: &Run, windows: &[(String, bool)]) -> Option<Vec<String>> {
    let token = format!("Bearer {}", run.token);
    let headers = [("Authorization", token.as_str())];
    let one = |(display, seen): &(String, bool)| json!({ "display": display, "seen": seen });
    let all: Vec<_> = windows.iter().map(one).collect();
    let number = SAID.fetch_add(1, Ordering::Relaxed);
    let body = json!({ "app": std::process::id(), "number": number, "windows": all }).to_string();
    let path = "/api/windows";
    let reply = client::ask(run.port, "PUT", path, &headers, body.as_bytes(), SAYS);
    let reply = reply.ok().filter(|reply| reply.status == 200)?;
    let said: Value = serde_json::from_slice(&reply.body).ok()?;
    let away = said["away"].as_array()?.iter().filter_map(Value::as_str);
    Some(away.map(str::to_string).collect())
}

/// Asks the server to stop, and ends it when it doesn't.
pub fn stop(process: &Process, run: Option<&Run>) {
    let asked = run.is_some_and(|run| ask(run, "/api/stop", b"").is_ok());
    if !asked || !process.ended_within(STOP) {
        process.end();
        process.ended();
    }
}

/// The server that has the folder, once it knows this app is the one to watch. One of another version or in another place makes room, and
/// one that doesn't answer is ended. None for one that has no room for the app now: it is asked again.
pub fn join(root: &Path, program: Option<&Path>) -> Option<(Process, Run)> {
    let (process, run) = server(root)?;
    let me = serde_json::to_vec(&Me {
        pid: std::process::id(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        program: program.map(Path::to_path_buf),
    })
    .ok()?;
    let beside = self::program().is_ok_and(|ours| process.runs(&ours));
    let mut silent = 0;
    for _ in 0..TRIES {
        match ask(&run, "/api/app", &me) {
            Ok(204) if beside => return Some((process, run)),
            // It is there, and has no room for now.
            Ok(503) => std::thread::sleep(AGAIN),
            Ok(_) => {
                log::say("another server is there, and has to stop");
                stop(&process, Some(&run));
                return None;
            }
            Err(e) => {
                log::say(&format!("the server that is there doesn't answer: {e}"));
                if !is_silence(&e) && port::owns(run.port, run.pid) {
                    std::thread::sleep(AGAIN);
                    continue;
                }
                silent += 1;
                if silent >= MISSES {
                    break;
                }
            }
        }
    }
    if silent < MISSES {
        // It has no room, but it is well: the next try can find one.
        return None;
    }
    log::say("it is ended");
    stop(&process, None);
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn a_server_is_known_wherever_it_lies() {
        for (path, is) in [
            (r"C:\old\sidegrid-server.exe", true),
            (r"D:\x\Sidegrid-Server.EXE", true),
            (r"C:\old\sidegrid-server.exe\other.exe", false),
            (r"C:\old\node.exe", false),
        ] {
            assert_eq!(is_server(Path::new(path)), is, "{path}");
        }
    }

    #[test]
    fn one_that_closes_is_alive_and_one_that_is_gone_is_not() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let run = Run {
            port: listener.local_addr().expect("its address").port(),
            pid: std::process::id(),
            token: String::new(),
        };
        let closes = std::thread::spawn(move || drop(listener.accept()));
        assert!(!is_silence(&ErrorKind::ConnectionRefused.into()));
        let run_of_another = Run {
            pid: 4,
            ..run.clone()
        };
        assert!(port::owns(run.port, run.pid) && !port::owns(run.port, 4));
        // It accepts one, closes it and is gone after that.
        let _ = client::ask(run.port, "GET", "/", &[], b"", ANSWER);
        closes.join().expect("closed");
        assert!(!answers(&run) && !answers(&run_of_another));
    }
}
