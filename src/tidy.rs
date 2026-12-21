//! Tidying: raw text into the canonical text the readers parse, in one fixed order.
//!
//! The order is part of the contract, because consumers store the result:
//!
//! 1. refuse raw text longer than four times the cap, before any other work;
//! 2. refuse a character whose NFKC form contains whitespace, unless it is itself whitespace;
//! 3. NFKC;
//! 4. lowercase, one character at a time, with the full mapping and no context rules;
//! 5. NFKC again;
//! 6. trim, and turn each inner run of whitespace into one underscore;
//! 7. refuse a character that is not allowed;
//! 8. refuse text longer than the cap, in scalar values.
//!
//! [`tag`] runs all eight. [`text`] is the whole-text tidy of searches and lists of changes: the
//! raw-length check, steps 2 to 5, then its length limit; whitespace is left for the caller to
//! split on, and steps 7 and 8 are the caller's, term by term.
//!
//! Every character property comes from the pinned [`crate::unicode`] module, never from the
//! toolchain. Every loop is iterative, and the allocation is bounded by the raw-length check: NFKC
//! expands one character into at most eighteen.
//!
//! # Positions and limits in a refusal
//!
//! Step 2 reports a character at its place in the **raw** text; step 7 at its place in the
//! **tidied** text. A length refusal names the limit that was passed and the
//! number of characters found; for step 1 that is four times the cap (saturating, so a cap of
//! `usize::MAX` cannot overflow) and the raw count, for step 8 the cap and the tidied count. Its
//! position is the first character over the limit.
//!
//! An empty result is not refused here: reading it is the grammar's work.

// The readers that call these come in later tasks.
#![allow(dead_code)]

use crate::diagnostic::{Diagnostic, InvalidTagReason};
use crate::limits::Limits;
use crate::unicode::{self, GeneralCategory};

/// How many times a limit the raw text may be before it is refused untidied.
const RAW_FACTOR: usize = 4;

/// The keyboard characters allowed besides letters, marks and digits.
const KEYBOARD: &str = "!#$%&*+,-./:;<=>?@[\\]^_{|}~`";

/// Why the whole-text tidy refused. The search reader turns `TooLong` into `SearchTooLong`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TidyRefusal {
    /// The raw text (step 1) or the tidied text is longer than a limit.
    TooLong {
        /// The limit that was passed: four times the given limit for raw text, else the limit.
        limit: usize,
        /// The number of characters found.
        found: usize,
    },
    /// A character that normalises into whitespace (step 2): an `InvalidTag`, positioned in the
    /// raw text.
    Invalid(Diagnostic),
}

/// Tidies a tag, key or fact: steps 1 to 8, against the tag cap in `limits`.
///
/// The text that comes back reads as itself under the same limits.
pub(crate) fn tag(raw: &str, limits: &Limits) -> Result<String, Diagnostic> {
    let cap = limits.tag_chars();
    let tidied = normalise(raw, cap).map_err(|refusal| match refusal {
        TidyRefusal::TooLong { limit, found } => too_long(limit, found),
        TidyRefusal::Invalid(diagnostic) => diagnostic,
    })?;
    let tidied = collapse_whitespace(&tidied);
    check_term(&tidied, cap)?;
    Ok(tidied)
}

/// Steps 7 and 8 on one term that whole-text tidying has already normalised and split: refuses a
/// character that is not allowed, then text longer than `cap`, in scalar values. Positions count
/// characters of the term.
pub(crate) fn check_term(term: &str, cap: usize) -> Result<(), Diagnostic> {
    if let Some((position, _)) = term.chars().enumerate().find(|&(_, c)| !is_allowed(c)) {
        return Err(Diagnostic::InvalidTag {
            reason: InvalidTagReason::CharacterNotAllowed,
            position,
        });
    }
    let found = term.chars().count();
    if found > cap {
        return Err(too_long(cap, found));
    }
    Ok(())
}

/// Tidies a whole text for a search or a list of changes: the raw-length check against `limit`,
/// steps 2 to 5, then `limit` on the tidied length. Whitespace is left as it is.
pub(crate) fn text(raw: &str, limit: usize) -> Result<String, TidyRefusal> {
    let tidied = normalise(raw, limit)?;
    let found = tidied.chars().count();
    if found > limit {
        return Err(TidyRefusal::TooLong { limit, found });
    }
    Ok(tidied)
}

/// Steps 1 to 5 against `limit`.
fn normalise(raw: &str, limit: usize) -> Result<String, TidyRefusal> {
    // Step 1.
    let raw_limit = limit.saturating_mul(RAW_FACTOR);
    // `len` is at least the character count, so a short byte length settles it without a scan.
    if raw.len() > raw_limit {
        let found = raw.chars().count();
        if found > raw_limit {
            return Err(TidyRefusal::TooLong {
                limit: raw_limit,
                found,
            });
        }
    }
    // Step 2.
    if let Some(position) = raw.chars().position(expands_to_whitespace) {
        return Err(TidyRefusal::Invalid(Diagnostic::InvalidTag {
            reason: InvalidTagReason::CharacterNotAllowed,
            position,
        }));
    }
    // Steps 3 to 5.
    let normalised = unicode::nfkc(raw);
    let lowered: String = normalised
        .chars()
        .flat_map(unicode::lowercase_full)
        .collect();
    Ok(unicode::nfkc(&lowered))
}

/// Whether a character's NFKC form contains whitespace although it is not whitespace itself.
fn expands_to_whitespace(c: char) -> bool {
    // NFKC leaves ASCII alone, and ASCII whitespace is whitespace itself.
    if c.is_ascii() || unicode::is_white_space(c) {
        return false;
    }
    let mut buffer = [0; 4];
    unicode::nfkc(c.encode_utf8(&mut buffer))
        .chars()
        .any(unicode::is_white_space)
}

/// Step 6: trims whitespace from both ends and turns each inner run into one underscore.
fn collapse_whitespace(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_run = false;
    for c in text.chars() {
        if unicode::is_white_space(c) {
            in_run = true;
        } else {
            if in_run && !out.is_empty() {
                out.push('_');
            }
            in_run = false;
            out.push(c);
        }
    }
    out
}

/// Step 7: letters, marks Mn and Mc, decimal digits and the keyboard characters; nothing the
/// version marks default-ignorable, even a letter; no private-use, unassigned or control.
fn is_allowed(c: char) -> bool {
    if unicode::is_default_ignorable(c) {
        return false;
    }
    match unicode::general_category(c) {
        GeneralCategory::Lu
        | GeneralCategory::Ll
        | GeneralCategory::Lt
        | GeneralCategory::Lm
        | GeneralCategory::Lo
        | GeneralCategory::Mn
        | GeneralCategory::Mc
        | GeneralCategory::Nd => true,
        _ => KEYBOARD.contains(c),
    }
}

fn too_long(limit: usize, found: usize) -> Diagnostic {
    Diagnostic::InvalidTag {
        reason: InvalidTagReason::TooLong { limit, found },
        position: limit,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn limits(cap: usize) -> Limits {
        Limits::default().with_tag_chars(cap)
    }

    fn tidy(raw: &str) -> Result<String, Diagnostic> {
        tag(raw, &Limits::default())
    }

    fn invalid(reason: InvalidTagReason, position: usize) -> Diagnostic {
        Diagnostic::InvalidTag { reason, position }
    }

    #[test]
    fn trims_and_joins_inner_runs_with_one_underscore() {
        assert_eq!(tidy(" Foo  Bar ").unwrap(), "foo_bar");
        assert_eq!(tidy("a \t\n b").unwrap(), "a_b");
        assert_eq!(tidy("\u{a0}a\u{3000}\u{2003}b\u{a0}").unwrap(), "a_b");
        assert_eq!(tidy("a_b").unwrap(), "a_b");
    }

    #[test]
    fn empty_and_blank_text_tidy_to_empty_for_the_grammar() {
        assert_eq!(tidy("").unwrap(), "");
        assert_eq!(tidy(" \u{a0}\t").unwrap(), "");
    }

    #[test]
    fn normalises_compatibility_forms() {
        assert_eq!(tidy("ＡＢ１").unwrap(), "ab1");
        assert_eq!(tidy("ﬁsh").unwrap(), "fish");
        assert_eq!(tidy("A\u{308}").unwrap(), "\u{e4}");
    }

    #[test]
    fn lowercases_with_the_full_mapping_then_normalises_again() {
        // U+0130 lowercases to `i` and U+0307, which NFKC keeps.
        assert_eq!(tidy("İ").unwrap(), "i\u{307}");
        assert_eq!(tidy("\u{1c5}").unwrap(), "d\u{17e}");
        // No context rule: a final sigma is a plain sigma.
        assert_eq!(tidy("ΑΣ").unwrap(), "ασ");
    }

    #[test]
    fn the_second_normalisation_is_needed() {
        // U+0130 then a dot below: lowercasing leaves `i`, U+0307, U+0323, out of canonical
        // order, so only the second NFKC makes tidying twice agree with tidying once.
        let once = tidy("İ\u{323}").unwrap();
        assert_eq!(tidy(&once).unwrap(), once);
        let lowered: String = "İ\u{323}"
            .chars()
            .flat_map(unicode::lowercase_full)
            .collect();
        assert_ne!(unicode::nfkc(&lowered), lowered);
    }

    #[test]
    fn refuses_a_character_that_is_not_allowed() {
        let not_allowed = InvalidTagReason::CharacterNotAllowed;
        assert_eq!(tidy("a(b"), Err(invalid(not_allowed.clone(), 1)));
        assert_eq!(tidy("a\"b"), Err(invalid(not_allowed.clone(), 1)));
        assert_eq!(tidy("a'b"), Err(invalid(not_allowed.clone(), 1)));
        assert_eq!(tidy("a\u{1f600}"), Err(invalid(not_allowed.clone(), 1)));
        assert_eq!(tidy("a\u{0}"), Err(invalid(not_allowed.clone(), 1)));
        assert_eq!(tidy("a\u{e000}"), Err(invalid(not_allowed.clone(), 1)));
        assert_eq!(tidy("a\u{378}"), Err(invalid(not_allowed.clone(), 1)));
        // Enclosing marks, letter numbers and other symbols are out.
        assert_eq!(tidy("a\u{20dd}"), Err(invalid(not_allowed.clone(), 1)));
        assert_eq!(tidy("a\u{16ee}"), Err(invalid(not_allowed.clone(), 1)));
        // Default-ignorable, even a letter (Hangul filler) or a mark (variation selector).
        assert_eq!(tidy("a\u{3164}"), Err(invalid(not_allowed.clone(), 1)));
        assert_eq!(tidy("a\u{fe0f}"), Err(invalid(not_allowed.clone(), 1)));
        assert_eq!(tidy("a\u{200d}"), Err(invalid(not_allowed, 1)));
    }

    #[test]
    fn position_counts_characters_of_the_tidied_text() {
        // The leading space and the doubled one are gone before step 7 looks.
        assert_eq!(
            tidy("  a   (b"),
            Err(invalid(InvalidTagReason::CharacterNotAllowed, 2))
        );
        assert_eq!(
            tidy("é(").unwrap_err(),
            invalid(InvalidTagReason::CharacterNotAllowed, 1)
        );
    }

    #[test]
    fn allows_letters_marks_digits_and_the_keyboard_characters() {
        for c in KEYBOARD.chars() {
            assert_eq!(tidy(&format!("a{c}b")).unwrap(), format!("a{c}b"));
        }
        assert_eq!(tidy("日本語").unwrap(), "日本語");
        assert_eq!(tidy("e\u{301}x").unwrap(), "\u{e9}x");
        // Spacing mark Mc, non-spacing Mn with no precomposed form, a digit of another script.
        assert_eq!(tidy("\u{915}\u{93e}").unwrap(), "\u{915}\u{93e}");
        assert_eq!(tidy("x\u{20d0}").unwrap(), "x\u{20d0}");
        assert_eq!(tidy("\u{663}").unwrap(), "\u{663}");
    }

    #[test]
    fn refuses_raw_text_over_four_times_the_cap_before_anything_else() {
        // Nine characters against a cap of 2; the bad characters are never looked at.
        let found = 9;
        assert_eq!(
            tag("(\u{fdfa}aaaaaaa", &limits(2)),
            Err(too_long_raw(8, found))
        );
        assert_eq!(tag("aaaaaaaaa", &limits(2)), Err(too_long_raw(8, found)));
        // Eight is not over: it reaches step 8 instead.
        assert_eq!(
            tag("aaaaaaaa", &limits(2)),
            Err(invalid(InvalidTagReason::TooLong { limit: 2, found: 8 }, 2))
        );
    }

    fn too_long_raw(limit: usize, found: usize) -> Diagnostic {
        invalid(InvalidTagReason::TooLong { limit, found }, limit)
    }

    #[test]
    fn the_raw_length_counts_characters_not_bytes() {
        // Four characters of three bytes each: twelve bytes, within a cap of 1 (four characters).
        assert_eq!(
            tag("日本語字", &limits(1)),
            Err(invalid(InvalidTagReason::TooLong { limit: 1, found: 4 }, 1))
        );
        assert_eq!(tag("日本語字日", &limits(1)), Err(too_long_raw(4, 5)));
    }

    #[test]
    fn a_huge_cap_does_not_overflow() {
        let huge = limits(usize::MAX);
        assert_eq!(tag(" Ab ", &huge).unwrap(), "ab");
        assert_eq!(text("Ab", usize::MAX).unwrap(), "ab");
    }

    #[test]
    fn a_zero_cap_refuses_any_text_that_is_left() {
        assert_eq!(tag("", &limits(0)).unwrap(), "");
        assert_eq!(
            tag("a", &limits(0)),
            Err(invalid(InvalidTagReason::TooLong { limit: 0, found: 1 }, 0))
        );
    }

    #[test]
    fn refuses_a_character_that_normalises_into_whitespace_at_its_raw_position() {
        let at = |position| invalid(InvalidTagReason::CharacterNotAllowed, position);
        // U+FDFA normalises into eighteen characters with spaces.
        assert_eq!(tidy("a\u{fdfa}"), Err(at(1)));
        assert_eq!(tidy("\u{fdfa}"), Err(at(0)));
        // The raw position counts the whitespace and the multi-byte characters before it.
        assert_eq!(tidy("  é \u{fdfa}"), Err(at(4)));
        // It comes before step 7 and before lowercasing: a `(` earlier is not reported.
        assert_eq!(tidy("(\u{fdfa}"), Err(at(1)));
    }

    #[test]
    fn whitespace_itself_is_never_refused_by_step_2() {
        // U+00A0 normalises to a space but is whitespace itself.
        assert_eq!(tidy("a\u{a0}b").unwrap(), "a_b");
        assert_eq!(tidy("a\u{2007}b").unwrap(), "a_b");
        assert_eq!(tidy("a\u{85}b").unwrap(), "a_b");
    }

    #[test]
    fn refuses_text_over_the_cap_in_scalar_values() {
        let limits = limits(3);
        assert_eq!(tag("abc", &limits).unwrap(), "abc");
        // Counted after tidying: the underscore counts, the trimmed spaces do not.
        assert_eq!(tag(" a b ", &limits).unwrap(), "a_b");
        assert_eq!(
            tag("abcd", &limits),
            Err(invalid(InvalidTagReason::TooLong { limit: 3, found: 4 }, 3))
        );
        // A character outside the BMP is one scalar value.
        assert_eq!(tag("𝐚𝐛𝐜", &limits).unwrap(), "abc");
        assert_eq!(tag("日本語", &limits).unwrap(), "日本語");
    }

    #[test]
    fn a_character_not_allowed_comes_before_the_length() {
        assert_eq!(
            tag("ab(d", &limits(3)),
            Err(invalid(InvalidTagReason::CharacterNotAllowed, 2))
        );
    }

    #[test]
    fn whole_text_leaves_whitespace_for_the_caller() {
        assert_eq!(text(" Foo  Bar ", 100).unwrap(), " foo  bar ");
        assert_eq!(text("a\u{a0}b", 100).unwrap(), "a b");
        // Steps 7 and 8 are per term, so the characters a tag refuses pass here.
        assert_eq!(text("(a or b) \"c\" 😀", 100).unwrap(), "(a or b) \"c\" 😀");
        assert_eq!(text("ＡＢ İ", 100).unwrap(), "ab i\u{307}");
    }

    #[test]
    fn whole_text_refuses_by_raw_length_then_by_tidied_length() {
        assert_eq!(
            text("aaaaaaaaa", 2),
            Err(TidyRefusal::TooLong { limit: 8, found: 9 })
        );
        // Over four times the limit is refused before step 2 looks at U+FDFA.
        assert_eq!(
            text("\u{fdfa}aaaaaaaa", 2),
            Err(TidyRefusal::TooLong { limit: 8, found: 9 })
        );
        assert_eq!(
            text("aaaaa", 2),
            Err(TidyRefusal::TooLong { limit: 2, found: 5 })
        );
        // The length is that of the tidied text: a trailing compatibility ligature grows it.
        assert_eq!(
            text("ﬁ", 1),
            Err(TidyRefusal::TooLong { limit: 1, found: 2 })
        );
        assert_eq!(text("ab", 2).unwrap(), "ab");
    }

    #[test]
    fn whole_text_refuses_a_whitespace_expanding_character_at_its_raw_position() {
        assert_eq!(
            text("a b\u{fdfa}", 100),
            Err(TidyRefusal::Invalid(invalid(
                InvalidTagReason::CharacterNotAllowed,
                3
            )))
        );
    }

    /// Characters that exercise every step: case, compatibility forms, marks, whitespace,
    /// expanders, ignorables and ordinary text.
    fn interesting() -> impl Strategy<Value = String> {
        let pieces = prop_oneof![
            4 => "[a-zA-Z0-9]",
            2 => Just(" ".to_string()),
            1 => Just("\u{a0}".to_string()),
            1 => Just("_".to_string()),
            1 => Just("(".to_string()),
            1 => Just("\u{130}".to_string()),
            1 => Just("\u{1e9e}".to_string()),
            1 => Just("\u{3a3}".to_string()),
            1 => Just("\u{fb01}".to_string()),
            1 => Just("\u{fdfa}".to_string()),
            1 => Just("\u{ff21}".to_string()),
            1 => Just("\u{1f88}".to_string()),
            2 => (0x300u32..0x370).prop_map(|n| char::from_u32(n).unwrap().to_string()),
            2 => any::<char>().prop_map(|c| c.to_string()),
        ];
        proptest::collection::vec(pieces, 0..24).prop_map(|parts| parts.concat())
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(2048))]

        #[test]
        fn tidying_a_tag_twice_gives_what_tidying_once_gives(raw in interesting()) {
            if let Ok(once) = tidy(&raw) {
                prop_assert_eq!(tidy(&once), Ok(once));
            }
        }

        #[test]
        fn tidying_a_tag_twice_holds_for_arbitrary_strings(raw in any::<String>()) {
            if let Ok(once) = tidy(&raw) {
                prop_assert_eq!(tidy(&once), Ok(once));
            }
        }

        #[test]
        fn tidying_a_whole_text_twice_gives_what_tidying_once_gives(raw in interesting()) {
            if let Ok(once) = text(&raw, 4096) {
                prop_assert_eq!(text(&once, 4096), Ok(once));
            }
        }

        #[test]
        fn tidying_a_whole_text_twice_holds_for_arbitrary_strings(raw in any::<String>()) {
            if let Ok(once) = text(&raw, 4096) {
                prop_assert_eq!(text(&once, 4096), Ok(once));
            }
        }

        #[test]
        fn a_tidied_tag_has_no_whitespace_and_fits_the_cap(raw in interesting(), cap in 0usize..40) {
            if let Ok(out) = tag(&raw, &limits(cap)) {
                prop_assert!(out.chars().count() <= cap);
                prop_assert!(!out.chars().any(unicode::is_white_space));
            }
        }
    }
}
