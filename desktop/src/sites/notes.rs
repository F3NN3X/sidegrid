//! What a site had stopped here, and which of its requests failed: kept in memory, and written to the log only when its page is loaded
//! again by the button or what draws it fails. Of an address there is only the host in it, and nothing of what the page is or says.
use serde_json::Value;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::time::Instant;
use tauri::Url;

/// So many different ones are kept, the last ones.
const MOST: usize = 30;
/// So many are on one line of the log.
const ON_A_LINE: usize = 10;
/// A part of a name that is as long and has a number in it is of one PC, one account or one network, and says nothing more.
const LONG: usize = 12;

struct Note {
    /// Stopped here, or the error of a request.
    what: String,
    host: String,
    count: u32,
    last: Instant,
}

#[derive(Default)]
pub struct Notes(RefCell<VecDeque<Note>>);

impl Notes {
    /// Sidegrid stopped this. `kind` is a word of ours.
    pub fn stopped(&self, kind: &str, address: &str) {
        self.add(format!("stopped {kind}"), host_of(address));
    }

    /// What the engine's own log says of a request that failed.
    pub fn failed(&self, said: &Value) {
        let entry = &said["entry"];
        let word = entry["text"].as_str().and_then(word_of);
        if let ("network", Some(word)) = (entry["source"].as_str().unwrap_or_default(), word) {
            let address = entry["url"].as_str().unwrap_or_default();
            self.add(word.into(), host_of(address));
        }
    }

    fn add(&self, what: String, host: String) {
        let mut all = self.0.borrow_mut();
        let before = all
            .iter()
            .position(|one| one.what == what && one.host == host);
        let before = before.and_then(|at| all.remove(at));
        if all.len() == MOST {
            all.pop_front();
        }
        all.push_back(Note {
            what,
            host,
            count: before.map_or(1, |one| one.count.saturating_add(1)),
            last: Instant::now(),
        });
    }

    /// The lines for the log, the newest first. From here on they are said, and begin anew.
    pub fn take(&self) -> Vec<String> {
        let all = self.0.take();
        if all.is_empty() {
            return vec!["a site, before that: nothing stopped, no request failed".into()];
        }
        let one = |note: &Note| {
            let many = match note.count {
                1 => String::new(),
                count => format!(" {count} times"),
            };
            let ago = note.last.elapsed().as_secs();
            format!("{} {}{many}, {ago} s ago", note.what, note.host)
        };
        let all: Vec<_> = all.iter().rev().map(one).collect();
        let lines = all.chunks(ON_A_LINE);
        lines
            .map(|some| format!("a site, before that: {}", some.join("; ")))
            .collect()
    }
}

/// The error of the engine or the number of the server's answer, and never the rest of that sentence.
fn word_of(text: &str) -> Option<&str> {
    let after = |front: &str| text.split_once(front).map(|(_, rest)| rest);
    let (rest, fits): (_, fn(char) -> bool) = match after("net::") {
        Some(rest) => (rest, |c| c.is_ascii_uppercase() || c == '_'),
        None => (after("a status of ")?, |c| c.is_ascii_digit()),
    };
    let word = rest.split(|c| !fits(c)).next()?;
    (!word.is_empty()).then_some(word)
}

/// The name in it. An address without one, such as that of a program, is only what stands before its colon.
fn host_of(address: &str) -> String {
    let Ok(url) = Url::parse(address) else {
        return "(no address)".into();
    };
    let Some(host) = url.host_str() else {
        return format!("{}:", url.scheme());
    };
    let is_own = |part: &&str| part.len() >= LONG && part.bytes().any(|b| b.is_ascii_digit());
    let parts = host.split('.');
    let parts = parts.map(|part| if is_own(&part) { "*" } else { part });
    parts.collect::<Vec<_>>().join(".")
}

#[test]
fn a_note_is_a_word_and_a_host_and_nothing_else() {
    let notes = Notes::default();
    assert_eq!(
        notes.take(),
        ["a site, before that: nothing stopped, no request failed"]
    );
    let fails = |text: &str, url: &str| {
        let entry = serde_json::json!({ "source": "network", "text": text, "url": url });
        notes.failed(&serde_json::json!({ "entry": entry }));
    };
    let refused = "Failed to load resource: the server responded with a status of 403 (kari)";
    for id in ["rr3---sn-abc123", "rr1---sn-xyz789"] {
        fails(
            refused,
            &format!("https://{id}.video.example/play?key=secret"),
        );
    }
    fails(
        "Failed to load resource: net::ERR_TIMED_OUT",
        "https://me:secret@api.example/kari#x",
    );
    // What isn't of a request, and what the page itself could have made up.
    fails("kari says hello", "https://api.example/");
    let other = serde_json::json!({ "source": "javascript", "text": refused, "url": "https://api.example/" });
    notes.failed(&serde_json::json!({ "entry": other }));
    notes.stopped("page", "https://login.example/kari?token=secret");
    notes.stopped("program", "spotify:user:kari");
    notes.stopped("frame", "kari");
    let said = notes.take();
    assert_eq!(
        said,
        [concat!(
            "a site, before that: stopped frame (no address), 0 s ago; stopped program spotify:, 0 s ago; ",
            "stopped page login.example, 0 s ago; ERR_TIMED_OUT api.example, 0 s ago; 403 *.video.example 2 times, 0 s ago"
        )]
    );
    for i in 0..100 {
        notes.stopped("page", &format!("https://a{i}.example/"));
    }
    let said = notes.take();
    assert_eq!(said.len(), 3);
    assert!(said[0].contains("a99.example") && !said.concat().contains("a69.example"));
}
