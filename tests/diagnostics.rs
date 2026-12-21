use dapple::{DepthWarning, Diagnostic, InvalidTagReason, RuleFailure};
use std::error::Error;

fn s(t: &str) -> String {
    t.to_string()
}

#[test]
fn invalid_tag_carries_reason_and_position() {
    let reasons = [
        InvalidTagReason::Empty,
        InvalidTagReason::TooLong {
            limit: 255,
            found: 300,
        },
        InvalidTagReason::CharacterNotAllowed,
        InvalidTagReason::NotAllowedAtPosition,
        InvalidTagReason::ReservedWord,
        InvalidTagReason::BadKey,
        InvalidTagReason::MissingValue,
    ];
    for reason in reasons {
        let d = Diagnostic::InvalidTag {
            reason: reason.clone(),
            position: 3,
        };
        match &d {
            Diagnostic::InvalidTag {
                reason: r,
                position,
            } => {
                assert_eq!(r, &reason);
                assert_eq!(*position, 3);
            }
            _ => panic!("wrong variant"),
        }
        assert!(!d.to_string().is_empty());
    }
}

#[test]
fn every_diagnostic_is_built_and_rendered() {
    let all = vec![
        Diagnostic::FactWithoutKey { fact: s("x") },
        Diagnostic::InvalidSearch {
            position: 0,
            hint: s("expected a tag"),
        },
        Diagnostic::SearchTooLong {
            limit: 4096,
            found: 5000,
        },
        Diagnostic::SearchTooDeep {
            limit: 16,
            found: 17,
        },
        Diagnostic::SearchTooManyTerms {
            limit: 40,
            found: 41,
        },
        Diagnostic::RuleRefused {
            failures: vec![RuleFailure {
                ruleset: s("Rs"),
                rule: s("r"),
                reason: s("why"),
            }],
        },
        Diagnostic::TaxonomyLoop {
            tags: vec![s("a"), s("b"), s("a")],
        },
        Diagnostic::AliasConflict {
            source: s("a"),
            first_target: s("b"),
            second_target: s("c"),
        },
        Diagnostic::AliasChangesKey {
            alias: s("k:a = j:a"),
        },
        Diagnostic::ProtectedKey {
            entry: s("score:a"),
        },
    ];
    for d in &all {
        assert!(!d.to_string().is_empty());
        let e: &dyn Error = d;
        let _ = e.to_string();
    }
    assert_eq!(
        all[2],
        Diagnostic::SearchTooLong {
            limit: 4096,
            found: 5000
        }
    );
}

#[test]
fn rule_refused_lists_every_failure() {
    let d = Diagnostic::RuleRefused {
        failures: vec![
            RuleFailure {
                ruleset: s("A"),
                rule: s("one"),
                reason: s("r1"),
            },
            RuleFailure {
                ruleset: s("B"),
                rule: s("two"),
                reason: s("r2"),
            },
        ],
    };
    let text = d.to_string();
    assert!(text.contains('A') && text.contains("one") && text.contains("r1"));
    assert!(text.contains('B') && text.contains("two") && text.contains("r2"));
}

#[test]
fn depth_warning_is_a_value_not_a_diagnostic() {
    let w = DepthWarning { depth: 20 };
    assert_eq!(w.depth, 20);
    assert!(w.to_string().contains("Depth over 16 is not recommended"));
}
