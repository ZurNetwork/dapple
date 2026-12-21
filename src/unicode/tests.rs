//! One test per table: each fixes the Unicode version, then spot-checks known code points.

use super::GeneralCategory::*;
use super::*;

/// The newest version the pinned `unicode-normalization` implements.
const PINNED: (u8, u8, u8) = (18, 0, 0);

fn lower(c: char) -> String {
    lowercase_full(c).collect()
}

#[test]
fn unicode_version_is_pinned() {
    assert_eq!(UNICODE_VERSION, PINNED);
}

#[test]
fn unicode_general_category_table() {
    assert_eq!(UNICODE_VERSION, PINNED);
    let cases = [
        ('A', Lu),
        ('a', Ll),
        ('\u{01C5}', Lt),
        ('\u{02B0}', Lm),
        ('\u{4E00}', Lo),
        ('\u{0300}', Mn),
        ('\u{0903}', Mc),
        ('\u{0488}', Me),
        ('7', Nd),
        ('\u{2160}', Nl),
        ('\u{00B2}', No),
        ('_', Pc),
        ('-', Pd),
        ('(', Ps),
        (')', Pe),
        ('\u{00AB}', Pi),
        ('\u{00BB}', Pf),
        ('!', Po),
        ('+', Sm),
        ('$', Sc),
        ('^', Sk),
        ('\u{00A9}', So),
        (' ', Zs),
        ('\u{2028}', Zl),
        ('\u{2029}', Zp),
        ('\u{0000}', Cc),
        ('\u{007F}', Cc),
        ('\u{200B}', Cf),
        ('\u{E000}', Co),
        ('\u{F8FF}', Co),
        ('\u{F0000}', Co),
        ('\u{10FFFD}', Co),
        // A code point the version does not assign, and the noncharacters.
        ('\u{0378}', Cn),
        ('\u{FFFE}', Cn),
        ('\u{10FFFF}', Cn),
        // The ends of a First/Last range of UnicodeData, and the code points beside them.
        ('\u{4DBF}', Lo),
        ('\u{4DC0}', So),
        ('\u{AC00}', Lo),
        ('\u{D7A3}', Lo),
        ('\u{D7A4}', Cn),
        ('\u{D7B0}', Lo),
    ];
    for (c, want) in cases {
        assert_eq!(general_category(c), want, "U+{:04X}", u32::from(c));
    }
}

#[test]
fn unicode_general_category_table_is_sorted_and_disjoint() {
    let table = tables::GENERAL_CATEGORY;
    assert!(table.iter().all(|&(first, last, _)| first <= last));
    assert!(table.windows(2).all(|w| w[0].1 < w[1].0));
}

#[test]
fn unicode_white_space_table() {
    assert_eq!(UNICODE_VERSION, PINNED);
    for c in [
        '\t', '\n', '\u{000B}', '\u{000C}', '\r', ' ', '\u{0085}', '\u{00A0}', '\u{1680}',
        '\u{2000}', '\u{200A}', '\u{2028}', '\u{2029}', '\u{202F}', '\u{205F}', '\u{3000}',
    ] {
        assert!(is_white_space(c), "U+{:04X}", u32::from(c));
    }
    // U+200B is not White_Space (it is default-ignorable); nor are the letters and U+180E.
    for c in [
        '\u{200B}', '\u{FEFF}', '\u{180E}', 'a', '0', '\u{0000}', '\u{001F}', '\u{3001}',
    ] {
        assert!(!is_white_space(c), "U+{:04X}", u32::from(c));
    }
}

#[test]
fn unicode_default_ignorable_table() {
    assert_eq!(UNICODE_VERSION, PINNED);
    for c in [
        '\u{00AD}',
        '\u{034F}',
        '\u{200B}',
        '\u{200C}',
        '\u{200D}',
        '\u{2060}',
        '\u{FE0F}',
        '\u{FEFF}',
        '\u{E0000}',
        '\u{E0001}',
        '\u{E0100}',
    ] {
        assert!(is_default_ignorable(c), "U+{:04X}", u32::from(c));
    }
    for c in [
        'a',
        ' ',
        '\u{00A0}',
        '\u{0300}',
        '\u{2000}',
        '\u{E1000}',
        '\u{10FFFF}',
    ] {
        assert!(!is_default_ignorable(c), "U+{:04X}", u32::from(c));
    }
}

#[test]
fn unicode_lowercase_table() {
    assert_eq!(UNICODE_VERSION, PINNED);
    // SpecialCasing, unconditional: one character becomes two.
    assert_eq!(lower('\u{0130}'), "i\u{0307}");
    // UnicodeData simple mappings.
    assert_eq!(lower('A'), "a");
    assert_eq!(lower('Z'), "z");
    assert_eq!(lower('\u{00C9}'), "\u{00E9}");
    assert_eq!(lower('\u{0394}'), "\u{03B4}");
    assert_eq!(lower('\u{0418}'), "\u{0438}");
    // Final_Sigma is a context rule and is not applied: capital sigma always becomes U+03C3.
    assert_eq!(lower('\u{03A3}'), "\u{03C3}");
    // Characters with no lowercase come back unchanged, whatever their case.
    assert_eq!(lower('a'), "a");
    assert_eq!(lower('1'), "1");
    assert_eq!(lower('\u{00DF}'), "\u{00DF}");
    assert_eq!(lower('\u{4E00}'), "\u{4E00}");
    assert_eq!(lower('\u{10FFFF}'), "\u{10FFFF}");
    // The iterator knows its length.
    assert_eq!(lowercase_full('\u{0130}').size_hint(), (2, Some(2)));
    assert_eq!(lowercase_full('x').count(), 1);
}

#[test]
fn unicode_lowercase_table_is_sorted() {
    assert!(tables::LOWERCASE_ONE.windows(2).all(|w| w[0].0 < w[1].0));
    assert!(tables::LOWERCASE_MANY.windows(2).all(|w| w[0].0 < w[1].0));
    assert!(
        tables::LOWERCASE_MANY
            .iter()
            .all(|&(_, to)| (2..=3).contains(&to.len()))
    );
}

#[test]
fn unicode_nfkc_version_agrees_with_the_tables() {
    assert_eq!(unicode_normalization::UNICODE_VERSION, UNICODE_VERSION);
}

#[test]
fn unicode_nfkc_maps_compatibility_characters() {
    assert_eq!(nfkc("\u{FB01}"), "fi");
    assert_eq!(nfkc("\u{2460}"), "1");
    assert_eq!(nfkc("\u{FF21}"), "A");
}

#[test]
fn unicode_nfkc_composes() {
    assert_eq!(nfkc("e\u{0301}"), "\u{00E9}");
}

#[test]
fn unicode_nfkc_long_input_does_not_overflow_the_stack() {
    let long = "e\u{0301}\u{FB01}".repeat(500_000);
    assert_eq!(long.chars().count(), 1_500_000);
    let out = nfkc(&long);
    assert_eq!(out.chars().count(), 1_500_000);
    assert!(out.starts_with("\u{00E9}fi"));
    let plain = "a".repeat(1_000_000);
    assert_eq!(nfkc(&plain), plain);
}
