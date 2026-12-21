//! The `Rule` trait and the `Ruleset`: what a consumer attaches to a `TagSet` to say what a valid
//! set is.

use std::fmt;
use std::sync::Arc;

use crate::tagset::TagSet;

/// One rule: a name and one judgement over a set of tags.
///
/// A rule only judges: it never changes the tags, and it sees nothing but the set it is handed
/// (no facts, no taxonomy, no clock). Because rules only judge, their order cannot matter.
///
/// A rule's name says what it checks and on which key, such as `one_per_key(size)`.
/// Rules are shared as `Arc<dyn Rule>`, so a set carrying them clones cheaply.
pub trait Rule: Send + Sync {
    /// The rule's name, such as `one_per_key(size)`.
    fn name(&self) -> String;

    /// `Ok` when the set satisfies the rule, or `Err` with the reason it does not.
    fn scrutinize(&self, tags: &TagSet) -> Result<(), String>;
}

/// A ruleset: a type name (free text, such as `Commission`) plus a list of rules.
///
/// Cloning is cheap: the rules are shared.
#[derive(Clone)]
pub struct Ruleset {
    type_name: String,
    rules: Arc<[Arc<dyn Rule>]>,
}

impl Ruleset {
    /// Makes a ruleset from a type name and its rules. Nothing is judged here.
    pub fn new(
        type_name: impl Into<String>,
        rules: impl IntoIterator<Item = Arc<dyn Rule>>,
    ) -> Ruleset {
        Ruleset {
            type_name: type_name.into(),
            rules: rules.into_iter().collect(),
        }
    }

    /// The type name, as given.
    pub fn type_name(&self) -> &str {
        &self.type_name
    }

    /// The rules, in the order given.
    pub fn rules(&self) -> &[Arc<dyn Rule>] {
        &self.rules
    }
}

impl fmt::Debug for Ruleset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<String> = self.rules.iter().map(|rule| rule.name()).collect();
        f.debug_struct("Ruleset")
            .field("type_name", &self.type_name)
            .field("rules", &names)
            .finish()
    }
}
