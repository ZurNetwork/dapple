use std::collections::BTreeSet;

use dapple::{Fact, Limits, Tag, TagSet, Taxonomy, read_search};
use proptest::prelude::*;

fn limits() -> Limits {
    Limits::default()
}

fn tag(text: &str) -> Tag {
    Tag::read(text, &limits()).unwrap_or_else(|e| panic!("{text:?}: {e}"))
}

fn fact(text: &str) -> Fact {
    Fact::read(text, &limits()).unwrap_or_else(|e| panic!("{text:?}: {e}"))
}

fn tags(texts: &str) -> Vec<Tag> {
    texts
        .split(' ')
        .filter(|t| !t.is_empty())
        .map(tag)
        .collect()
}

fn facts(texts: &str) -> Vec<Fact> {
    texts
        .split(' ')
        .filter(|t| !t.is_empty())
        .map(fact)
        .collect()
}

/// The written sample's snapshots, with their facts.
struct Snapshot {
    name: &'static str,
    set: TagSet,
    facts: Vec<Fact>,
}

fn snapshots() -> Vec<Snapshot> {
    [
        ("A", "anthro gay character:zuri size:m", "rating:safe"),
        ("B", "human gay score:7", "rating:adult"),
        (
            "C",
            "anthro straight lion feline mammal size:m size:l",
            "rating:safe",
        ),
        ("D", "feral harness shiba_inu score:3", "rating:safe"),
        ("E", "lion", "rating:safe"),
    ]
    .into_iter()
    .map(|(name, tag_texts, fact_texts)| Snapshot {
        name,
        set: TagSet::new(tags(tag_texts), []),
        facts: facts(fact_texts),
    })
    .collect()
}

/// The names of the snapshots a search matches, as one string such as `"ABC"`.
fn matching(text: &str, taxonomy: &Taxonomy) -> String {
    let search = read_search(text, &limits(), taxonomy)
        .unwrap_or_else(|e| panic!("{text:?} should read: {e}"));
    snapshots()
        .iter()
        .filter(|s| search.matches(&s.set, &s.facts))
        .map(|s| s.name)
        .collect()
}

// The written sample's search table.

#[test]
fn every_row_of_the_written_samples_search_table_matches_as_stated() {
    let empty = Taxonomy::empty();
    let rows: &[(&[&str], &str)] = &[
        (&["((anthro or human) and gay) or straight"], "ABC"),
        (&["anthro gay"], "A"),
        (&["-anthro"], "BDE"),
        (&["not (gay or straight)"], "DE"),
        (&["not not anthro", "--anthro"], "AC"),
        (&["-(anthro gay)"], "BCDE"),
        (&["character:zuri"], "A"),
        (&["zuri"], ""),
        (&["size::m"], "A"),
        (&["size:*"], "AC"),
        (&["score:>5"], "B"),
        (&["score:>=3"], "BD"),
        (&["feline"], "C"),
        (&["lion -mammal"], "E"),
        (&["rating:safe"], "ACDE"),
        (&["safe"], ""),
        (&["rating::safe"], "ACDE"),
        (&["nothing", "not-x"], ""),
    ];
    for (searches, expected) in rows {
        for text in *searches {
            assert_eq!(&matching(text, &empty), expected, "{text:?}");
        }
    }
}

#[test]
fn shiba_read_with_the_taxonomy_matches_d_as_shiba_inu() {
    let taxonomy = Taxonomy::build([(tag("shiba"), tag("shiba_inu"))], [], []).unwrap();
    assert_eq!(matching("shiba", &taxonomy), "D");
    // Match itself uses no taxonomy: the empty one finds no `shiba` in any snapshot.
    assert_eq!(matching("shiba", &Taxonomy::empty()), "");
}

#[test]
fn the_empty_set_matches_what_the_sample_says() {
    let empty: [&Tag; 0] = [];
    let anything = read_search("anything_at_all", &limits(), &Taxonomy::empty()).unwrap();
    let not_anything = read_search("-anything_at_all", &limits(), &Taxonomy::empty()).unwrap();
    assert!(!anything.matches(empty, &[]));
    assert!(not_anything.matches(empty, &[]));
    let set = TagSet::new(tags("anything_at_all"), []);
    assert!(anything.matches(&set, &[]));
    assert!(!not_anything.matches(&set, &[]));
}

// A plain set of tags works as well as a `TagSet`.

#[test]
fn tags_may_be_passed_as_any_collection_of_references() {
    let list = tags("anthro size:m");
    let search = read_search("anthro size::m", &limits(), &Taxonomy::empty()).unwrap();
    assert!(search.matches(&list, &[]));
    assert!(search.matches(list.iter(), &[]));
    assert!(search.matches(list.as_slice(), &[]));
    let ordered: BTreeSet<Tag> = list.iter().cloned().collect();
    assert!(search.matches(&ordered, &[]));
    assert!(search.matches(&TagSet::new(list.clone(), []), &[]));
}

// What each piece means.

/// Whether `search` matches the tags and facts written as text.
fn holds(search: &str, tag_texts: &str, fact_texts: &str) -> bool {
    read_search(search, &limits(), &Taxonomy::empty())
        .unwrap_or_else(|e| panic!("{search:?}: {e}"))
        .matches(&TagSet::new(tags(tag_texts), []), &facts(fact_texts))
}

#[test]
fn a_tag_piece_matches_a_tag_or_a_fact() {
    assert!(holds("size:m", "size:m", ""));
    assert!(holds("size:m", "", "size:m"));
    assert!(!holds("size:m", "size:l", ""));
    assert!(!holds("m", "size:m", ""));
    assert!(!holds("size", "size:m", ""));
}

#[test]
fn only_counts_the_distinct_tags_and_facts_under_the_key_together() {
    assert!(holds("size::m", "size:m", ""));
    assert!(holds("size::m", "", "size:m"));
    // The same tag in a set and as a fact is one.
    assert!(holds("size::m", "size:m", "size:m"));
    assert!(!holds("size::m", "size:m size:l", ""));
    assert!(!holds("size::m", "size:m", "size:l"));
    assert!(!holds("size::m", "size:l", ""));
    assert!(!holds("size::m", "anthro", ""));
    // Another key does not count against it.
    assert!(holds(
        "size::m",
        "size:m species:cat size_x:q",
        "rating:safe"
    ));
}

#[test]
fn has_any_value_matches_any_tag_or_fact_with_the_key() {
    assert!(holds("size:*", "size:m", ""));
    assert!(holds("size:*", "", "size:l"));
    assert!(!holds("size:*", "size", ""));
    assert!(!holds("size:*", "sizes:m size_x:m", ""));
    assert!(!holds("size:*", "", ""));
}

#[test]
fn keys_that_share_a_prefix_or_a_separator_are_kept_apart() {
    // `a`, `a_b:x` and `ab:x` sort near `a:x`; none may leak into the key `a`.
    assert!(!holds("a:*", "a_b:x ab:x a a1:x", ""));
    assert!(holds("a:*", "a_b:x a:x ab:x", ""));
    assert!(holds("a::x", "a_b:x a:x ab:x", ""));
    assert!(!holds("a::x", "a_b:x a:x ab:x a:y", ""));
}

#[test]
fn a_comparison_matches_a_number_or_a_date_in_range_compared_exactly() {
    assert!(holds("score:>5", "score:7", ""));
    assert!(holds("score:>5", "", "score:7"));
    assert!(!holds("score:>5", "score:5", ""));
    assert!(holds("score:>=5", "score:5", ""));
    assert!(holds("score:>=5", "score:05", ""));
    assert!(holds("score:>=5", "score:5.0", ""));
    assert!(holds("score:<5", "score:4.99999999999999999999", ""));
    assert!(!holds("score:<5", "score:5.00000000000000000001", ""));
    assert!(holds("score:<=5", "score:5", ""));
    assert!(holds("score:<-1", "score:-2", ""));
    assert!(holds("score:<=0", "score:-0", ""));
    assert!(holds(
        "score:>99999999999999999999",
        "score:100000000000000000000",
        ""
    ));
    assert!(!holds(
        "score:>99999999999999999999",
        "score:99999999999999999999",
        ""
    ));
    // Any value under the key will do.
    assert!(holds("score:>5", "score:1 score:9", ""));
    assert!(holds("score:>5", "score:1", "score:9"));
    assert!(!holds("score:>5", "score:1 score:2", "score:3"));
}

#[test]
fn a_comparison_compares_a_number_with_a_number_and_a_date_with_a_date() {
    assert!(holds("date:>2026-02-27", "date:2026-02-28", ""));
    assert!(holds("date:>=2026-02-28", "", "date:2026-02-28"));
    assert!(!holds("date:>2026-02-28", "date:2026-02-28", ""));
    assert!(holds("date:<2026-03-01", "date:2026-02-28", ""));
    assert!(holds("date:<=2026-02-28", "date:2026-02-28", ""));
    assert!(!holds("date:<2026-02-28", "date:2027-01-01", ""));
    // A number is not a date, and a date is not a number.
    assert!(!holds("date:>0", "date:2026-02-28", ""));
    assert!(!holds("date:>2026-02-28", "date:99999", ""));
    assert!(!holds("score:>2026-01-01", "score:99999", ""));
    assert!(!holds("score:<5", "score:2026-01-01", ""));
}

#[test]
fn a_word_value_never_matches_a_comparison() {
    for search in ["score:>0", "score:>=0", "score:<5", "score:<=5"] {
        assert!(!holds(search, "score:high", ""), "{search}");
        assert!(!holds(search, "", "score:high"), "{search}");
        assert!(!holds(search, "score:2026-02-30", ""), "{search}");
        assert!(!holds(search, "score:5x", ""), "{search}");
    }
    assert!(!holds("date:>2026-01-01", "date:2026-13-01", ""));
    assert!(!holds("score:>0", "score", ""));
}

#[test]
fn and_or_not_combine_as_written() {
    assert!(holds("a b", "a b c", ""));
    assert!(!holds("a b", "a c", ""));
    assert!(holds("a or b", "b", ""));
    assert!(!holds("a or b", "c", ""));
    assert!(holds("not a", "b", ""));
    assert!(!holds("not a", "a", ""));
    assert!(holds("a (b or -c) -d", "a b", ""));
    assert!(!holds("a (b or -c) -d", "a b d", ""));
    assert!(holds("a (b or -c) -d", "a", ""));
    assert!(!holds("a (b or -c) -d", "a c", ""));
    assert!(holds("-(a or b)", "c", ""));
    assert!(!holds("-(a or b)", "b", ""));
    assert!(holds("-score:>5", "score:1", ""));
    assert!(holds("-score:>5", "score:high", ""));
    assert!(!holds("-score:>5", "score:9", ""));
    assert!(holds("-size:*", "a", ""));
}

#[test]
fn match_uses_no_taxonomy_so_implied_tags_are_not_found_in_a_stale_set() {
    assert!(!holds("mammal", "lion", ""));
    assert!(holds("lion -mammal", "lion", ""));
}

// A tag's own text finds it.

/// Text that is mostly valid tags, and a share of the odd characters the tag grammar judges.
fn interesting() -> impl Strategy<Value = String> {
    let pieces = prop_oneof![
        6 => "[a-z0-9]",
        2 => Just(":".to_string()),
        2 => Just("_".to_string()),
        1 => Just(" ".to_string()),
        1 => Just("-".to_string()),
        1 => Just("<".to_string()),
        1 => Just(">".to_string()),
        1 => Just("=".to_string()),
        1 => Just("*".to_string()),
        1 => Just("~".to_string()),
        1 => Just(".".to_string()),
        1 => Just("A".to_string()),
        1 => Just("\u{130}".to_string()),
        1 => Just("\u{fb01}".to_string()),
        1 => (0x300u32..0x370).prop_map(|n| char::from_u32(n).unwrap().to_string()),
        2 => any::<char>().prop_map(|c| c.to_string()),
    ];
    proptest::collection::vec(pieces, 0..20).prop_map(|parts| parts.concat())
}

/// The three plain tags that are search keywords: written alone, they read as a keyword, and a
/// search for them has to be written another way.
fn is_keyword(tag: &Tag) -> bool {
    matches!(tag.as_str(), "and" | "or" | "not")
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4096))]

    /// A tag's text, read as a search with an empty taxonomy, matches a set holding the tag.
    #[test]
    fn m7_a_tags_text_read_as_a_search_matches_a_set_holding_it(
        raw in interesting(),
        others in proptest::collection::vec(interesting(), 0..4),
    ) {
        let wide = Limits::default().with_search_chars(10_000);
        let Ok(tag) = Tag::read(&raw, &wide) else { return Ok(()); };
        prop_assume!(!is_keyword(&tag));
        let search = read_search(tag.as_str(), &wide, &Taxonomy::empty());
        prop_assert!(search.is_ok(), "{:?} should read as a search: {:?}", tag, search);
        let search = search.unwrap();

        // Held in a set, with other tags beside it.
        let mut held = vec![tag.clone()];
        held.extend(others.iter().filter_map(|text| Tag::read(text, &wide).ok()));
        prop_assert!(search.matches(&TagSet::new(held.clone(), []), &[]));
        prop_assert!(search.matches(&held, &[]));
        // Held as a fact, when it has a key.
        if let Ok(fact) = Fact::read(tag.as_str(), &wide) {
            prop_assert!(search.matches(&TagSet::default(), &[fact]));
        }
        // And not held: the empty set does not match, and its "not" does.
        prop_assert!(!search.matches(&TagSet::default(), &[]));
        let negated = read_search(&format!("-{}", tag.as_str()), &wide, &Taxonomy::empty());
        if let Ok(negated) = negated {
            prop_assert!(!negated.matches(&held, &[]));
            prop_assert!(negated.matches(&TagSet::default(), &[]));
        }
    }
}

#[test]
fn m7_holds_for_the_samples_tags_and_for_keys_and_values_that_look_like_syntax() {
    for text in [
        "anthro",
        "character:did:plc:abc",
        "score:-2.5",
        "date:2026-02-28",
        "not-x",
        "not:x",
        "and:or",
        "a_b:c",
        "key:v:w",
    ] {
        let tag = tag(text);
        let search = read_search(text, &limits(), &Taxonomy::empty()).unwrap();
        assert!(search.matches(&TagSet::new([tag], []), &[]), "{text}");
    }
}

// Huge input, on a small stack.

const SMALL_STACK: usize = 256 * 1024;
const MILLION: usize = 1_000_000;

fn raised() -> Limits {
    Limits::default()
        .with_search_chars(usize::MAX / 8)
        .with_search_terms(usize::MAX)
        .with_search_depth(usize::MAX)
        .0
}

/// Reads `text` and matches it against a set and a fact, on a 256 KiB stack, then drops all of it
/// there; gives back what the match said.
fn match_on_a_small_stack(text: String) -> bool {
    std::thread::Builder::new()
        .stack_size(SMALL_STACK)
        .spawn(move || {
            let search = read_search(&text, &raised(), &Taxonomy::empty()).unwrap();
            drop(text);
            let set = TagSet::new(tags("a size:m"), []);
            let facts = facts("rating:safe");
            let matched = search.matches(&set, &facts);
            drop(search);
            matched
        })
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn a_million_nested_parentheses_around_a_tag_match_on_a_small_stack() {
    let nested = |tag: &str| format!("{}{tag}{}", "(".repeat(MILLION), ")".repeat(MILLION));
    assert!(match_on_a_small_stack(nested("a")));
    assert!(!match_on_a_small_stack(nested("b")));
    assert!(match_on_a_small_stack(nested("rating::safe")));
}

#[test]
fn deep_shapes_that_do_not_collapse_match_on_a_small_stack() {
    // A million nots, and a million negated levels, in a row.
    assert!(match_on_a_small_stack(format!(
        "{}a",
        "not ".repeat(MILLION)
    )));
    assert!(!match_on_a_small_stack(format!(
        "{}a",
        "not ".repeat(MILLION + 1)
    )));
    assert!(match_on_a_small_stack(format!(
        "{}a{}",
        "-(".repeat(MILLION),
        ")".repeat(MILLION)
    )));
    // Each level holds a tag and the level below, a million deep.
    assert!(match_on_a_small_stack(format!(
        "{}a{}",
        "(b or ".repeat(MILLION),
        ")".repeat(MILLION)
    )));
    assert!(!match_on_a_small_stack(format!(
        "{}b{}",
        "(a and ".repeat(MILLION),
        ")".repeat(MILLION)
    )));
    // A million atoms side by side, and a million alternatives.
    assert!(match_on_a_small_stack("a ".repeat(MILLION)));
    assert!(match_on_a_small_stack("b or ".repeat(MILLION) + "a"));
}
