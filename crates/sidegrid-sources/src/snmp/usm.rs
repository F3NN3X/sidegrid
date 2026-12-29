//! How v3 signs and encrypts (RFC 3414, 3826 and 7860): the keys that are made of a password, the signature of a message, and the ciphers.
//! AES with 192 and 256 bits is as net-snmp has it: the key goes on with its own hash (draft-blumenthal-aes-usm-04).
use aes::cipher::{Block, BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use sha2::Digest;
use std::iter::repeat_n;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Md5,
    Sha1,
    Sha224,
    Sha256,
    Sha384,
    Sha512,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seal {
    Des,
    Aes128,
    Aes192,
    Aes256,
}

/// A password is hashed until it is this long.
const STRETCHED: usize = 1024 * 1024;

fn hashed<D: Digest>(parts: &mut dyn Iterator<Item = &[u8]>) -> Vec<u8> {
    let mut hash = D::new();
    parts.for_each(|part| hash.update(part));
    hash.finalize().to_vec()
}

impl Sign {
    fn hash<'a>(self, parts: impl IntoIterator<Item = &'a [u8]>) -> Vec<u8> {
        let mut parts = parts.into_iter();
        let parts: &mut dyn Iterator<Item = &[u8]> = &mut parts;
        match self {
            Self::Md5 => hashed::<md5::Md5>(parts),
            Self::Sha1 => hashed::<sha1::Sha1>(parts),
            Self::Sha224 => hashed::<sha2::Sha224>(parts),
            Self::Sha256 => hashed::<sha2::Sha256>(parts),
            Self::Sha384 => hashed::<sha2::Sha384>(parts),
            Self::Sha512 => hashed::<sha2::Sha512>(parts),
        }
    }

    /// How much of the hash a message has.
    pub fn length(self) -> usize {
        match self {
            Self::Md5 | Self::Sha1 => 12,
            Self::Sha224 => 16,
            Self::Sha256 => 24,
            Self::Sha384 => 32,
            Self::Sha512 => 48,
        }
    }

    /// HMAC, as RFC 2104 has it.
    fn hmac(self, key: &[u8], message: &[u8]) -> Vec<u8> {
        let block = match self {
            Self::Sha384 | Self::Sha512 => 128,
            _ => 64,
        };
        // The keys here are hashes, and none is longer than a block.
        let padded = |with: u8| -> Vec<u8> {
            let key = key.iter().copied().chain(repeat_n(0, block));
            key.take(block).map(|byte| byte ^ with).collect()
        };
        let inner = self.hash([&*padded(0x36), message]);
        self.hash([&*padded(0x5c), &*inner])
    }

    pub fn signature(self, key: &[u8], message: &[u8]) -> Vec<u8> {
        let mut own = self.hmac(key, message);
        own.truncate(self.length());
        own
    }

    fn stretched(self, password: &[u8]) -> Vec<u8> {
        if password.is_empty() {
            return Vec::new();
        }
        // Whole passwords, so many at once that the hash isn't asked a million times.
        let some = password.repeat(4096 / password.len() + 1);
        let whole = STRETCHED / some.len();
        let rest = &some[..STRETCHED % some.len()];
        self.hash(repeat_n(&*some, whole).chain([rest]))
    }

    /// The key of a password, for this one engine only.
    pub fn key(self, password: &[u8], engine: &[u8]) -> Vec<u8> {
        let key = self.stretched(password);
        self.hash([&*key, engine, &*key])
    }
}

type Iv = [u8; 16];

impl Seal {
    /// Of DES half of it is the key, and half goes in the first block.
    fn length(self) -> usize {
        match self {
            Self::Des | Self::Aes128 => 16,
            Self::Aes192 => 24,
            Self::Aes256 => 32,
        }
    }

    pub fn key(self, sign: Sign, password: &[u8], engine: &[u8]) -> Vec<u8> {
        let mut key = sign.key(password, engine);
        while key.len() < self.length() {
            let more = sign.hash([&*key]);
            key.extend(more);
        }
        key.truncate(self.length());
        key
    }

    /// Encrypts, and gives the salt that goes with it. `count` is never the same twice.
    pub fn seal(
        self,
        key: &[u8],
        (boots, time): (u32, u32),
        count: u64,
        plain: &[u8],
    ) -> (Vec<u8>, Vec<u8>) {
        if self != Self::Des {
            let salt = count.to_be_bytes();
            let sealed = self.aes(key, iv(boots, time, salt), plain, true);
            return (sealed, salt.to_vec());
        }
        let salt = [boots.to_be_bytes(), (count as u32).to_be_bytes()].concat();
        let mut data = plain.to_vec();
        data.resize(plain.len().next_multiple_of(8), 0);
        let (cipher, mut before) = des_with(key, &salt);
        for block in data.as_chunks_mut::<8>().0 {
            *block = std::array::from_fn(|i| block[i] ^ before[i]);
            cipher.encrypt_block(block.into());
            before = *block;
        }
        (data, salt)
    }

    /// Reads it again. None: it can't have been written like this.
    pub fn open(
        self,
        key: &[u8],
        (boots, time): (u32, u32),
        salt: &[u8],
        sealed: &[u8],
    ) -> Option<Vec<u8>> {
        let own = <[u8; 8]>::try_from(salt).ok()?;
        if self != Self::Des {
            return Some(self.aes(key, iv(boots, time, own), sealed, false));
        }
        let mut data = sealed.to_vec();
        let (cipher, mut before) = des_with(key, salt);
        let (blocks, rest) = data.as_chunks_mut::<8>();
        rest.is_empty().then_some(())?;
        for block in blocks {
            let sealed = *block;
            cipher.decrypt_block(block.into());
            *block = std::array::from_fn(|i| block[i] ^ before[i]);
            before = sealed;
        }
        Some(data)
    }

    fn aes(self, key: &[u8], iv: Iv, data: &[u8], seals: bool) -> Vec<u8> {
        match self {
            Self::Aes192 => cfb::<aes::Aes192>(key, iv, data, seals),
            Self::Aes256 => cfb::<aes::Aes256>(key, iv, data, seals),
            _ => cfb::<aes::Aes128>(key, iv, data, seals),
        }
    }
}

/// The cipher, and what stands for the block before the first.
fn des_with(key: &[u8], salt: &[u8]) -> (des::Des, [u8; 8]) {
    let cipher = des::Des::new_from_slice(&key[..8]).expect("as long as it has to be");
    (cipher, std::array::from_fn(|i| key[8 + i] ^ salt[i]))
}

fn iv(boots: u32, time: u32, salt: [u8; 8]) -> Iv {
    let mut iv = [0; 16];
    iv[..4].copy_from_slice(&boots.to_be_bytes());
    iv[4..8].copy_from_slice(&time.to_be_bytes());
    iv[8..].copy_from_slice(&salt);
    iv
}

/// CFB with whole blocks. The last one may be shorter.
fn cfb<C: BlockCipherEncrypt + KeyInit>(key: &[u8], iv: Iv, data: &[u8], seals: bool) -> Vec<u8> {
    let cipher = C::new_from_slice(key).expect("as long as it has to be");
    let mut before = Block::<C>::try_from(&iv[..]).expect("a block of AES");
    let mut out = Vec::with_capacity(data.len());
    for chunk in data.chunks(iv.len()) {
        cipher.encrypt_block(&mut before);
        let done = chunk.iter().zip(before.iter()).map(|(a, b)| a ^ b);
        let done: Vec<u8> = done.collect();
        let sealed = if seals { &done } else { chunk };
        before[..chunk.len()].copy_from_slice(sealed);
        out.extend(done);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn keys_and_signatures_are_those_of_the_standards() {
        // RFC 3414, A.3.
        let engine = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2];
        for (sign, stretched, key) in [
            (
                Sign::Md5,
                "9faf3283884e92834ebc9847d8edd963",
                "526f5eed9fcce26f8964c2930787d82b",
            ),
            (
                Sign::Sha1,
                "9fb5cc0381497b3793528939ff788d5d79145211",
                "6695febc9288e36282235fc7151f128497b38f3f",
            ),
        ] {
            assert_eq!(hex(&sign.stretched(b"maplesyrup")), stretched);
            assert_eq!(hex(&sign.key(b"maplesyrup", &engine)), key);
        }
        // RFC 2202 and RFC 4231, the first of each.
        for (sign, long, all) in [
            (Sign::Md5, 16, "9294727a3638bb1c13f48ef8158bfc9d"),
            (Sign::Sha1, 20, "b617318655057264e28bc0b6fb378c8ef146be00"),
            (
                Sign::Sha224,
                20,
                "896fb1128abbdf196832107cd49df33f47b4b1169912ba4f53684b22",
            ),
            (
                Sign::Sha256,
                20,
                "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7",
            ),
            (
                Sign::Sha384,
                20,
                "afd03944d84895626b0825f4ab46907f15f9dadbe4101ec682aa034c7cebc59cfaea9ea9076ede7f4af152e8b2fa9cb6",
            ),
            (
                Sign::Sha512,
                20,
                "87aa7cdea5ef619d4ff0b4241a1d6cb02379f4e2ce4ec2787ad0b30545e17cdedaa833b7d6b8a702038b274eaea3f4e4be9d914eeb61f1702e696c203a126854",
            ),
        ] {
            assert_eq!(hex(&sign.hmac(&vec![0x0b; long], b"Hi There")), all);
        }
    }

    #[test]
    fn what_is_encrypted_is_as_the_standards_have_it_and_can_be_read_again() {
        // NIST SP 800-38A, F.3.13 and F.3.17: CFB128, its first two blocks.
        let iv: Iv = std::array::from_fn(|i| i as u8);
        let plain = "6bc1bee22e409f96e93d7e117393172aae2d8a571e03ac9c9eb76fac45af8e51";
        let bytes = |hex: &str| -> Vec<u8> {
            let pairs = hex.as_bytes().chunks(2);
            let pairs = pairs.map(|pair| std::str::from_utf8(pair).expect("hex"));
            pairs
                .map(|pair| u8::from_str_radix(pair, 16).expect("hex"))
                .collect()
        };
        let key = bytes("2b7e151628aed2a6abf7158809cf4f3c");
        let sealed = Seal::Aes128.aes(&key, iv, &bytes(plain), true);
        assert_eq!(
            hex(&sealed),
            "3b3fd92eb72dad20333449f8e83cfb4ac8a64537a0b3a93fcde3cdad9f1ce58b"
        );
        assert_eq!(hex(&Seal::Aes128.aes(&key, iv, &sealed, false)), plain);
        // FIPS 81: DES in CBC.
        let key = bytes("0123456789abcdef");
        let (cipher, before) = des_with(&[&*key, &bytes("1234567890abcdef")].concat(), &[0; 8]);
        let mut block: [u8; 8] = std::array::from_fn(|i| b"Now is t"[i] ^ before[i]);
        cipher.encrypt_block((&mut block).into());
        assert_eq!(hex(&block), "e5c7cdde872bf27c");

        let plain = b"a question that fills no whole number of blocks".to_vec();
        for seal in [Seal::Des, Seal::Aes128, Seal::Aes192, Seal::Aes256] {
            for sign in [Sign::Md5, Sign::Sha1, Sign::Sha512] {
                let key = seal.key(sign, b"a password", b"engine");
                let (sealed, salt) = seal.seal(&key, (7, 1000), 0x0102_0304_0506_0708, &plain);
                assert_ne!(sealed[..plain.len()], plain);
                let read = seal.open(&key, (7, 1000), &salt, &sealed);
                assert_eq!(
                    read.expect("read")[..plain.len()],
                    plain,
                    "{seal:?} {sign:?}"
                );
                assert_eq!(seal.open(&key, (7, 1000), &salt[1..], &sealed), None);
            }
        }
        // The key goes on with its own hash.
        let (short, long) = (
            Sign::Sha1.key(b"a password", b"e"),
            Seal::Aes256.key(Sign::Sha1, b"a password", b"e"),
        );
        assert_eq!(
            (&long[..20], &long[20..]),
            (&*short, &Sign::Sha1.hash([&*short])[..12])
        );
    }
}
