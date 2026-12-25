//
//  Zoba
//  keys.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Whose word counts.
//!
//! The key that signs releases never leaves the place where they are made. Its
//! other half is in every Zoba, and tells whether something was signed with it.

use aws_lc_rs::signature::{ED25519, UnparsedPublicKey};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};

const BEGIN: &str = "-----BEGIN PUBLIC KEY-----";
const END: &str = "-----END PUBLIC KEY-----";

/// The keys that this Zoba goes by. There can be several, so that a new one is
/// known before the old one is given up.
#[derive(Clone, Debug)]
pub(crate) struct Keys(Vec<Vec<u8>>);

impl Keys {
    /// Reads them as `openssl` writes them, one after the other.
    pub(crate) fn read(text: &str) -> Self {
        let blocks = text.split(BEGIN).skip(1);
        let keys = blocks.filter_map(|block| {
            let (key, _) = block.split_once(END)?;
            unpack(key)
        });
        Self(keys.collect())
    }

    /// How many there are that can be used at all.
    #[cfg(test)]
    pub(crate) fn count(&self) -> usize {
        self.0.iter().filter(|key| key.len() == 44).count()
    }

    /// Whether one of them signed exactly this. The signature is Ed25519's, in
    /// Base64.
    pub(crate) fn signed(&self, words: &[u8], signature: &str) -> bool {
        let Some(signature) = unpack(signature) else {
            return false;
        };
        self.0.iter().any(|key| {
            let key = UnparsedPublicKey::new(&ED25519, key);
            key.verify(words, &signature).is_ok()
        })
    }
}

/// What is in Base64, which most programs break over several lines.
fn unpack(text: &str) -> Option<Vec<u8>> {
    let text: String = text.split_whitespace().collect();
    BASE64.decode(text).ok()
}

#[cfg(test)]
#[path = "keys_tests.rs"]
mod tests;
