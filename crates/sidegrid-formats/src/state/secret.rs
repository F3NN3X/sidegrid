//! Words in a name that say what it holds is a secret, matched by the parts of the name and not by its letters.

/// A name is cut into its parts at dashes, dots, underscores and where a capital begins: `userPwd` is `user` and `pwd`.
fn parts(name: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut before_lower = false;
    for c in name.chars() {
        if !c.is_alphanumeric() {
            if !current.is_empty() {
                found.push(std::mem::take(&mut current));
            }
            before_lower = false;
            continue;
        }
        if c.is_uppercase() && before_lower && !current.is_empty() {
            found.push(std::mem::take(&mut current));
        }
        before_lower = c.is_lowercase() || c.is_ascii_digit();
        current.extend(c.to_lowercase());
    }
    if !current.is_empty() {
        found.push(current);
    }
    found
}

const SECRET: [&str; 12] = [
    "pwd",
    "pass",
    "password",
    "passphrase",
    "secret",
    "token",
    "apikey",
    "auth",
    "bearer",
    "cookie",
    "credential",
    "credentials",
];

/// How sure a name is.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Sign {
    Secret,
    Maybe,
    No,
}

/// Whether the name is one that holds a secret, or may. The last part says what a thing is: `user-pwd` is a password, and
/// `token-limit` is a limit.
pub(super) fn sign(name: &str) -> Sign {
    let parts = parts(name);
    let last = |back: usize| parts.iter().rev().nth(back).map(String::as_str);
    let is_secret = |part: Option<&str>| part.is_some_and(|p| SECRET.contains(&p));
    if is_secret(last(0))
        || (last(0) == Some("key") && matches!(last(1), Some("api" | "private" | "secret")))
    {
        Sign::Secret
    } else if parts.iter().any(|p| {
        SECRET.contains(&p.as_str()) || matches!(p.as_str(), "key" | "session" | "private")
    }) {
        Sign::Maybe
    } else {
        Sign::No
    }
}
