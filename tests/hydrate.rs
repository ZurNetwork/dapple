//! "Hydrate": a set of tags and a taxonomy into a set of tags, under the option `derive`.

use std::collections::{BTreeSet, HashMap};

use dapple::{Limits, Options, Tag, Taxonomy, hydrate};
use proptest::prelude::*;

fn tag(text: &str) -> Tag {
    Tag::read(text, &Limits::default()).unwrap()
}

fn tags(texts: &[&str]) -> Vec<Tag> {
    texts.iter().map(|t| tag(t)).collect()
}

fn set(texts: &[&str]) -> BTreeSet<Tag> {
    texts.iter().map(|t| tag(t)).collect()
}

fn pairs(entries: &[(&str, &str)]) -> Vec<(Tag, Tag)> {
    entries.iter().map(|&(a, b)| (tag(a), tag(b))).collect()
}

fn on() -> Options {
    Options::default().with_derive(true)
}

fn off() -> Options {
    Options::default()
}

fn sample() -> Taxonomy {
    Taxonomy::build(
        pairs(&[("shiba", "shiba_inu")]),
        pairs(&[
            ("lion", "feline"),
            ("feline", "mammal"),
            ("wolf", "canine"),
            ("fox", "vulpine"),
        ]),
        [dapple::Key::read("rating", &Limits::default()).unwrap()],
    )
    .unwrap()
}

// The written sample.

#[test]
fn the_sample_hydrates_with_derive_on() {
    let start = tags(&["lion", "wolf", "fox", "shiba"]);
    assert_eq!(
        hydrate(&start, &sample(), &on()),
        set(&[
            "lion",
            "feline",
            "mammal",
            "wolf",
            "canine",
            "fox",
            "vulpine",
            "shiba_inu"
        ])
    );
}

#[test]
fn the_sample_hydrates_with_derive_off() {
    let start = tags(&["lion", "wolf", "fox", "shiba"]);
    assert_eq!(
        hydrate(&start, &sample(), &off()),
        set(&["lion", "wolf", "fox", "shiba_inu"])
    );
}

#[test]
fn hydrating_the_sample_result_again_gives_the_same_set() {
    let start = tags(&["lion", "wolf", "fox", "shiba"]);
    let once = hydrate(&start, &sample(), &on());
    assert_eq!(hydrate(&once, &sample(), &on()), once);
}

#[test]
fn a_set_that_lost_an_implied_tag_gets_it_back_only_with_derive_on() {
    let start = tags(&["lion", "feline"]);
    assert_eq!(
        hydrate(&start, &sample(), &on()),
        set(&["lion", "feline", "mammal"])
    );
    assert_eq!(hydrate(&start, &sample(), &off()), set(&["lion", "feline"]));
}

// Options.

#[test]
fn derive_is_off_by_default() {
    assert!(!Options::default().derive);
}

#[test]
fn derive_can_be_set_by_field_or_by_method() {
    let mut options = Options::default();
    options.derive = true;
    assert_eq!(options, on());
    assert!(!on().with_derive(false).derive);
}

// Meaning.

#[test]
fn an_empty_taxonomy_leaves_the_set_as_it_is() {
    let start = tags(&["lion", "artist:fox", "shiba"]);
    for options in [on(), off()] {
        assert_eq!(
            hydrate(&start, &Taxonomy::empty(), &options),
            start.iter().cloned().collect()
        );
    }
}

#[test]
fn an_empty_set_stays_empty() {
    assert!(hydrate(Vec::<Tag>::new(), &sample(), &on()).is_empty());
}

#[test]
fn an_alias_chain_resolves_to_its_end_either_way() {
    let taxonomy = Taxonomy::build(pairs(&[("a", "b"), ("b", "c")]), [], []).unwrap();
    for options in [on(), off()] {
        assert_eq!(hydrate(tags(&["a", "b"]), &taxonomy, &options), set(&["c"]));
    }
}

#[test]
fn an_implication_does_not_spread_to_another_key() {
    let taxonomy = Taxonomy::build([], pairs(&[("lion", "feline")]), []).unwrap();
    let hydrated = hydrate(tags(&["species:lion"]), &taxonomy, &on());
    assert_eq!(hydrated, set(&["species:lion"]));
}

#[test]
fn an_implication_written_with_an_alias_applies_to_the_target() {
    let taxonomy = Taxonomy::build(
        pairs(&[("shiba", "shiba_inu")]),
        pairs(&[("shiba", "dog")]),
        [],
    )
    .unwrap();
    assert_eq!(
        hydrate(tags(&["shiba"]), &taxonomy, &on()),
        set(&["shiba_inu", "dog"])
    );
}

#[test]
fn an_implied_tag_is_not_left_as_an_alias() {
    let taxonomy =
        Taxonomy::build(pairs(&[("pup", "dog")]), pairs(&[("shiba_inu", "pup")]), []).unwrap();
    assert_eq!(
        hydrate(tags(&["shiba_inu"]), &taxonomy, &on()),
        set(&["shiba_inu", "dog"])
    );
}

#[test]
fn a_diamond_adds_each_tag_once() {
    let taxonomy = Taxonomy::build(
        [],
        pairs(&[("a", "b"), ("a", "c"), ("b", "d"), ("c", "d")]),
        [],
    )
    .unwrap();
    assert_eq!(
        hydrate(tags(&["a"]), &taxonomy, &on()),
        set(&["a", "b", "c", "d"])
    );
}

#[test]
fn the_order_and_repeats_of_the_input_do_not_matter() {
    let forward = hydrate(tags(&["lion", "wolf", "shiba"]), &sample(), &on());
    let backward = hydrate(tags(&["shiba", "wolf", "lion", "wolf"]), &sample(), &on());
    assert_eq!(forward, backward);
}

#[test]
fn a_set_or_a_vec_may_be_passed() {
    let owned: BTreeSet<Tag> = tags(&["lion"]).into_iter().collect();
    let by_ref = hydrate(&owned, &sample(), &on());
    let by_value = hydrate(owned, &sample(), &on());
    assert_eq!(by_ref, by_value);
}

// The laws, over random taxonomies and sets.

const NAMES: usize = 8;

fn name(i: usize) -> Tag {
    tag(&format!("t{i}"))
}

/// A random taxonomy over `t0..t7`: its aliases and implications as indices, and the taxonomy
/// when it is sound (a random one may hold a loop; those are skipped).
#[derive(Debug, Clone)]
struct Case {
    aliases: Vec<(usize, usize)>,
    implications: Vec<(usize, usize)>,
    start: Vec<usize>,
}

fn cases() -> impl Strategy<Value = Case> {
    (
        proptest::collection::vec((0..NAMES, 0..NAMES), 0..6),
        proptest::collection::vec((0..NAMES, 0..NAMES), 0..10),
        proptest::collection::vec(0..NAMES, 0..NAMES),
    )
        .prop_map(|(aliases, implications, start)| Case {
            aliases,
            implications,
            start,
        })
}

impl Case {
    fn taxonomy(&self) -> Option<Taxonomy> {
        let edge = |&(a, b): &(usize, usize)| (name(a), name(b));
        Taxonomy::build(
            self.aliases.iter().map(edge),
            self.implications.iter().map(edge),
            [],
        )
        .ok()
    }

    fn start(&self) -> Vec<Tag> {
        self.start.iter().map(|&i| name(i)).collect()
    }

    fn sources(&self) -> BTreeSet<Tag> {
        self.aliases.iter().map(|&(s, _)| name(s)).collect()
    }
}

proptest! {
    #[test]
    fn hydration_is_idempotent(case in cases(), derive in any::<bool>()) {
        if let Some(taxonomy) = case.taxonomy() {
            let options = Options::default().with_derive(derive);
            let once = hydrate(case.start(), &taxonomy, &options);
            let twice = hydrate(&once, &taxonomy, &options);
            prop_assert_eq!(once, twice);
        }
    }

    #[test]
    fn hydration_is_deterministic_whatever_the_input_order(case in cases(), derive in any::<bool>()) {
        if let Some(taxonomy) = case.taxonomy() {
            let options = Options::default().with_derive(derive);
            let mut reversed = case.start();
            reversed.reverse();
            prop_assert_eq!(
                hydrate(case.start(), &taxonomy, &options),
                hydrate(reversed, &taxonomy, &options)
            );
        }
    }

    #[test]
    fn only_aliases_are_dropped(case in cases(), derive in any::<bool>()) {
        if let Some(taxonomy) = case.taxonomy() {
            let options = Options::default().with_derive(derive);
            let result = hydrate(case.start(), &taxonomy, &options);
            let sources = case.sources();
            for tag in case.start() {
                if !result.contains(&tag) {
                    prop_assert!(sources.contains(&tag), "{tag} was dropped but is no alias");
                }
            }
            // No alias source is left in the result.
            for source in &sources {
                prop_assert!(!result.contains(source), "{source} is still an alias");
            }
        }
    }

    #[test]
    fn derive_only_adds(case in cases()) {
        if let Some(taxonomy) = case.taxonomy() {
            let without = hydrate(case.start(), &taxonomy, &off());
            let with = hydrate(case.start(), &taxonomy, &on());
            prop_assert!(without.is_subset(&with));
        }
    }

    #[test]
    fn derive_off_with_no_aliases_changes_nothing(case in cases()) {
        let case = Case { aliases: vec![], ..case };
        if let Some(taxonomy) = case.taxonomy() {
            let result = hydrate(case.start(), &taxonomy, &off());
            prop_assert_eq!(result, case.start().into_iter().collect::<BTreeSet<_>>());
        }
    }

    #[test]
    fn derive_on_keeps_every_implication(case in cases()) {
        let case = Case { aliases: vec![], ..case };
        if let Some(taxonomy) = case.taxonomy() {
            let result = hydrate(case.start(), &taxonomy, &on());
            let implied: HashMap<usize, Vec<usize>> =
                case.implications.iter().fold(HashMap::new(), |mut m, &(q, p)| {
                    m.entry(q).or_default().push(p);
                    m
                });
            for (q, ps) in implied {
                if result.contains(&name(q)) {
                    for p in ps {
                        prop_assert!(result.contains(&name(p)), "t{q} holds but t{p} does not");
                    }
                }
            }
        }
    }
}

// Without recursion.

const SMALL_STACK: usize = 256 * 1024;
const LINKS: usize = 1_000_000;

#[test]
fn a_million_link_implication_chain_hydrates_on_a_small_stack() {
    let chain: Vec<Tag> = (0..=LINKS).map(|i| tag(&format!("t{i}"))).collect();
    let links: Vec<(Tag, Tag)> = chain
        .windows(2)
        .map(|w| (w[0].clone(), w[1].clone()))
        .collect();
    let taxonomy = Taxonomy::build([], links, []).unwrap();
    let start = [chain[0].clone()];
    let expected = chain.len();

    let derived = std::thread::Builder::new()
        .stack_size(SMALL_STACK)
        .spawn(move || {
            let on = hydrate(&start, &taxonomy, &Options::default().with_derive(true));
            let off = hydrate(&start, &taxonomy, &Options::default());
            (on.len(), off.len())
        })
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(derived, (expected, 1));
}
