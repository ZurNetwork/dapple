//! Check: judging a `TagSet` as stored, with rules the consumer writes.

use std::sync::Arc;

use dapple::{Limits, Rule, Ruleset, Tag, TagSet};

/// Fails when the set holds the given tag text.
struct Forbids(&'static str);

impl Rule for Forbids {
    fn name(&self) -> String {
        format!("forbids({})", self.0)
    }

    fn scrutinize(&self, tags: &TagSet) -> Result<(), String> {
        if tags.iter().any(|tag| tag.as_str() == self.0) {
            Err(format!("the set holds {}", self.0))
        } else {
            Ok(())
        }
    }
}

fn tags(texts: &[&str]) -> Vec<Tag> {
    let limits = Limits::default();
    texts
        .iter()
        .map(|text| Tag::read(text, &limits).unwrap())
        .collect()
}

fn ruleset(type_name: &str, rules: Vec<Arc<dyn Rule>>) -> Ruleset {
    Ruleset::new(type_name, rules)
}

fn texts(set: &TagSet) -> Vec<String> {
    set.iter().map(|tag| tag.as_str().to_string()).collect()
}

#[test]
fn two_rules_in_two_rulesets_both_fail_in_order() {
    let set = TagSet::new(
        tags(&["a", "b", "c"]),
        [
            ruleset(
                "First",
                vec![Arc::new(Forbids("z")), Arc::new(Forbids("a"))],
            ),
            ruleset("Second", vec![Arc::new(Forbids("b"))]),
        ],
    );
    let failures = set.check().unwrap_err();
    let got: Vec<(&str, &str, &str)> = failures
        .iter()
        .map(|f| (f.ruleset.as_str(), f.rule.as_str(), f.reason.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("First", "forbids(a)", "the set holds a"),
            ("Second", "forbids(b)", "the set holds b"),
        ]
    );
}

#[test]
fn every_rule_is_visited_after_one_fails() {
    let set = TagSet::new(
        tags(&["a", "b"]),
        [ruleset(
            "Only",
            vec![Arc::new(Forbids("a")), Arc::new(Forbids("b"))],
        )],
    );
    assert_eq!(set.check().unwrap_err().len(), 2);
}

#[test]
fn a_set_with_no_rulesets_checks_ok() {
    assert_eq!(TagSet::new(tags(&["a"]), []).check(), Ok(()));
    assert_eq!(TagSet::new([], []).check(), Ok(()));
}

#[test]
fn a_set_satisfying_its_rules_checks_ok() {
    let set = TagSet::new(
        tags(&["a"]),
        [ruleset("Only", vec![Arc::new(Forbids("z"))])],
    );
    assert_eq!(set.check(), Ok(()));
}

#[test]
fn check_leaves_the_set_unchanged_and_repeats() {
    let set = TagSet::new(
        tags(&["b", "a"]),
        [ruleset("Only", vec![Arc::new(Forbids("a"))])],
    );
    let before = texts(&set);
    let first = set.check();
    let second = set.check();
    assert!(first.is_err());
    assert_eq!(first, second);
    assert_eq!(before, texts(&set));
}
