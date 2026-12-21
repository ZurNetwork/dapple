//! The `Change` value and "Read changes": text into a list of changes.

use crate::diagnostic::Diagnostic;
use crate::diagnostic::InvalidTagReason;
use crate::grammar;
use crate::limits::Limits;
use crate::tag::Tag;
use crate::tidy::{self, TidyRefusal};
use crate::unicode;

/// One change to a set of tags.
///
/// Consumers may build changes from tags directly, with no text. Applying changes is the write's
/// work; reading text into them never resolves aliases.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Change {
    /// Put the tag in the set.
    Add(Tag),
    /// Take the tag out of the set.
    Remove(Tag),
    /// Make this keyed tag (`key:value`) the only tag under its key.
    Only(Tag),
}

/// Reads the text of a list of changes into changes, in the order written.
///
/// The text is tidied as a whole (raw text over four times the change-list limit is refused
/// first), refused when longer than the change-list limit, split on whitespace, and each term
/// read: `harness` adds, `-harness` removes, `size::m` is "only" and holds the tag `size:m`. A
/// removal takes one leading `-` off; what is left must be a tag. Positions count characters of
/// the tidied text. Empty or whitespace-only text is refused as empty, at position 0.
///
/// ```
/// use dapple::{Change, Limits, read_changes};
///
/// let changes = read_changes("harness -shiba Size::M", &Limits::default())?;
/// assert!(matches!(&changes[..], [Change::Add(_), Change::Remove(_), Change::Only(_)]));
/// # Ok::<(), dapple::Diagnostic>(())
/// ```
pub fn read_changes(text: &str, limits: &Limits) -> Result<Vec<Change>, Diagnostic> {
    let limit = limits.change_chars();
    let tidied = tidy::text(text, limit).map_err(|refusal| match refusal {
        TidyRefusal::TooLong { limit, found } => Diagnostic::InvalidTag {
            reason: InvalidTagReason::TooLong { limit, found },
            position: limit,
        },
        TidyRefusal::Invalid(diagnostic) => diagnostic,
    })?;

    let mut changes = Vec::new();
    // Characters before the current term; each separator is one character.
    let mut offset = 0;
    for term in tidied.split(unicode::is_white_space) {
        let length = term.chars().count();
        if length > 0 {
            changes.push(read_term(term, offset, limits)?);
        }
        offset += length + 1;
    }
    if changes.is_empty() {
        return Err(Diagnostic::InvalidTag {
            reason: InvalidTagReason::Empty,
            position: 0,
        });
    }
    Ok(changes)
}

/// Reads one term, which starts `offset` characters into the tidied text.
fn read_term(term: &str, offset: usize, limits: &Limits) -> Result<Change, Diagnostic> {
    if let Some(body) = term.strip_prefix('-') {
        return Tag::read_term(body, limits)
            .map(Change::Remove)
            .map_err(|d| shift(d, offset + 1, |at| at));
    }
    if let Some(key_len) = grammar::tag::only_key_len(term) {
        // `key::value` holds the tag `key:value`: the value follows the doubled colon.
        let tag = format!("{}:{}", &term[..key_len], &term[key_len + 2..]);
        return Tag::read_term(&tag, limits)
            .map(Change::Only)
            .map_err(|d| shift(d, offset, |at| if at > key_len { at + 1 } else { at }));
    }
    Tag::read_term(term, limits)
        .map(Change::Add)
        .map_err(|d| shift(d, offset, |at| at))
}

/// Moves a refusal's position from the tag read to the tidied text: `place` maps it within the
/// term, then `offset` characters are added.
fn shift(diagnostic: Diagnostic, offset: usize, place: impl Fn(usize) -> usize) -> Diagnostic {
    match diagnostic {
        Diagnostic::InvalidTag { reason, position } => Diagnostic::InvalidTag {
            reason,
            position: offset + place(position),
        },
        other => other,
    }
}
