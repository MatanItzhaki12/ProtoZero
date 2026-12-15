//! The console keys LDN needs, read from the player's own `prod.keys`, and LDN's key chain.
//!
//! Nothing here holds a key: every one comes from the file the player dumped from their own
//! Switch. The four sources below are not keys; LDN feeds them through the console's keys.

use std::collections::HashMap;

use aes::cipher::{BlockCipherDecrypt, KeyInit};
use sha2::{Digest, Sha256};

/// The keys read from `prod.keys`, by name.
pub const NEEDED: [&str; 3] = [
    "aes_kek_generation_source",
    "aes_key_generation_source",
    "master_key_12",
];

/// Fed through the keys for the advertisement's key (kinnay/LDN).
pub const ADVERTISE_SOURCE: [u8; 16] = [
    0x19, 0x18, 0x84, 0x74, 0x3e, 0x24, 0xc7, 0x7d, 0x87, 0xc6, 0x9e, 0x42, 0x07, 0xd0, 0xc4, 0x38,
];
/// Fed through the keys for the session's keys: the radio's and the join's (kinnay/LDN).
pub const SESSION_SOURCE: [u8; 16] = [
    0xf1, 0xe7, 0x01, 0x84, 0x19, 0xa8, 0x4f, 0x71, 0x1d, 0xa7, 0x14, 0xc2, 0xcf, 0x91, 0x9c, 0x9c,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeysError {
    /// No file at the path.
    Missing,
    /// The file lacks these keys, or has them in a form that is not 16 bytes of hex.
    Lacking(Vec<&'static str>),
}

#[derive(Clone)]
pub struct Keys {
    kek_source: [u8; 16],
    key_source: [u8; 16],
    master: [u8; 16],
}

impl std::fmt::Debug for Keys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Keys(..)")
    }
}

fn hex16(v: &str) -> Option<[u8; 16]> {
    let v = v.trim();
    if v.len() != 32 {
        return None;
    }
    let mut out = [0u8; 16];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(v.get(2 * i..2 * i + 2)?, 16).ok()?;
    }
    Some(out)
}

fn ecb_decrypt(key: &[u8; 16], block: &[u8]) -> [u8; 16] {
    let cipher = aes::Aes128::new(key.into());
    let mut b: aes::Block = <[u8; 16]>::try_from(&block[..16]).expect("16 bytes").into();
    cipher.decrypt_block(&mut b);
    b.into()
}

impl Keys {
    /// The keys in a `prod.keys` text: `name = hex` lines.
    pub fn parse(text: &str) -> Result<Keys, KeysError> {
        let found: HashMap<&str, [u8; 16]> = text
            .lines()
            .filter_map(|l| {
                let (k, v) = l.split_once('=')?;
                Some((k.trim(), hex16(v)?))
            })
            .collect();
        let lacking: Vec<&'static str> = NEEDED
            .iter()
            .copied()
            .filter(|k| !found.contains_key(k))
            .collect();
        if !lacking.is_empty() {
            return Err(KeysError::Lacking(lacking));
        }
        Ok(Keys {
            kek_source: found[NEEDED[0]],
            key_source: found[NEEDED[1]],
            master: found[NEEDED[2]],
        })
    }

    pub fn load(path: &std::path::Path) -> Result<Keys, KeysError> {
        let text = std::fs::read_to_string(path).map_err(|_| KeysError::Missing)?;
        Keys::parse(&text)
    }

    /// LDN's derivation: the master key through the KEK source, the given source and the key
    /// source, then the first half of the data's SHA-256 through the result.
    pub fn derive(&self, source: &[u8; 16], data: &[u8]) -> [u8; 16] {
        let k = ecb_decrypt(&self.master, &self.kek_source);
        let k = ecb_decrypt(&k, source);
        let k = ecb_decrypt(&k, &self.key_source);
        let digest = Sha256::digest(data);
        ecb_decrypt(&k, &digest[..16])
    }
}

#[cfg(test)]
pub(crate) fn test_keys() -> Keys {
    Keys {
        kek_source: [1; 16],
        key_source: [2; 16],
        master: [3; 16],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_keys_are_read_and_nothing_else_is_needed() {
        let text = "aes_kek_generation_source = 01010101010101010101010101010101\n\
                    aes_key_generation_source=02020202020202020202020202020202\n\
                    master_key_12 = 03030303030303030303030303030303\n\
                    header_key = 00\n";
        let keys = Keys::parse(text).unwrap();
        assert_eq!(
            keys.derive(&SESSION_SOURCE, b"x"),
            test_keys().derive(&SESSION_SOURCE, b"x")
        );
        assert_ne!(
            keys.derive(&SESSION_SOURCE, b"x"),
            keys.derive(&ADVERTISE_SOURCE, b"x")
        );
    }

    #[test]
    fn a_file_without_the_newer_master_key_says_which_is_missing() {
        let text = "aes_kek_generation_source = 01010101010101010101010101010101\n\
                    aes_key_generation_source = 02020202020202020202020202020202\n\
                    master_key_11 = 03030303030303030303030303030303\n";
        assert_eq!(
            Keys::parse(text).unwrap_err(),
            KeysError::Lacking(vec!["master_key_12"])
        );
    }

    #[test]
    fn the_debug_form_shows_no_key() {
        assert_eq!(format!("{:?}", test_keys()), "Keys(..)");
    }
}
