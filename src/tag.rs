//! The `Tag`: one tag's canonical text, the only way into the engine's tag values.

use std::fmt;

use crate::diagnostic::Diagnostic;
use crate::grammar;
use crate::key::Key;
use crate::limits::Limits;
use crate::tidy;
use crate::value::{self, ValueKind};

/// A tag, held as its one canonical text.
///
/// A `Tag` exists only by reading text ([`Tag::read`]), so its text is tidied and reads back as
/// the same `Tag` under the same limits. Tags are equal when their text is, and are ordered by the
/// Unicode scalar order of their text. `fox` and `artist:fox` are different tags.
///
/// What it exposes: [`Tag::as_str`], `Tag::key() -> Option<Key>`, `Tag::key_text() -> Option<&str>`,
/// `Tag::value_text() -> Option<&str>` and `Tag::kind() -> ValueKind`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Tag {
    // Field order matters for the derived `Ord`: the text decides; the key length is a function
    // of the text, so it never has to break a tie.
    text: String,
    /// Byte length of the key (the colon follows it), `None` for a plain tag.
    key_len: Option<usize>,
}

impl Tag {
    /// Reads text into a tag: tidies it, then reads it with the tag grammar.
    ///
    /// `Foo Bar` reads as `foo_bar`. Reading never resolves aliases. Refuses with
    /// [`Diagnostic::InvalidTag`], naming the reason and the position in characters.
    ///
    /// ```
    /// use dapple::{Limits, Tag};
    ///
    /// let tag = Tag::read("Character:did:plc:abc", &Limits::default())?;
    /// assert_eq!(tag.key_text(), Some("character"));
    /// assert_eq!(tag.value_text(), Some("did:plc:abc"));
    /// # Ok::<(), dapple::Diagnostic>(())
    /// ```
    pub fn read(text: &str, limits: &Limits) -> Result<Tag, Diagnostic> {
        let text = tidy::tag(text, limits)?;
        let key_len = grammar::tag::read(&text)?;
        Ok(Tag { text, key_len })
    }

    /// Reads one term that whole-text tidying has already normalised and split: steps 7 and 8
    /// against the tag cap, then the grammar. Positions count characters of the term.
    pub(crate) fn read_term(term: &str, limits: &Limits) -> Result<Tag, Diagnostic> {
        tidy::check_term(term, limits.tag_chars())?;
        let key_len = grammar::tag::read(term)?;
        Ok(Tag {
            text: term.to_owned(),
            key_len,
        })
    }

    /// The canonical text.
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The tag's [`Key`] when it is keyed, `None` for a plain tag.
    ///
    /// The key was read with the tag, so no limits are checked again.
    pub fn key(&self) -> Option<Key> {
        self.key_text().map(Key::from_checked)
    }

    /// The key's text when the tag is keyed (`character` in `character:did:plc:abc`).
    pub fn key_text(&self) -> Option<&str> {
        self.key_len.map(|len| &self.text[..len])
    }

    /// The value's text when the tag is keyed (`did:plc:abc` in `character:did:plc:abc`).
    pub fn value_text(&self) -> Option<&str> {
        self.key_len.map(|len| &self.text[len + 1..])
    }

    /// The kind of the tag's value: a number, a date, or a word. A plain tag has no value and is
    /// a word; so is a keyed tag whose value is neither a number nor a real date.
    ///
    /// ```
    /// use dapple::{Limits, Tag, ValueKind};
    ///
    /// let tag = Tag::read("score:-2.5", &Limits::default())?;
    /// assert!(matches!(tag.kind(), ValueKind::Number(_)));
    /// # Ok::<(), dapple::Diagnostic>(())
    /// ```
    pub fn kind(&self) -> ValueKind {
        self.value_text().map_or(ValueKind::Word, value::kind_of)
    }
}

impl fmt::Debug for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Tag").field(&self.text).finish()
    }
}

impl fmt::Display for Tag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}
