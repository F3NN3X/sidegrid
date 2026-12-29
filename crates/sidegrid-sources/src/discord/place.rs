//! What Discord's pipes are called. A debug build never looks for the real ones, and neither does one that is given a data folder, so no
//! test and no try-run can reach somebody's own Discord: they take only the name they are given, and never a real one.
use std::ffi::OsString;

/// Another name on this PC to look for, for a stand-in.
const GIVEN: &str = "SIDEGRID_DISCORD_PIPE";
/// What they are called, each with a number after it.
const USUAL: &str = "discord-ipc";

/// The name to look for now. None: there is no Discord to look for.
pub fn place() -> Option<String> {
    let is_try = cfg!(any(debug_assertions, test, feature = "stand-in"));
    named(is_try, |name| {
        std::env::var_os(name).filter(|value| !value.is_empty())
    })
}

fn named(is_try: bool, set: impl Fn(&str) -> Option<OsString>) -> Option<String> {
    if let Some(given) = set(GIVEN) {
        return given.into_string().ok().filter(|name| is_stand_in(name));
    }
    (!is_try && set("SIDEGRID_DATA_DIR").is_none()).then(|| USUAL.to_string())
}

/// Something wrong is never taken for the real one, and Windows doesn't care about large letters.
fn is_stand_in(name: &str) -> bool {
    let is_plain = |c: char| c.is_ascii_alphanumeric() || c == '-';
    name.chars().all(is_plain) && !name.to_ascii_lowercase().contains("discord")
}

#[test]
fn a_test_and_a_try_never_find_the_real_one() {
    let nothing = |_: &str| None;
    let only = |name: &'static str, value: &'static str| {
        move |asked: &str| (asked == name).then(|| OsString::from(value))
    };
    assert_eq!(named(true, nothing), None);
    assert_eq!(named(false, only("SIDEGRID_DATA_DIR", "E:/try")), None);
    assert_eq!(named(false, nothing).as_deref(), Some(USUAL));
    for wrong in ["discord-ipc", "Discord-IPC", r"..\pipe\x", "a/b"] {
        assert_eq!(named(false, only(GIVEN, wrong)), None, "{wrong}");
    }
    assert_eq!(
        named(true, only(GIVEN, "test-1")).as_deref(),
        Some("test-1")
    );
    if std::env::var_os(GIVEN).is_none() {
        assert_eq!(place(), None);
    }
}
