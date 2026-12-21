//! The `Fact`: a keyed value in tag shape that a consumer passes beside a set of tags.

use std::fmt;

use crate::diagnostic::Diagnostic;
use crate::key::Key;
use crate::limits::Limits;
use crate::tag::Tag;

/// A fact, held as a keyed [`Tag`].
///
/// A `Fact` exists only by reading text ([`Fact::read`]), so it is tidied, reads as a tag and has
/// a key. Facts are equal when their tags are, and are ordered like them. They are never put in a
/// `TagSet`: the consumer passes them beside one.
///
/// What it exposes: `Fact::tag() -> &Tag` and `Fact::key() -> Key`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fact {
    tag: Tag,
}

impl Fact {
    /// Reads text into a fact: reads it exactly as a tag, then requires a key.
    ///
    /// `Rating:Safe` reads as `rating:safe`. Refuses with [`Diagnostic::InvalidTag`] when the text
    /// is not a tag, and with [`Diagnostic::FactWithoutKey`] carrying the fact's tidied text when
    /// it reads as a plain tag (`safe`).
    ///
    /// ```
    /// use dapple::{Diagnostic, Fact, Limits};
    ///
    /// let fact = Fact::read("Rating:Safe", &Limits::default())?;
    /// assert_eq!(fact.tag().as_str(), "rating:safe");
    /// assert_eq!(fact.key().as_str(), "rating");
    /// assert!(matches!(
    ///     Fact::read("safe", &Limits::default()),
    ///     Err(Diagnostic::FactWithoutKey { .. })
    /// ));
    /// # Ok::<(), dapple::Diagnostic>(())
    /// ```
    pub fn read(text: &str, limits: &Limits) -> Result<Fact, Diagnostic> {
        let tag = Tag::read(text, limits)?;
        if tag.key_text().is_none() {
            return Err(Diagnostic::FactWithoutKey {
                fact: tag.as_str().to_owned(),
            });
        }
        Ok(Fact { tag })
    }

    /// The fact as a tag, which Match treats it as under its key.
    pub fn tag(&self) -> &Tag {
        &self.tag
    }

    /// The fact's [`Key`]; every fact has one.
    pub fn key(&self) -> Key {
        match self.tag.key() {
            Some(key) => key,
            None => unreachable!("a fact is read only from a keyed tag"),
        }
    }
}

impl fmt::Debug for Fact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Fact").field(&self.tag.as_str()).finish()
    }
}

impl fmt::Display for Fact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.tag.as_str())
    }
}
