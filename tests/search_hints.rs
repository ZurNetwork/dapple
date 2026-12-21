//! Every search refusal has a position and a hint.
//! Each input is refused at the start of the term that cannot be read, or at the end of the text
//! when something is missing. Hint wording is not a contract; the position and the fact of a hint
//! are, and `key:=5` hints at `key:5`.

use dapple::{Diagnostic, Limits, Taxonomy, read_search};

fn refused_with(text: &str, limits: &Limits) -> (usize, String) {
    match read_search(text, limits, &Taxonomy::empty()) {
        Err(Diagnostic::InvalidSearch { position, hint }) => (position, hint),
        other => panic!("{text:?}: expected InvalidSearch, got {other:?}"),
    }
}

#[test]
fn every_listed_refusal_has_its_position_and_a_hint() {
    let limits = Limits::default();
    for (text, position) in [
        // An unmatched `)`.
        (")", 0),
        ("a)", 1),
        ("a b) c", 3),
        ("(a))", 3),
        // `)` followed by text.
        ("(a)(b)", 2),
        ("(a)b", 2),
        // A `-` in the wrong place.
        ("- x", 0),
        ("a - x", 2),
        ("- -(a)", 0),
        ("- not a", 0),
        ("--", 2),
        ("a --", 4),
        // A keyword where a tag is expected.
        ("and a", 0),
        ("or", 0),
        ("a and or b", 6),
        ("a or or b", 5),
        ("-not", 0),
        ("a -and", 2),
        // A character not allowed.
        ("a \"b\"", 2),
        ("a 😀", 2),
        ("a size:*\"", 2),
        ("a \u{fdfa}", 2),
        // The shapes.
        ("*", 0),
        ("a *", 2),
        ("<3", 0),
        ("a <3", 2),
        ("size:*x", 0),
        ("size::*", 0),
        ("a:::b", 0),
        ("key::", 0),
        ("a key::", 2),
        ("key:=5", 0),
        ("a key:=5", 2),
    ] {
        let (at, hint) = refused_with(text, &limits);
        assert_eq!(at, position, "{text:?}: {hint}");
        assert!(!hint.is_empty(), "{text:?}");
    }
}

#[test]
fn an_over_long_tag_inside_a_search_is_refused_at_its_term_with_a_hint() {
    let short = Limits::default().with_tag_chars(8);
    for (text, position) in [
        ("abcdefghi", 0),
        ("a abcdefghi", 2),
        ("a size::abcd", 2),
        ("a size:>abcdefghi", 2),
        ("a key_that_is_long:*", 2),
    ] {
        let (at, hint) = refused_with(text, &short);
        assert_eq!(at, position, "{text:?}: {hint}");
        assert!(!hint.is_empty(), "{text:?}");
    }
}

#[test]
fn key_equals_five_hints_at_key_colon_five() {
    for (text, position) in [("key:=5", 0), ("a key:=5", 2)] {
        let (at, hint) = refused_with(text, &Limits::default());
        assert_eq!(at, position);
        assert!(hint.contains("`key:5`"), "{hint}");
    }
}

#[test]
fn the_hint_for_a_shape_says_what_to_write() {
    let hint = |text: &str| refused_with(text, &Limits::default()).1;
    assert!(hint("size:*x").contains("`size:*`"));
    assert!(hint("size::*").contains("`size:*`"));
    assert!(hint("a:::b").contains("`a::value`"));
    assert!(hint("<3").contains("`key:<3`"));
    assert!(hint("*").contains("`key:*`"));
    assert!(hint("-not").contains("keyword"));
    assert!(hint(")").contains("`(`"));
}

#[test]
fn the_length_check_still_comes_first() {
    let short = Limits::default().with_search_chars(3);
    assert_eq!(
        read_search("a) and", &short, &Taxonomy::empty()).unwrap_err(),
        Diagnostic::SearchTooLong { limit: 3, found: 6 }
    );
}

#[test]
fn the_first_problem_in_reading_order_is_still_the_one_given() {
    let limits = Limits::default();
    assert_eq!(refused_with("key:=5 )", &limits).0, 0);
    assert_eq!(refused_with("a ) key:=5", &limits).0, 2);
    assert_eq!(refused_with("and )", &limits).0, 0);
}
