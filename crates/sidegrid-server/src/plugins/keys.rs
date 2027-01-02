//! The keys of a connection, to be found in what its server answers. A server can repeat what it was sent, such as the headers of a
//! request, and then the answer isn't given to the script.
//!
//! This is no wall: a server that means to can write a key in a form that nobody looks for here (turned round, in pieces, sealed). It
//! holds for one that repeats a key as it came: as it is, in the codes of an address or of JSON, or in the sign-in as it was sent. What
//! a script does with an answer goes nowhere but to the connection's own server and into its values, so that is where it could show.
use super::one::lock;
use sidegrid_formats::percent_decode;
use sidegrid_sources::asking::basic as signed;
use std::collections::VecDeque;
use std::sync::Mutex;

/// A key that is shorter is looked for only within the sign-in: a password such as "admin" is also a word that many answers have.
pub(super) const SHORTEST: usize = 8;

/// So many of a connection's sessions are looked for: a server can still repeat one that was given up.
const SESSIONS: usize = 12;

/// The name of a cookie, and what is looked for.
type Form = (Option<String>, String);

/// What was found.
#[derive(Debug, Clone, PartialEq)]
pub enum Repeated {
    Own,
    /// A cookie, by its name.
    Cookie(String),
}

/// No `Debug`: they are keys.
pub struct Keys {
    own: Vec<String>,
    /// Those that the server gave, the newest last, each in all its forms, with the name of the cookie it came in.
    sessions: Mutex<VecDeque<Vec<Form>>>,
}

impl Keys {
    /// `basic`: the name and the password, when those are sent as one. `pairs`: each secret as it is sent together with its name, which is
    /// looked for however short it is.
    pub fn new<'a>(
        secrets: impl Iterator<Item = &'a str>,
        basic: Option<(String, String)>,
        pairs: Vec<String>,
    ) -> Self {
        // A header comes without the spaces around it.
        let mut all: Vec<_> = secrets.map(|secret| secret.trim().to_string()).collect();
        // Some write a space in an address as a plus.
        let plus = all.iter().filter(|secret| secret.contains(' '));
        let plus: Vec<_> = plus.map(|secret| secret.replace(' ', "+")).collect();
        all.extend(plus);
        if let Some((name, password)) = basic.filter(|(_, password)| !password.is_empty()) {
            let sent = signed(&name, &password);
            let (_, both) = sent.split_once(' ').unwrap_or_default();
            all.push(both.trim_end_matches('=').to_string());
        }
        all.retain(|secret| secret.len() >= SHORTEST);
        all.extend(pairs);
        Self {
            own: all,
            sessions: Mutex::default(),
        }
    }

    /// One more that nobody may be told: what the server gave for the name and the password, each part as it came and with its codes read.
    /// With a part is the name of its cookie, by which it is looked for however short it is.
    pub fn add(&self, parts: &[(Option<&str>, String)]) {
        let forms = |(name, part): &(Option<&str>, String)| {
            let read = Some(percent_decode(part)).filter(|read| read != part);
            let all = [Some(part.clone()), read].into_iter().flatten();
            let named = name.map(|name| format!("{name}={part}"));
            all.filter(|s| s.len() >= SHORTEST)
                .chain(named)
                .map(|form| (name.map(str::to_string), form))
                .collect::<Vec<_>>()
        };
        let mut sessions = lock(&self.sessions);
        sessions.push_back(parts.iter().flat_map(forms).collect());
        while sessions.len() > SESSIONS {
            sessions.pop_front();
        }
    }

    /// Whether one of them is in this text, also when that is JSON, or has JSON in it.
    pub fn are_in(&self, text: &str) -> bool {
        self.found_in(text).is_some()
    }

    /// Which of them is.
    pub fn found_in(&self, text: &str) -> Option<Repeated> {
        let unescaped = || text.contains('\\').then(|| unescaped(text));
        let plain = self.found_in_plain(text);
        plain.or_else(|| self.found_in_plain(&unescaped()?))
    }

    fn found_in_plain(&self, text: &str) -> Option<Repeated> {
        let sessions = lock(&self.sessions);
        let find = |text: &str| {
            if self.own.iter().any(|key| text.contains(key.as_str())) {
                return Some(Repeated::Own);
            }
            let mut all = sessions.iter().flatten();
            let (cookie, _) = all.find(|(_, form)| text.contains(form.as_str()))?;
            Some(cookie.clone().map_or(Repeated::Own, Repeated::Cookie))
        };
        let decoded = || text.contains('%').then(|| percent_decode(text));
        find(text).or_else(|| find(&decoded()?))
    }
}

/// The text with what JSON writes after a backslash as it is meant.
fn unescaped(text: &str) -> String {
    let mut units: Vec<u16> = Vec::with_capacity(text.len());
    let mut rest = text.chars();
    while let Some(c) = rest.next() {
        let c = match (c, if c == '\\' { rest.next() } else { None }) {
            (_, Some('u')) => {
                let code = rest.as_str().get(..4);
                let code = code.and_then(|digits| u16::from_str_radix(digits, 16).ok());
                if let Some(code) = code {
                    rest = rest.as_str()[4..].chars();
                    units.push(code);
                }
                continue;
            }
            (_, Some('n')) => '\n',
            (_, Some('t')) => '\t',
            (_, Some(own)) => own,
            (c, None) => c,
        };
        units.extend(c.encode_utf16(&mut [0; 2]).iter());
    }
    String::from_utf16_lossy(&units)
}

#[test]
fn a_key_is_found_in_the_ways_it_is_repeated() {
    let basic = |password: &str| Some(("me".to_string(), password.to_string()));
    let long = Keys::new(
        ["a key/of \"8+\""].into_iter(),
        basic("a key/of \"8+\""),
        Vec::new(),
    );
    for repeated in [
        "X-Key: a key/of \"8+\"",
        "?k=a%20key%2fof%20%228%2B%22&x=100%",
        "?k=a+key/of+\"8+\"",
        "Basic bWU6YSBrZXkvb2YgIjgrIg==",
    ] {
        assert!(long.are_in(repeated), "{repeated}");
    }
    let json = serde_json::json!({ "headers": [{ "a key/of \"8+\"": 1 }] });
    assert!(long.are_in(&json.to_string()));
    assert!(long.are_in(r#"a key\/of \u0022\u0038+\""#));
    assert!(long.are_in(r#"\ud83d\ude00a\u0020key/of \"8+\""#));
    assert!(!long.are_in(r"\u00") && !long.are_in(r"a\"));
    assert!(!long.are_in("a key of 8, 100%"));
    let short = Keys::new(
        ["admin"].into_iter(),
        basic("admin"),
        vec!["p=admin".into()],
    );
    assert!(short.are_in("you sent u=me&p=admin"));
    assert!(!short.are_in("the admin is me:admin") && short.are_in("Basic bWU6YWRtaW4="));
    assert!(!Keys::new([""].into_iter(), basic(""), Vec::new()).are_in("bWU6"));
}

#[test]
fn a_session_is_found_as_it_came_with_its_codes_read_and_with_its_name() {
    let keys = Keys::new([].into_iter(), None, Vec::new());
    keys.add(&[(Some("SID"), "a%2Fb%3Dlong".into())]);
    keys.add(&[
        (Some("SID"), "abc".into()),
        (Some("seal"), "the-second-one".into()),
    ]);
    let found = keys.found_in("is the-second-one");
    assert_eq!(found, Some(Repeated::Cookie("seal".into())));
    assert!(keys.are_in("is a%2Fb%3Dlong") && keys.are_in("is a/b=long"));
    assert!(keys.are_in("Cookie: SID=abc") && !keys.are_in("abc"));
}
