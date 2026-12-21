//! The nodes of a `Search`: a flat vector, each node naming its children by index.
//!
//! Nothing here holds a node inside a node, so dropping, cloning or printing a search is a loop
//! over a vector, never a walk down a chain: a million parentheses build a shape a million deep
//! that costs the same stack as one tag. Matching and translating walk it with an
//! explicit stack, from [`Search::root`](super::Search::root).
//!
//! What the reader builds: `And` and `Or` hold two or more children in written order; a group
//! or a list of one is the child itself; `Not` never holds a `Not`, so a run of "not"s is one or
//! none; "has any value" and the comparisons carry a [`Key`], never a tag.

// The walkers that read these come in later tasks.
#![allow(dead_code)]

use crate::key::Key;
use crate::tag::Tag;
use crate::value::{Date, Number};

/// A node's place in its search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NodeId(pub(super) usize);

impl NodeId {
    /// The index into the search's node vector.
    pub(crate) fn index(self) -> usize {
        self.0
    }
}

/// A comparison operator, handed to a translator as [`Comparison`](crate::Comparison).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmp {
    /// `>`
    Gt,
    /// `>=`
    Ge,
    /// `<`
    Lt,
    /// `<=`
    Le,
}

/// What a comparison compares against: a number or a date, never a word. Handed to a translator
/// as `dapple`'s own value.
///
/// Shape: `dapple::Operand { Number(Number), Date(Date) }`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operand {
    /// A number, compared exactly.
    Number(Number),
    /// A real calendar date.
    Date(Date),
}

/// One node of a search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Node {
    /// Every child holds. Two or more children.
    And(Vec<NodeId>),
    /// At least one child holds. Two or more children.
    Or(Vec<NodeId>),
    /// The child does not hold. The child is never a `Not`.
    Not(NodeId),
    /// The set has this tag, as the taxonomy spells it (a plain or a keyed tag).
    Tag(Tag),
    /// "Only": the one tag under its key is this keyed tag, as the taxonomy spells it.
    Only(Tag),
    /// "Has any value": the set has some tag under this key. Not alias-resolved.
    HasAny(Key),
    /// The set has a tag under `key` whose value is a number or date in range. Not
    /// alias-resolved.
    Compare {
        key: Key,
        cmp: Cmp,
        operand: Operand,
    },
}
