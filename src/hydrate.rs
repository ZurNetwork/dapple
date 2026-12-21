//! Hydrate: apply a taxonomy to a set of tags.
//!
//! A worklist, not recursion, so a million-link chain of implications runs on a small stack.

use std::borrow::Borrow;
use std::collections::BTreeSet;

use crate::tag::Tag;
use crate::taxonomy::Taxonomy;

/// The options of an operation. Today only [`Options::derive`]; members can be added later
/// without changing callers, so build one from [`Options::default`] and set what you need.
///
/// ```
/// use dapple::Options;
///
/// assert!(!Options::default().derive);
/// assert!(Options::default().with_derive(true).derive);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Options {
    /// On: hydration adds everything the tags imply, following chains. Off, the default: it
    /// does not. Aliases are replaced either way.
    pub derive: bool,
}

impl Options {
    /// These options with `derive` set.
    #[must_use]
    pub fn with_derive(mut self, derive: bool) -> Options {
        self.derive = derive;
        self
    }
}

/// `dapple::hydrate(tags, &Taxonomy, &Options) -> BTreeSet<Tag>`
///
/// Replaces every alias by its target. If `derive` is on, adds everything the tags imply,
/// following chains, until nothing changes. An empty taxonomy leaves the set as it is.
///
/// The same inputs always give the same set; hydrating the result again gives it back; and no
/// tag is dropped except to replace an alias by its target.
///
/// ```
/// use dapple::{hydrate, Diagnostic, Limits, Options, Tag, Taxonomy};
///
/// let tag = |text| Tag::read(text, &Limits::default());
/// let taxonomy = Taxonomy::build(
///     [(tag("shiba")?, tag("shiba_inu")?)],
///     [(tag("lion")?, tag("feline")?), (tag("feline")?, tag("mammal")?)],
///     [],
/// )?;
/// let start = [tag("lion")?, tag("shiba")?];
///
/// let off = hydrate(&start, &taxonomy, &Options::default());
/// assert_eq!(off.len(), 2);
///
/// let on = hydrate(&start, &taxonomy, &Options::default().with_derive(true));
/// assert_eq!(on.len(), 4);
/// # Ok::<(), Diagnostic>(())
/// ```
pub fn hydrate<I>(tags: I, taxonomy: &Taxonomy, options: &Options) -> BTreeSet<Tag>
where
    I: IntoIterator,
    I::Item: Borrow<Tag>,
{
    let mut set: BTreeSet<Tag> = tags
        .into_iter()
        .map(|tag| taxonomy.resolve(tag.borrow()).clone())
        .collect();
    if !options.derive {
        return set;
    }

    // Implications are stored against resolved tags and name resolved tags, so a resolved set
    // stays resolved. Each tag enters the worklist once, when it first enters the set.
    let mut work: Vec<Tag> = set.iter().cloned().collect();
    while let Some(tag) = work.pop() {
        for implied in taxonomy.implied_by(&tag) {
            if !set.contains(implied) {
                set.insert(implied.clone());
                work.push(implied.clone());
            }
        }
    }
    set
}
