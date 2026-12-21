//! "Read a fact": keyed text into a `Fact`, refusing one without a key.

use dapple::{Diagnostic, Fact, InvalidTagReason, Limits, Tag};

fn read(text: &str) -> Result<Fact, Diagnostic> {
    Fact::read(text, &Limits::default())
}

#[test]
fn a_keyed_fact_reads_tidied_with_its_key() {
    let fact = read("Rating:Safe").unwrap();
    assert_eq!(fact.to_string(), "rating:safe");
    assert_eq!(fact.tag().as_str(), "rating:safe");
    assert_eq!(fact.key().as_str(), "rating");
    assert_eq!(
        fact.tag(),
        &Tag::read("rating:safe", &Limits::default()).unwrap()
    );
}

#[test]
fn a_colon_in_the_value_leaves_the_first_colon_as_the_key_end() {
    let fact = read("character:did:plc:abc").unwrap();
    assert_eq!(fact.key().as_str(), "character");
}

#[test]
fn facts_with_the_same_text_are_equal_and_ordered_by_it() {
    assert_eq!(read("Rating:Safe").unwrap(), read("rating:safe").unwrap());
    assert!(read("a:b").unwrap() < read("a:c").unwrap());
}

#[test]
fn a_plain_tag_is_refused_without_a_key_carrying_its_text() {
    assert_eq!(
        read("safe"),
        Err(Diagnostic::FactWithoutKey {
            fact: "safe".into()
        })
    );
    assert_eq!(
        read("  Safe  Cat "),
        Err(Diagnostic::FactWithoutKey {
            fact: "safe_cat".into()
        })
    );
}

#[test]
fn an_invalid_tag_is_refused_as_invalid_not_as_keyless() {
    assert!(matches!(
        read("rating:"),
        Err(Diagnostic::InvalidTag {
            reason: InvalidTagReason::MissingValue,
            ..
        })
    ));
    assert!(matches!(
        read(""),
        Err(Diagnostic::InvalidTag {
            reason: InvalidTagReason::Empty,
            ..
        })
    ));
    assert!(matches!(
        read("a:b\u{7}"),
        Err(Diagnostic::InvalidTag { .. })
    ));
}

#[test]
fn the_limits_apply_as_for_a_tag() {
    let limits = Limits::default();
    let long = format!("k:{}", "a".repeat(10_000));
    assert_eq!(
        Fact::read(&long, &limits),
        Err(Tag::read(&long, &limits).unwrap_err())
    );
}
