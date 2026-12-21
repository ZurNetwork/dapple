//! "Rules": empty taxonomy, `derive` off, the consumer's "Card" and "Body" rulesets.

use dapple::{Diagnostic, Taxonomy};

use crate::kennel::{both, card, key, refused_rules, set, tag, texts, words, write};

fn names(rules: &[&str]) -> std::collections::BTreeSet<String> {
    rules.iter().map(|rule| (*rule).to_owned()).collect()
}

#[test]
fn row_1_a_second_size_is_refused_naming_one_per_key_size() {
    let start = set("anthro size:m", &both());
    let refused = write(&start, "size:l", &Taxonomy::empty(), false).unwrap_err();
    assert_eq!(refused_rules(refused), names(&["one_per_key(size)"]));
}

#[test]
fn row_2_without_rulesets_both_sizes_are_kept() {
    let start = set("anthro size:m", &[]);
    let got = write(&start, "size:l", &Taxonomy::empty(), false).unwrap();
    assert_eq!(texts(&got), words("anthro size:m size:l"));
}

#[test]
fn row_3_only_replaces_the_size_and_is_accepted() {
    let start = set("anthro size:m", &both());
    let got = write(&start, "size::l", &Taxonomy::empty(), false).unwrap();
    assert_eq!(texts(&got), words("anthro size:l"));
}

#[test]
fn row_4_a_size_without_a_body_is_refused_naming_needs_a_body() {
    let start = set("size:m", &both());
    let refused = write(&start, "harness", &Taxonomy::empty(), false).unwrap_err();
    assert_eq!(refused_rules(refused), names(&["needs_a_body"]));
}

#[test]
fn row_5_two_broken_one_per_key_rules_are_both_named() {
    let start = set("anthro size:m size:l species:a species:b", &both());
    let refused = write(&start, "harness", &Taxonomy::empty(), false).unwrap_err();
    assert_eq!(
        refused_rules(refused),
        names(&["one_per_key(size)", "one_per_key(species)"])
    );
}

#[test]
fn row_6_one_write_repairs_a_set_that_breaks_two_rules() {
    let start = set("anthro size:m size:l species:a species:b", &both());
    let got = write(&start, "size::m species::a", &Taxonomy::empty(), false).unwrap();
    assert_eq!(texts(&got), words("anthro size:m species:a"));
}

#[test]
fn row_7_with_no_rules_any_tag_is_added_found_and_removed() {
    let empty = set("", &[]);
    let added = write(&empty, "anything_at_all", &Taxonomy::empty(), false).unwrap();
    assert_eq!(texts(&added), words("anything_at_all"));

    let search = dapple::read_search(
        "anything_at_all",
        &crate::kennel::limits(),
        &Taxonomy::empty(),
    )
    .unwrap();
    assert!(search.matches(&added, &[]));

    let removed = write(&added, "-anything_at_all", &Taxonomy::empty(), false).unwrap();
    assert!(removed.is_empty());
}

fn species_taxonomy() -> Taxonomy {
    Taxonomy::build(
        [],
        [(tag("species:lion"), tag("species:feline"))],
        [key("rating")],
    )
    .unwrap()
}

#[test]
fn species_lion_implies_species_feline_when_derive_is_on() {
    let empty = set("", &[]);
    let got = write(&empty, "species::lion", &species_taxonomy(), true).unwrap();
    assert_eq!(texts(&got), words("species:lion species:feline"));
}

#[test]
fn species_lion_implying_species_feline_is_refused_under_one_per_key_species() {
    let empty = set("", &[card()]);
    let refused = write(&empty, "species::lion", &species_taxonomy(), true).unwrap_err();
    assert!(
        matches!(refused, Diagnostic::RuleRefused { .. }),
        "{refused:?}"
    );
    assert_eq!(refused_rules(refused), names(&["one_per_key(species)"]));
}
