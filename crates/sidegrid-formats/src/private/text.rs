//! What in a text is about the user, their PC or their network: addresses, places of files, keys. What looks like one counts, also when it
//! is none: a text that is left out is written again soon, and one that got out never comes back.

/// How the names in the internet end that are of a country.
const COUNTRIES: &str = "\
    ac ad ae af ag ai al am ao aq ar as at au aw ax az ba bb bd be bf bg bh bi bj bm bn bo br bs bt bv bw by bz ca cc cd \
    cf cg ch ci ck cl cm cn co cr cu cv cw cx cy cz de dj dk dm do dz ec ee eg er es et eu fi fj fk fm fo fr ga gb gd ge \
    gf gg gh gi gl gm gn gp gq gr gs gt gu gw gy hk hm hn hr ht hu id ie il im in io iq ir is it je jm jo jp ke kg kh ki \
    km kn kp kr kw ky kz la lb lc li lk lr ls lt lu lv ly ma mc md me mg mh mk ml mm mn mo mp mq mr ms mt mu mv mw mx my \
    mz na nc ne nf ng ni nl no np nr nu nz om pa pe pf pg ph pk pl pm pn pr ps pt pw py qa re ro rs ru rw sa sb sc sd se \
    sg sh si sj sk sl sm sn so sr ss st su sv sx sy sz tc td tf tg th tj tk tl tm tn to tr tt tv tw tz ua ug uk us uy uz \
    va vc ve vg vi vn vu wf ws ye yt za zm zw";
/// The other ends that something in a network has. A text such as "Node.js" is none.
const ENDS: [&str; 37] = [
    "app",
    "arpa",
    "biz",
    "box",
    "cloud",
    "club",
    "com",
    "corp",
    "dev",
    "duckdns",
    "edu",
    "gateway",
    "gov",
    "home",
    "info",
    "internal",
    "intra",
    "intranet",
    "lan",
    "local",
    "localdomain",
    "localhost",
    "mil",
    "nas",
    "net",
    "onion",
    "online",
    "org",
    "private",
    "router",
    "shop",
    "site",
    "space",
    "tech",
    "website",
    "xyz",
    "zone",
];
/// How the names of files end, of those that somebody writes about.
const FILES: [&str; 36] = [
    "avif", "bat", "bmp", "cfg", "conf", "css", "csv", "dll", "exe", "gif", "gz", "htm", "html",
    "ico", "ics", "ini", "jpeg", "jpg", "js", "json", "log", "map", "mjs", "mp3", "mp4", "pdf",
    "png", "sidegrid", "svg", "ts", "ttf", "txt", "webm", "webp", "xml", "yml",
];
/// How keys of well-known services begin.
const KEYS: [&str; 9] = [
    "sk-",
    "sk_",
    "pk_",
    "ghp_",
    "gho_",
    "github_pat_",
    "xoxb-",
    "xoxp-",
    "eyJ",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Address,
    Path,
    Key,
}

/// What is in this text that nobody else may have.
pub fn kind(text: &str) -> Option<Kind> {
    if is_path(text) {
        return Some(Kind::Path);
    }
    if has_link(text) || text.contains("mailto:") {
        return Some(Kind::Address);
    }
    text.split(is_between).find_map(kind_of_word)
}

/// Whether an address follows, also one that a value begins. "It starts with https://." says nothing yet.
pub fn has_link(text: &str) -> bool {
    let is_begun = |c: char| c.is_alphanumeric() || "_-{$%".contains(c);
    let mut all = text.split("://").skip(1);
    all.any(|rest| rest.starts_with(is_begun))
}

/// Whether a word ends here, also at “ and →.
pub fn is_between(c: char) -> bool {
    c.is_whitespace()
        || "\"'`<>(){}[],;=&|*!^%".contains(c)
        || (!c.is_ascii() && !c.is_alphanumeric())
}

/// The same for one word, and for each part of it: `host:nas.lan`.
pub fn kind_of_word(word: &str) -> Option<Kind> {
    let bare = |word: &str| is_address(word.trim_matches(['.', '?', ':']));
    let parts = || word.split([':', '/', '?', '#', '+', '~', '$', '\\']);
    if bare(word) || parts().any(bare) {
        Some(Kind::Address)
    } else if parts()
        .flat_map(|part| part.split('.'))
        .chain([word])
        .any(is_key)
    {
        Some(Kind::Key)
    } else {
        None
    }
}

pub fn is_path(text: &str) -> bool {
    let bytes = text.as_bytes();
    let on_a_drive = bytes.windows(3).enumerate().any(|(at, w)| {
        let is_first = at == 0 || !bytes[at - 1].is_ascii_alphanumeric();
        is_first && w[0].is_ascii_alphabetic() && w[1] == b':' && matches!(w[2], b'\\' | b'/')
            // As in https://, which is an address.
            && bytes.get(at + 3) != Some(&b'/')
    });
    let lower = text.to_lowercase();
    on_a_drive
        || text.contains("\\\\")
        // "Page file: 4 GB" is none.
        || lower.contains("file:/")
        || lower.contains("file:\\")
        || lower.contains("%appdata%")
        || lower.contains("%userprofile%")
        || lower.contains("%localappdata%")
        || ["/home/", "/users/", "/mnt/", "/volume1/", "~/", "\\users\\"]
            .iter()
            .any(|start| lower.contains(start))
}

fn is_number(part: &str, most: u32) -> bool {
    !part.is_empty()
        && part.len() <= 5
        && part.bytes().all(|b| b.is_ascii_digit())
        && part.parse::<u32>().is_ok_and(|n| n <= most)
}

/// Such as 192.168.1.20.
pub fn is_four_numbers(word: &str) -> bool {
    let parts: Vec<&str> = word.trim_matches('.').split('.').collect();
    parts.len() == 4 && parts.iter().all(|part| is_number(part, 255))
}

fn is_address(word: &str) -> bool {
    if let Some((who, at)) = word.split_once('@') {
        let host = at.split(['/', ':', '?']).next().unwrap_or_default();
        let is_one = host.split('.').all(is_part) && host.contains('.');
        return !who.is_empty() && is_one;
    }
    let host = word.split(['/', '?', '#']).next().unwrap_or_default();
    let has_more = host.len() < word.len();
    if is_ip6(host) {
        return true;
    }
    let (host, port) = match host.rsplit_once(':') {
        Some((host, port)) if is_number(port, 65_535) => (host, true),
        _ => (host, false),
    };
    let parts: Vec<&str> = host.split('.').collect();
    // Also with a name before them: nas-192.168.1.20.
    let numbers = host
        .rsplit_once('-')
        .filter(|(front, _)| front.len() > 1)
        .map_or(host, |(_, numbers)| numbers);
    if is_four_numbers(numbers) {
        return true;
    }
    // "nas:8080" is one, and "10:30" is a time.
    let is_name = host.starts_with(|c: char| c.is_ascii_alphabetic())
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    is_host(host) || (is_name && port) || (is_name && has_more && parts.len() > 1)
}

fn is_part(part: &str) -> bool {
    let fits = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_');
    !part.is_empty() && part.chars().all(fits)
}

fn is_of_a_country(end: &str) -> bool {
    end.len() == 2 && COUNTRIES.split(' ').any(|own| own == end)
}

/// A name with an end that is one in a network.
fn is_host(host: &str) -> bool {
    let Some((front, end)) = host.rsplit_once('.') else {
        return host.eq_ignore_ascii_case("localhost");
    };
    let end = end.to_lowercase();
    // Austria's end is also "item.at", which a widget sorts by.
    let first = front.split('.').next().unwrap_or_default();
    let is_value = matches!(
        first.trim_start_matches('-'),
        "this" | "set" | "item" | "pkg"
    );
    let is_known = ENDS.contains(&end.as_str()) || end.starts_with("xn--");
    let is_one = is_known || (!is_value && (is_of_a_country(&end) || is_deep(front, &end)));
    is_one && front.split('.').all(is_part)
}

/// Whether a name with two dots or more is one in a network, whatever its end: `nas.anna.family`. Files, versions, dates as `dd.MM.yyyy`
/// and "e.g." have them too.
fn is_deep(front: &str, end: &str) -> bool {
    // With two different letters, so neither "v2" nor "yyyy".
    let is_word = |part: &str| {
        let mut letters = part.chars().filter(|c| c.is_alphabetic());
        let first = letters.next();
        part == "www" || letters.any(|c| Some(c) != first)
    };
    let mut parts = front.split('.');
    front.contains('.')
        && end.len() > 1
        && end.chars().all(char::is_alphabetic)
        && !FILES.contains(&end)
        && parts.any(is_word)
}

/// With at least two of its marks: a time has one or two too, and is only made of short numbers.
fn is_ip6(word: &str) -> bool {
    let word = word.trim_matches(['[', ']']);
    let parts: Vec<&str> = word.split(':').collect();
    let is_part = |part: &&str| part.len() <= 4 && part.bytes().all(|b| b.is_ascii_hexdigit());
    parts.len() >= 3
        && parts.iter().all(is_part)
        && (word.contains("::") && word.len() > 3 || parts.len() >= 6)
}

/// Long and without a word in it that a person would write.
fn is_key(word: &str) -> bool {
    let is_made = word
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'_' | b'-' | b'.'));
    if !is_made {
        return false;
    }
    if word.len() >= 16 && KEYS.iter().any(|start| word.starts_with(start)) {
        return true;
    }
    let has = |is: fn(&u8) -> bool| word.as_bytes().iter().any(is);
    let is_hex = word.len() >= 32 && word.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-');
    let is_mixed = word.len() >= 20
        && has(u8::is_ascii_digit)
        && has(u8::is_ascii_uppercase)
        && has(u8::is_ascii_lowercase);
    // Letters and numbers in one piece, large or small: no name of anything has so many.
    let is_long = word.split(|c: char| !c.is_ascii_alphanumeric()).any(|run| {
        let has = |is: fn(&u8) -> bool| run.as_bytes().iter().any(is);
        run.len() >= 20 && has(u8::is_ascii_digit) && has(u8::is_ascii_alphabetic)
    });
    (is_hex && has(u8::is_ascii_digit)) || is_mixed || is_long
}

/// Only its letters and numbers, small, with one space for all that is between them: a name is the same one in a folder's name.
pub fn plain(text: &str) -> String {
    let lower = text.to_lowercase();
    let words = lower.split(|c: char| !c.is_alphanumeric());
    let words: Vec<&str> = words.filter(|word| !word.is_empty()).collect();
    format!(" {} ", words.join(" "))
}

/// Whether these words are in the text, as words, in any letters and with anything between them.
pub fn has_words(text: &str, words: &str) -> bool {
    let words = plain(words);
    !words.trim().is_empty() && plain(text).contains(&words)
}

#[test]
fn what_looks_like_something_private() {
    let is = |text: &str| kind(text);
    for address in [
        "https://a.example/x",
        "https://{set.host}.anna.family",
        "192.168.1.20",
        "nas.local",
        "Look at nas:8080 now",
        "me@mail.example.com",
        "http://10.0.0.1:81",
        "fe80::1c2:3",
        "tower.lan/share",
        "example.com",
        "me@tower.anything",
        "fritz.box",
        "db.internal",
        "home.example.is",
        "host=nas.lan",
        "nas.anna.family",
        "www.x.family",
        "ask nas.anna.family:8080/x",
        "“nas.lan”",
        "nas-192.168.1.20",
        "box·10.0.0.1",
    ] {
        assert_eq!(is(address), Some(Kind::Address), "{address}");
    }
    for path in [
        "C:\\Users\\anna\\x.png",
        "D:/games",
        "\\\\tower\\media",
        "see /home/anna",
    ] {
        assert_eq!(is(path), Some(Kind::Path), "{path}");
    }
    for key in [
        "sk-abcdef0123456789",
        "Ab3dEf6hIj9kLm2nOp5q",
        "d41d8cd98f00b204e9800998ecf8427e",
        "ab3def6hij9klm2nop5q",
        "key:ab3def6hij9klm2nop5q",
        "AB3DEF6HIJ9KLM2NOP5Q",
        "x#ab3def6hij9klm2nop5q",
    ] {
        assert_eq!(is(key), Some(Kind::Key), "{key}");
    }
    for plain in [
        "Good evening",
        "10:30",
        "Node.js",
        "CPU 1.5 GHz",
        "{this.name}: {n} of 4",
        "24/7",
        "cpu.load@max",
        "#ff00aa",
        "a/b",
        "12:30:45",
        "sidegrid/cpu",
        "libre._cpu_0_cpu_total",
        "index.min.js",
        "logo.v2.png",
        "1.2.3",
        "v2.0.1",
        "1.2.beta",
        "22.12.2026",
        "dd.MM.yyyy",
        "e.g. this",
        "the U.S.A.",
        "Wait... what",
        "item.load.max",
        "-item.at",
        "Page file: 4 GB",
        "It starts with https://. Or not",
        "sidegrid-2-widgets-and-pages",
        "internationalization",
    ] {
        assert_eq!(is(plain), None, "{plain}");
    }
    assert!(has_words("In Oslo now", "oslo") && !has_words("Oslofjord", "oslo"));
    assert!(has_words("my-hot-chip", "My hot chip"));
}
