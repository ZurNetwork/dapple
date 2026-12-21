//! "Build a taxonomy": aliases, implications and protected keys into a sound `Taxonomy`, or the
//! first refusal.

use dapple::{Diagnostic, Key, Limits, Tag, Taxonomy};

fn tag(text: &str) -> Tag {
    Tag::read(text, &Limits::default()).unwrap()
}

fn key(text: &str) -> Key {
    Key::read(text, &Limits::default()).unwrap()
}

fn pairs(entries: &[(&str, &str)]) -> Vec<(Tag, Tag)> {
    entries.iter().map(|&(a, b)| (tag(a), tag(b))).collect()
}

fn keys(names: &[&str]) -> Vec<Key> {
    names.iter().map(|&n| key(n)).collect()
}

fn build(
    aliases: &[(&str, &str)],
    implications: &[(&str, &str)],
    protected: &[&str],
) -> Result<Taxonomy, Diagnostic> {
    Taxonomy::build(pairs(aliases), pairs(implications), keys(protected))
}

fn loop_of(tags: &[&str]) -> Diagnostic {
    Diagnostic::TaxonomyLoop {
        tags: tags.iter().map(|t| t.to_string()).collect(),
    }
}

const SAMPLE_ALIASES: &[(&str, &str)] = &[("shiba", "shiba_inu")];
const SAMPLE_IMPLICATIONS: &[(&str, &str)] = &[
    ("lion", "feline"),
    ("feline", "mammal"),
    ("wolf", "canine"),
    ("fox", "vulpine"),
];

fn sample_with(
    extra_aliases: &[(&str, &str)],
    extra_implications: &[(&str, &str)],
) -> Result<Taxonomy, Diagnostic> {
    let aliases: Vec<_> = SAMPLE_ALIASES
        .iter()
        .chain(extra_aliases)
        .copied()
        .collect();
    let implications: Vec<_> = SAMPLE_IMPLICATIONS
        .iter()
        .chain(extra_implications)
        .copied()
        .collect();
    build(&aliases, &implications, &["rating"])
}

// The written sample.

#[test]
fn the_written_sample_builds() {
    assert!(sample_with(&[], &[]).is_ok());
}

#[test]
fn mammal_implying_lion_is_a_loop() {
    assert_eq!(
        sample_with(&[], &[("mammal", "lion")]).unwrap_err(),
        loop_of(&["lion", "feline", "mammal"])
    );
}

#[test]
fn an_implication_to_a_protected_key_is_refused() {
    assert_eq!(
        sample_with(&[], &[("cute", "rating:safe")]).unwrap_err(),
        Diagnostic::ProtectedKey {
            entry: "cute -> rating:safe".into()
        }
    );
}

#[test]
fn an_alias_of_a_protected_key_is_refused() {
    assert_eq!(
        sample_with(&[("rating:a", "rating:adult")], &[]).unwrap_err(),
        Diagnostic::ProtectedKey {
            entry: "rating:a -> rating:adult".into()
        }
    );
}

#[test]
fn shiba_aliased_to_akita_as_well_is_a_conflict() {
    assert_eq!(
        sample_with(&[("shiba", "akita")], &[]).unwrap_err(),
        Diagnostic::AliasConflict {
            source: "shiba".into(),
            first_target: "shiba_inu".into(),
            second_target: "akita".into(),
        }
    );
}

#[test]
fn size_m_aliased_to_a_plain_tag_changes_the_key() {
    assert_eq!(
        sample_with(&[("size:m", "m_size")], &[]).unwrap_err(),
        Diagnostic::AliasChangesKey {
            alias: "size:m -> m_size".into()
        }
    );
}

// Each refusal.

#[test]
fn a_tag_implying_itself_is_a_loop() {
    assert_eq!(build(&[], &[("a", "a")], &[]).unwrap_err(), loop_of(&["a"]));
}

#[test]
fn an_implication_loop_names_only_the_tags_in_it() {
    // `x` leads into the loop but is not in it.
    assert_eq!(
        build(&[], &[("x", "a"), ("a", "b"), ("b", "c"), ("c", "a")], &[]).unwrap_err(),
        loop_of(&["a", "b", "c"])
    );
}

#[test]
fn a_tag_aliased_to_itself_is_a_loop() {
    assert_eq!(build(&[("a", "a")], &[], &[]).unwrap_err(), loop_of(&["a"]));
}

#[test]
fn an_alias_loop_of_any_length_is_a_loop() {
    assert_eq!(
        build(&[("a", "b"), ("b", "c"), ("c", "a")], &[], &[]).unwrap_err(),
        loop_of(&["a", "b", "c"])
    );
}

#[test]
fn an_alias_loop_is_found_before_a_conflict() {
    // `a` has two targets and is in a loop: the loop comes first.
    assert_eq!(
        build(&[("a", "b"), ("a", "c"), ("b", "a")], &[], &[]).unwrap_err(),
        loop_of(&["a", "b"])
    );
}

#[test]
fn two_targets_for_one_source_name_the_source_and_both_targets() {
    assert_eq!(
        build(&[("a", "b"), ("c", "d"), ("a", "e")], &[], &[]).unwrap_err(),
        Diagnostic::AliasConflict {
            source: "a".into(),
            first_target: "b".into(),
            second_target: "e".into(),
        }
    );
}

#[test]
fn an_alias_from_plain_to_keyed_changes_the_key() {
    assert!(matches!(
        build(&[("m", "size:m")], &[], &[]).unwrap_err(),
        Diagnostic::AliasChangesKey { .. }
    ));
}

#[test]
fn an_alias_between_two_keys_changes_the_key() {
    assert!(matches!(
        build(&[("size:m", "scale:m")], &[], &[]).unwrap_err(),
        Diagnostic::AliasChangesKey { .. }
    ));
}

#[test]
fn an_alias_inside_one_key_or_between_plain_tags_is_allowed() {
    assert!(build(&[("size:m", "size:medium"), ("a", "b")], &[], &[]).is_ok());
}

#[test]
fn a_protected_key_on_either_side_of_an_alias_is_refused() {
    for entry in [
        ("rating:a", "rating:b"),
        ("rating:a", "b"),
        ("a", "rating:b"),
    ] {
        let refused = build(&[entry], &[], &["rating"]).unwrap_err();
        // A plain/keyed alias changes the key first; only the same-key case reaches check 5.
        let expected = if entry.0.starts_with("rating") && entry.1.starts_with("rating") {
            Diagnostic::ProtectedKey {
                entry: format!("{} -> {}", entry.0, entry.1),
            }
        } else {
            Diagnostic::AliasChangesKey {
                alias: format!("{} -> {}", entry.0, entry.1),
            }
        };
        assert_eq!(refused, expected);
    }
}

#[test]
fn a_protected_key_on_either_side_of_an_implication_is_refused() {
    for entry in [
        ("rating:a", "b"),
        ("a", "rating:b"),
        ("rating:a", "rating:b"),
    ] {
        assert_eq!(
            build(&[], &[entry], &["rating"]).unwrap_err(),
            Diagnostic::ProtectedKey {
                entry: format!("{} -> {}", entry.0, entry.1)
            }
        );
    }
}

#[test]
fn a_key_nobody_protects_is_free_to_use() {
    assert!(build(&[("size:m", "size:l")], &[("a", "rating:b")], &["species"]).is_ok());
}

#[test]
fn a_bare_tag_is_not_the_protected_key() {
    // `rating` and `rating:safe` are unrelated.
    assert!(build(&[], &[("rating", "a")], &["rating"]).is_ok());
}

// The order.

#[test]
fn an_implication_loop_is_reported_before_an_alias_loop() {
    assert_eq!(
        build(&[("x", "x")], &[("a", "b"), ("b", "a")], &[]).unwrap_err(),
        loop_of(&["a", "b"])
    );
}

#[test]
fn an_alias_loop_is_reported_before_a_conflict() {
    assert_eq!(
        build(&[("a", "b"), ("c", "d"), ("c", "e"), ("x", "x")], &[], &[]).unwrap_err(),
        loop_of(&["x"])
    );
}

#[test]
fn a_conflict_is_reported_before_a_changed_key() {
    assert!(matches!(
        build(&[("size:m", "m_size"), ("a", "b"), ("a", "c")], &[], &[]).unwrap_err(),
        Diagnostic::AliasConflict { .. }
    ));
}

#[test]
fn a_changed_key_is_reported_before_a_protected_alias() {
    assert!(matches!(
        build(
            &[("rating:a", "rating:b"), ("size:m", "m_size")],
            &[],
            &["rating"]
        )
        .unwrap_err(),
        Diagnostic::AliasChangesKey { .. }
    ));
}

#[test]
fn a_protected_alias_is_reported_before_a_protected_implication() {
    assert_eq!(
        build(
            &[("rating:a", "rating:b")],
            &[("a", "rating:c")],
            &["rating"]
        )
        .unwrap_err(),
        Diagnostic::ProtectedKey {
            entry: "rating:a -> rating:b".into()
        }
    );
}

#[test]
fn every_problem_at_once_reports_the_loop() {
    assert_eq!(
        build(
            &[
                ("size:m", "m_size"),
                ("a", "b"),
                ("a", "c"),
                ("rating:a", "rating:b")
            ],
            &[("rating:x", "y"), ("p", "q"), ("q", "p")],
            &["rating"]
        )
        .unwrap_err(),
        loop_of(&["p", "q"])
    );
}

#[test]
fn the_first_problem_in_the_entries_order_is_reported_within_a_check() {
    assert_eq!(
        build(&[], &[("a", "b"), ("b", "a"), ("c", "d"), ("d", "c")], &[]).unwrap_err(),
        loop_of(&["a", "b"])
    );
    assert_eq!(
        build(&[("size:a", "x"), ("size:b", "y")], &[], &[]).unwrap_err(),
        Diagnostic::AliasChangesKey {
            alias: "size:a -> x".into()
        }
    );
}

// Aliased implications.

#[test]
fn an_implication_loop_that_shows_only_through_an_alias_is_found() {
    // shiba is shiba_inu, so shiba_inu -> dog -> shiba is a loop.
    assert_eq!(
        build(
            &[("shiba", "shiba_inu")],
            &[("shiba_inu", "dog"), ("dog", "shiba")],
            &[]
        )
        .unwrap_err(),
        loop_of(&["shiba_inu", "dog"])
    );
}

#[test]
fn an_implication_through_an_alias_chain_loops_at_its_end() {
    assert_eq!(
        build(&[("a", "b"), ("b", "c")], &[("c", "x"), ("x", "a")], &[]).unwrap_err(),
        loop_of(&["c", "x"])
    );
}

#[test]
fn an_implication_written_with_an_alias_is_stored_against_the_target() {
    let written = build(&[("shiba", "shiba_inu")], &[("shiba", "dog")], &[]).unwrap();
    let stored = build(&[("shiba", "shiba_inu")], &[("shiba_inu", "dog")], &[]).unwrap();
    assert_eq!(written, stored);
    // And on both sides.
    let both = build(
        &[("shiba", "shiba_inu"), ("pup", "dog")],
        &[("shiba", "pup")],
        &[],
    )
    .unwrap();
    let target = build(
        &[("shiba", "shiba_inu"), ("pup", "dog")],
        &[("shiba_inu", "dog")],
        &[],
    )
    .unwrap();
    assert_eq!(both, target);
}

#[test]
fn alias_chains_resolve_to_their_end() {
    let chain = build(&[("a", "b"), ("b", "c")], &[("a", "x")], &[]).unwrap();
    let flat = build(&[("a", "c"), ("b", "c")], &[("c", "x")], &[]).unwrap();
    assert_eq!(chain, flat);
}

// Duplicates, and the empty value.

#[test]
fn the_same_entry_twice_is_accepted_once() {
    let once = build(&[("a", "b")], &[("x", "y")], &["rating"]).unwrap();
    let twice = build(
        &[("a", "b"), ("a", "b")],
        &[("x", "y"), ("x", "y")],
        &["rating", "rating"],
    )
    .unwrap();
    assert_eq!(once, twice);
}

#[test]
fn a_duplicate_is_not_a_conflict() {
    assert!(build(&[("a", "b"), ("a", "b")], &[], &[]).is_ok());
}

#[test]
fn implications_that_meet_after_resolving_are_one() {
    let meet = build(&[("a", "b")], &[("a", "x"), ("b", "x")], &[]).unwrap();
    let one = build(&[("a", "b")], &[("b", "x")], &[]).unwrap();
    assert_eq!(meet, one);
}

// Equality is by what is resolved and implied, not by the order it was given in.

#[test]
fn implications_given_in_another_order_are_equal() {
    let one = build(&[], &[("a", "b"), ("a", "c")], &[]).unwrap();
    let other = build(&[], &[("a", "c"), ("a", "b")], &[]).unwrap();
    assert_eq!(one, other);
}

#[test]
fn one_different_implication_is_not_equal() {
    let one = build(&[], &[("a", "b"), ("a", "c")], &[]).unwrap();
    let other = build(&[], &[("a", "b"), ("a", "d")], &[]).unwrap();
    let fewer = build(&[], &[("a", "b")], &[]).unwrap();
    assert_ne!(one, other);
    assert_ne!(one, fewer);
    assert_ne!(fewer, one);
}

#[test]
fn one_different_alias_is_not_equal() {
    let one = build(&[("a", "b")], &[], &[]).unwrap();
    let other = build(&[("a", "c")], &[], &[]).unwrap();
    let none = build(&[], &[], &[]).unwrap();
    assert_ne!(one, other);
    assert_ne!(one, none);
}

#[test]
fn a_duplicate_implication_equals_the_one_without_it() {
    let plain = build(&[], &[("a", "b"), ("a", "c")], &[]).unwrap();
    let duplicated = build(&[], &[("a", "b"), ("a", "c"), ("a", "b")], &[]).unwrap();
    assert_eq!(plain, duplicated);
}

#[test]
fn an_empty_taxonomy_is_a_value() {
    assert_eq!(build(&[], &[], &[]).unwrap(), Taxonomy::empty());
    assert_eq!(Taxonomy::empty(), Taxonomy::default());
}

#[test]
fn protected_keys_alone_build_an_empty_taxonomy() {
    assert_eq!(build(&[], &[], &["rating"]).unwrap(), Taxonomy::empty());
}

#[test]
fn a_taxonomy_with_entries_is_not_the_empty_one() {
    assert_ne!(build(&[("a", "b")], &[], &[]).unwrap(), Taxonomy::empty());
    assert_ne!(build(&[], &[("a", "b")], &[]).unwrap(), Taxonomy::empty());
}

// Without recursion.

const SMALL_STACK: usize = 256 * 1024;
const LINKS: usize = 1_000_000;

fn on_small_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(SMALL_STACK)
        .spawn(f)
        .unwrap()
        .join()
        .unwrap()
}

fn chain_tags() -> Vec<Tag> {
    // `t0` .. `t999999`, read once, so only the build is on the small stack.
    (0..=LINKS).map(|i| tag(&format!("t{i}"))).collect()
}

#[test]
fn a_million_link_implication_chain_builds_on_a_small_stack() {
    let tags = chain_tags();
    let built = on_small_stack(move || {
        let links: Vec<(Tag, Tag)> = tags
            .windows(2)
            .map(|w| (w[0].clone(), w[1].clone()))
            .collect();
        Taxonomy::build([], links, [])
    });
    assert!(built.is_ok());
}

#[test]
fn a_million_link_implication_loop_is_found_on_a_small_stack() {
    let tags = chain_tags();
    let built = on_small_stack(move || {
        let mut links: Vec<(Tag, Tag)> = tags
            .windows(2)
            .map(|w| (w[0].clone(), w[1].clone()))
            .collect();
        links.push((tags[LINKS].clone(), tags[0].clone()));
        Taxonomy::build([], links, [])
    });
    match built.unwrap_err() {
        Diagnostic::TaxonomyLoop { tags } => assert_eq!(tags.len(), LINKS + 1),
        other => panic!("expected a loop, got {other}"),
    }
}

#[test]
fn a_million_link_alias_chain_builds_on_a_small_stack() {
    let tags = chain_tags();
    let built = on_small_stack(move || {
        let links: Vec<(Tag, Tag)> = tags
            .windows(2)
            .map(|w| (w[0].clone(), w[1].clone()))
            .collect();
        Taxonomy::build(links, [], [])
    });
    assert!(built.is_ok());
}
