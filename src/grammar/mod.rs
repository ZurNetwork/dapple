//! The grammars, read with `winnow` as a private backend.
//!
//! Nothing in here is public and no `winnow` type crosses a `pub(crate)` signature: the entries
//! take tidied text and hand back plain values and [`Diagnostic`]s. The readers of changes and
//! searches reuse [`tag::read`] on a term they have already tidied and split.
//!
//! [`Diagnostic`]: crate::Diagnostic

pub(crate) mod search;
pub(crate) mod tag;
