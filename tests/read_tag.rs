//! "Read a tag": text into its canonical `Tag` through the tag grammar.

use std::collections::BTreeSet;

use dapple::{Diagnostic, InvalidTagReason, Limits, Tag};
use proptest::prelude::*;

fn read(text: &str) -> Result<Tag, Diagnostic> {
    Tag::read(text, &Limits::default())
}

fn refused(reason: InvalidTagReason, position: usize) -> Diagnostic {
    Diagnostic::InvalidTag { reason, position }
}

fn tag(text: &str) -> Tag {
    read(text).unwrap_or_else(|e| panic!("{text:?} should read: {e}"))
}

// Keyed versus plain.

#[test]
fn a_keyed_tag_ends_its_key_at_the_first_colon() {
    let t = tag("character:did:plc:abc");
    assert_eq!(t.as_str(), "character:did:plc:abc");
    assert_eq!(t.key_text(), Some("character"));
    assert_eq!(t.value_text(), Some("did:plc:abc"));
}

#[test]
fn a_plain_tag_has_no_key_and_no_value() {
    let t = tag("fox");
    assert_eq!(t.as_str(), "fox");
    assert_eq!(t.key_text(), None);
    assert_eq!(t.value_text(), None);
}

#[test]
fn fox_and_artist_fox_are_different_tags() {
    assert_ne!(tag("fox"), tag("artist:fox"));
    assert_eq!(tag("artist:fox").key_text(), Some("artist"));
    assert_eq!(tag("artist:fox").value_text(), Some("fox"));
}

#[test]
fn a_value_may_start_with_a_minus_sign() {
    let t = tag("score:-5");
    assert_eq!(t.key_text(), Some("score"));
    assert_eq!(t.value_text(), Some("-5"));
}

#[test]
fn a_value_may_hold_every_character_after_its_first() {
    for text in [
        "a:b:c", "a:b<c", "a:b>c", "a:b=c", "a:b*c", "a:x::y", "a:~", "a:!x", "a:|&",
    ] {
        let t = tag(text);
        assert_eq!(t.key_text(), Some("a"), "{text}");
        assert_eq!(t.value_text(), Some(&text[2..]), "{text}");
    }
}

#[test]
fn keys_hold_lowercase_ascii_digits_and_underscores() {
    assert_eq!(tag("a_b9:x").key_text(), Some("a_b9"));
    assert_eq!(tag("9:x").key_text(), Some("9"));
    assert_eq!(read("_:x"), Err(refused(InvalidTagReason::BadKey, 0)));
}

#[test]
fn a_plain_tag_may_hold_the_operator_characters_after_its_first() {
    for text in [
        "a-b",
        "a<b",
        "a=b",
        "a*b",
        "a~b",
        "a!b",
        "a|b",
        "a&b",
        "3d",
        "日本語",
    ] {
        assert_eq!(tag(text).key_text(), None, "{text}");
    }
}

// The first-character rules.

#[test]
fn a_plain_tag_cannot_start_with_an_operator_character() {
    for c in [':', '-', '<', '>', '=', '*', '~', '!', '|', '&'] {
        let text = format!("{c}a");
        let err = read(&text).unwrap_err();
        assert_eq!(
            err,
            refused(InvalidTagReason::NotAllowedAtPosition, 0),
            "{text}"
        );
    }
}

#[test]
fn a_dash_or_a_comparison_is_not_allowed_at_that_position() {
    assert_eq!(
        read("-a"),
        Err(refused(InvalidTagReason::NotAllowedAtPosition, 0))
    );
    assert_eq!(
        read("<3"),
        Err(refused(InvalidTagReason::NotAllowedAtPosition, 0))
    );
}

#[test]
fn a_leading_colon_is_refused_at_position_zero() {
    assert_eq!(
        read(":x"),
        Err(refused(InvalidTagReason::NotAllowedAtPosition, 0))
    );
}

#[test]
fn a_value_cannot_start_with_a_colon_comparison_equals_or_star() {
    for c in [':', '<', '>', '=', '*'] {
        let text = format!("key:{c}x");
        assert_eq!(
            read(&text),
            Err(refused(InvalidTagReason::NotAllowedAtPosition, 4)),
            "{text}"
        );
    }
    assert_eq!(
        read("size:*"),
        Err(refused(InvalidTagReason::NotAllowedAtPosition, 5))
    );
}

#[test]
fn a_tag_cannot_start_with_a_combining_mark() {
    // U+0301 stays a mark alone; the mark is refused at the first position of a tag or a value.
    assert_eq!(
        read("\u{301}a"),
        Err(refused(InvalidTagReason::NotAllowedAtPosition, 0))
    );
    assert_eq!(
        read("k:\u{301}a"),
        Err(refused(InvalidTagReason::NotAllowedAtPosition, 2))
    );
    // Spacing mark (Mc) too.
    assert_eq!(
        read("\u{93e}"),
        Err(refused(InvalidTagReason::NotAllowedAtPosition, 0))
    );
    // A mark after its base is fine.
    assert!(read("k:a\u{301}").is_ok());
}

#[test]
fn a_key_with_no_value_is_a_missing_value_at_the_end() {
    assert_eq!(
        read("key:"),
        Err(refused(InvalidTagReason::MissingValue, 4))
    );
}

#[test]
fn a_bad_key_is_refused_at_the_first_character_that_cannot_be_in_it() {
    assert_eq!(read("a-b:x"), Err(refused(InvalidTagReason::BadKey, 1)));
    assert_eq!(read("a.b:x"), Err(refused(InvalidTagReason::BadKey, 1)));
    assert_eq!(read("日本:x"), Err(refused(InvalidTagReason::BadKey, 0)));
    assert_eq!(read("_a:x"), Err(refused(InvalidTagReason::BadKey, 0)));
}

// The reserved words.

#[test]
fn and_or_not_are_reserved_as_plain_tags() {
    for word in ["and", "or", "not"] {
        assert_eq!(
            read(word),
            Err(refused(InvalidTagReason::ReservedWord, 0)),
            "{word}"
        );
    }
}

#[test]
fn reserved_words_are_tidied_first() {
    assert_eq!(
        read(" AND "),
        Err(refused(InvalidTagReason::ReservedWord, 0))
    );
    assert_eq!(read("Not"), Err(refused(InvalidTagReason::ReservedWord, 0)));
}

#[test]
fn near_misses_and_keyed_forms_of_the_reserved_words_are_tags() {
    for text in [
        "nothing", "android", "not-x", "not:x", "and:or", "or:not", "a:and", "not_",
    ] {
        assert!(read(text).is_ok(), "{text}");
    }
    assert_eq!(tag("not:x").key_text(), Some("not"));
}

// Empty text.

#[test]
fn empty_and_blank_text_is_refused_as_empty() {
    assert_eq!(read(""), Err(refused(InvalidTagReason::Empty, 0)));
    assert_eq!(read(" \t "), Err(refused(InvalidTagReason::Empty, 0)));
}

// Tidying comes first, and reading never resolves aliases.

#[test]
fn foo_bar_reads_as_foo_underscore_bar() {
    assert_eq!(tag("Foo Bar").as_str(), "foo_bar");
    assert_eq!(tag(" Red   Fox ").as_str(), "red_fox");
    // Tidying runs first, so the spaces around a colon become underscores of the key and value.
    let t = tag("Red Fox:Big Ears");
    assert_eq!(t.key_text(), Some("red_fox"));
    assert_eq!(t.value_text(), Some("big_ears"));
}

#[test]
fn text_is_normalised_and_lowercased_before_the_grammar() {
    let t = tag("ＡＲＴＩＳＴ:Ｆｏｘ");
    assert_eq!(t.as_str(), "artist:fox");
    assert_eq!(t.key_text(), Some("artist"));
}

#[test]
fn a_character_that_is_not_allowed_is_refused_with_its_position() {
    assert_eq!(
        read("a(b"),
        Err(refused(InvalidTagReason::CharacterNotAllowed, 1))
    );
}

// Limits.

#[test]
fn text_over_the_cap_is_refused_with_the_limit_and_the_count() {
    let limits = Limits::default().with_tag_chars(5);
    assert!(Tag::read("abcde", &limits).is_ok());
    assert_eq!(
        Tag::read("abcdef", &limits),
        Err(refused(InvalidTagReason::TooLong { limit: 5, found: 6 }, 5))
    );
    // The default cap is 255 characters.
    assert!(read(&"a".repeat(255)).is_ok());
    assert_eq!(
        read(&"a".repeat(256)),
        Err(refused(
            InvalidTagReason::TooLong {
                limit: 255,
                found: 256
            },
            255
        ))
    );
}

#[test]
fn raw_text_over_four_times_the_cap_is_refused_before_anything_else() {
    let limits = Limits::default().with_tag_chars(2);
    assert_eq!(
        Tag::read("(aaaaaaaa", &limits),
        Err(refused(InvalidTagReason::TooLong { limit: 8, found: 9 }, 8))
    );
}

#[test]
fn the_cap_counts_the_keyed_text_as_a_whole() {
    let limits = Limits::default().with_tag_chars(6);
    assert!(Tag::read("ab:cde", &limits).is_ok());
    assert!(Tag::read("ab:cdef", &limits).is_err());
}

// Equality, order, hash, display.

#[test]
fn tags_order_by_the_unicode_scalar_order_of_their_text() {
    let mut texts = ["b", "a:z", "a", "é", "z", "a_b", "\u{10000}", "\u{a000}"];
    let tags: BTreeSet<Tag> = texts.iter().map(|t| tag(t)).collect();
    texts.sort_by(|a, b| a.chars().cmp(b.chars()));
    let got: Vec<&str> = tags.iter().map(Tag::as_str).collect();
    assert_eq!(got, texts);
}

#[test]
fn display_is_the_text_and_debug_names_the_tag() {
    let t = tag("Artist:Fox");
    assert_eq!(t.to_string(), "artist:fox");
    assert_eq!(format!("{t:?}"), "Tag(\"artist:fox\")");
}

#[test]
fn equal_text_is_one_tag_and_hashes_alike() {
    use std::collections::HashSet;
    let set: HashSet<Tag> = ["Fox", "fox", " FOX "].iter().map(|t| tag(t)).collect();
    assert_eq!(set.len(), 1);
}

// The public surface.

#[test]
fn the_public_signatures_name_no_winnow_type() {
    // Pinning each public function to a plain-type signature fails to compile if one changes.
    let _: fn(&str, &Limits) -> Result<Tag, Diagnostic> = Tag::read;
    let _: for<'a> fn(&'a Tag) -> &'a str = Tag::as_str;
    let _: for<'a> fn(&'a Tag) -> Option<&'a str> = Tag::key_text;
    let _: for<'a> fn(&'a Tag) -> Option<&'a str> = Tag::value_text;
    // And no file that holds a public item mentions the backend.
    for (file, source) in [
        ("lib.rs", include_str!("../src/lib.rs")),
        ("tag.rs", include_str!("../src/tag.rs")),
        ("diagnostic.rs", include_str!("../src/diagnostic.rs")),
        ("limits.rs", include_str!("../src/limits.rs")),
    ] {
        assert!(!source.contains("winnow"), "{file} names winnow");
    }
}

// Round trip.

fn interesting() -> impl Strategy<Value = String> {
    let pieces = prop_oneof![
        6 => "[a-z0-9]",
        2 => Just(":".to_string()),
        2 => Just("_".to_string()),
        1 => Just(" ".to_string()),
        1 => Just("-".to_string()),
        1 => Just("<".to_string()),
        1 => Just("*".to_string()),
        1 => Just("~".to_string()),
        1 => Just("A".to_string()),
        1 => Just("\u{130}".to_string()),
        1 => Just("\u{fb01}".to_string()),
        1 => (0x300u32..0x370).prop_map(|n| char::from_u32(n).unwrap().to_string()),
        2 => any::<char>().prop_map(|c| c.to_string()),
    ];
    proptest::collection::vec(pieces, 0..20).prop_map(|parts| parts.concat())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    #[test]
    fn a_tags_text_reads_back_as_the_same_tag(raw in interesting(), cap in 1usize..40) {
        let limits = Limits::default().with_tag_chars(cap);
        if let Ok(first) = Tag::read(&raw, &limits) {
            prop_assert_eq!(Tag::read(first.as_str(), &limits), Ok(first));
        }
    }

    #[test]
    fn a_tags_text_reads_back_for_arbitrary_strings(raw in any::<String>()) {
        if let Ok(first) = read(&raw) {
            prop_assert_eq!(read(first.as_str()), Ok(first));
        }
    }

    #[test]
    fn key_and_value_rebuild_the_text(raw in interesting()) {
        if let Ok(t) = read(&raw) {
            match (t.key_text(), t.value_text()) {
                (Some(k), Some(v)) => {
                    prop_assert_eq!(format!("{k}:{v}"), t.as_str());
                    prop_assert!(!k.is_empty() && !v.is_empty());
                    prop_assert!(!k.contains(':'));
                }
                (None, None) => prop_assert!(!t.as_str().contains(':')),
                _ => prop_assert!(false, "key and value come together"),
            }
        }
    }

    #[test]
    fn reading_never_panics_on_arbitrary_text(raw in any::<String>(), cap in 0usize..300) {
        let _ = Tag::read(&raw, &Limits::default().with_tag_chars(cap));
    }
}
