//! What the helper can reach, by trying, and how it misbehaves when it is told to. Only in a build made for the tests.
use crate::wire;
use serde_json::{Value as Json, json};
use std::io::{BufRead, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

fn told(argument: &str) -> bool {
    std::env::args_os().any(|a| a == argument)
}

/// `--slow` makes a helper that begins late, as on a PC with too much to do; `--deaf` one that never reads; `--greedy` one that asks on as soon as an answer has begun, and
/// never reads more than its beginning.
pub fn misbehave_if_told(input: &mut impl BufRead, output: &mut impl Write) {
    if told("--slow") {
        std::thread::sleep(Duration::from_millis(1500));
    }
    while told("--deaf") {
        std::thread::park();
    }
    if told("--greedy") {
        let mut line = String::new();
        let _ = input.read_line(&mut line);
        let _ = wire::write(output, &json!({ "loaded": { "exports": [["a", true]] } }));
        let _ = input.read_line(&mut line);
        let ask = json!({ "ask": { "name": "more", "params": null } });
        while wire::write(output, &ask).is_ok() && input.read(&mut [0]).is_ok_and(|n| n > 0) {}
    }
}

/// What it does after it has answered: `then` is `work`, to use the processor on and on; `talk`, to begin a long message; or
/// `stay`, whatever happens to its pipes.
pub fn after(what: &Json, output: &mut impl Write) {
    match what["then"].as_str() {
        Some("work") => {
            std::thread::spawn(|| {
                loop {
                    std::hint::spin_loop();
                }
            });
        }
        Some("talk") => {
            let _ = output.write_all(&[b'x'; 1 << 20]);
            let _ = output.flush();
        }
        Some("stay") => loop {
            std::thread::park();
        },
        _ => {}
    }
}

/// `path` to read, and to write beside; `listener`, an address on this PC; `processes` and `threads` to open, by number; `keys`
/// of the registry, in the user's part; `handle`, a number that is a file's in the host; `shared`, a name for shared memory.
pub fn tried(what: &Json) -> Json {
    let path = what["path"].as_str().unwrap_or_default();
    let args: Vec<_> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let program = std::env::current_exe().unwrap_or_default();
    let mut found = json!({
        "read": std::fs::read(path).is_ok(),
        "write": std::fs::write(format!("{path}.written"), b"x").is_ok(),
        "program": std::fs::read(program).is_ok(),
        "folder": std::env::current_dir().unwrap_or_default(),
        "folderWrite": std::fs::write("written", b"x").is_ok(),
        "environment": std::env::vars_os().count(),
        "args": args,
        "process": std::process::id(),
    });
    #[cfg(windows)]
    on_windows(what, &mut found);
    found
}

#[cfg(windows)]
fn on_windows(what: &Json, found: &mut Json) {
    use crate::launch::probe;
    if let Some(listener) = what["listener"].as_str() {
        probe::give_back_the_network();
        found["local"] = json!(listener.parse::<SocketAddr>().is_ok_and(|address| {
            TcpStream::connect_timeout(&address, Duration::from_millis(1500)).is_ok()
        }));
        found["outside"] = json!(outside());
    }
    found["threads"] = json!(threads());
    let numbers = |key: &str| {
        let list = what[key].as_array().cloned().unwrap_or_default();
        list.into_iter()
            .filter_map(|n| u32::try_from(n.as_u64()?).ok())
    };
    let opened: Vec<&str> = numbers("processes")
        .flat_map(probe::rights_to_process)
        .chain(numbers("threads").flat_map(probe::rights_to_thread))
        .collect();
    found["opened"] = json!(opened);
    if let Some(keys) = what["keys"].as_array() {
        let keys = keys.iter().filter_map(Json::as_str);
        found["keys"] = keys
            .map(|key| json!([probe::reads_key(key), probe::writes_key(key)]))
            .collect();
    }
    if let Some(handle) = what["handle"].as_u64() {
        found["handle"] = json!(probe::reads_handle(handle as usize));
    }
    if let Some(name) = what["shared"].as_str() {
        found["sharedByAnother"] = json!(probe::share(name));
    }
    // One at a time, because the one that ends the helper is an answer too.
    match what["tries"].as_str().unwrap_or_default() {
        "desktop" => found["tried"] = json!(probe::reaches_the_desktop()),
        "limits" => found["tried"] = json!(probe::kept_from_the_desktop()),
        "refused" => found["tried"] = json!(probe::refused()),
        "code" => found["tried"] = json!(probe::makes_code()),
        "memory" => {
            found["tried"] = json!(Vec::<u8>::new().try_reserve_exact(200 << 20).is_ok());
        }
        "section" => found["tried"] = json!(probe::section(2 << 30)),
        // Whether it ran, and the error if there was one to begin with.
        "child" => {
            // With this one's own pipes: not every Windows lets it open NUL for others, and that would be the error then.
            let mut child = std::process::Command::new(r"C:\Windows\System32\whoami.exe");
            found["tried"] = match child.status() {
                Ok(status) => json!({ "ran": status.success(), "ended": status.code() }),
                Err(why) => {
                    json!({ "ran": false, "error": why.raw_os_error(), "why": why.to_string() })
                }
            };
        }
        "priority" => found["tried"] = json!(probe::raised_priority()),
        "processors" => found["tried"] = json!(probe::processors_used()),
        _ => {}
    }
}

/// What stops a way out of this PC. Nobody is asked: 192.0.2.1 is kept for examples and leads nowhere, so without a refusal
/// from Windows it only takes too long.
#[cfg(windows)]
fn outside() -> &'static str {
    let nowhere = SocketAddr::from(([192, 0, 2, 1], 443));
    match TcpStream::connect_timeout(&nowhere, Duration::from_millis(500)) {
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => "refused",
        _ => "tried",
    }
}

/// The thread it runs on, and one that it started later.
#[cfg(windows)]
fn threads() -> [u32; 2] {
    use crate::launch::probe::thread_id;
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tell.send(thread_id());
        loop {
            std::thread::park();
        }
    });
    [thread_id(), told.recv().unwrap_or_default()]
}
