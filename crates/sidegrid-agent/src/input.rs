//! What the agent tells the program, all of it. An agent that never ends it is not waited for.
use std::io::{IsTerminal, Read};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const LONGEST: Duration = Duration::from_secs(3);
/// More than an agent ever says at once. What comes after it is read, so the agent is never stuck, and not kept.
const MOST: usize = 64 * 1024 * 1024;

pub fn all() -> Vec<u8> {
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        return Vec::new();
    }
    let (send, parts) = mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut stdin = stdin.lock();
        let mut buffer = vec![0u8; 64 * 1024];
        while let Ok(read @ 1..) = stdin.read(&mut buffer) {
            if send.send(buffer[..read].to_vec()).is_err() {
                return;
            }
        }
    });
    let end = Instant::now() + LONGEST;
    let mut all = Vec::new();
    while let Ok(part) = parts.recv_timeout(end.saturating_duration_since(Instant::now())) {
        if all.len() + part.len() <= MOST {
            all.extend_from_slice(&part);
        }
    }
    all
}
