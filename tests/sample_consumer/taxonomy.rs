//! "Taxonomy refusals": five entries the sample taxonomy cannot take.

use dapple::Diagnostic;

use crate::kennel::{taxonomy, taxonomy_with};

#[test]
fn the_sample_taxonomy_is_sound() {
    assert_eq!(taxonomy(), taxonomy());
}

#[test]
fn refusal_1_mammal_implies_lion_is_a_taxonomy_loop() {
    let refused = taxonomy_with(&[], &[("mammal", "lion")]);
    assert!(
        matches!(refused, Err(Diagnostic::TaxonomyLoop { .. })),
        "{refused:?}"
    );
}

#[test]
fn refusal_2_cute_implies_rating_safe_is_a_protected_key() {
    let refused = taxonomy_with(&[], &[("cute", "rating:safe")]);
    assert!(
        matches!(refused, Err(Diagnostic::ProtectedKey { .. })),
        "{refused:?}"
    );
}

#[test]
fn refusal_3_rating_a_as_an_alias_of_rating_adult_is_a_protected_key() {
    let refused = taxonomy_with(&[("rating:a", "rating:adult")], &[]);
    assert!(
        matches!(refused, Err(Diagnostic::ProtectedKey { .. })),
        "{refused:?}"
    );
}

#[test]
fn refusal_4_shiba_as_an_alias_of_akita_as_well_is_an_alias_conflict() {
    let refused = taxonomy_with(&[("shiba", "akita")], &[]);
    assert!(
        matches!(refused, Err(Diagnostic::AliasConflict { .. })),
        "{refused:?}"
    );
}

#[test]
fn refusal_5_size_m_as_an_alias_of_m_size_changes_the_key() {
    let refused = taxonomy_with(&[("size:m", "m_size")], &[]);
    assert!(
        matches!(refused, Err(Diagnostic::AliasChangesKey { .. })),
        "{refused:?}"
    );
}
