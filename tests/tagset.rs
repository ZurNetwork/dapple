//! "Make a `TagSet`" and "List": a set of tags plus rulesets, listed in order.

use std::sync::Arc;

use dapple::{Limits, Rule, Ruleset, Tag, TagSet};

fn tag(text: &str) -> Tag {
    Tag::read(text, &Limits::default()).unwrap_or_else(|e| panic!("{text:?} should read: {e}"))
}

fn tags(texts: &str) -> Vec<Tag> {
    texts.split(' ').map(tag).collect()
}

fn texts(set: &TagSet) -> Vec<&str> {
    set.list().into_iter().map(Tag::as_str).collect()
}

/// A rule written outside the library: refuses any set that holds a tag under `size`.
struct NoSize;

impl Rule for NoSize {
    fn name(&self) -> String {
        "no_size".to_string()
    }

    fn scrutinize(&self, tags: &TagSet) -> Result<(), String> {
        match tags.iter().find(|t| t.key_text() == Some("size")) {
            Some(t) => Err(format!("{t} is under `size`")),
            None => Ok(()),
        }
    }
}

fn card() -> Ruleset {
    Ruleset::new("Card", [Arc::new(NoSize) as Arc<dyn Rule>])
}

#[test]
fn making_a_set_keeps_distinct_tags_and_judges_nothing() {
    let set = TagSet::new(tags("size:m anthro size:m"), [card()]);
    assert_eq!(set.len(), 2);
    assert!(set.contains(&tag("size:m")));
    assert!(set.contains(&tag("anthro")));
    assert!(!set.contains(&tag("feral")));
    // The set breaks the rule it carries, and it was made all the same.
    let rule = &set.rulesets()[0].rules()[0];
    assert!(rule.scrutinize(&set).is_err());
}

#[test]
fn an_empty_set_lists_nothing() {
    let set = TagSet::new([], []);
    assert!(set.is_empty());
    assert!(set.list().is_empty());
    assert!(set.rulesets().is_empty());
}

#[test]
fn list_orders_by_unicode_scalar_value() {
    let set = TagSet::new(tags("ä b a"), []);
    assert_eq!(texts(&set), ["a", "b", "ä"]);
}

#[test]
fn list_does_not_depend_on_the_order_tags_were_given() {
    let one = TagSet::new(tags("c a b artist:x"), []);
    let two = TagSet::new(tags("artist:x b a c"), []);
    assert_eq!(texts(&one), texts(&two));
    assert_eq!(texts(&one), ["a", "artist:x", "b", "c"]);
}

#[test]
fn a_rule_written_outside_the_crate_goes_in_a_ruleset_and_judges() {
    let ruleset = card();
    assert_eq!(ruleset.type_name(), "Card");
    assert_eq!(ruleset.rules().len(), 1);
    assert_eq!(ruleset.rules()[0].name(), "no_size");

    let fine = TagSet::new(tags("anthro"), [ruleset.clone()]);
    let bad = TagSet::new(tags("anthro size:m"), [ruleset]);
    let rule = &bad.rulesets()[0].rules()[0];
    assert_eq!(rule.scrutinize(&fine), Ok(()));
    assert_eq!(
        rule.scrutinize(&bad),
        Err("size:m is under `size`".to_string())
    );
}

#[test]
fn a_set_carries_several_rulesets_in_the_order_given() {
    let set = TagSet::new([], [Ruleset::new("A", []), Ruleset::new("B", [])]);
    let names: Vec<&str> = set.rulesets().iter().map(Ruleset::type_name).collect();
    assert_eq!(names, ["A", "B"]);
}

#[test]
fn a_clone_lists_the_same_and_shares_its_rules() {
    let set = TagSet::new(tags("b a"), [card()]);
    let copy = set.clone();
    assert_eq!(texts(&copy), texts(&set));
    assert!(Arc::ptr_eq(
        &set.rulesets()[0].rules()[0],
        &copy.rulesets()[0].rules()[0]
    ));
}

#[test]
fn a_set_can_cross_threads() {
    fn is_send_sync<T: Send + Sync>() {}
    is_send_sync::<TagSet>();
    is_send_sync::<Ruleset>();
}
