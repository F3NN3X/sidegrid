//! A sign for what has a volume, guessed from what it is called: a headset for one that people talk with, a note for one that plays music.
use super::{Channel, Kind};

/// Each with the words that say so. A short word has to stand alone, so that `obs` isn't found in `jobs`.
const APPS: [(&str, &[&str]); 6] = [
    (
        "headset",
        &[
            "discord",
            "teamspeak",
            "ts3client",
            "teams",
            "skype",
            "zoom",
            "mumble",
            "ventrilo",
            "slack",
            "telegram",
            "whatsapp",
            "signal",
            "voice",
            "call",
        ],
    ),
    (
        "music",
        &[
            "spotify", "music", "tidal", "deezer", "itunes", "foobar", "winamp", "musicbee",
            "aimp", "plexamp", "qobuz", "roon", "lofi", "cider",
        ],
    ),
    (
        "video",
        &[
            "obs",
            "obs64",
            "stream",
            "streamlabs",
            "meld",
            "vlc",
            "mpc",
            "mpv",
            "plex",
            "netflix",
            "kodi",
            "jellyfin",
            "xsplit",
        ],
    ),
    (
        "globe",
        &[
            "chrome", "firefox", "msedge", "edge", "opera", "brave", "vivaldi", "browser", "zen",
            "chromium", "arc",
        ],
    ),
    (
        "game",
        &[
            "game",
            "games",
            "steam",
            "steamwebhelper",
            "epicgameslauncher",
            "battle",
            "riot",
            "shipping",
            "xbox",
            "gog",
            "galaxyclient",
        ],
    ),
    ("bell", &["system sounds"]),
];
const LONG: usize = 6;

/// One of the icons that come with Sidegrid, or None when nothing says what it is.
pub fn icon(channel: &Channel) -> Option<&'static str> {
    let text = format!("{} {}", channel.id, channel.name).to_lowercase();
    let is_head = || {
        ["headset", "headphone", "earphone", "earbud"]
            .iter()
            .any(|word| text.contains(word))
    };
    match channel.kind {
        Kind::Output if is_head() => return Some("headphones"),
        Kind::Output => return Some("speaker"),
        Kind::Input => return Some("mic"),
        Kind::App => {}
    }
    let text = text.strip_prefix("app:").unwrap_or(&text);
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).collect();
    let says = |word: &&str| words.contains(word) || (word.len() >= LONG && text.contains(*word));
    let mut all = APPS.iter();
    all.find(|(_, own)| own.iter().any(says))
        .map(|(icon, _)| *icon)
}

#[cfg(test)]
mod tests {
    use super::*;
}
