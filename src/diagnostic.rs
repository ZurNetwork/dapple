//! The diagnostic values every dapple operation returns on refusal.
//!
//! Plain data, with no dependency on other dapple types. Names are the public
//! contract callers match on; hint wording is free text and is not.
//!
//! # Untrusted text
//!
//! Diagnostics echo the text they were given (a tag, a fact, a search term, an
//! alias), held as the text the operation saw. That text may come from the
//! public. A consumer that shows a diagnostic **must escape** it for where it
//! is shown (HTML, a terminal, a log line).

use std::error::Error;
use std::fmt;

/// Why a piece of text is not a valid tag, key, fact or change.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InvalidTagReason {
    /// The text is empty.
    Empty,
    /// The text is longer than the limit.
    TooLong {
        /// The limit, in characters.
        limit: usize,
        /// The number of characters found.
        found: usize,
    },
    /// A character that is not allowed.
    CharacterNotAllowed,
    /// A character that is allowed, but not at that position (`-a`, `<3`).
    NotAllowedAtPosition,
    /// A reserved word.
    ReservedWord,
    /// A bad key.
    BadKey,
    /// A key with no value.
    MissingValue,
}

impl fmt::Display for InvalidTagReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("empty"),
            Self::TooLong { limit, found } => {
                write!(f, "too long: {found} characters, the limit is {limit}")
            }
            Self::CharacterNotAllowed => f.write_str("a character is not allowed"),
            Self::NotAllowedAtPosition => f.write_str("not allowed at that position"),
            Self::ReservedWord => f.write_str("a reserved word"),
            Self::BadKey => f.write_str("a bad key"),
            Self::MissingValue => f.write_str("a missing value"),
        }
    }
}

/// One failing rule: the type name of its ruleset, its name, and its reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleFailure {
    /// The type name of the ruleset the rule belongs to.
    pub ruleset: String,
    /// The rule's name.
    pub rule: String,
    /// Why the rule failed.
    pub reason: String,
}

impl fmt::Display for RuleFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}: {}", self.ruleset, self.rule, self.reason)
    }
}

/// A warning, not a refusal: the depth limit was set above 16.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DepthWarning {
    /// The depth limit that was set.
    pub depth: usize,
}

impl fmt::Display for DepthWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Depth over 16 is not recommended (set to {})",
            self.depth
        )
    }
}

/// A named refusal. Callers match on the variant; the wording of a hint is free
/// text. Positions count characters in the tidied text.
///
/// Echoed text may be untrusted: see the module docs.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Diagnostic {
    /// Text is not a tag, key, fact or change.
    InvalidTag {
        /// Why.
        reason: InvalidTagReason,
        /// Where, as a character position.
        position: usize,
    },
    /// A fact has no key.
    FactWithoutKey {
        /// The fact, as the operation saw it.
        fact: String,
    },
    /// Search text cannot be read.
    InvalidSearch {
        /// Where, as a character position.
        position: usize,
        /// One chosen hint (free text).
        hint: String,
    },
    /// The search text is over its limit.
    SearchTooLong {
        /// The limit.
        limit: usize,
        /// The number found.
        found: usize,
    },
    /// The search nests deeper than its limit.
    SearchTooDeep {
        /// The limit.
        limit: usize,
        /// The number found.
        found: usize,
    },
    /// The search has more terms than its limit.
    SearchTooManyTerms {
        /// The limit.
        limit: usize,
        /// The number found.
        found: usize,
    },
    /// A write would leave the set breaking a rule.
    RuleRefused {
        /// Every failing rule.
        failures: Vec<RuleFailure>,
    },
    /// An implication loop or an alias loop.
    TaxonomyLoop {
        /// The tags in the loop.
        tags: Vec<String>,
    },
    /// One alias source with two targets.
    AliasConflict {
        /// The source.
        source: String,
        /// The first target.
        first_target: String,
        /// The second target.
        second_target: String,
    },
    /// An alias whose sides differ in key.
    AliasChangesKey {
        /// The alias, as the operation saw it.
        alias: String,
    },
    /// An alias or implication uses a protected key.
    ProtectedKey {
        /// The entry, as the operation saw it.
        entry: String,
    },
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTag { reason, position } => {
                write!(f, "invalid tag at {position}: {reason}")
            }
            Self::FactWithoutKey { fact } => write!(f, "fact without a key: {fact}"),
            Self::InvalidSearch { position, hint } => {
                write!(f, "invalid search at {position}: {hint}")
            }
            Self::SearchTooLong { limit, found } => {
                write!(
                    f,
                    "search too long: {found} characters, the limit is {limit}"
                )
            }
            Self::SearchTooDeep { limit, found } => {
                write!(f, "search too deep: {found} levels, the limit is {limit}")
            }
            Self::SearchTooManyTerms { limit, found } => {
                write!(
                    f,
                    "search has too many terms: {found}, the limit is {limit}"
                )
            }
            Self::RuleRefused { failures } => {
                f.write_str("rule refused")?;
                for (i, failure) in failures.iter().enumerate() {
                    f.write_str(if i == 0 { ": " } else { "; " })?;
                    write!(f, "{failure}")?;
                }
                Ok(())
            }
            Self::TaxonomyLoop { tags } => write!(f, "taxonomy loop: {}", tags.join(" -> ")),
            Self::AliasConflict {
                source,
                first_target,
                second_target,
            } => write!(
                f,
                "alias conflict: {source} has two targets, {first_target} and {second_target}"
            ),
            Self::AliasChangesKey { alias } => write!(f, "alias changes the key: {alias}"),
            Self::ProtectedKey { entry } => write!(f, "protected key in: {entry}"),
        }
    }
}

impl Error for Diagnostic {}
