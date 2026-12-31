//! Which lines of a log can be given away. A line is free text: a name, an address or what a service answered can be anywhere in it. So
//! only a line that is one of these sentences is told, and of what stands in a gap only what is a number, a version or a word of
//! Sidegrid's own. A new line in the program that isn't here is left out, and nothing else happens.
use super::CODES;
use crate::http::table::table;
use crate::logic::BEGINS_AGAIN;

/// A gap: `#` a number, `^` a version, `@` one of Sidegrid's own sources, `!` why one stopped, `~` a route, `%` a place in the program, and
/// `*` anything, which is not told but for the number of an error of Windows.
const SENTENCES: &[&str] = &[
    // The server.
    "listening on port #",
    "moved to port #",
    "port # is given up",
    "stopped",
    "~: #, # ms",
    "this went wrong at %: *",
    "more is written down from here on",
    "no more than usual is written down",
    "cannot write state/run.json: *",
    "it is as it was before",
    "it can't listen again: *",
    "the port can't be taken again, so the server stops",
    "the port can't be kept: *",
    "another version of the app is here, so this server makes room",
    "the app is gone, so the server stops too",
    "the app's file is gone, so the server stops too",
    "the app was gone, and is started again",
    "the app cannot be started again: *",
    "Sidegrid can't read your settings now, so the last ones that worked are used. Another program is probably using the file. Close it, and Sidegrid reads them by itself.",
    "the settings can be read again",
    "the settings are not written again: *",
    "a file could not be read or written: *",
    "the displays and their screens could not be read",
    BEGINS_AGAIN,
    "* asks for something that only a page knows, so it never holds",
    "* asks for a countdown, which each screen has its own of, so it never holds",
    "Your sources give more values than Sidegrid can hold, so the newest ones are left out. To make room, remove connections you don't need in Data sources.",
    "keys that were left are still in the file: *",
    "the remotes can't be read: *",
    "who was sent away is still in the file: *",
    "what a remote may read isn't in the file: *",
    "the connections can't be read again for the plugins yet",
    "the coding agents are switched on, but there is no key for them",
    "the settings of * have our lines",
    "our lines are out of the settings of *",
    // What is kept.
    "state/settings.json was put aside: *",
    "state/displays.json was put aside: *",
    "state/connections.json was put aside: *",
    "* was put aside: *",
    "* is left as it is: *",
    "* cannot be put aside: *",
    "* is not taken away: *",
    "* can't be made: *",
    "* stays there: *",
    "the mark of * stays: *",
    "a change by hand is kept as *",
    "* still has secrets in it: *",
    "* is brought back",
    "the backup is not put back: *",
    "going on with a restore that was cut off",
    "it can't go on: *",
    "and it can't go back: *",
    "^ comes after ^: the backup * was made",
    "no backup between ^ and ^: *",
    "the version can't be written down: *",
    "the backup * was made on schedule",
    "no backup on schedule: *",
    "the time of the next backup can't be written down: *",
    "History isn't being saved. Check that the disk has space. Sidegrid tries again by itself. Details: *",
    "the history can't be cleared: *",
    "* can't be read now, so nothing of it is taken away",
    "* can't be taken away",
    // The packages.
    "the list of packages can't be read: *",
    "the connections of * can't be put back",
    "the files of * are not what was installed",
    "the package * ^ is installed",
    "the package * is removed",
    "the packages of the backup aren't listed: *",
    "the package * is put back later: *",
    "the mark of * is still there: *",
    "* can't go back to where it was unpacked: *",
    "* is put back as it was",
    "a package is not put back yet: *",
    "* isn't read: *",
    "the container of * stays: *",
    // The sources.
    "@: waits",
    "@: reads",
    "@: !",
    "@: stopped, !: *",
    "@: signed out by the service",
    "@: an answer that cannot be read: *",
    "@: the connection ended: *",
    "@: Unable to connect to Wave Link. Check the app. Details: *",
    "@: Wave Link refused *",
    "@: *: Wave Link is not running",
    "@: OBS declined a request.",
    "@: which decks are its own can't be written now",
    "@: *: the picture is too large",
    "@: *: the picture is not a png, jpeg, webp or gif",
    "@: * is dropped: *",
    // The app.
    "Windows doesn't let the start with Windows be changed",
    "* can't be opened",
    "where the windows are can't be kept: *",
    "another server is there, and has to stop",
    "the server that is there doesn't answer: *",
    "it is ended",
    "the server is started again, as the user asked",
    "the server is gone",
    "the server no longer answers, so it is ended",
    "a window cannot be opened: *",
    "a window doesn't know the server is back: *",
];

const GAPS: [char; 7] = ['#', '^', '@', '!', '~', '%', '*'];

pub struct Lines<'a> {
    sources: &'a [&'a str],
    routes: Vec<String>,
}

/// Whether it is written as the versions of Sidegrid are.
fn is_version(text: &str) -> bool {
    let (number, end) = text.split_once('-').unwrap_or((text, ""));
    let is_number = |n: &str| (1..=5).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit());
    let mut parts = number.split('.');
    let is_end = end.is_empty()
        || end
            .split_once('.')
            .is_some_and(|(word, n)| ["alpha", "beta", "rc"].contains(&word) && is_number(n));
    parts.by_ref().take(3).filter(|n| is_number(n)).count() == 3 && parts.next().is_none() && is_end
}

/// A place in our own files, and not one of somebody's folders.
fn is_place(text: &str) -> bool {
    let is_ours = [
        "crates\\sidegrid-",
        "crates/sidegrid-",
        "desktop\\src",
        "desktop/src",
    ];
    let mut parts = text.split(['\\', '/', ':']);
    is_ours.iter().any(|own| text.starts_with(own))
        && text.len() < 120
        && parts.all(|part| {
            part.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        })
}

/// `(os error 32)`, when that is in it.
fn number_of(error: &str) -> String {
    const FRONT: &str = "(os error ";
    let number = error
        .rfind(FRONT)
        .and_then(|at| error[at + FRONT.len()..].split_once(')'))
        .map(|(number, _)| number)
        .filter(|n| (1..=10).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()));
    number.map_or_else(|| "…".into(), |number| format!("… {FRONT}{number})"))
}

impl<'a> Lines<'a> {
    pub fn new(sources: &'a [&'a str]) -> Self {
        let route = |r: crate::http::table::Route| format!("{} {}", r.method, r.path);
        Self {
            sources,
            routes: table().into_iter().map(route).collect(),
        }
    }

    /// What is told of what stands in this gap. None: it doesn't belong there.
    fn gap(&self, gap: char, text: &str) -> Option<String> {
        let fits = match gap {
            '#' => (1..=9).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit()),
            '^' => is_version(text),
            '@' => self.sources.contains(&text),
            '!' => CODES.contains(&text),
            '~' => self.routes.iter().any(|route| route == text),
            '%' => is_place(text),
            _ => return (!text.is_empty()).then(|| number_of(text)),
        };
        fits.then(|| text.to_string())
    }

    /// The text as this sentence tells it, when it is one.
    fn fits(&self, sentence: &str, text: &str) -> Option<String> {
        let Some(at) = sentence.find(GAPS) else {
            return (sentence == text).then(|| text.to_string());
        };
        let front = &sentence[..at];
        let text = text.strip_prefix(front)?;
        let mut rest = sentence[at..].chars();
        let gap = rest.next()?;
        let rest = rest.as_str();
        // What comes after the gap, up to the next one, says where it can end.
        let next = &rest[..rest.find(GAPS).unwrap_or(rest.len())];
        let ends = text.match_indices(next).map(|(end, _)| end);
        let ends = ends.chain([text.len()]);
        let mut found = ends.filter_map(|end| {
            let own = self.gap(gap, &text[..end])?;
            Some(format!("{front}{own}{}", self.fits(rest, &text[end..])?))
        });
        found.next()
    }

    /// Whether it is about a request that was answered as it should be: with more in the log there are thousands of them.
    pub fn went_well(&self, line: &str) -> bool {
        let request = line
            .split_once(' ')
            .and_then(|(_, text)| text.split_once(": "));
        request.is_some_and(|(route, how)| {
            self.gap('~', route).is_some() && (how.starts_with('2') || how.starts_with('3'))
        })
    }

    /// A line of a log, with its time, as it can be told.
    pub fn told(&self, line: &str) -> Option<String> {
        let (time, text) = line.split_once(' ')?;
        // In UTC, whatever the line has: where this PC is, is nobody's business.
        let time = crate::clock::utc_of(time)?;
        let told = SENTENCES.iter().find_map(|one| self.fits(one, text))?;
        Some(format!("  {time} {told}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_tells_only_our_own_words() {
        let lines = Lines::new(&["obs", "weather"]);
        let told = |text: &str| lines.told(&format!("2026-01-31T18:30:00Z {text}"));
        let is = |text: &str, as_told: &str| {
            let as_told = format!("  2026-01-31T18:30:00Z {as_told}");
            assert_eq!(told(text), Some(as_told), "{text}");
        };
        is("listening on port 3932", "listening on port 3932");
        is(
            "obs: stopped, network: no answer from ws://nas.lan",
            "obs: stopped, network: …",
        );
        is(
            "C:\\Users\\kari\\x.json is left as it is: denied (os error 5)",
            "… is left as it is: … (os error 5)",
        );
        is(
            "2.0.0-alpha.0 comes after 1.9.0: the backup 000001-x was made",
            "2.0.0-alpha.0 comes after 1.9.0: the backup … was made",
        );
        is(
            "GET /api/files/{kind}/{id}: 404, 1 ms",
            "GET /api/files/{kind}/{id}: 404, 1 ms",
        );
        is(
            "this went wrong at crates\\sidegrid-server\\src\\log.rs:12:4: kari",
            "this went wrong at crates\\sidegrid-server\\src\\log.rs:12:4: …",
        );
        for secret in [
            "kari.lamp (Living room): listening on port 3932",
            "obs: stopped, hunter2: it",
            "kari: reads",
            "GET /api/files/kari: 404, 1 ms",
            "2.0.0-kari.1 comes after 1.9.0: the backup x was made",
            "this went wrong at C:\\Users\\kari\\crates\\x.rs:1:1: it",
            "listening on port kari",
        ] {
            assert_eq!(told(secret), None, "{secret}");
        }
        assert_eq!(lines.told("kari stopped"), None);
    }
}
