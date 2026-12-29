//! The numbers of versions, and which of them Themely still takes.
use super::*;

/// So many digits a number of a version can have.
const MOST_DIGITS: usize = 9;
/// So many numbers are looked at to find one that is free.
const MOST_TRIES: usize = 1000;

/// The version after this one. None: there is none that Themely would take.
pub(super) fn next(version: &str) -> Option<String> {
    let front = version.split('-').next().unwrap_or_default();
    let numbers: Option<Vec<u32>> = front.split('.').map(|n| n.parse().ok()).collect();
    let [a, b, c] = numbers?.try_into().ok()?;
    let next = format!("{a}.{b}.{}", c.checked_add(1)?);
    is_version(&next).then_some(next)
}

/// As `sidegrid.json` has it, and nothing that would be more than that in an address.
pub(super) fn is_version(version: &str) -> bool {
    let (numbers, word) = version.split_once('-').unwrap_or((version, "a"));
    let is_number = |n: &str| {
        (1..=MOST_DIGITS).contains(&n.len())
            && n.bytes().all(|b| b.is_ascii_digit())
            && (n == "0" || !n.starts_with('0'))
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
    let is_taken = |version: &str| has_taken(there, version);
    // Such as the next one that is free, when there is one.
    let such_as = |after: &str| {
        let all = std::iter::successors(next(after), |own| next(own));
        let mut free = all.take(MOST_TRIES).filter(|own| !is_taken(own));
        free.next()
            .map(|own| format!(", such as {own}"))
            .unwrap_or_default()
    };
    let highest = there["highest"].as_str().map(line);
    if let Some(highest) = highest.filter(|own| compare(version, own) != Ordering::Greater) {
        return Err(Not::Say(format!(
            "Version {highest} is on Themely already, so this one has to be higher{}.",
            such_as(&highest)
        )));
    }
    if is_taken(version) {
        return Err(Not::Say(format!(
            "Version {version} was sent before, and Themely takes a number only once. Choose another{}.",
            such_as(version)
        )));
    }
    Ok(())
}

/// Whether Themely has had this version, whatever became of it.
pub(super) fn has_taken(there: &Value, version: &str) -> bool {
    let mut taken = there["taken"].as_array().into_iter().flatten();
    taken.any(|own| own == version)
}

#[test]
fn a_number_has_an_end() {
    assert_eq!(next("1.2.3").as_deref(), Some("1.2.4"));
    assert_eq!(next("1.2.3-beta.1").as_deref(), Some("1.2.4"));
    for none in ["1.0.999999999", "1.0.18446744073709551615", "1.0", "x"] {
        assert_eq!(next(none), None, "{none}");
    }
    assert!(is_version("0.999999999.1") && !is_version("1.0.1234567890"));

    // It ends, whatever Themely says is taken.
    let say = |there: Value, version: &str| match is_free_to_go(&there, version) {
        Err(Not::Say(say)) => say,
        other => panic!("{other:?}"),
    };
    let last = "1.0.18446744073709551615";
    let told = say(json!({ "highest": last, "taken": [last] }), "1.0.1");
    assert!(told.ends_with("has to be higher."), "{told}");
    let all: Vec<String> = (0..2 * MOST_TRIES).map(|n| format!("1.0.{n}")).collect();
    let told = say(json!({ "highest": "1.0.0", "taken": all }), "1.0.1");
    assert!(told.ends_with("Choose another."), "{told}");
}
