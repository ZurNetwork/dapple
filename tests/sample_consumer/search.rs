//! "Search": snapshots A to E and their facts, read with the sample taxonomy.

use dapple::{Taxonomy, read_search};

use crate::kennel::{fact, limits, snapshots, tags, taxonomy};
use dapple::TagSet;

/// The names of the snapshots a search finds, in order, read with `taxonomy`.
fn found_with(text: &str, taxonomy: &Taxonomy) -> String {
    let search =
        read_search(text, &limits(), taxonomy).unwrap_or_else(|e| panic!("search {text:?}: {e}"));
    snapshots()
        .iter()
        .filter(|s| search.matches(&s.set, &s.facts))
        .map(|s| s.name)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Asserts every search finds exactly `expected` ("" for none).
fn finds(searches: &[&str], expected: &str) {
    for text in searches {
        assert_eq!(found_with(text, &taxonomy()), expected, "search {text:?}");
    }
}

#[test]
fn the_consumer_reads_its_rating_facts() {
    let snapshots = snapshots();
    let ratings: Vec<_> = snapshots
        .iter()
        .map(|s| s.facts[0].tag().as_str().to_owned())
        .collect();
    assert_eq!(
        ratings,
        [
            "rating:safe",
            "rating:adult",
            "rating:safe",
            "rating:safe",
            "rating:safe"
        ]
    );
    assert!(
        snapshots
            .iter()
            .all(|s| s.facts[0].key().as_str() == "rating")
    );
    // A fact is no tag of the set it sits beside.
    assert!(!snapshots[0].set.contains(snapshots[0].facts[0].tag()));
}

#[test]
fn a_fact_needs_a_key() {
    assert!(dapple::Fact::read("safe", &limits()).is_err());
    assert_eq!(fact("rating:safe").key().as_str(), "rating");
}

#[test]
fn row_1_the_complex_search_finds_a_b_and_c() {
    finds(&["((anthro or human) and gay) or straight"], "A B C");
}

#[test]
fn row_2_anthro_gay_finds_a() {
    finds(&["anthro gay"], "A");
}

#[test]
fn row_3_minus_anthro_finds_b_d_and_e() {
    finds(&["-anthro"], "B D E");
}

#[test]
fn row_4_not_gay_or_straight_finds_d_and_e() {
    finds(&["not (gay or straight)"], "D E");
}

#[test]
fn row_5_a_double_negation_finds_a_and_c() {
    finds(&["not not anthro", "--anthro"], "A C");
}

#[test]
fn row_6_minus_a_group_finds_b_c_d_and_e() {
    finds(&["-(anthro gay)"], "B C D E");
}

#[test]
fn row_7_a_keyed_tag_finds_a() {
    finds(&["character:zuri"], "A");
}

#[test]
fn row_8_a_bare_value_finds_none() {
    finds(&["zuri"], "");
}

#[test]
fn row_9_only_finds_a() {
    finds(&["size::m"], "A");
}

#[test]
fn row_10_has_any_value_finds_a_and_c() {
    finds(&["size:*"], "A C");
}

#[test]
fn row_11_greater_than_finds_b() {
    finds(&["score:>5"], "B");
}

#[test]
fn row_12_at_least_finds_b_and_d() {
    finds(&["score:>=3"], "B D");
}

#[test]
fn row_13_feline_finds_c() {
    finds(&["feline"], "C");
}

#[test]
fn row_14_lion_without_mammal_finds_the_stale_e() {
    finds(&["lion -mammal"], "E");
}

#[test]
fn row_15_a_fact_is_found_as_a_tag() {
    finds(&["rating:safe"], "A C D E");
}

#[test]
fn row_16_a_bare_fact_value_finds_none() {
    finds(&["safe"], "");
}

#[test]
fn row_17_only_finds_a_fact() {
    finds(&["rating::safe"], "A C D E");
}

#[test]
fn row_18_words_that_look_like_keywords_are_read_as_tags_and_find_none() {
    finds(&["nothing", "not-x"], "");
}

#[test]
fn row_19_shiba_read_with_the_taxonomy_finds_d_as_shiba_inu() {
    assert_eq!(found_with("shiba", &taxonomy()), "D");
    // Without the taxonomy it is only the spelling `shiba`, which no snapshot holds.
    assert_eq!(found_with("shiba", &Taxonomy::empty()), "");
}

#[test]
fn a_set_built_by_hand_is_found_too() {
    let search = read_search("anthro size::m", &limits(), &Taxonomy::empty()).unwrap();
    let set = TagSet::new(tags("anthro size:m"), []);
    assert!(search.matches(&set, &[]));
}
