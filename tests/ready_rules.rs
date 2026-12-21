//! The ready-made rules, judged through `TagSet::check`.

use std::sync::Arc;

use dapple::rules::{max_tags, one_per_key, reserved_key};
use dapple::{Key, Limits, Rule, Ruleset, Tag, TagSet};

fn key(text: &str) -> Key {
    Key::read(text, &Limits::default()).unwrap()
}

fn set_with(rule: impl Rule + 'static, texts: &str) -> TagSet {
    let tags = texts
        .split(' ')
        .filter(|t| !t.is_empty())
        .map(|t| Tag::read(t, &Limits::default()).unwrap());
    let ruleset = Ruleset::new("Card", [Arc::new(rule) as Arc<dyn Rule>]);
    TagSet::new(tags, [ruleset])
}

#[test]
fn one_per_key_refuses_two_under_the_key() {
    let failures = set_with(one_per_key(key("size")), "size:m size:l")
        .check()
        .unwrap_err();
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].ruleset, "Card");
    assert_eq!(failures[0].rule, "one_per_key(size)");
    assert!(failures[0].reason.contains("size:l") && failures[0].reason.contains("size:m"));
}

#[test]
fn one_per_key_accepts_one_or_none() {
    assert!(
        set_with(one_per_key(key("size")), "size:m anthro")
            .check()
            .is_ok()
    );
    assert!(set_with(one_per_key(key("size")), "anthro").check().is_ok());
    assert!(set_with(one_per_key(key("size")), "").check().is_ok());
}

#[test]
fn one_per_key_ignores_other_keys_and_plain_tags() {
    assert!(
        set_with(one_per_key(key("size")), "sizes:m sizes:l size")
            .check()
            .is_ok()
    );
}

#[test]
fn a_misspelt_key_is_refused_before_a_rule_is_made() {
    assert!(Key::read("size-x", &Limits::default()).is_err());
}

#[test]
fn reserved_key_refuses_any_tag_under_the_key() {
    let failures = set_with(reserved_key(key("rating")), "rating:safe")
        .check()
        .unwrap_err();
    assert_eq!(failures[0].rule, "reserved_key(rating)");
    assert!(failures[0].reason.contains("rating:safe"));
}

#[test]
fn reserved_key_accepts_a_similar_key_and_a_plain_tag() {
    assert!(
        set_with(reserved_key(key("rating")), "ratings:safe rating")
            .check()
            .is_ok()
    );
}

#[test]
fn max_tags_counts_what_the_set_holds() {
    assert!(set_with(max_tags(2), "a b").check().is_ok());
    let failures = set_with(max_tags(2), "a b c").check().unwrap_err();
    assert_eq!(failures[0].rule, "max_tags(2)");
    assert!(failures[0].reason.contains('3'));
}

#[test]
fn names_are_written_as_the_design_writes_them() {
    assert_eq!(max_tags(40).name(), "max_tags(40)");
    assert_eq!(reserved_key(key("rating")).name(), "reserved_key(rating)");
}
