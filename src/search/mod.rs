//! The `Search` value and "Read a search".

mod matching;
pub(crate) mod node;
mod read;
mod translate;

pub use node::{Cmp as Comparison, Operand};
pub use read::read_search;
pub use translate::Translator;

use node::{Node, NodeId};

/// A search, read from text and closed: a consumer cannot see inside it or build one by hand.
///
/// It is held as a flat vector of nodes, so cloning, printing and dropping one take a loop and
/// no recursion, however deeply its text nested.
#[derive(Debug, Clone)]
// Matching and translating read the nodes.
#[allow(dead_code)]
pub struct Search {
    nodes: Vec<Node>,
    root: NodeId,
}

#[allow(dead_code)]
impl Search {
    /// The node the whole search is.
    pub(crate) fn root(&self) -> NodeId {
        self.root
    }

    /// One node, by its place.
    pub(crate) fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.index()]
    }
}
