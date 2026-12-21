//! The five limits every reader checks text against.
//!
//! Plain `usize` values in a `Copy` type, passed by reference to every reader.
//! `dapple` holds no ceiling on any of them and enforces none here: the tidying,
//! tag, change and search readers do. Setting depth above 16 hands back a
//! [`DepthWarning`] with the limits; the consumer prints it, since `dapple`
//! writes to no log.

use crate::diagnostic::DepthWarning;

/// The depth above which a [`DepthWarning`] is handed back.
const RECOMMENDED_DEPTH: usize = 16;

/// The five limits, in characters or counts, with their defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    tag_chars: usize,
    search_terms: usize,
    search_depth: usize,
    search_chars: usize,
    change_chars: usize,
}

impl Default for Limits {
    /// 255 characters per tag, 40 search terms, depth 16, 4,096 search
    /// characters and 16,384 change-list characters (the last two after tidying).
    fn default() -> Self {
        Self {
            tag_chars: 255,
            search_terms: 40,
            search_depth: RECOMMENDED_DEPTH,
            search_chars: 4_096,
            change_chars: 16_384,
        }
    }
}

impl Limits {
    /// Builds the limits from five numbers, in the order of the accessors.
    ///
    /// Returns a [`DepthWarning`] with them when `search_depth` is above 16.
    pub fn new(
        tag_chars: usize,
        search_terms: usize,
        search_depth: usize,
        search_chars: usize,
        change_chars: usize,
    ) -> (Self, Option<DepthWarning>) {
        Self {
            tag_chars,
            search_terms,
            search_chars,
            change_chars,
            ..Self::default()
        }
        .with_search_depth(search_depth)
    }

    /// Sets the characters allowed in one tag.
    #[must_use]
    pub fn with_tag_chars(mut self, n: usize) -> Self {
        self.tag_chars = n;
        self
    }

    /// Sets the terms allowed in one search.
    #[must_use]
    pub fn with_search_terms(mut self, n: usize) -> Self {
        self.search_terms = n;
        self
    }

    /// Sets the nesting depth allowed in a search.
    ///
    /// Above 16 the limits come back with a [`DepthWarning`] for the consumer
    /// to print; the value is kept either way.
    #[must_use]
    pub fn with_search_depth(mut self, n: usize) -> (Self, Option<DepthWarning>) {
        self.search_depth = n;
        let warning = (n > RECOMMENDED_DEPTH).then_some(DepthWarning { depth: n });
        (self, warning)
    }

    /// Sets the characters of search text allowed, after tidying.
    #[must_use]
    pub fn with_search_chars(mut self, n: usize) -> Self {
        self.search_chars = n;
        self
    }

    /// Sets the characters of a list of changes allowed, after tidying.
    #[must_use]
    pub fn with_change_chars(mut self, n: usize) -> Self {
        self.change_chars = n;
        self
    }

    /// Characters allowed in one tag.
    pub fn tag_chars(&self) -> usize {
        self.tag_chars
    }

    /// Terms allowed in one search.
    pub fn search_terms(&self) -> usize {
        self.search_terms
    }

    /// Nesting depth allowed in a search.
    pub fn search_depth(&self) -> usize {
        self.search_depth
    }

    /// Characters of search text allowed, after tidying.
    pub fn search_chars(&self) -> usize {
        self.search_chars
    }

    /// Characters of a list of changes allowed, after tidying.
    pub fn change_chars(&self) -> usize {
        self.change_chars
    }
}
