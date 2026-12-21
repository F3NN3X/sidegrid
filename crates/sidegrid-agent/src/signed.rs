//! How the program and the server know each other: by a key that only this user can open. Another program that took the port has none, so
//! nothing it says can allow anything.
use blake2::digest::consts::U32;
use blake2::digest::{KeyInit, Mac};
use blake2::{Blake2b, Blake2bMac, Digest};

pub const KEY: usize = 32;
/// Before everything that is signed, so what is signed here is never of use for anything else.
const DOMAIN: &str = "sidegrid-2-agents-v1";

#[derive(Clone)]
pub struct Key(pub [u8; KEY]);

/// What a signature is for. One is never good for another.
#[derive(Debug, Clone, Copy)]
pub enum For {
    /// The program says who it is.
    Hook,
    /// The server says that a display may answer a request.
    Wanted,
    /// A person's answer.
    Answer,
}

fn mac(key: &Key, is_for: For, parts: &[&str]) -> Blake2bMac<U32> {
    let mut mac = <Blake2bMac<U32> as KeyInit>::new_from_slice(&key.0).expect("a key is 32 bytes");
    let kind = match is_for {
        For::Hook => "hook",
        For::Wanted => "wanted",
        For::Answer => "answer",
    };
    for part in [DOMAIN, kind].iter().chain(parts) {
        // With its length first, so no two lists of parts are the same bytes.
        Mac::update(&mut mac, &(part.len() as u64).to_le_bytes());
        Mac::update(&mut mac, part.as_bytes());
    }
    mac
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn from_hex(text: &str) -> Option<Vec<u8>> {
    let two = |i: usize| u8::from_str_radix(text.get(i..i + 2)?, 16).ok();
    (0..text.len()).step_by(2).map(two).collect()
}

pub fn sign(key: &Key, is_for: For, parts: &[&str]) -> String {
    hex(&mac(key, is_for, parts).finalize().into_bytes())
}

/// Takes as long for a wrong signature as for a right one.
pub fn is_signed(key: &Key, is_for: For, parts: &[&str], signature: &str) -> bool {
    from_hex(signature).is_some_and(|given| mac(key, is_for, parts).verify_slice(&given).is_ok())
}

/// 16 random bytes in hex, so an answer is never good for another request. None when Windows gives no random numbers.
pub fn nonce() -> Option<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).ok()?;
    Some(hex(&bytes))
}

/// What stands for these bytes in what is signed: no others have the same.
pub fn print(bytes: &[u8]) -> String {
    hex(&Blake2b::<U32>::digest(bytes))
}

/// What stands for an agent's own id, so that never gets out.
pub fn name_of(id: &str) -> String {
    hex(&Blake2b::<U32>::digest(id.as_bytes())[..8])
}

/// How the program shows who it is: `<nonce>.<ms>.<signature>`.
pub fn proof(key: &Key, path: &str, nonce: &str, at: u64) -> String {
    let time = at.to_string();
    let signature = sign(key, For::Hook, &[path, nonce, &time]);
    format!("{nonce}.{time}.{signature}")
}

/// How old a proof can be, in ms. Somebody who overheard one can't use it later.
const OLDEST: u64 = 10_000;

/// The nonce, when it is the program that asks.
pub fn proven<'a>(key: &Key, path: &str, given: &'a str, now: u64) -> Option<&'a str> {
    let mut parts = given.splitn(3, '.');
    let (nonce, time, signature) = (parts.next()?, parts.next()?, parts.next()?);
    let is_now = time.parse().is_ok_and(|at: u64| now.abs_diff(at) <= OLDEST);
    let is_ours = is_signed(key, For::Hook, &[path, nonce, time], signature);
    (is_now && is_ours).then_some(nonce)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_signature_is_good_for_one_thing_only() {
        let key = Key([7; KEY]);
        let right = ["n", "r1", "allow"];
        let signature = sign(&key, For::Answer, &right);
        assert!(is_signed(&key, For::Answer, &right, &signature));
        for (key, is_for, parts) in [
            (&key, For::Answer, ["n", "r1", "deny"]),
            (&key, For::Answer, ["n", "r2", "allow"]),
            (&key, For::Answer, ["m", "r1", "allow"]),
            (&key, For::Answer, ["nr", "1", "allow"]),
            (&key, For::Wanted, right),
            (&Key([8; KEY]), For::Answer, right),
        ] {
            assert!(!is_signed(key, is_for, &parts, &signature), "{parts:?}");
        }
        for wrong in ["", "zz", "æ", &signature[..62], &signature[1..]] {
            assert!(!is_signed(&key, For::Answer, &right, wrong), "{wrong}");
        }
    }

    #[test]
    fn a_proof_is_for_one_path_and_a_short_time() {
        let key = Key([7; KEY]);
        let given = proof(&key, "/a", "n", 100_000);
        assert_eq!(proven(&key, "/a", &given, 105_000), Some("n"));
        assert_eq!(proven(&key, "/b", &given, 105_000), None);
        assert_eq!(proven(&key, "/a", &given, 111_000), None);
        assert_eq!(proven(&Key([8; KEY]), "/a", &given, 105_000), None);
    }
}
