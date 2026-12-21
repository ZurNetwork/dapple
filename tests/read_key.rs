//! "Read a key": text into a `Key`, tidied like a tag and checked against the key grammar.

use std::collections::BTreeSet;

use dapple::{Diagnostic, InvalidTagReason, Key, Limits, Tag};
use proptest::prelude::*;

fn read(text: &str) -> Result<Key, Diagnostic> {
    Key::read(text, &Limits::default())
}

fn refused(reason: InvalidTagReason, position: usize) -> Diagnostic {
    Diagnostic::InvalidTag { reason, position }
}

// Tidying.

#[test]
fn size_reads_as_key_size() {
    let key = read("Size").unwrap();
    assert_eq!(key.as_str(), "size");
    assert_eq!(key.to_string(), "size");
}

#[test]
fn text_is_tidied_like_a_tag() {
    assert_eq!(read("  Foo Bar ").unwrap().as_str(), "foo_bar");
    // Full-width letters fold through NFKC.
    assert_eq!(read("ＳＩＺＥ").unwrap().as_str(), "size");
    assert_eq!(read("a1_b2").unwrap().as_str(), "a1_b2");
    assert_eq!(read("9lives").unwrap().as_str(), "9lives");
}

#[test]
fn the_limits_apply() {
    let limits = Limits::default().with_tag_chars(3);
    assert_eq!(Key::read("abc", &limits).unwrap().as_str(), "abc");
    assert!(matches!(
        Key::read("abcd", &limits),
        Err(Diagnostic::InvalidTag {
            reason: InvalidTagReason::TooLong { limit: 3, found: 4 },
            ..
        })
    ));
}

// The key grammar.

#[test]
fn text_that_is_not_a_key_is_a_bad_key() {
    assert_eq!(read("size:"), Err(refused(InvalidTagReason::BadKey, 4)));
    assert_eq!(read("-size"), Err(refused(InvalidTagReason::BadKey, 0)));
    assert_eq!(read("_size"), Err(refused(InvalidTagReason::BadKey, 0)));
    assert_eq!(read("size-x"), Err(refused(InvalidTagReason::BadKey, 4)));
    assert_eq!(read("size:m"), Err(refused(InvalidTagReason::BadKey, 4)));
    assert_eq!(read("café"), Err(refused(InvalidTagReason::BadKey, 3)));
}

#[test]
fn empty_text_is_empty() {
    assert_eq!(read(""), Err(refused(InvalidTagReason::Empty, 0)));
    assert_eq!(read("   "), Err(refused(InvalidTagReason::Empty, 0)));
}

#[test]
fn text_tidying_refuses_is_refused_with_its_own_reason() {
    assert!(matches!(
        read("a\u{0}b"),
        Err(Diagnostic::InvalidTag {
            reason: InvalidTagReason::CharacterNotAllowed,
            ..
        })
    ));
}

// The link from a keyed tag.

#[test]
fn a_keyed_tag_hands_back_its_key() {
    let tag = Tag::read("size:m", &Limits::default()).unwrap();
    assert_eq!(tag.key(), Some(read("size").unwrap()));
    let tag = Tag::read("Character:did:plc:abc", &Limits::default()).unwrap();
    assert_eq!(tag.key().unwrap().as_str(), "character");
}

#[test]
fn a_plain_tag_has_no_key() {
    assert_eq!(Tag::read("fox", &Limits::default()).unwrap().key(), None);
}

#[test]
fn keys_order_and_hash_by_text() {
    let keys: BTreeSet<Key> = ["b", "a", "A"].iter().map(|t| read(t).unwrap()).collect();
    assert_eq!(keys.len(), 2);
    assert_eq!(keys.iter().next().unwrap().as_str(), "a");
}

proptest! {
    #[test]
    fn a_key_reads_back_as_itself(text in "[a-z0-9][a-z0-9_]{0,20}") {
        let key = read(&text).unwrap();
        prop_assert_eq!(key.as_str(), text.as_str());
        prop_assert_eq!(read(key.as_str()).unwrap(), key);
    }

    #[test]
    fn a_keyed_tag_agrees_with_its_key(key in "[a-z0-9][a-z0-9_]{0,10}", value in "[a-z0-9]{1,10}") {
        let tag = Tag::read(&format!("{key}:{value}"), &Limits::default()).unwrap();
        prop_assert_eq!(tag.key(), Some(read(&key).unwrap()));
    }

    #[test]
    fn reading_never_panics(text in ".{0,40}") {
        let _ = read(&text);
    }
}
