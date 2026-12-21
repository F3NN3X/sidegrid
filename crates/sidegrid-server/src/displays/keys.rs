//! Keys: 32 random bytes that a display or a remote shows with every request. Only what is worked out from one is kept.
use crate::store::disk;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::{Duration, Instant};

/// After so many wrong ones from an address, the next are not looked at for a while.
const WRONG: u32 = 10;
const PAUSE: Duration = Duration::from_secs(60);
/// So many addresses are remembered.
const ADDRESSES: usize = 1000;

/// None when Windows gives no random numbers.
pub fn new() -> Option<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).ok()?;
    Some(disk::hex(&bytes))
}

/// How a key is kept, as `display.schema.json` has it.
pub fn hash(key: &str) -> String {
    format!("sha256:{}", disk::hex(&Sha256::digest(key.as_bytes())))
}

/// Whether two texts are the same, in a time that doesn't tell how far they are.
pub fn same(given: &str, token: &str) -> bool {
    let differs = given
        .bytes()
        .zip(token.bytes())
        .fold(0, |differs, (a, b)| std::hint::black_box(differs | (a ^ b)));
    given.len() == token.len() && differs == 0
}

/// Who an address is counted as: this PC is one, whichever of its own addresses it takes, and so is a network of IPv6, where one device
/// has as many as it likes.
pub fn one(from: IpAddr) -> IpAddr {
    match from.to_canonical() {
        from if from.is_loopback() => IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(from) => IpAddr::V6(Ipv6Addr::from_bits(from.to_bits() >> 64 << 64)),
        from => from,
    }
}

/// Wrong keys, by where they came from. A right one always gets in: nobody can lock out a display by guessing beside it.
#[derive(Default)]
pub struct Wrong(HashMap<IpAddr, (u32, Instant)>);

impl Wrong {
    /// Another wrong one. Whether that were too many.
    pub fn add(&mut self, now: Instant, from: IpAddr) -> bool {
        self.0
            .retain(|_, (_, last)| now.saturating_duration_since(*last) < PAUSE);
        if self.0.len() >= ADDRESSES && !self.0.contains_key(&from) {
            return true;
        }
        let (count, last) = self.0.entry(from).or_insert((0, now));
        if *count >= WRONG {
            return true;
        }
        (*count, *last) = (*count + 1, now);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_device_is_one_address() {
        let same = |a: &str, b: &str| {
            let [a, b] = [a, b].map(|text| one(text.parse().expect("an address")));
            a == b
        };
        assert!(same("127.0.0.1", "127.9.8.7") && same("127.0.0.1", "::1"));
        assert!(same("::ffff:10.0.0.1", "10.0.0.1") && !same("10.0.0.1", "10.0.0.2"));
        assert!(same("2001:db8:1:2::1", "2001:db8:1:2:9::1"));
        assert!(!same("2001:db8:1:2::1", "2001:db8:1:3::1"));
    }

    #[test]
    fn ten_wrong_ones_cost_a_wait() {
        let (mut wrong, now) = (Wrong::default(), Instant::now());
        let [a, b] = [1, 2].map(|n| IpAddr::from([10, 0, 0, n]));
        assert!((0..10).all(|_| !wrong.add(now, a)));
        assert!(wrong.add(now, a) && !wrong.add(now, b));
        assert!(!wrong.add(now + PAUSE, a));
        assert!(same("abc", "abc") && !same("abc", "abd") && !same("abc", "ab"));
    }
}
