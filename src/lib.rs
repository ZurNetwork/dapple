//! `dapple` is a tag engine: a pure Rust library that is handed values and hands values back.
//! It stores nothing, keeps no state between calls, and knows no application. A consumer keeps
//! its own tags, facts and rules and asks `dapple` to read, judge, hydrate and match them.
//!
//! # The pieces
//!
//! - [`Tag`]: one tag, read from text into its single canonical form.
//! - [`Key`]: the part of a keyed tag before the colon, such as `size` in `size:m`.
//! - [`Fact`]: a keyed tag the consumer records about a subject, kept beside its set and never
//!   part of it; a search finds it like a tag.
//! - [`TagSet`]: a snapshot of tags together with the rulesets that judge it.
//! - [`Rule`] and [`Ruleset`]: a rule judges a whole set; a ruleset names a group of rules. The
//!   ready-made rules are in [`rules`] (`one_per_key`, `reserved_key`, `max_tags`).
//! - [`Taxonomy`]: aliases, implications and protected keys, built once and sound.
//! - [`hydrate`] and [`Options`]: replace aliases by their targets and, with `derive` on, add
//!   everything the tags imply.
//! - [`read_changes`] and [`TagSet::write`]: read text such as `size::l -harness` into changes,
//!   apply them, and keep the result only if every rule accepts it.
//! - [`read_search`] and [`Search`]: read text into a search and say whether a set and its facts
//!   match it ([`Search::matches`]).
//! - [`Translator`]: what a consumer implements to turn a [`Search`] into a query for its own
//!   storage ([`Search::translate`]); `dapple` never runs the query.
//! - [`Limits`]: the sizes `dapple` accepts for tags, searches and changes.
//! - [`Diagnostic`]: the named refusal that every failing operation returns.
//!
//! # Left to the consumer
//!
//! Version 0.1 offers no suggestions, no sorting, no rule about who may tag or see, and no tag
//! descriptions. For safety a consumer must itself:
//!
//! - hand `dapple` only the tags and facts the viewer may see;
//! - pass tag text to its storage as data, never pasted into query text, inside its
//!   [`Translator`];
//! - name its fact keys as protected in the [`Taxonomy`].
//!
//! # Example
//!
//! ```
//! use std::sync::Arc;
//! use dapple::rules::one_per_key;
//! use dapple::{
//!     Diagnostic, Fact, Key, Limits, Options, Rule, Ruleset, Tag, TagSet, Taxonomy, hydrate,
//!     read_changes, read_search,
//! };
//!
//! let limits = Limits::default();
//! let tag = |text| Tag::read(text, &limits);
//!
//! // Read tags into a set that carries a one-per-key rule on `size`.
//! let card = Ruleset::new(
//!     "Card",
//!     [Arc::new(one_per_key(Key::read("size", &limits)?)) as Arc<dyn Rule>],
//! );
//! let set = TagSet::new([tag("anthro")?, tag("size:m")?], [card]);
//!
//! // A second `size` is refused; `size::l` ("only") replaces the first.
//! let second = read_changes("size:l", &limits)?;
//! let refused = set.write(&second, &Taxonomy::empty(), &Options::default());
//! assert!(matches!(refused, Err(Diagnostic::RuleRefused { .. })));
//! let only = read_changes("size::l", &limits)?;
//! assert!(set.write(&only, &Taxonomy::empty(), &Options::default()).is_ok());
//!
//! // Hydrate with a small taxonomy: `shiba` is an alias and `lion` implies `feline`. The
//! // fact key `rating` is protected, so no alias or implication may use it.
//! let taxonomy = Taxonomy::build(
//!     [(tag("shiba")?, tag("shiba_inu")?)],
//!     [(tag("lion")?, tag("feline")?)],
//!     [Key::read("rating", &limits)?],
//! )?;
//! let derive = Options::default().with_derive(true);
//! let hydrated = hydrate([tag("lion")?, tag("shiba")?], &taxonomy, &derive);
//! assert_eq!(hydrated.len(), 3); // lion, feline, shiba_inu
//!
//! // Read a search with the taxonomy and match it against the tags and the facts.
//! let search = read_search("feline rating:safe -harness", &limits, &taxonomy)?;
//! let facts = [Fact::read("rating:safe", &limits)?];
//! assert!(search.matches(&hydrated, &facts));
//! # Ok::<(), Diagnostic>(())
//! ```

mod change;
mod check;
mod diagnostic;
mod fact;
mod grammar;
mod hydrate;
mod key;
mod limits;
mod rule;
pub mod rules;
mod search;
mod tag;
mod tagset;
mod taxonomy;
mod tidy;
mod unicode;
mod value;
mod write;

pub use change::{Change, read_changes};
pub use diagnostic::{DepthWarning, Diagnostic, InvalidTagReason, RuleFailure};
pub use fact::Fact;
pub use hydrate::{Options, hydrate};
pub use key::Key;
pub use limits::Limits;
pub use rule::{Rule, Ruleset};
pub use search::{Comparison, Operand, Search, Translator, read_search};
pub use tag::Tag;
pub use tagset::TagSet;
pub use taxonomy::Taxonomy;
pub use value::{Date, Number, ValueKind};
