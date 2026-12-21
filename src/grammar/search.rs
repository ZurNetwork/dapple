//! The shape of one search term, over text that is already tidied and has lost its leading `-`s:
//!
//! ```text
//! atom    = key '::' value  |  key ':' cmp operand  |  key ':*'  |  tag
//! cmp     = '>=' | '<=' | '>' | '<'
//! ```
//!
//! This reads only the shape: which of the four forms a term is written as, and the pieces of
//! the three keyed ones. Whether a value is a tag, a number or a date is for the caller, which
//! reads the pieces with the tag grammar and the value readers. Anything that is not one of the
//! three keyed forms is a plain or keyed tag, and the tag grammar judges it.

use winnow::ModalResult;
use winnow::Parser;
use winnow::combinator::{alt, eof, preceded};
use winnow::token::rest;

use super::tag::key_parser;
use crate::search::node::Cmp;

/// How a term is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape<'a> {
    /// `key::value`: the only tag under `key` is `key:value`. The value is not read here.
    Only { key: &'a str, value: &'a str },
    /// `key:*`.
    HasAny { key: &'a str },
    /// `key:` cmp operand. The operand is not read here.
    Compare {
        key: &'a str,
        cmp: Cmp,
        operand: &'a str,
    },
    /// Anything else: a tag, or text that is refused as one.
    Tag,
}

/// Tells how one tidied term is written.
pub(crate) fn shape(term: &str) -> Shape<'_> {
    keyed.parse(term).unwrap_or(Shape::Tag)
}

/// `key ':'` and then one of the three forms. Backtracks, so `shape` falls back to a tag.
fn keyed<'a>(input: &mut &'a str) -> ModalResult<Shape<'a>> {
    let key = key_parser.parse_next(input)?;
    ':'.parse_next(input)?;
    alt((
        preceded(':', rest).map(|value| Shape::Only { key, value }),
        ('*', eof).map(|_| Shape::HasAny { key }),
        (comparison, rest).map(|(cmp, operand)| Shape::Compare { key, cmp, operand }),
    ))
    .parse_next(input)
}

fn comparison(input: &mut &str) -> ModalResult<Cmp> {
    alt((
        ">=".value(Cmp::Ge),
        "<=".value(Cmp::Le),
        ">".value(Cmp::Gt),
        "<".value(Cmp::Lt),
    ))
    .parse_next(input)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_three_keyed_forms() {
        assert_eq!(
            shape("size::m"),
            Shape::Only {
                key: "size",
                value: "m"
            }
        );
        assert_eq!(shape("size:*"), Shape::HasAny { key: "size" });
        assert_eq!(
            shape("score:>=-5"),
            Shape::Compare {
                key: "score",
                cmp: Cmp::Ge,
                operand: "-5"
            }
        );
        assert_eq!(
            shape("score:<2.5"),
            Shape::Compare {
                key: "score",
                cmp: Cmp::Lt,
                operand: "2.5"
            }
        );
    }

    #[test]
    fn the_first_colon_ends_the_key_and_only_keeps_the_rest() {
        assert_eq!(
            shape("a::b::c"),
            Shape::Only {
                key: "a",
                value: "b::c"
            }
        );
        // Refused later, as the tag `a::b`, whose value starts with a colon.
        assert_eq!(
            shape("a:::b"),
            Shape::Only {
                key: "a",
                value: ":b"
            }
        );
    }

    #[test]
    fn everything_else_is_left_to_the_tag_grammar() {
        for term in [
            "shiba",
            "rating:safe",
            "size:*x",
            "size:",
            "key:=5",
            "<3",
            "*",
            "-a",
            ":x",
            "did:plc:abc",
        ] {
            assert_eq!(shape(term), Shape::Tag, "{term}");
        }
    }

    #[test]
    fn a_comparison_may_have_no_operand() {
        assert_eq!(
            shape("score:>"),
            Shape::Compare {
                key: "score",
                cmp: Cmp::Gt,
                operand: ""
            }
        );
    }
}
