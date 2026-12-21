//! Where the Stream Deck app listens. A debug build never looks for it, so no test and no try-run can reach the real one by accident:
//! it takes only the port it is given, and never the one the app has always used.

/// Another port on this PC to look at, for a stand-in.
const GIVEN: &str = "SIDEGRID_STREAM_DECK_PORT";
/// Where the app has always listened. It is used when the app hasn't written which one it is.
const USUAL: u16 = 28198;

/// The port to look at now. None: there is no app to look for.
pub fn port() -> Option<u16> {
    if let Some(given) = std::env::var_os(GIVEN) {
        return given.to_str().and_then(stand_in);
    }
    if cfg!(any(debug_assertions, test, feature = "stand-in")) {
        return None;
    }
    Some(written().unwrap_or(USUAL))
}

/// Something wrong is never taken for "the real one".
fn stand_in(given: &str) -> Option<u16> {
    given.parse().ok().filter(|port| ![0, USUAL].contains(port))
}

#[cfg(windows)]
fn written() -> Option<u16> {
    crate::win::registry::stream_deck_port()
}

#[cfg(not(windows))]
fn written() -> Option<u16> {
    None
}

#[test]
fn a_test_never_finds_the_real_app() {
    assert_eq!(stand_in("28198"), None);
    assert_eq!(stand_in("x"), None);
    assert_eq!(stand_in("5000"), Some(5000));
    if std::env::var_os(GIVEN).is_none() {
        assert_eq!(port(), None);
    }
}
