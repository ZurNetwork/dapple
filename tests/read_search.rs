//! "Read a search": text, limits and a taxonomy into a closed `Search`, or a diagnostic.
//!
//! A `Search` is opaque, so what a text reads as is pinned in the crate's own unit tests; here
//! are the refusals, the limits, the order of diagnostics, alias resolution as far as `Debug`
//! shows it, the huge inputs on a small stack, and the public surface.

use dapple::{Diagnostic, Key, Limits, Search, Tag, Taxonomy, read_search};
use proptest::prelude::*;

fn limits() -> Limits {
    Limits::default()
}

fn read(text: &str) -> Result<Search, Diagnostic> {
    read_search(text, &limits(), &Taxonomy::empty())
}

fn read_with(text: &str, limits: &Limits) -> Result<Search, Diagnostic> {
    read_search(text, limits, &Taxonomy::empty())
}

/// The position and hint of an `InvalidSearch`.
fn refused(text: &str) -> (usize, String) {
    match read(text) {
        Err(Diagnostic::InvalidSearch { position, hint }) => (position, hint),
        other => panic!("{text:?}: expected InvalidSearch, got {other:?}"),
    }
}

fn depth_limit(n: usize) -> Limits {
    limits().with_search_depth(n).0
}

fn nested(levels: usize) -> String {
    format!("{}a{}", "(".repeat(levels), ")".repeat(levels))
}

fn tags(n: usize) -> String {
    (0..n)
        .map(|i| format!("t{i}"))
        .collect::<Vec<_>>()
        .join(" ")
}

// The search reading table: every text reads, the refused row does not.

#[test]
fn every_text_of_the_reading_table_reads() {
    for text in [
        "feline harness",
        "((anthro or human) and gay) or straight",
        "-mammal",
        "not mammal",
        "--mammal",
        "-(anthro gay)",
        "size::m",
        "size:*",
        "score:>5",
        "score:>=-5",
        "score:<2.5",
        "a::b::c",
        // The written sample.
        "anthro gay",
        "not (gay or straight)",
        "not not anthro",
        "--anthro",
        "character:zuri",
        "zuri",
        "score:>=3",
        "lion -mammal",
        "rating:safe",
        "rating::safe",
        "nothing",
        "not-x",
        "shiba",
    ] {
        assert!(read(text).is_ok(), "{text:?}: {:?}", read(text));
    }
}

#[test]
fn every_text_of_the_refused_row_is_refused() {
    for text in [
        "- x",
        "a(b)",
        "size:*x",
        "size::*",
        "a:::b",
        "score:>5.",
        "score:>abc",
        "date:>2026-02-30",
        "<3",
    ] {
        assert!(
            matches!(read(text), Err(Diagnostic::InvalidSearch { .. })),
            "{text:?}: {:?}",
            read(text)
        );
    }
}

#[test]
fn other_shapes_the_design_lists_are_refused_too() {
    for text in [
        "*",
        "key::",
        "key:=5",
        "a-(b)",
        "(a)(b)",
        "(a)b",
        "a)",
        ")",
        "--",
        "- -(a)",
        "- not a",
        "and a",
        "or",
        "a and or b",
        "-not",
        "not and",
        "(a b",
        "a b)",
        "a \"b\"",
        "a 😀",
        "(a or )",
        "(or a)",
        "a or or b",
        "score:>=",
        "-key:",
        "a :x",
    ] {
        assert!(
            matches!(read(text), Err(Diagnostic::InvalidSearch { .. })),
            "{text:?}: {:?}",
            read(text)
        );
    }
}

// The parse-error table: where, and with what hint.

#[test]
fn a_missing_close_is_reported_at_the_end() {
    let (at, hint) = refused("(anthro or human");
    assert_eq!(at, 16);
    assert!(hint.contains("`and`, `or` or `)`"), "{hint}");
}

#[test]
fn a_missing_tag_is_reported_at_the_end() {
    for (text, at) in [("anthro and", 10), ("-", 1), ("not", 3), ("a or", 4)] {
        assert_eq!(refused(text), (at, "expected a tag".to_owned()), "{text:?}");
    }
}

#[test]
fn an_empty_group_is_reported_at_its_close() {
    assert_eq!(refused("()"), (1, "expected a tag".to_owned()));
    assert_eq!(refused("(a or ())"), (7, "expected a tag".to_owned()));
}

#[test]
fn a_comparison_needs_a_number_or_a_date() {
    for text in [
        "score:>",
        "score:>abc",
        "score:>5.",
        "score:<=",
        "score:>=x",
    ] {
        let (at, hint) = refused(text);
        assert_eq!(at, 0, "{text:?}");
        assert!(
            hint.contains("expected a number or a date after the comparison"),
            "{hint}"
        );
    }
}

#[test]
fn a_key_with_no_value_is_reported_at_the_term() {
    assert_eq!(refused("key:"), (0, "expected a value".to_owned()));
    assert_eq!(refused("a key:"), (2, "expected a value".to_owned()));
}

#[test]
fn a_term_that_starts_with_a_colon_wants_a_tag() {
    assert_eq!(refused(":x"), (0, "expected a tag".to_owned()));
}

#[test]
fn a_tag_stuck_to_a_parenthesis_wants_a_space() {
    assert_eq!(
        refused("a(b)"),
        (1, "expected a space before `(`".to_owned())
    );
    assert_eq!(refused("a-(b)").0, 2);
}

#[test]
fn an_empty_or_blank_search_is_expected_a_tag_at_zero() {
    for text in ["", " ", "   ", "\t\n", "\u{a0}\u{3000}"] {
        assert_eq!(refused(text), (0, "expected a tag".to_owned()), "{text:?}");
    }
}

#[test]
fn other_refusals_are_at_the_term_with_some_hint() {
    // The hints are checked in tests/search_hints.rs; here the place is the term.
    for (text, at) in [
        ("a size:*x", 2),
        ("a size::*", 2),
        ("a a:::b", 2),
        ("a <3", 2),
        ("a *", 2),
        ("a key:=5", 2),
        ("a - x", 2),
        ("a b) c", 3),
        ("(a)(b)", 2),
        ("a 😀", 2),
        ("and a", 0),
        ("a and or b", 6),
    ] {
        let (position, hint) = refused(text);
        assert_eq!(position, at, "{text:?}: {hint}");
        assert!(!hint.is_empty());
    }
}

#[test]
fn positions_count_characters_of_the_tidied_text() {
    // The doubled space stays, since terms are split on it; the capital and the compatibility
    // form are one character each, and a multi-byte character is one.
    assert_eq!(refused("é  ＡＢ :x").0, 6);
    assert_eq!(refused("日本語 :x").0, 4);
}

// The limits.

#[test]
fn forty_one_tags_side_by_side_are_too_many_terms() {
    assert!(read(&tags(40)).is_ok());
    assert_eq!(
        read(&tags(41)).unwrap_err(),
        Diagnostic::SearchTooManyTerms {
            limit: 40,
            found: 41
        }
    );
}

#[test]
fn the_term_limit_counts_atoms_wherever_they_stand() {
    let tight = limits().with_search_terms(3);
    assert!(read_with("a b c", &tight).is_ok());
    for text in [
        "a b c d",
        "a or b or c or d",
        "(a (b (c d)))",
        "-a -b -c -d",
        "a b c size:*",
    ] {
        assert_eq!(
            read_with(text, &tight).unwrap_err(),
            Diagnostic::SearchTooManyTerms { limit: 3, found: 4 },
            "{text:?}"
        );
    }
    // Keywords and parentheses are not atoms.
    assert!(read_with("a and (b or not c)", &tight).is_ok());
    let none = limits().with_search_terms(0);
    assert_eq!(
        read_with("a", &none).unwrap_err(),
        Diagnostic::SearchTooManyTerms { limit: 0, found: 1 }
    );
}

#[test]
fn sixteen_levels_read_and_seventeen_are_too_deep() {
    assert!(read(&nested(16)).is_ok());
    assert_eq!(
        read(&nested(17)).unwrap_err(),
        Diagnostic::SearchTooDeep {
            limit: 16,
            found: 17
        }
    );
    let message = read(&nested(17)).unwrap_err().to_string();
    assert!(
        message.contains("17") && message.contains("16"),
        "{message}"
    );
}

#[test]
fn depth_is_the_deepest_nesting_and_zero_without_parentheses() {
    let flat = depth_limit(0);
    assert!(read_with("a b or not c -d", &flat).is_ok());
    assert_eq!(
        read_with("a (b)", &flat).unwrap_err(),
        Diagnostic::SearchTooDeep { limit: 0, found: 1 }
    );
    let two = depth_limit(2);
    // Siblings are not nesting.
    assert!(read_with("(a) (b) ((c) (d))", &two).is_ok());
    assert_eq!(
        read_with("(a ((b)))", &two).unwrap_err(),
        Diagnostic::SearchTooDeep { limit: 2, found: 3 }
    );
}

#[test]
fn negated_groups_count_as_levels() {
    assert!(read(&format!("{}a{}", "-(".repeat(16), ")".repeat(16))).is_ok());
    assert_eq!(
        read(&format!("{}a{}", "-(".repeat(17), ")".repeat(17))).unwrap_err(),
        Diagnostic::SearchTooDeep {
            limit: 16,
            found: 17
        }
    );
}

#[test]
fn text_over_the_limit_is_too_long() {
    let short = limits().with_search_chars(10);
    assert!(read_with("aaaaaaaaaa", &short).is_ok());
    assert_eq!(
        read_with("aaaaaaaaaaa", &short).unwrap_err(),
        Diagnostic::SearchTooLong {
            limit: 10,
            found: 11
        }
    );
    // The length is that of the tidied text.
    assert_eq!(
        read_with("ﬁﬁﬁﬁﬁﬁ", &short).unwrap_err(),
        Diagnostic::SearchTooLong {
            limit: 10,
            found: 12
        }
    );
    // It counts characters, not bytes.
    assert!(read_with("日本語日本語日本語日", &short).is_ok());
}

#[test]
fn raw_text_over_four_times_the_limit_is_refused_first() {
    let short = limits().with_search_chars(10);
    // 41 characters: over 40. The `(` and the U+FDFA would be refused by anything that looked.
    let text = format!("(\u{fdfa}{}", "a".repeat(39));
    assert_eq!(
        read_with(&text, &short).unwrap_err(),
        Diagnostic::SearchTooLong {
            limit: 40,
            found: 41
        }
    );
    // The default limit: more than 16,384 characters.
    let huge = "a ".repeat(8_193);
    assert_eq!(
        read(&huge).unwrap_err(),
        Diagnostic::SearchTooLong {
            limit: 16_384,
            found: 16_386
        }
    );
}

#[test]
fn a_character_that_normalises_into_white_space_is_refused_at_its_raw_position() {
    let (position, _) = refused("a \u{fdfa}");
    assert_eq!(position, 2);
}

// The order of diagnostics: the length check, then the first problem in reading order.

#[test]
fn the_length_comes_before_a_syntax_error() {
    let short = limits().with_search_chars(5);
    assert_eq!(
        read_with("a(b) and :x", &short).unwrap_err(),
        Diagnostic::SearchTooLong {
            limit: 5,
            found: 11
        }
    );
}

#[test]
fn the_first_problem_in_reading_order_is_the_one_reported() {
    // A syntax error before the 41st atom comes first.
    assert_eq!(refused(&format!("() {}", tags(41))).0, 1);
    // The 41st atom comes before a syntax error after it.
    assert_eq!(
        read(&format!("{} )", tags(41))).unwrap_err(),
        Diagnostic::SearchTooManyTerms {
            limit: 40,
            found: 41
        }
    );
    // The 17th level comes before the missing `)` and before a bad term after it.
    assert_eq!(
        read(&format!("{}a :x", "(".repeat(17))).unwrap_err(),
        Diagnostic::SearchTooDeep {
            limit: 16,
            found: 17
        }
    );
    // A bad term before the deep one.
    assert_eq!(refused(&format!(":x {}", nested(17))).0, 0);
    // A term that is not a tag is not counted as an atom.
    let one = limits().with_search_terms(1);
    assert!(matches!(
        read_with("a :x", &one),
        Err(Diagnostic::InvalidSearch { position: 2, .. })
    ));
    // A stuck `(` comes before the term that follows it.
    assert_eq!(refused("a(b :x").0, 1);
    // A missing `)` is only known at the end, after every term has been read.
    assert_eq!(refused("(a :x").0, 3);
}

// Tags and values inside a search pass the tag checks.

#[test]
fn a_tag_inside_a_search_passes_the_tag_checks() {
    let short = limits().with_tag_chars(8);
    // `size::abc` is the tag `size:abc`: eight characters, though the term is nine.
    assert!(read_with("abcdefgh size::abc size:* size:>5", &short).is_ok());
    for text in [
        "abcdefghi",
        "a size::abcd",
        "a size:>abcdefghi",
        "a key_that_is_long:*",
        "a size:>=123456",
    ] {
        assert!(
            matches!(
                read_with(text, &short),
                Err(Diagnostic::InvalidSearch { .. })
            ),
            "{text:?}: {:?}",
            read_with(text, &short)
        );
    }
    // A character a tag may not have.
    for text in [
        "a \"b\"",
        "a b'c",
        "a size::\"x\"",
        "a size:*\"",
        "a score:>\"5\"",
    ] {
        assert!(
            matches!(read(text), Err(Diagnostic::InvalidSearch { .. })),
            "{text:?}"
        );
    }
    // Reserved words are tags nowhere, and not the key `and` with a value either.
    assert!(read("and:x or:y not:z").is_ok());
    assert!(read("-and").is_err());
}

#[test]
fn tidying_applies_to_the_whole_text() {
    assert!(read("ＡＢ ﬁsh").is_ok());
    assert!(read("Anthro\u{a0}OR\u{2003}Human").is_ok());
    // `OR` is a keyword once tidied.
    assert!(read("a OR b").is_ok());
    assert!(read("a Or").is_err());
}

// Alias resolution, as far as Debug shows it.

fn sample() -> Taxonomy {
    let tag = |text| Tag::read(text, &limits()).unwrap();
    Taxonomy::build(
        [
            (tag("shiba"), tag("shiba_inu")),
            (tag("species:cat"), tag("species:feline")),
        ],
        [(tag("lion"), tag("feline"))],
        [Key::read("rating", &limits()).unwrap()],
    )
    .unwrap()
}

fn debug_of(text: &str) -> String {
    format!(
        "{:?}",
        read_search(text, &limits(), &sample()).unwrap_or_else(|e| panic!("{text:?}: {e}"))
    )
}

#[test]
fn a_tag_term_is_resolved_with_the_taxonomy() {
    let shown = debug_of("shiba");
    assert!(shown.contains("shiba_inu"), "{shown}");
    assert!(!shown.contains("\"shiba\""), "{shown}");
    assert!(debug_of("-shiba").contains("shiba_inu"));
    assert!(debug_of("species:cat").contains("species:feline"));
    assert!(debug_of("(a or shiba)").contains("shiba_inu"));
}

#[test]
fn the_tag_inside_only_is_resolved() {
    let shown = debug_of("species::cat");
    assert!(shown.contains("species:feline"), "{shown}");
    assert!(!shown.contains("species:cat"), "{shown}");
}

#[test]
fn has_any_value_and_comparisons_are_not_resolved() {
    let shown = debug_of("size:*");
    assert!(shown.contains("HasAny"), "{shown}");
    assert!(shown.contains("size"), "{shown}");
    let shown = debug_of("score:>5");
    assert!(shown.contains("Compare"), "{shown}");
    assert!(shown.contains("score"), "{shown}");
    // Implications are not applied by reading either.
    assert!(!debug_of("lion").contains("feline"));
}

#[test]
fn reading_with_the_empty_taxonomy_leaves_tags_as_written() {
    let shown = format!("{:?}", read("shiba").unwrap());
    assert!(
        shown.contains("shiba") && !shown.contains("shiba_inu"),
        "{shown}"
    );
}

// Huge inputs, on a small stack.

const SMALL_STACK: usize = 256 * 1024;
const MILLION: usize = 1_000_000;

/// Raised limits: no depth, term or length limit gets in the way.
fn raised() -> Limits {
    Limits::default()
        .with_search_chars(usize::MAX / 8)
        .with_search_terms(usize::MAX)
        .with_search_depth(usize::MAX)
        .0
}

/// Reads `text` on a thread with a small stack, clones the result and drops both there.
fn read_and_drop_on_a_small_stack(text: String) {
    std::thread::Builder::new()
        .stack_size(SMALL_STACK)
        .spawn(move || {
            let search = read_search(&text, &raised(), &Taxonomy::empty()).unwrap();
            let copy = search.clone();
            drop(text);
            drop(search);
            drop(copy);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn a_million_dashes_before_a_tag_are_read_and_dropped_on_a_small_stack() {
    read_and_drop_on_a_small_stack(format!("{}a", "-".repeat(MILLION)));
    read_and_drop_on_a_small_stack(format!("{}a", "-".repeat(MILLION + 1)));
}

#[test]
fn a_million_nots_before_a_tag_are_read_and_dropped_on_a_small_stack() {
    read_and_drop_on_a_small_stack(format!("{}a", "not ".repeat(MILLION)));
}

#[test]
fn a_million_nested_parentheses_around_a_tag_are_read_and_dropped_on_a_small_stack() {
    read_and_drop_on_a_small_stack(nested(MILLION));
}

#[test]
fn a_million_negated_levels_are_read_and_dropped_on_a_small_stack() {
    read_and_drop_on_a_small_stack(format!("{}a{}", "-(".repeat(MILLION), ")".repeat(MILLION)));
}

#[test]
fn a_chain_a_million_deep_that_does_not_collapse_is_dropped_on_a_small_stack() {
    // Each level holds a tag and the level below, so the shape really is a million deep.
    read_and_drop_on_a_small_stack(format!(
        "{}a{}",
        "(a or ".repeat(MILLION),
        ")".repeat(MILLION)
    ));
    // A negated group inside each level, two parentheses per level.
    read_and_drop_on_a_small_stack(format!(
        "{}a{}",
        "(a -(".repeat(MILLION / 2),
        "))".repeat(MILLION / 2)
    ));
}

#[test]
fn a_million_atoms_and_a_million_keywords_are_read_on_a_small_stack() {
    read_and_drop_on_a_small_stack("a ".repeat(MILLION));
    read_and_drop_on_a_small_stack("a or ".repeat(MILLION) + "a");
    read_and_drop_on_a_small_stack("a and not ".repeat(MILLION) + "a");
}

#[test]
fn the_default_limits_refuse_those_inputs_cheaply() {
    assert!(matches!(
        read(&format!("{}a", "-".repeat(MILLION))),
        Err(Diagnostic::SearchTooLong { .. })
    ));
    let text = nested(MILLION);
    assert!(matches!(read(&text), Err(Diagnostic::SearchTooLong { .. })));
    // Within the text limit, deep is refused at the 17th level, not after reading it all.
    let text = nested(2_000);
    assert_eq!(
        read(&text).unwrap_err(),
        Diagnostic::SearchTooDeep {
            limit: 16,
            found: 17
        }
    );
}

// The public surface.

#[test]
fn the_public_signature_is_plain() {
    let _: fn(&str, &Limits, &Taxonomy) -> Result<Search, Diagnostic> = read_search;
    fn clone_and_debug<T: Clone + std::fmt::Debug>() {}
    clone_and_debug::<Search>();
}

#[test]
fn no_public_item_of_search_exposes_its_inner_shape() {
    let source = include_str!("../src/search/mod.rs");
    // The only things `pub` in the module that holds `Search`: the struct, the reader, and what
    // a translator is handed (the trait, the comparison operator and the operand).
    let public: Vec<&str> = source
        .lines()
        .map(|line| line.trim_start_matches(' '))
        .filter(|line| line.starts_with("pub ") && !line.starts_with("pub(crate)"))
        .collect();
    assert_eq!(
        public,
        [
            "pub use node::{Cmp as Comparison, Operand};",
            "pub use read::read_search;",
            "pub use translate::Translator;",
            "pub struct Search {"
        ]
    );
    // Every field of the struct is private, and so is every method it has.
    let body = source
        .split("pub struct Search {")
        .nth(1)
        .and_then(|rest| rest.split('}').next())
        .unwrap();
    assert!(!body.contains("pub"), "{body}");
    // The nodes are crate-private, and the backend is named in no file that holds a public item.
    assert!(include_str!("../src/search/node.rs").contains("pub(crate) enum Node"));
    // The two public enums there are the translator's values, nothing of the node itself.
    let node_source = include_str!("../src/search/node.rs");
    let public_enums: Vec<&str> = node_source
        .lines()
        .filter(|line| line.starts_with("pub enum"))
        .collect();
    assert_eq!(public_enums, ["pub enum Cmp {", "pub enum Operand {"]);
    for (file, source) in [
        ("lib.rs", include_str!("../src/lib.rs")),
        ("search/mod.rs", source),
        ("search/read.rs", include_str!("../src/search/read.rs")),
    ] {
        assert!(!source.contains("winnow"), "{file} names winnow");
    }
}

// Reading never panics.

fn pieces() -> impl Strategy<Value = String> {
    prop_oneof![
        6 => Just("a".to_string()),
        3 => Just(" ".to_string()),
        3 => Just("(".to_string()),
        3 => Just(")".to_string()),
        2 => Just("-".to_string()),
        2 => Just("and".to_string()),
        2 => Just("or".to_string()),
        2 => Just("not".to_string()),
        1 => Just("size:*".to_string()),
        1 => Just("size::m".to_string()),
        1 => Just("score:>5".to_string()),
        1 => Just("score:<=-2.5".to_string()),
        1 => Just("d:>2026-02-28".to_string()),
        1 => Just(":".to_string()),
        1 => Just("*".to_string()),
        1 => Just("<".to_string()),
        1 => Just("\u{a0}".to_string()),
        1 => Just("\u{fdfa}".to_string()),
        1 => Just("\u{130}".to_string()),
        2 => any::<char>().prop_map(|c| c.to_string()),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    #[test]
    fn reading_never_panics_on_arbitrary_text(text in any::<String>()) {
        let _ = read(&text);
    }

    #[test]
    fn reading_never_panics_on_text_made_of_search_pieces(
        parts in proptest::collection::vec(pieces(), 0..40),
        terms in 0usize..10,
        depth in 0usize..5,
        chars in 0usize..80,
        tag_chars in 0usize..8,
    ) {
        let limits = Limits::new(tag_chars, terms, depth, chars, 100).0;
        let text = parts.concat();
        let first = read_with(&text, &limits);
        // Reading is a function of the text and the limits.
        prop_assert_eq!(format!("{first:?}"), format!("{:?}", read_with(&text, &limits)));
    }

    #[test]
    fn a_refusal_is_inside_the_text(parts in proptest::collection::vec(pieces(), 0..40)) {
        let text = parts.concat();
        if let Err(Diagnostic::InvalidSearch { position, hint }) = read(&text) {
            // Positions are characters of the tidied text, which is at most 18 times the raw
            // length; the end of the text is never past the text.
            prop_assert!(position <= text.chars().count() * 18);
            prop_assert!(!hint.is_empty());
        }
    }

    #[test]
    fn a_read_search_reads_again_when_wrapped_in_a_group(
        parts in proptest::collection::vec(pieces(), 0..20),
    ) {
        let text = parts.concat();
        let wide = limits().with_search_terms(1000);
        let wide = wide.with_search_depth(1000).0;
        if read_with(&text, &wide).is_ok() {
            for wrapped in [
                format!("({text})"),
                format!("-({text})"),
                format!("{text} or {text}"),
            ] {
                prop_assert!(read_with(&wrapped, &wide).is_ok(), "{:?}", wrapped);
            }
        }
    }
}
