//! What a picture is, by its first bytes: never by what it is called or said to be.
use sidegrid_sources::asking::media_type;

/// The end of its name. None for anything that is not a picture a screen in a package can have, and that holds no script.
pub fn extension(bytes: &[u8]) -> Option<&'static str> {
    match media_type(bytes)? {
        "image/png" => Some("png"),
        "image/jpeg" => Some("jpg"),
        "image/webp" => Some("webp"),
        _ => None,
    }
}
