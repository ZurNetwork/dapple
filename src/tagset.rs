//! The `TagSet`: a set of distinct tags plus the rulesets it carries.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::rule::Ruleset;
use crate::tag::Tag;

/// A set of distinct tags plus the rulesets it carries.
///
/// A `TagSet` is an immutable value: nothing in it changes after it is made, and cloning it is
/// cheap (the rulesets and their rules are shared). Making one ([`TagSet::new`]) does not judge
/// the tags against the rulesets.
#[derive(Clone, Debug, Default)]
pub struct TagSet {
    // A `BTreeSet` keeps the tags in `Tag` order: the Unicode scalar order of their text.
    tags: BTreeSet<Tag>,
    rulesets: Arc<[Ruleset]>,
}

impl TagSet {
    /// Makes a set from tags and rulesets, without judging them.
    ///
    /// Equal tags collapse into one.
    ///
    /// ```
    /// use dapple::{Limits, Tag, TagSet};
    ///
    /// let limits = Limits::default();
    /// let tags = ["size:m", "anthro", "size:m"]
    ///     .iter()
    ///     .map(|text| Tag::read(text, &limits))
    ///     .collect::<Result<Vec<_>, _>>()?;
    /// let set = TagSet::new(tags, []);
    /// assert_eq!(set.len(), 2);
    /// # Ok::<(), dapple::Diagnostic>(())
    /// ```
    pub fn new(
        tags: impl IntoIterator<Item = Tag>,
        rulesets: impl IntoIterator<Item = Ruleset>,
    ) -> TagSet {
        TagSet {
            tags: tags.into_iter().collect(),
            rulesets: rulesets.into_iter().collect(),
        }
    }

    /// Its tags, sorted by the Unicode scalar value of their text.
    pub fn list(&self) -> Vec<&Tag> {
        self.iter().collect()
    }

    /// Its tags in [`list`](TagSet::list) order, without collecting them.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &Tag> + DoubleEndedIterator {
        self.tags.iter()
    }

    /// Whether the set holds this tag.
    pub fn contains(&self, tag: &Tag) -> bool {
        self.tags.contains(tag)
    }

    /// How many tags the set holds.
    pub fn len(&self) -> usize {
        self.tags.len()
    }

    /// Whether the set holds no tag.
    pub fn is_empty(&self) -> bool {
        self.tags.is_empty()
    }

    /// The rulesets the set carries, in the order given.
    pub fn rulesets(&self) -> &[Ruleset] {
        &self.rulesets
    }
}

/// A `&TagSet` yields its tags in [`list`](TagSet::list) order, so a set goes where a plain
/// collection of `&Tag` does, as in `Search::matches`.
impl<'a> IntoIterator for &'a TagSet {
    type Item = &'a Tag;
    type IntoIter = std::collections::btree_set::Iter<'a, Tag>;

    fn into_iter(self) -> Self::IntoIter {
        self.tags.iter()
    }
}
