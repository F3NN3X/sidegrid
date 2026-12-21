//! The name of an entry in an archive, held to what a file in a package may be called on Windows.
use crate::names::device;

/// The longest name of an entry. A package is unpacked under a folder of its own, and Windows stops at 260 in all.
const LONGEST: usize = 200;

/// Why this name, as the archive gives it, cannot be a file of a package. A name is the bytes of the archive and nothing more:
/// it is not read as a path until it has passed.
pub(super) fn problem(raw: &[u8]) -> Option<String> {
    let Ok(name) = std::str::from_utf8(raw) else {
        return Some("its name is not text in UTF-8".to_string());
    };
    if name.is_empty() {
        return Some("it has no name".to_string());
    }
    if name.len() > LONGEST {
        return Some(format!("its name is longer than {LONGEST} bytes"));
    }
    if name
        .chars()
        .any(|c| c.is_control() || crate::explain::turns_text(c))
    {
        return Some("its name has a control character or one that turns text round".into());
    }
    if name.contains('\\') {
        return Some("its name has a backslash: names are written with /".to_string());
    }
    if name.starts_with('/') {
        return Some("its name starts at the root of a drive".to_string());
    }
    if name.contains(':') {
        return Some("its name has a colon, which names a drive or a hidden stream".to_string());
    }
    let name = name.strip_suffix('/').unwrap_or(name);
    for part in name.split('/') {
        if part.is_empty() {
            return Some("its name has an empty part".to_string());
        }
        if part == "." || part == ".." {
            return Some(format!(
                "its name has \"{part}\" in it, which leaves the folder"
            ));
        }
        if part.ends_with('.') || part.ends_with(' ') {
            return Some(
                "a part of its name ends with a dot or a space, which Windows drops".into(),
            );
        }
        if part.contains(['<', '>', '"', '|', '?', '*']) {
            return Some("its name has a character Windows does not allow in a name".to_string());
        }
        // `con.txt` is the device too, and so is `con .txt`, as Windows drops the space.
        let stem = part.split('.').next().unwrap_or(part);
        if part.contains('.') && stem.ends_with(' ') {
            return Some(
                "a part of its name has a space before the dot, which Windows drops".into(),
            );
        }
        if device(&stem.to_lowercase()) {
            return Some(format!("\"{part}\" is a name Windows keeps for a device"));
        }
    }
    None
}

/// The name with its folder markers taken off, and made small, for telling two names that Windows would take as one.
pub(super) fn folded(name: &str) -> String {
    name.trim_end_matches('/').to_lowercase()
}
