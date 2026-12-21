//! The grammar of one tag, over text that is already tidied:
//!
//! ```text
//! tag    = key ':' value  |  plain
//! key    = [a-z0-9][a-z0-9_]*
//! plain  = pfirst prest*     no colon anywhere
//! value  = vfirst vrest*     colons allowed after the first character
//! pfirst = not  : - < > = * ~ ! | &  and not a combining mark
//! vfirst = not  : < > = *            and not a combining mark
//! ```
//!
//! The keyed form is tried first and the key ends at the first colon. A plain tag cannot be
//! `and`, `or` or `not`. Tidying has already refused every character that is not allowed, so the
//! grammar only decides shape.
//!
//! The parsers are `winnow` ones. A refusal is a cut error carrying one label; the label picks
//! the reason, and the position is worked out from the text, never from the parser's offset.

use winnow::ModalResult;
use winnow::Parser;
use winnow::combinator::{alt, cut_err, fail, peek};
use winnow::error::{ContextError, StrContext};
use winnow::token::{any, one_of, rest, take_till, take_while};

use crate::diagnostic::{Diagnostic, InvalidTagReason};
use crate::unicode::{self, GeneralCategory};

const EMPTY: &str = "empty";
const PLAIN_START: &str = "plain-start";
const VALUE_START: &str = "value-start";
const MISSING_VALUE: &str = "missing-value";
const BAD_KEY: &str = "bad-key";
const RESERVED: &str = "reserved";

/// The words a plain tag cannot be: the keywords of a search.
const RESERVED_WORDS: [&str; 3] = ["and", "or", "not"];

/// Reads one tidied tag.
///
/// Returns the byte length of its key when it is keyed (the colon follows it), `None` when it is
/// plain. The whole text must be read.
pub(crate) fn read(tidied: &str) -> Result<Option<usize>, Diagnostic> {
    tag.parse(tidied)
        .map_err(|error| refusal(tidied, error.into_inner()))
}

/// Reads one tidied key: the whole text must be `key`. A refusal is a bad key, or `empty` for no
/// text at all.
pub(crate) fn read_key(tidied: &str) -> Result<(), Diagnostic> {
    if tidied.is_empty() {
        return Err(Diagnostic::InvalidTag {
            reason: InvalidTagReason::Empty,
            position: 0,
        });
    }
    key_parser
        .void()
        .parse(tidied)
        .map_err(|_| Diagnostic::InvalidTag {
            reason: InvalidTagReason::BadKey,
            position: tidied
                .chars()
                .enumerate()
                .find(|&(at, c)| {
                    !(if at == 0 {
                        is_key_first(c)
                    } else {
                        is_key_rest(c)
                    })
                })
                .map_or(0, |(at, _)| at),
        })
}

/// For a term of a list of changes: the byte length of its key when the term is `key '::' value`,
/// the "only" form, and `None` otherwise. The value is not read here.
pub(crate) fn only_key_len(term: &str) -> Option<usize> {
    let (rest, key) = key_parser.parse_peek(term).ok()?;
    rest.starts_with("::").then_some(key.len())
}

/// `key = [a-z0-9][a-z0-9_]*`.
pub(super) fn key_parser<'a>(input: &mut &'a str) -> ModalResult<&'a str> {
    (one_of(is_key_first), take_while(0.., is_key_rest))
        .take()
        .parse_next(input)
}

/// `tag = key ':' value | plain`, the keyed form first.
fn tag(input: &mut &str) -> ModalResult<Option<usize>> {
    alt((keyed.map(Some), plain.map(|()| None))).parse_next(input)
}

/// `key ':' value`. Backtracks while the text is not `key ':'`; after the colon, any failure is
/// final, since a plain tag has no colon to fall back on.
fn keyed(input: &mut &str) -> ModalResult<usize> {
    let key = key_parser.parse_next(input)?;
    ':'.parse_next(input)?;
    cut_err(value).parse_next(input)?;
    Ok(key.len())
}

/// `value = vfirst vrest*`.
fn value(input: &mut &str) -> ModalResult<()> {
    peek(any)
        .context(StrContext::Label(MISSING_VALUE))
        .parse_next(input)?;
    one_of(is_value_first)
        .context(StrContext::Label(VALUE_START))
        .parse_next(input)?;
    rest.void().parse_next(input)
}

/// `plain = pfirst prest*`, with no colon anywhere and not a reserved word.
fn plain(input: &mut &str) -> ModalResult<()> {
    cut_err(peek(any).context(StrContext::Label(EMPTY)))
        .void()
        .parse_next(input)?;
    // A colon at the very start leaves nothing to take: `:x` is not a tag.
    let word =
        cut_err(take_till(1.., ':').context(StrContext::Label(PLAIN_START))).parse_next(input)?;
    // A colon further on means a keyed tag whose key was not one.
    if !input.is_empty() {
        return refuse(BAD_KEY, input);
    }
    if word.chars().next().is_some_and(|c| !is_plain_first(c)) {
        return refuse(PLAIN_START, input);
    }
    if RESERVED_WORDS.contains(&word) {
        return refuse(RESERVED, input);
    }
    Ok(())
}

/// A final failure with one label.
fn refuse(label: &'static str, input: &mut &str) -> ModalResult<()> {
    cut_err(fail.context(StrContext::Label(label))).parse_next(input)
}

fn is_key_first(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit()
}

fn is_key_rest(c: char) -> bool {
    is_key_first(c) || c == '_'
}

fn is_plain_first(c: char) -> bool {
    !matches!(c, ':' | '-' | '<' | '>' | '=' | '*' | '~' | '!' | '|' | '&') && !is_mark(c)
}

fn is_value_first(c: char) -> bool {
    !matches!(c, ':' | '<' | '>' | '=' | '*') && !is_mark(c)
}

/// A combining mark: the kinds the tag characters allow, Mn and Mc.
fn is_mark(c: char) -> bool {
    matches!(
        unicode::general_category(c),
        GeneralCategory::Mn | GeneralCategory::Mc
    )
}

/// The refusal for a failed read: the label gives the reason, the text gives the position, in
/// characters.
fn refusal(text: &str, error: ContextError) -> Diagnostic {
    let label = error.context().find_map(|context| match context {
        StrContext::Label(label) => Some(*label),
        _ => None,
    });
    let (reason, position) = match label {
        Some(EMPTY) => (InvalidTagReason::Empty, 0),
        Some(PLAIN_START) => (InvalidTagReason::NotAllowedAtPosition, 0),
        Some(RESERVED) => (InvalidTagReason::ReservedWord, 0),
        Some(BAD_KEY) => (InvalidTagReason::BadKey, bad_key_position(text)),
        Some(VALUE_START) => (InvalidTagReason::NotAllowedAtPosition, value_position(text)),
        Some(MISSING_VALUE) => (InvalidTagReason::MissingValue, text.chars().count()),
        // Every failure is labelled; were one not, the start is the place to point at.
        _ => (InvalidTagReason::CharacterNotAllowed, 0),
    };
    Diagnostic::InvalidTag { reason, position }
}

/// Where the value starts: just after the first colon.
fn value_position(text: &str) -> usize {
    text.chars().take_while(|&c| c != ':').count() + 1
}

/// The first character before the first colon that cannot be in a key.
fn bad_key_position(text: &str) -> usize {
    text.chars()
        .take_while(|&c| c != ':')
        .enumerate()
        .find(|&(at, c)| {
            !(if at == 0 {
                is_key_first(c)
            } else {
                is_key_rest(c)
            })
        })
        .map_or(0, |(at, _)| at)
}
