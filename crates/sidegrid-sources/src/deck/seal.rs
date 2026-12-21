//! What goes to the Stream Deck app is sealed: after the two hellos, every frame is a nonce and a box, as libsodium's `crypto_box`
//! makes them. The app trusts our public key, and shows a code made from it when it asks the user.
use crate::connection::Secret;
use blake2::digest::consts::U32;
use blake2::{Blake2b, Digest};
use crypto_box::aead::Aead;
use crypto_box::aead::generic_array::GenericArray;
use crypto_box::{PublicKey, SalsaBox, SecretKey};

const NONCE: usize = 24;
const TAG: usize = 16;
const KEY: usize = 32;

/// The key as it is kept: 64 hex digits. None for anything else.
pub fn key(kept: &Secret) -> Option<SecretKey> {
    let text = kept.expose();
    if text.len() != KEY * 2 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut bytes = [0u8; KEY];
    for (at, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[at * 2..at * 2 + 2], 16).ok()?;
    }
    Some(SecretKey::from(bytes))
}

/// The code the app shows beside its question: the first three bytes of the public key's BLAKE2b-256.
pub fn code(public: &[u8]) -> String {
    let hash = Blake2b::<U32>::digest(public);
    hash.iter().take(3).map(|b| format!("{b:02x}")).collect()
}

/// The box of one link.
pub struct Seal(SalsaBox);

impl Seal {
    pub fn new(theirs: &[u8], ours: &SecretKey) -> Option<Self> {
        let theirs: [u8; KEY] = theirs.try_into().ok()?;
        Some(Self(SalsaBox::new(&PublicKey::from(theirs), ours)))
    }

    /// Under a new nonce each time. None when Windows gives no random bytes.
    pub fn close(&self, plain: &[u8]) -> Option<Vec<u8>> {
        let mut nonce = [0u8; NONCE];
        getrandom::fill(&mut nonce).ok()?;
        let sealed = self.0.encrypt(GenericArray::from_slice(&nonce), plain);
        Some([nonce.as_slice(), &sealed.ok()?].concat())
    }

    /// None when it is too short, or not from whom it says.
    pub fn open(&self, frame: &[u8]) -> Option<Vec<u8>> {
        if frame.len() < NONCE + TAG {
            return None;
        }
        let (nonce, sealed) = frame.split_at(NONCE);
        self.0.decrypt(GenericArray::from_slice(nonce), sealed).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(hex: &str) -> Vec<u8> {
        let pairs = (0..hex.len()).step_by(2);
        pairs
            .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).expect("hex"))
            .collect()
    }

    /// The keys, the nonce and the start of the box of NaCl's own test, and RFC 7693's hash of `abc` with 32 bytes.
    #[test]
    fn it_is_sealed_as_libsodium_does_it() {
        let bob = "5dab087e624a8a4b79e17f8b83800ee66f3bb1292618b6fd1c2f8b27ff88e0eb";
        let alice = "8520f0098930a754748b7ddcb43ef75a0dbf3a0d26381af4eba4a98eaa9b4e6a";
        let frame = "69696ee955b62b73cd62bda875fc73d68219e0036b7a0b37\
            f3ffc7703f9400e52a7dfb4b3d3305d98e993b9f48681273c29650ba32fc76ce48332ea7164d96a4476fb8c531a1186ac0dfc17c98dce87b4da7f011ec48c97271d2c20f9b928fe2270d6fb863d51738b48eeee314a7cc8ab932164548e526ae90224368517acfeabd6bb3732bc0e9da99832b61ca01b6de56244a9e88d5f9b37973f622a43d14a6599b1f654cb45a74e355a5";
        let plain = "be075fc53c81f2d5cf141316ebeb0c7b5228c52a4c62cbd44b66849b64244ffce5ecbaaf33bd751a1ac728d45e6c61296cdc3c01233561f41db66cce314adb310e3be8250c46f06dceea3a7fa1348057e2f6556ad6b1318a024a838f21af1fde048977eb48f59ffd4924ca1c60902e52f0a089bc76897040e082f937763848645e0705";
        let bob = key(&Secret::new(bob)).expect("a key");
        let seal = Seal::new(&bytes(alice), &bob).expect("a box");
        let mut frame = bytes(frame);
        assert_eq!(seal.open(&frame), Some(bytes(plain)));
        frame[30] ^= 1;
        assert_eq!(seal.open(&frame), None);
        assert_eq!(code(b"abc"), "bddd81");
        assert!(key(&Secret::new("5dab")).is_none());
    }
}
