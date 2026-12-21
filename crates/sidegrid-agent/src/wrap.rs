//! Text in the arguments of a command that a shell reads first: only letters, digits, - and _.
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

pub fn wrap(text: &str) -> String {
    URL_SAFE_NO_PAD.encode(text)
}

pub fn unwrap(wrapped: &str) -> Option<String> {
    String::from_utf8(URL_SAFE_NO_PAD.decode(wrapped).ok()?).ok()
}

/// What an argument such as `--at=` has.
pub fn given(args: &[String], name: &str) -> Option<String> {
    unwrap(args.iter().find_map(|a| a.strip_prefix(name))?)
}
