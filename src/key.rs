//! The `Key`: the part of a keyed tag before its first colon, read on its own.

use std::fmt;

use crate::diagnostic::Diagnostic;
use crate::grammar;
use crate::limits::Limits;
use crate::tidy;

/// A key, held as its canonical text: `[a-z0-9][a-z0-9_]*`.
///
/// A `Key` exists only by reading text ([`Key::read`]) or from a keyed [`Tag`](crate::Tag), so its
/// text is tidied and matches the key grammar. Keys are equal when their text is, and are ordered
/// by it.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key {
    text: String,
}

impl Key {
    /// Reads text into a key: tidies it like a tag (so it takes the limits), then requires the
    /// whole text to match `[a-z0-9][a-z0-9_]*`.
    ///
    /// `Size` reads as `size`. Refuses with [`Diagnostic::InvalidTag`]: the reason is
    /// [`InvalidTagReason::BadKey`](crate::InvalidTagReason::BadKey) for text that is not a key
    /// (`size:`, `-size`, `_size`, `size-x`), `Empty` for no text, or the tidying's own reason.
    ///
    /// ```
    /// use dapple::{Key, Limits};
    ///
    /// assert_eq!(Key::read("Size", &Limits::default())?.as_str(), "size");
    /// assert!(Key::read("size-x", &Limits::default()).is_err());
    /// # Ok::<(), dapple::Diagnostic>(())
    /// ```
    pub fn read(text: &str, limits: &Limits) -> Result<Key, Diagnostic> {
        let text = tidy::tag(text, limits)?;
        grammar::tag::read_key(&text)?;
        Ok(Key { text })
    }

    /// The key of a tag that has already been read: its text is tidied and within the limits.
    pub(crate) fn from_checked(text: &str) -> Key {
        Key {
            text: text.to_owned(),
        }
    }

    /// The canonical text.
    pub fn as_str(&self) -> &str {
        &self.text
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Key").field(&self.text).finish()
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}
