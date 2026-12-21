//! Write: applying changes to a `TagSet` and keeping the result only if its rulesets accept it.

use std::sync::Arc;

use dapple::rules::one_per_key;
use dapple::{
    Change, Diagnostic, Key, Limits, Options, Rule, Ruleset, Tag, TagSet, Taxonomy, read_changes,
};
use proptest::prelude::*;

fn tag(text: &str) -> Tag {
    Tag::read(text, &Limits::default()).unwrap()
}

/// The space-separated words of a test's text.
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(' ').filter(|word| !word.is_empty())
}

fn tags(texts: &str) -> Vec<Tag> {
    words(texts).map(tag).collect()
}

fn changes(text: &str) -> Vec<Change> {
    read_changes(text, &Limits::default()).unwrap()
}

fn texts(set: &TagSet) -> Vec<String> {
    set.iter().map(|tag| tag.as_str().to_string()).collect()
}

fn sorted(text: &str) -> Vec<String> {
    let mut list: Vec<String> = words(text).map(str::to_string).collect();
    list.sort();
    list.dedup();
    list
}

fn on() -> Options {
    Options::default().with_derive(true)
}

fn off() -> Options {
    Options::default()
}

/// The written sample's taxonomy.
fn sample_taxonomy() -> Taxonomy {
    Taxonomy::build(
        [(tag("shiba"), tag("shiba_inu"))],
        [
            (tag("lion"), tag("feline")),
            (tag("feline"), tag("mammal")),
            (tag("wolf"), tag("canine")),
            (tag("fox"), tag("vulpine")),
        ],
        [Key::read("rating", &Limits::default()).unwrap()],
    )
    .unwrap()
}

fn key(text: &str) -> Key {
    Key::read(text, &Limits::default()).unwrap()
}

/// The sample consumer's own rule: a set with any `size:` tag must also hold `anthro`, `human`
/// or `feral`.
struct NeedsABody;

impl Rule for NeedsABody {
    fn name(&self) -> String {
        "needs_a_body".to_string()
    }

    fn scrutinize(&self, set: &TagSet) -> Result<(), String> {
        let sized = set.iter().any(|tag| tag.key_text() == Some("size"));
        let bodied = set
            .iter()
            .any(|tag| ["anthro", "human", "feral"].contains(&tag.as_str()));
        if sized && !bodied {
            Err("a sized set needs anthro, human or feral".to_string())
        } else {
            Ok(())
        }
    }
}

fn card() -> Ruleset {
    Ruleset::new(
        "Card",
        [
            Arc::new(one_per_key(key("size"))) as Arc<dyn Rule>,
            Arc::new(one_per_key(key("species"))),
        ],
    )
}

fn body() -> Ruleset {
    Ruleset::new("Body", [Arc::new(NeedsABody) as Arc<dyn Rule>])
}

fn set(texts: &str, rulesets: Vec<Ruleset>) -> TagSet {
    TagSet::new(tags(texts), rulesets)
}

fn write(start: &TagSet, change_text: &str, taxonomy: &Taxonomy, options: Options) -> TagSet {
    start
        .write(&changes(change_text), taxonomy, &options)
        .unwrap()
}

fn refused_rules(result: Result<TagSet, Diagnostic>) -> Vec<(String, String)> {
    match result {
        Err(Diagnostic::RuleRefused { failures }) => failures
            .into_iter()
            .map(|failure| (failure.ruleset, failure.rule))
            .collect(),
        other => panic!("expected RuleRefused, got {other:?}"),
    }
}

// ---- Hydration rows ----

#[test]
fn hydration_rows_with_no_change() {
    let taxonomy = sample_taxonomy();
    let start = set("lion wolf fox shiba", vec![]);

    let hydrated = start.write(&[], &taxonomy, &on()).unwrap();
    assert_eq!(
        texts(&hydrated),
        sorted("lion feline mammal wolf canine fox vulpine shiba_inu")
    );
    let again = hydrated.write(&[], &taxonomy, &on()).unwrap();
    assert_eq!(texts(&again), texts(&hydrated));

    let plain = start.write(&[], &taxonomy, &off()).unwrap();
    assert_eq!(texts(&plain), sorted("lion wolf fox shiba_inu"));
}

#[test]
fn removing_mammal_while_lion_stays() {
    let taxonomy = sample_taxonomy();
    let start = set("lion feline mammal", vec![]);
    assert_eq!(
        texts(&write(&start, "-mammal", &taxonomy, on())),
        sorted("lion feline mammal")
    );
    assert_eq!(
        texts(&write(&start, "-mammal", &taxonomy, off())),
        sorted("lion feline")
    );
}

#[test]
fn removing_an_alias_spelling_removes_its_target() {
    let taxonomy = sample_taxonomy();
    let start = set("shiba harness", vec![]);
    assert_eq!(
        texts(&write(&start, "-shiba", &taxonomy, off())),
        sorted("harness")
    );
}

// ---- Write order and set semantics ----

#[test]
fn changes_apply_in_order() {
    let taxonomy = Taxonomy::empty();
    let start = set("a", vec![]);
    assert_eq!(texts(&write(&start, "b -b", &taxonomy, off())), ["a"]);
    assert_eq!(texts(&write(&start, "-b b", &taxonomy, off())), ["a", "b"]);
    assert_eq!(texts(&write(&start, "-a a", &taxonomy, off())), ["a"]);
    assert_eq!(
        texts(&write(&start, "a -a", &taxonomy, off())),
        Vec::<String>::new()
    );
}

#[test]
fn adding_a_present_tag_and_removing_an_absent_one_change_nothing() {
    let taxonomy = Taxonomy::empty();
    let start = set("a b", vec![]);
    let written = write(&start, "a -z", &taxonomy, off());
    assert_eq!(texts(&written), ["a", "b"]);
}

#[test]
fn aliases_are_resolved_in_the_changes_and_the_start() {
    let taxonomy = sample_taxonomy();
    let start = set("shiba", vec![]);
    // The alias in the start and the alias in an add meet as one tag.
    assert_eq!(
        texts(&write(&start, "shiba shiba_inu", &taxonomy, off())),
        ["shiba_inu"]
    );
    // A removal by the target removes the alias spelling held in the start.
    assert_eq!(
        texts(&write(&start, "-shiba_inu", &taxonomy, off())),
        Vec::<String>::new()
    );
}

#[test]
fn only_removes_every_other_tag_under_the_key() {
    let taxonomy = Taxonomy::empty();
    let start = set("anthro size:m size:l score:3", vec![]);
    let written = write(&start, "size::s", &taxonomy, off());
    assert_eq!(texts(&written), sorted("anthro score:3 size:s"));
}

#[test]
fn only_is_settled_by_order() {
    let taxonomy = Taxonomy::empty();
    let start = set("size:m", vec![]);
    assert_eq!(
        texts(&write(&start, "size:l size::s", &taxonomy, off())),
        ["size:s"]
    );
    assert_eq!(
        texts(&write(&start, "size::s size:l", &taxonomy, off())),
        ["size:l", "size:s"]
    );
}

#[test]
fn only_leaves_a_plain_tag_and_other_keys_alone() {
    let taxonomy = Taxonomy::empty();
    let start = set("size size:m sizes:x", vec![]);
    let written = write(&start, "size::l", &taxonomy, off());
    assert_eq!(texts(&written), sorted("size size:l sizes:x"));
}

#[test]
fn the_input_set_is_never_changed() {
    let taxonomy = sample_taxonomy();
    let start = set("lion shiba", vec![card()]);
    let before = texts(&start);
    let _ = start.write(&changes("-lion size::m"), &taxonomy, &on());
    assert_eq!(texts(&start), before);
    assert_eq!(start.rulesets().len(), 1);
}

#[test]
fn the_result_carries_the_same_rulesets() {
    let start = set("anthro", vec![card(), body()]);
    let written = write(&start, "size:m", &Taxonomy::empty(), off());
    let names: Vec<&str> = written.rulesets().iter().map(Ruleset::type_name).collect();
    assert_eq!(names, ["Card", "Body"]);
}

// ---- Empty writes ----

#[test]
fn an_empty_write_hydrates_and_judges() {
    let taxonomy = sample_taxonomy();
    let start = set("lion", vec![]);
    assert_eq!(
        texts(&start.write(&[], &taxonomy, &on()).unwrap()),
        sorted("lion feline mammal")
    );

    let broken = set("size:m size:l", vec![card()]);
    assert_eq!(
        refused_rules(broken.write(&[], &Taxonomy::empty(), &off())),
        [("Card".to_string(), "one_per_key(size)".to_string())]
    );
}

// ---- Rules rows ----

#[test]
fn rules_rows_of_the_written_sample() {
    let taxonomy = Taxonomy::empty();
    let both = || vec![card(), body()];

    // `anthro size:m` + `size:l`, both rulesets: refused, naming one_per_key(size).
    let start = set("anthro size:m", both());
    assert_eq!(
        refused_rules(start.write(&changes("size:l"), &taxonomy, &off())),
        [("Card".to_string(), "one_per_key(size)".to_string())]
    );

    // No rulesets: accepted as written.
    let bare = set("anthro size:m", vec![]);
    assert_eq!(
        texts(&write(&bare, "size:l", &taxonomy, off())),
        sorted("anthro size:m size:l")
    );

    // "Only" repairs it.
    assert_eq!(
        texts(&write(&start, "size::l", &taxonomy, off())),
        sorted("anthro size:l")
    );

    // `size:m` + `harness`: refused, naming needs_a_body.
    let sized = set("size:m", both());
    assert_eq!(
        refused_rules(sized.write(&changes("harness"), &taxonomy, &off())),
        [("Body".to_string(), "needs_a_body".to_string())]
    );

    // Two broken keys: both one_per_key rules named, in rule order.
    let broken = set("anthro size:m size:l species:a species:b", both());
    assert_eq!(
        refused_rules(broken.write(&changes("harness"), &taxonomy, &off())),
        [
            ("Card".to_string(), "one_per_key(size)".to_string()),
            ("Card".to_string(), "one_per_key(species)".to_string()),
        ]
    );

    // One write repairs both.
    assert_eq!(
        texts(&write(&broken, "size::m species::a", &taxonomy, off())),
        sorted("anthro size:m species:a")
    );

    // An empty set takes any tag, and loses it again.
    let empty = set("", both());
    let written = write(&empty, "anything_at_all", &taxonomy, off());
    assert_eq!(texts(&written), ["anything_at_all"]);
    let cleared = write(&written, "-anything_at_all", &taxonomy, off());
    assert!(cleared.is_empty());
}

#[test]
fn only_followed_by_an_implication_that_doubles_the_key() {
    let taxonomy = Taxonomy::build([], [(tag("species:lion"), tag("species:feline"))], []).unwrap();

    let empty = set("", vec![]);
    assert_eq!(
        texts(&write(&empty, "species::lion", &taxonomy, on())),
        sorted("species:lion species:feline")
    );

    let ruled = TagSet::new(
        [],
        [Ruleset::new(
            "Card",
            [Arc::new(one_per_key(key("species"))) as Arc<dyn Rule>],
        )],
    );
    assert_eq!(
        refused_rules(ruled.write(&changes("species::lion"), &taxonomy, &on())),
        [("Card".to_string(), "one_per_key(species)".to_string())]
    );
    // With derive off nothing is implied, so it is accepted.
    assert_eq!(
        texts(&write(&ruled, "species::lion", &taxonomy, off())),
        ["species:lion"]
    );
}

// ---- The after-write law ----

const NAMES: &[&str] = &[
    "a",
    "b",
    "lion",
    "feline",
    "mammal",
    "shiba",
    "shiba_inu",
    "size:m",
    "size:l",
    "species:a",
    "species:b",
    "anthro",
];

fn change_strategy() -> impl Strategy<Value = Change> {
    (0..3usize, 0..NAMES.len()).prop_filter_map("only needs a keyed tag", |(kind, name)| {
        let tag = tag(NAMES[name]);
        match kind {
            0 => Some(Change::Add(tag)),
            1 => Some(Change::Remove(tag)),
            _ => tag.key_text().is_some().then_some(Change::Only(tag)),
        }
    })
}

proptest! {
    #[test]
    fn an_accepted_write_passes_check(
        start in proptest::collection::vec(0..NAMES.len(), 0..6),
        edits in proptest::collection::vec(change_strategy(), 0..8),
        derive in any::<bool>(),
        with_rules in any::<bool>(),
    ) {
        let rulesets = if with_rules { vec![card(), body()] } else { vec![] };
        let start = TagSet::new(start.into_iter().map(|i| tag(NAMES[i])), rulesets);
        let taxonomy = sample_taxonomy();
        let options = Options::default().with_derive(derive);
        let before = texts(&start);

        match start.write(&edits, &taxonomy, &options) {
            Ok(written) => prop_assert_eq!(written.check(), Ok(())),
            Err(Diagnostic::RuleRefused { failures }) => prop_assert!(!failures.is_empty()),
            Err(other) => prop_assert!(false, "unexpected {:?}", other),
        }
        prop_assert_eq!(texts(&start), before);
    }
}
