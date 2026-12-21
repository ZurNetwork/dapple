//! What the library promises a consumer, checked from the outside.

use dapple::{Diagnostic, Taxonomy, hydrate, read_search};

use crate::kennel::{
    key, limits, options, refused_rules, set, tags, taxonomy, texts, words, write,
};
use dapple::rules::one_per_key;
use dapple::{Rule, Ruleset};
use std::sync::Arc;

fn one_size() -> Ruleset {
    Ruleset::new(
        "Card",
        [Arc::new(one_per_key(key("size"))) as Arc<dyn Rule>],
    )
}

#[test]
fn o2_a_second_size_is_refused_naming_the_rule() {
    let start = set("size:m", &[one_size()]);
    let refused = write(&start, "size:l", &Taxonomy::empty(), false).unwrap_err();
    assert!(
        refused.to_string().contains("one_per_key(size)"),
        "{refused}"
    );
    assert_eq!(
        refused_rules(refused),
        ["one_per_key(size)".to_owned()].into_iter().collect()
    );
}

#[test]
fn o2_without_the_rule_both_sizes_are_kept() {
    let start = set("size:m", &[]);
    let got = write(&start, "size:l", &Taxonomy::empty(), false).unwrap();
    assert_eq!(texts(&got), words("size:m size:l"));
}

#[test]
fn o3_the_same_tags_taxonomy_and_options_always_give_the_same_set() {
    for derive in [true, false] {
        let first = hydrate(tags("lion wolf fox shiba"), &taxonomy(), &options(derive));
        for _ in 0..10 {
            assert_eq!(
                first,
                hydrate(tags("lion wolf fox shiba"), &taxonomy(), &options(derive))
            );
        }
    }
}

#[test]
fn o3_nothing_changes_unless_the_consumer_asks() {
    // No taxonomy: the set stays as it is, whatever `derive` says.
    for derive in [true, false] {
        let got = hydrate(
            tags("lion wolf shiba"),
            &Taxonomy::empty(),
            &options(derive),
        );
        assert_eq!(texts(&got), words("lion wolf shiba"));
    }
    // A taxonomy with `derive` off: nothing is added.
    let got = hydrate(tags("lion"), &taxonomy(), &options(false));
    assert_eq!(texts(&got), words("lion"));
    // A write with no changes and no rules leaves a set that holds nothing new as it was.
    let start = set("lion harness", &[]);
    let got = start.write(&[], &taxonomy(), &options(false)).unwrap();
    assert_eq!(texts(&got), words("lion harness"));
}

#[test]
fn o4_a_complex_search_works() {
    let search = read_search(
        "((anthro or human) and gay) or straight",
        &limits(),
        &Taxonomy::empty(),
    )
    .unwrap();
    assert!(search.matches(&set("anthro gay", &[]), &[]));
    assert!(search.matches(&set("human gay", &[]), &[]));
    assert!(search.matches(&set("straight", &[]), &[]));
    assert!(!search.matches(&set("feral gay", &[]), &[]));
}

#[test]
fn o4_an_unfinished_group_hints_at_what_was_expected() {
    let refused = read_search("(anthro or human", &limits(), &Taxonomy::empty()).unwrap_err();
    match refused {
        Diagnostic::InvalidSearch { position, hint } => {
            assert_eq!(position, "(anthro or human".chars().count());
            assert!(hint.contains("expected `and`, `or` or `)`"), "{hint}");
        }
        other => panic!("expected InvalidSearch, got {other:?}"),
    }
}

#[test]
fn o5_an_open_vocabulary_needs_nobody_to_maintain_a_list() {
    for text in ["anything_at_all", "size:xl", "never_heard_of_it", "x:7"] {
        let empty = set("", &[]);
        let added = write(&empty, text, &Taxonomy::empty(), false).unwrap();
        assert_eq!(texts(&added), words(text));

        let search = read_search(text, &limits(), &Taxonomy::empty()).unwrap();
        assert!(search.matches(&added, &[]), "{text}");

        let removed = write(&added, &format!("-{text}"), &Taxonomy::empty(), false).unwrap();
        assert!(removed.is_empty(), "{text}");
    }
}
