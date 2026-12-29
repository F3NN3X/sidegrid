//! The numbers of versions, and which of them Themely still takes.
use super::*;

/// The version after this one.
pub(super) fn next(version: &str) -> String {
    let front = version.split('-').next().unwrap_or_default();
    let numbers: Vec<u64> = front.split('.').filter_map(|n| n.parse().ok()).collect();
    match numbers.as_slice() {
        [a, b, c] => format!("{a}.{b}.{}", c.saturating_add(1)),
        _ => "1.0.0".into(),
    }
}

/// As `sidegrid.json` has it, and nothing that would be more than that in an address.
pub(super) fn is_version(version: &str) -> bool {
    let (numbers, word) = version.split_once('-').unwrap_or((version, "a"));
    let is_number = |n: &str| {
        !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && (n == "0" || !n.starts_with('0'))
    };
    let is_letter = |b: u8| b.is_ascii_alphanumeric() || b == b'.' || b == b'-';
    version.len() <= 40
        && numbers.split('.').count() == 3
        && numbers.split('.').all(is_number)
        && !word.is_empty()
        && word.bytes().all(is_letter)
}

/// Whether Themely takes this version now. One it refused is not higher than any, and still can't be used again.
pub(super) fn is_free_to_go(there: &Value, version: &str) -> Result<(), Not> {
    if let Some(waiting) = there["waiting"]["version"].as_str().map(line) {
        return Err(Not::Say(format!(
            "Version {waiting} still waits at Themely, and only one can. Wait for it, or withdraw it there first."
        )));
    }
    let taken = there["taken"].as_array().map_or(&[][..], Vec::as_slice);
    let is_taken = |version: &str| taken.iter().any(|own| own == version);
    let free = |after: &str| {
        let mut free = next(after);
        while is_taken(&free) {
            free = next(&free);
        }
        free
    };
    let highest = there["highest"].as_str().map(line);
    if let Some(highest) = highest.filter(|own| compare(version, own) != Ordering::Greater) {
        return Err(Not::Say(format!(
            "Version {highest} is on Themely already, so this one has to be higher, such as {}.",
            free(&highest)
        )));
    }
    if is_taken(version) {
        return Err(Not::Say(format!(
            "Version {version} was sent before, and Themely takes a number only once. Choose another, such as {}.",
            free(version)
        )));
    }
    Ok(())
}
