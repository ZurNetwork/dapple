//! "Read changes": text into a list of add, remove and only changes.

use dapple::{Change, Diagnostic, InvalidTagReason, Limits, Tag, read_changes};

fn read(text: &str) -> Result<Vec<Change>, Diagnostic> {
    read_changes(text, &Limits::default())
}

fn tag(text: &str) -> Tag {
    Tag::read(text, &Limits::default()).unwrap()
}

fn refused(reason: InvalidTagReason, position: usize) -> Diagnostic {
    Diagnostic::InvalidTag { reason, position }
}

// Each change form.

#[test]
fn add_remove_and_only_read_in_written_order() {
    assert_eq!(
        read("harness -shiba Size::M").unwrap(),
        vec![
            Change::Add(tag("harness")),
            Change::Remove(tag("shiba")),
            Change::Only(tag("size:m")),
        ]
    );
}

#[test]
fn only_holds_the_keyed_tag() {
    let [Change::Only(only)] = &read("size::m").unwrap()[..] else {
        panic!("expected one only");
    };
    assert_eq!(only.as_str(), "size:m");
    assert_eq!(only.key_text(), Some("size"));
    assert_eq!(only.value_text(), Some("m"));
}

#[test]
fn only_takes_everything_after_the_first_doubled_colon_as_the_value() {
    assert_eq!(read("a::b::c").unwrap(), vec![Change::Only(tag("a:b::c"))]);
}

#[test]
fn a_keyed_tag_with_one_colon_adds() {
    assert_eq!(
        read("character:did:plc:abc score:-5").unwrap(),
        vec![
            Change::Add(tag("character:did:plc:abc")),
            Change::Add(tag("score:-5")),
        ]
    );
}

#[test]
fn a_removal_may_be_keyed() {
    assert_eq!(
        read("-size:m").unwrap(),
        vec![Change::Remove(tag("size:m"))]
    );
}

#[test]
fn the_same_tag_may_come_twice_and_order_is_kept() {
    assert_eq!(
        read("a -a a").unwrap(),
        vec![
            Change::Add(tag("a")),
            Change::Remove(tag("a")),
            Change::Add(tag("a")),
        ]
    );
}

#[test]
fn text_is_tidied_and_split_on_any_whitespace() {
    assert_eq!(
        read("  Fox\t\u{a0} -ＳＨＩＢＡ\n\nsize::M  ").unwrap(),
        vec![
            Change::Add(tag("fox")),
            Change::Remove(tag("shiba")),
            Change::Only(tag("size:m")),
        ]
    );
}

#[test]
fn changes_can_be_built_from_tags_with_no_text() {
    let c = Change::Add(tag("fox"));
    assert_eq!(c.clone(), c);
    assert_ne!(Change::Add(tag("fox")), Change::Remove(tag("fox")));
}

// Refusals.

#[test]
fn bad_terms_are_refused_with_a_reason_and_a_position() {
    use InvalidTagReason::*;
    for (text, reason, position) in [
        ("--x", NotAllowedAtPosition, 1),
        ("-", Empty, 1),
        ("::m", NotAllowedAtPosition, 0),
        ("size::", MissingValue, 6),
        ("a(b", CharacterNotAllowed, 1),
        ("-size::m", NotAllowedAtPosition, 6),
        ("size::*", NotAllowedAtPosition, 6),
        ("and", ReservedWord, 0),
        ("-not", ReservedWord, 1),
        ("a:::b", NotAllowedAtPosition, 3),
    ] {
        assert_eq!(read(text), Err(refused(reason, position)), "{text:?}");
    }
}

#[test]
fn a_position_counts_characters_of_the_tidied_text() {
    // Terms before it, whitespace runs and multi-byte characters all count; the whitespace
    // is left as it is by whole-text tidying.
    assert_eq!(
        read("é  fox -(b"),
        Err(refused(InvalidTagReason::CharacterNotAllowed, 8))
    );
    assert_eq!(
        read("ab  size:: cd"),
        Err(refused(InvalidTagReason::MissingValue, 10))
    );
}

#[test]
fn the_first_bad_term_is_the_one_refused() {
    assert_eq!(
        read("ok a(b c(d"),
        Err(refused(InvalidTagReason::CharacterNotAllowed, 4))
    );
}

#[test]
fn empty_and_blank_text_are_refused_as_empty() {
    assert_eq!(read(""), Err(refused(InvalidTagReason::Empty, 0)));
    assert_eq!(read(" \t\u{a0}"), Err(refused(InvalidTagReason::Empty, 0)));
}

#[test]
fn a_tag_over_the_tag_cap_is_refused_at_the_limit() {
    let limits = Limits::default().with_tag_chars(3);
    assert!(read_changes("abc -abc", &limits).is_ok());
    assert_eq!(
        read_changes("ab abcd", &limits),
        Err(refused(
            InvalidTagReason::TooLong { limit: 3, found: 4 },
            3 + 3
        ))
    );
    // The cap counts the tag as held: `size::m` is the six characters of `size:m`.
    assert_eq!(
        read_changes("size::m", &Limits::default().with_tag_chars(6)).map(|c| c.len()),
        Ok(1)
    );
    assert!(read_changes("size::m", &Limits::default().with_tag_chars(5)).is_err());
}

#[test]
fn a_character_that_normalises_into_whitespace_is_refused_in_the_raw_text() {
    assert_eq!(
        read("a \u{fdfa}"),
        Err(refused(InvalidTagReason::CharacterNotAllowed, 2))
    );
}

// Length guards.

#[test]
fn a_list_over_the_change_list_limit_is_refused_naming_the_limit_and_the_number_found() {
    let limits = Limits::default().with_change_chars(10);
    assert!(read_changes("aaaa bbbbb", &limits).is_ok());
    assert_eq!(
        read_changes("aaaa bbbb cccc", &limits),
        Err(refused(
            InvalidTagReason::TooLong {
                limit: 10,
                found: 14
            },
            10
        ))
    );
}

#[test]
fn the_limit_counts_the_tidied_text() {
    let limits = Limits::default().with_change_chars(4);
    // Fullwidth letters tidy to four.
    assert!(read_changes("ＡＢＣＤ", &limits).is_ok());
    // A ligature grows when tidied.
    assert_eq!(
        read_changes("ﬁﬁﬁ", &limits),
        Err(refused(InvalidTagReason::TooLong { limit: 4, found: 6 }, 4))
    );
}

#[test]
fn raw_text_over_four_times_the_limit_is_refused_before_tidying() {
    let limits = Limits::default().with_change_chars(10);
    // Forty-one characters; the expanding character is never looked at.
    let text = format!("\u{fdfa}{}", "a".repeat(40));
    assert_eq!(
        read_changes(&text, &limits),
        Err(refused(
            InvalidTagReason::TooLong {
                limit: 40,
                found: 41
            },
            40
        ))
    );
    // Forty is not over: it is tidied, then refused for its tidied length.
    let text = "a".repeat(40);
    assert_eq!(
        read_changes(&text, &limits),
        Err(refused(
            InvalidTagReason::TooLong {
                limit: 10,
                found: 40
            },
            10
        ))
    );
}

#[test]
fn a_huge_limit_does_not_overflow() {
    let limits = Limits::default().with_change_chars(usize::MAX);
    assert_eq!(read_changes("a", &limits).map(|c| c.len()), Ok(1));
}

#[test]
fn a_zero_limit_refuses_any_text() {
    let limits = Limits::default().with_change_chars(0);
    assert_eq!(
        read_changes("a", &limits),
        Err(refused(InvalidTagReason::TooLong { limit: 0, found: 1 }, 0))
    );
}

// Capacity.

#[test]
fn two_hundred_fifty_five_tags_of_sixty_three_characters_fit_the_default_limit() {
    let tags: Vec<String> = (0..255)
        .map(|i| format!("{i:03}{}", "x".repeat(60)))
        .collect();
    assert!(tags.iter().all(|t| t.chars().count() == 63));
    let changes = read(&tags.join(" ")).unwrap();
    assert_eq!(changes.len(), 255);
    assert_eq!(changes[254], Change::Add(tag(&tags[254])));
}

#[test]
fn a_long_list_reads_without_recursion() {
    let limits = Limits::default().with_change_chars(1_000_000);
    let text = "-a ".repeat(300_000);
    assert_eq!(read_changes(&text, &limits).map(|c| c.len()), Ok(300_000));
}
