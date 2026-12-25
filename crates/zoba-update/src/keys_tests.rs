//
//  Zoba
//  keys_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use aws_lc_rs::signature::KeyPair as _;
use proptest::prelude::*;
use zoba_file::testing::config;

use super::*;
use crate::testing::{keys, pem, signer};

fn sign(number: u8, words: &[u8]) -> String {
    BASE64.encode(signer(number).sign(words))
}

/// The public half of a key that `openssl` made, and what it signed with it, as
/// the pipeline does.
const OPENSSL: &str = "-----BEGIN PUBLIC KEY-----\n\
MCowBQYDK2VwAyEArf7baheI/rIAWtymkXsu+pl5LtlaaRMDKnLV/8928qQ=\n\
-----END PUBLIC KEY-----\n\
";
const LIST: &str = "60303ae22b998861bce3b28f33eec1be758a213c86c93c076dbe9f558c11c752  \
                    Zoba-0.3.0-macos-arm64.tar.xz\n";
const SIGNATURE: &str = "uLVNHCL30WB/QAHUrRwwCKjtZ3L+ixsTO5J/AUZ/ahqU\
                         5MgIosdjcwAtrKQry51vzrFiN1SNQf3q2DznORDFDA==\n";

#[test]
fn what_openssl_signs_counts() {
    let keys = Keys::read(OPENSSL);
    assert_eq!(keys.0.len(), 1);
    assert!(keys.signed(LIST.as_bytes(), SIGNATURE));
    assert!(!keys.signed(LIST.trim_end().as_bytes(), SIGNATURE));
    // `openssl base64` and `base64` break it after 64 and 76 letters.
    for width in [64, 76] {
        let (line, rest) = SIGNATURE.split_at(width);
        assert!(keys.signed(LIST.as_bytes(), &format!("{line}\n{rest}")));
        assert!(keys.signed(LIST.as_bytes(), &format!("{line}\r\n{rest}")));
        assert!(!keys.signed(LIST.as_bytes(), line));
    }
}

#[test]
fn it_goes_by_what_everybody_goes_by() {
    // The second example in RFC 8032, which says what Ed25519 is.
    let bytes = |hex: &str| -> Vec<u8> {
        let two = |at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap();
        (0..hex.len()).step_by(2).map(two).collect()
    };
    let key = "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c";
    let signature = "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da\
                     085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00";
    let keys = Keys(vec![bytes(key)]);
    assert!(keys.signed(&[0x72], &BASE64.encode(bytes(signature))));
}

#[test]
fn only_the_words_that_were_signed_count() {
    let words = b"9f86  Zoba-0.3.0-macos-arm64.dmg\n";
    assert!(keys().signed(words, &sign(7, words)));
    assert!(keys().signed(words, &format!("  {}\r\n", sign(7, words))));
    assert!(!keys().signed(&words[..words.len() - 1], &sign(7, words)));
    assert!(!keys().signed(words, &sign(8, words)));
    for wrong in ["", "\n", "Not Found", "AAAA", "====", "🙂"] {
        assert!(!keys().signed(words, wrong), "{wrong}");
    }
}

#[test]
fn a_new_key_can_come_beside_the_old_one() {
    let both = format!("The old one:\n{}\n{}", pem(&signer(7)), pem(&signer(9)));
    let both = Keys::read(&both);
    assert_eq!(both.0.len(), 2);
    assert!(both.0[1].ends_with(signer(9).public_key().as_ref()));
    assert!(both.signed(b"words", &sign(7, b"words")));
    assert!(both.signed(b"words", &sign(9, b"words")));
    assert!(!both.signed(b"words", &sign(8, b"words")));
}

#[test]
fn nothing_counts_without_a_key() {
    let broken = pem(&signer(7)).replace("END", "FIN");
    for none in ["", "ssh-ed25519 AAAA", &broken] {
        let none = Keys::read(none);
        assert!(!none.signed(b"words", &sign(7, b"words")));
    }
}

proptest! {
    #![proptest_config(config(64))]

    #[test]
    fn one_changed_bit_is_enough_to_refuse(
        words in proptest::collection::vec(any::<u8>(), 1..200), at: prop::sample::Index, bit in 0u8..8,
    ) {
        let signature = sign(7, &words);
        prop_assert!(keys().signed(&words, &signature));
        let mut other = words.clone();
        other[at.index(words.len())] ^= 1 << bit;
        prop_assert!(!keys().signed(&other, &signature));
        let mut other = BASE64.decode(&signature).unwrap();
        let at = at.index(other.len());
        other[at] ^= 1 << bit;
        prop_assert!(!keys().signed(&words, &BASE64.encode(other)));
    }
}
