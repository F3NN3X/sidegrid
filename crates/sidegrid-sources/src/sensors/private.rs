//! What a text from another PC says of a person there, by what it is called and what it looks like. It can't know every such text: Help
//! says so too.
use super::wire::Sensor;

/// A word in the key or the name of a text that says who somebody is.
const WHO: [&str; 18] = [
    "user",
    "users",
    "username",
    "account",
    "accounts",
    "login",
    "logon",
    "email",
    "mail",
    "owner",
    "profile",
    "person",
    "persona",
    "nick",
    "nickname",
    "hostname",
    "firstname",
    "lastname",
];
/// The same in two words.
const WHO_IN_TWO: [&str; 7] = [
    "computername",
    "hostname",
    "machinename",
    "pcname",
    "firstname",
    "lastname",
    "fullname",
];

/// The words of a name, in small letters: `accountName`, `account_name` and `PCName` have two each.
fn words(text: &str) -> Vec<String> {
    let letters: Vec<char> = text.chars().collect();
    let mut all = vec![String::new()];
    for (at, c) in letters.iter().enumerate() {
        if !c.is_alphabetic() {
            all.push(String::new());
            continue;
        }
        let before = at.checked_sub(1).map(|at| letters[at]);
        let is_next_small = letters.get(at + 1).is_some_and(|c| c.is_lowercase());
        let is_new = c.is_uppercase()
            && before.is_some_and(|b| b.is_lowercase() || (b.is_uppercase() && is_next_small));
        if is_new {
            all.push(String::new());
        }
        if let Some(word) = all.last_mut() {
            word.extend(c.to_lowercase());
        }
    }
    all.retain(|word| !word.is_empty());
    all
}

fn is_of_who(name: &str) -> bool {
    let words = words(name);
    words.iter().any(|word| WHO.contains(&word.as_str()))
        || words
            .windows(2)
            .any(|two| WHO_IN_TWO.contains(&two.concat().as_str()))
}

/// Where something is on a disk. The same rules as `sidegrid_formats::private::is_path`, which this crate doesn't know.
fn is_path(text: &str) -> bool {
    let bytes = text.as_bytes();
    let on_a_drive = bytes.windows(3).enumerate().any(|(at, w)| {
        let is_first = at == 0 || !bytes[at - 1].is_ascii_alphanumeric();
        is_first && w[0].is_ascii_alphabetic() && w[1] == b':' && matches!(w[2], b'\\' | b'/')
            // As in https://, which is an address.
            && bytes.get(at + 3) != Some(&b'/')
    });
    let lower = text.to_lowercase();
    on_a_drive
        || [
            "\\\\",
            "file:/",
            "file:\\",
            "%appdata%",
            "%userprofile%",
            "%localappdata%",
            "/home/",
            "/users/",
            "/mnt/",
            "/volume1/",
            "~/",
            "\\users\\",
        ]
        .iter()
        .any(|part| lower.contains(part))
}

fn is_mail(text: &str) -> bool {
    let is_part = |c: char| c.is_alphanumeric() || matches!(c, '.' | '_' | '%' | '+' | '-' | '@');
    text.split(|c| !is_part(c)).any(|word| {
        let mail = word.split_once('@');
        mail.is_some_and(|(who, at)| !who.is_empty() && at.trim_matches('.').contains('.'))
    })
}

/// Whether this is a text that says something of a person, or where something is on a disk. A number never is: "User load" is a load.
pub(super) fn is_private(sensor: &Sensor) -> bool {
    let Some(text) = &sensor.text else {
        return false;
    };
    is_of_who(&sensor.key) || is_of_who(&sensor.name) || is_path(text) || is_mail(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(key: &str, name: &str, text: &str) -> Sensor {
        Sensor {
            key: key.into(),
            name: name.into(),
            number: None,
            text: Some(text.into()),
            unit: String::new(),
        }
    }

    #[test]
    fn who_somebody_is_and_what_is_on_a_disk_stays_there() {
        for key in [
            "plugins.system-info-plugin.user_name",
            "plugins.acme.steam.accountName",
            "plugins.acme.currentUser",
            "plugins.acme.nickname",
            "plugins.acme.computer_name",
            "plugins.acme.PCName",
            "plugins.acme.user2",
        ] {
            assert!(is_private(&text(key, "Some", "somebody")), "{key}");
        }
        for name in ["Current user", "Account", "Computer name", "HostName"] {
            assert!(is_private(&text("plugins.x", name, "somebody")), "{name}");
        }
        for says in [
            "From somebody@pc.example",
            "<somebody@pc.example>",
            r"C:\Users\somebody\notes.txt",
            r"[C:\Users\somebody]",
            r"File:C:\notes.txt",
            r"%USERPROFILE%\notes.txt",
            "/Users/somebody/notes.txt",
            "~/notes.txt",
            r"open=\\nas\somebody",
            "file:///C:/Users/somebody",
        ] {
            assert!(is_private(&text("plugins.x", "Last", says)), "{says}");
        }
        for (key, name, says) in [
            ("plugins.acme.fps.window-title", "Title", "Game: Part 2"),
            ("plugins.acme.net.ssid", "Network name", "Home 5G"),
            ("plugins.acme.clock.date", "Date", "29/12/2026"),
            ("plugins.acme.cover", "Cover", "/api/images/acme/cover"),
            ("plugins.acme.link", "Site", "https://pc.example/a"),
        ] {
            assert!(!is_private(&text(key, name, says)), "{key}: {says}");
        }
        let mut load = text("libre.cpu_user_time", "User time", "");
        (load.text, load.number) = (None, Some(12.0));
        assert!(!is_private(&load));
    }
}
