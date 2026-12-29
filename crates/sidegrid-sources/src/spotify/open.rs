//! Opening Spotify on this PC, only when somebody asks for it. A debug build never does, and neither does one that is given a data folder:
//! no test and no try-run starts somebody's own player.
use super::now::is_of;

fn is_try() -> bool {
    cfg!(any(debug_assertions, test, feature = "stand-in"))
        || std::env::var_os("SIDEGRID_DATA_DIR").is_some()
}

/// What Windows is asked to open: Spotify's own address, and its website when the app isn't there.
fn places(uri: Option<&str>) -> [String; 2] {
    let parts = uri
        .filter(|uri| is_of(uri, &["track", "episode", "playlist"]))
        .map(|uri| uri.split(':'));
    match parts.map(|mut parts| (parts.nth(1), parts.next())) {
        Some((Some(kind), Some(id))) => [
            format!("spotify:{kind}:{id}"),
            format!("https://open.spotify.com/{kind}/{id}"),
        ],
        _ => ["spotify:".into(), "https://open.spotify.com/".into()],
    }
}

/// It isn't waited for.
pub fn open(uri: Option<&str>) {
    let places = places(uri);
    if !is_try() {
        #[cfg(windows)]
        std::thread::spawn(move || places.iter().any(|place| crate::win::shell::open(place)));
        #[cfg(not(windows))]
        drop(places);
    }
}

#[test]
fn only_what_is_of_spotify_is_opened() {
    let own = places(Some("spotify:track:4rOoJ6Egrf8K2IrywzwOMk"));
    assert_eq!(own[0], "spotify:track:4rOoJ6Egrf8K2IrywzwOMk");
    assert_eq!(
        own[1],
        "https://open.spotify.com/track/4rOoJ6Egrf8K2IrywzwOMk"
    );
    for odd in [None, Some("file:///c:/x.exe"), Some("spotify:playlist:a b")] {
        assert_eq!(places(odd)[0], "spotify:");
    }
    assert!(is_try());
}
