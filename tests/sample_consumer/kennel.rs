//! The consumer's own side: its taxonomy, its two rulesets, its `needs_a_body` rule, its five
//! stored snapshots, and small helpers to read text through dapple.

use std::collections::BTreeSet;
use std::sync::Arc;

use dapple::rules::one_per_key;
use dapple::{
    Diagnostic, Fact, Key, Limits, Options, Rule, Ruleset, Tag, TagSet, Taxonomy, read_changes,
};

pub fn limits() -> Limits {
    Limits::default()
}

pub fn tag(text: &str) -> Tag {
    Tag::read(text, &limits()).unwrap_or_else(|e| panic!("tag {text:?}: {e}"))
}

pub fn tags(texts: &str) -> Vec<Tag> {
    texts
        .split(' ')
        .filter(|t| !t.is_empty())
        .map(tag)
        .collect()
}

pub fn fact(text: &str) -> Fact {
    Fact::read(text, &limits()).unwrap_or_else(|e| panic!("fact {text:?}: {e}"))
}

pub fn key(text: &str) -> Key {
    Key::read(text, &limits()).unwrap_or_else(|e| panic!("key {text:?}: {e}"))
}

/// A set of tags, written as text, carrying the given rulesets. Nothing is judged.
pub fn set(texts: &str, rulesets: &[Ruleset]) -> TagSet {
    TagSet::new(tags(texts), rulesets.iter().cloned())
}

/// The canonical text of each tag, as a set, whatever holds them.
pub fn texts<'a>(tags: impl IntoIterator<Item = &'a Tag>) -> BTreeSet<String> {
    tags.into_iter()
        .map(|tag| tag.as_str().to_owned())
        .collect()
}

/// The words of a written row, as a set.
pub fn words(text: &str) -> BTreeSet<String> {
    text.split(' ')
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect()
}

pub fn options(derive: bool) -> Options {
    Options::default().with_derive(derive)
}

/// The aliases of the sample taxonomy.
const ALIASES: &[(&str, &str)] = &[("shiba", "shiba_inu")];
/// Its implications.
const IMPLICATIONS: &[(&str, &str)] = &[
    ("lion", "feline"),
    ("feline", "mammal"),
    ("wolf", "canine"),
    ("fox", "vulpine"),
];
/// Its protected key.
const PROTECTED: &str = "rating";

fn pairs(entries: &[(&str, &str)]) -> Vec<(Tag, Tag)> {
    entries.iter().map(|&(a, b)| (tag(a), tag(b))).collect()
}

/// The sample taxonomy, with entries added to it: what the consumer tries to add after the fact.
pub fn taxonomy_with(
    more_aliases: &[(&str, &str)],
    more_implications: &[(&str, &str)],
) -> Result<Taxonomy, Diagnostic> {
    let mut aliases = pairs(ALIASES);
    aliases.extend(pairs(more_aliases));
    let mut implications = pairs(IMPLICATIONS);
    implications.extend(pairs(more_implications));
    Taxonomy::build(aliases, implications, [key(PROTECTED)])
}

/// The sample taxonomy.
pub fn taxonomy() -> Taxonomy {
    taxonomy_with(&[], &[]).expect("the sample taxonomy is sound")
}

/// The "Card" ruleset: `one_per_key(size)` and `one_per_key(species)`.
pub fn card() -> Ruleset {
    Ruleset::new(
        "Card",
        [
            Arc::new(one_per_key(key("size"))) as Arc<dyn Rule>,
            Arc::new(one_per_key(key("species"))),
        ],
    )
}

/// The consumer's own rule: a set with any `size:` tag must hold `anthro`, `human` or `feral`.
struct NeedsABody;

impl Rule for NeedsABody {
    fn name(&self) -> String {
        "needs_a_body".to_owned()
    }

    fn scrutinize(&self, tags: &TagSet) -> Result<(), String> {
        let sized = tags.iter().any(|tag| tag.key_text() == Some("size"));
        let bodied = tags
            .iter()
            .any(|tag| ["anthro", "human", "feral"].contains(&tag.as_str()));
        if sized && !bodied {
            Err("a size needs anthro, human or feral beside it".to_owned())
        } else {
            Ok(())
        }
    }
}

/// The "Body" ruleset, holding `needs_a_body`.
pub fn body() -> Ruleset {
    Ruleset::new("Body", [Arc::new(NeedsABody) as Arc<dyn Rule>])
}

/// Both rulesets.
pub fn both() -> Vec<Ruleset> {
    vec![card(), body()]
}

/// Writes `changes` (as text) to `set`.
pub fn write(
    set: &TagSet,
    changes: &str,
    taxonomy: &Taxonomy,
    derive: bool,
) -> Result<TagSet, Diagnostic> {
    let changes =
        read_changes(changes, &limits()).unwrap_or_else(|e| panic!("changes {changes:?}: {e}"));
    set.write(&changes, taxonomy, &options(derive))
}

/// The names of the rules a refusal names, as a set.
pub fn refused_rules(refusal: Diagnostic) -> BTreeSet<String> {
    match refusal {
        Diagnostic::RuleRefused { failures } => {
            failures.into_iter().map(|failure| failure.rule).collect()
        }
        other => panic!("expected RuleRefused, got {other:?}"),
    }
}

/// One stored snapshot: its tags and its facts.
pub struct Snapshot {
    pub name: &'static str,
    pub set: TagSet,
    pub facts: Vec<Fact>,
}

/// Snapshots A to E. E is stale: it was stored before the implications existed.
pub fn snapshots() -> Vec<Snapshot> {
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
        set: set(tag_texts, &[]),
        facts: fact_texts.split(' ').map(fact).collect(),
    })
    .collect()
}
