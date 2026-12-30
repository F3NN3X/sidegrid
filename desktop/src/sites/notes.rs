//! What a site had stopped here, and which of its requests failed: kept in memory, and written to the log only when its page is loaded
//! again by the button or what draws it fails. Of an address there is only whose server it is, and nothing of what the page is or says.
use serde_json::Value;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::time::Instant;
use tauri::Url;

/// So many different ones are kept, the last ones.
const MOST: usize = 30;
/// So many are on one line of the log.
const ON_A_LINE: usize = 10;
/// No word and no name is written longer: a page can choose them, and would push everything else out of the log.
const WORD: usize = 40;
const NAME: usize = 253;
/// What stands before a domain can be an account, a company or a PC, so only these are written: they say what a server is for.
const PLAIN: [&str; 5] = ["www", "accounts", "login", "auth", "api"];
/// Here it is always the name of a service, but where it is long and has a number in it.
const SERVICES: [&str; 3] = ["google.com", "googleapis.com", "youtube.com"];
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

    /// Sidegrid let the page go there for its sign-in.
    pub fn renews(&self, address: &str) {
        self.add("renewed at".into(), host_of(address));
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

/// The number of the server's answer or the error of the engine, and never the rest of that sentence: a server can write into it.
fn word_of(text: &str) -> Option<&str> {
    let after = |front: &str| text.split_once(front).map(|(_, rest)| rest);
    let (rest, fits): (_, fn(char) -> bool) = match after("a status of ") {
        Some(rest) => (rest, |c| c.is_ascii_digit()),
        None => (after("net::")?, |c| c.is_ascii_uppercase() || c == '_'),
    };
    let word = rest.split(|c| !fits(c)).next()?;
    let word = &word[..word.len().min(WORD)];
    (!word.is_empty()).then_some(word)
}

/// Whose server it is. Of what isn't of the web only what stands before its colon: the rest can be a number or a name.
fn host_of(address: &str) -> String {
    let Ok(url) = Url::parse(address) else {
        return "(no address)".into();
    };
    if !["http", "https", "ws", "wss"].contains(&url.scheme()) {
        return format!("{}:", cut(url.scheme(), WORD));
    }
    let name = url.domain().map(|name| name.trim_end_matches('.'));
    name.and_then(public)
        .unwrap_or_else(|| "(own network)".into())
}

/// A name on the internet: the part that somebody owns, and what of the rest names nobody. None: nobody can own it, as at home.
fn public(name: &str) -> Option<String> {
    let suffix = psl::suffix(name.as_bytes()).filter(psl::Suffix::is_known)?;
    if name.ends_with(".home.arpa") {
        return None;
    }
    // Under one that gives each of its users a name, such as github.io, that name is the user.
    let is_shared = suffix.typ() == Some(psl::Type::Private);
    let whole = if is_shared {
        psl::suffix_str(name)?
    } else {
        psl::domain_str(name)?
    };
    let is_service = SERVICES.contains(&whole);
    let is_told = |part: &str| {
        let is_long = part.len() >= LONG && part.bytes().any(|b| b.is_ascii_digit());
        PLAIN.contains(&part) || is_service && !is_long
    };
    let front = name.strip_suffix(whole)?.split_terminator('.');
    let front = front.map(|part| if is_told(part) { part } else { "*" });
    let parts: Vec<_> = front.chain([whole]).collect();
    Some(cut(&parts.join("."), NAME))
}

fn cut(text: &str, longest: usize) -> String {
    text.chars().take(longest).collect()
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
            &format!("https://{id}.googlevideo.com/play?key=secret"),
        );
    }
    fails(
        "Failed to load resource: net::ERR_TIMED_OUT",
        "https://me:secret@api.example.com/kari#x",
    );
    // What isn't of a request, and what the page itself could have made up.
    fails("kari says hello", "https://api.example/");
    let other = serde_json::json!({ "source": "javascript", "text": refused, "url": "https://api.example/" });
    notes.failed(&serde_json::json!({ "entry": other }));
    notes.stopped("page", "https://login.example.com/kari?token=secret");
    notes.stopped("program", "spotify:user:kari");
    notes.stopped("frame", "kari");
    let said = notes.take();
    assert_eq!(
        said,
        [concat!(
            "a site, before that: stopped frame (no address), 0 s ago; stopped program spotify:, 0 s ago; ",
            "stopped page login.example.com, 0 s ago; ERR_TIMED_OUT api.example.com, 0 s ago; 403 *.googlevideo.com 2 times, 0 s ago"
        )]
    );
    for i in 0..100 {
        notes.stopped("page", &format!("https://a{i}.com/"));
    }
    let said = notes.take();
    assert_eq!(said.len(), 3);
    assert!(said[0].contains("a99.com") && !said.concat().contains("a69.com"));
}

#[test]
fn a_name_says_whose_server_it_is_and_not_whose_account() {
    for (address, told) in [
        ("https://accounts.google.com/x", "accounts.google.com"),
        ("https://jnn-pa.googleapis.com/", "jnn-pa.googleapis.com"),
        ("wss://www.example.co.uk/", "www.example.co.uk"),
        ("https://example.com", "example.com"),
        ("https://kari.example.com/", "*.example.com"),
        ("https://firm.sharepoint.com/", "*.sharepoint.com"),
        ("https://kari.github.io/", "*.github.io"),
        ("https://nas.lan/", "(own network)"),
        ("https://nas/", "(own network)"),
        ("https://pc.home.arpa/", "(own network)"),
        ("http://192.168.1.20:8080/", "(own network)"),
        ("https://[fd00::5]/", "(own network)"),
        ("facetime://+4712345678", "facetime:"),
        ("x://token", "x:"),
    ] {
        assert_eq!(host_of(address), told, "{address}");
    }
}

#[test]
fn nothing_that_a_page_or_a_server_chooses_is_long() {
    let long = "a".repeat(5000);
    assert_eq!(host_of(&format!("{long}:x")).len(), WORD + 1);
    let many = "b.".repeat(3000);
    for address in [
        format!("https://{long}.com/"),
        format!("https://{many}com/"),
    ] {
        assert!(host_of(&address).len() <= NAME, "{}", host_of(&address));
    }
    let word = format!("net::{}", "E".repeat(5000));
    assert_eq!(word_of(&word).map(str::len), Some(WORD));
    let made_up = "the server responded with a status of 403 (net::ERR_KARI)";
    assert_eq!(word_of(made_up), Some("403"));
}
