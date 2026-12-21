//! Check: judge a `TagSet` as stored against every rule of every ruleset it carries.

use crate::diagnostic::{Diagnostic, RuleFailure};
use crate::tagset::TagSet;

impl TagSet {
    /// Judges the set as stored against every rule of every ruleset it carries.
    ///
    /// Returns `Ok` when every rule is satisfied, or every failing rule (its ruleset's type name,
    /// its name and its reason) in ruleset order, then rule order. Every rule is visited, even
    /// after one fails. The set is never hydrated or changed, so old data that breaks a newer
    /// rule still loads and is found here; the same set always gets the same verdict.
    ///
    /// ```
    /// use dapple::TagSet;
    ///
    /// // A set with no rulesets has nothing to break.
    /// assert!(TagSet::new([], []).check().is_ok());
    /// ```
    pub fn check(&self) -> Result<(), Vec<RuleFailure>> {
        let mut failures = Vec::new();
        for ruleset in self.rulesets() {
            for rule in ruleset.rules() {
                if let Err(reason) = rule.scrutinize(self) {
                    failures.push(RuleFailure {
                        ruleset: ruleset.type_name().to_string(),
                        rule: rule.name(),
                        reason,
                    });
                }
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(failures)
        }
    }
}

/// The judging step Write reuses: the same verdict as [`TagSet::check`], as `RuleRefused`.
pub(crate) fn judge(set: &TagSet) -> Result<(), Diagnostic> {
    set.check()
        .map_err(|failures| Diagnostic::RuleRefused { failures })
}
