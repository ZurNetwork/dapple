//! "Match": whether one set of tags, with the facts passed beside it, matches a [`Search`].
//!
//! No taxonomy is used: a consumer that wants implied tags found matches a hydrated set. Tags and
//! facts are looked at together, as one sorted list of distinct tags, so "only", "has any value"
//! and a comparison see the same thing a tag piece does. The search is walked after its children,
//! with an explicit stack, so a million nested parentheses cost a vector and no calls.

use std::cmp::Ordering;

use crate::fact::Fact;
use crate::tag::Tag;
use crate::value::ValueKind;

use super::Search;
use super::node::{Cmp, Node, NodeId, Operand};

impl Search {
    /// Says whether a set of tags, with the facts passed beside it, matches this search.
    ///
    /// `tags` is anything that yields `&Tag`: a `&TagSet`, a `&BTreeSet<Tag>`, `&Vec<Tag>` or a
    /// slice's `iter()`. Facts are searched under their key like any tag. Nothing is hydrated and
    /// no taxonomy is used; the tags are taken as they are.
    ///
    /// - A tag piece matches when the tags or the facts hold that tag.
    /// - "Only" (`size::m`) matches when the distinct tags and facts under that key are exactly the
    ///   one given.
    /// - "Has any value" (`size:*`) matches when any tag or fact has that key.
    /// - A comparison (`score:>5`) matches when any tag or fact under that key has a value of the
    ///   operand's kind (a number for a number, a date for a date) in range, compared exactly. A
    ///   word value never matches.
    /// - "and", "or" and "not" combine as written.
    ///
    /// The walk uses no recursion, however deeply the search nests.
    ///
    /// ```
    /// use dapple::{Fact, Limits, Tag, TagSet, Taxonomy, read_search};
    ///
    /// let limits = Limits::default();
    /// let tags = ["anthro", "size:m"]
    ///     .iter()
    ///     .map(|text| Tag::read(text, &limits))
    ///     .collect::<Result<Vec<_>, _>>()?;
    /// let set = TagSet::new(tags, []);
    /// let facts = [Fact::read("rating:safe", &limits)?];
    ///
    /// let search = read_search("anthro rating::safe", &limits, &Taxonomy::empty())?;
    /// assert!(search.matches(&set, &facts));
    /// let search = read_search("safe", &limits, &Taxonomy::empty())?;
    /// assert!(!search.matches(&set, &facts));
    /// # Ok::<(), dapple::Diagnostic>(())
    /// ```
    pub fn matches<'a>(&self, tags: impl IntoIterator<Item = &'a Tag>, facts: &'a [Fact]) -> bool {
        let held = Held::new(tags, facts);
        let mut walk = Walk::default();
        walk.push(self.root());
        while let Some(step) = walk.stack.pop() {
            match step {
                Step::Enter(id) => match self.node(id) {
                    Node::And(children) | Node::Or(children) => {
                        walk.stack.push(Step::Leave(id));
                        walk.stack
                            .extend(children.iter().rev().map(|child| Step::Enter(*child)));
                    }
                    Node::Not(child) => {
                        walk.stack.push(Step::Leave(id));
                        walk.stack.push(Step::Enter(*child));
                    }
                    atom => walk.values.push(held.atom(atom)),
                },
                Step::Leave(id) => {
                    let (children, all) = match self.node(id) {
                        Node::And(children) => (children.len(), true),
                        Node::Or(children) => (children.len(), false),
                        // A "not" has one child and flips its value.
                        _ => {
                            let value = walk.values.pop().expect("a child has a value");
                            walk.values.push(!value);
                            continue;
                        }
                    };
                    let from = walk.values.len() - children;
                    let value = if all {
                        walk.values[from..].iter().all(|v| *v)
                    } else {
                        walk.values[from..].iter().any(|v| *v)
                    };
                    walk.values.truncate(from);
                    walk.values.push(value);
                }
            }
        }
        walk.values.pop().expect("the root has a value")
    }
}

/// One step of the walk: reaching a node, or having reached all of its children.
enum Step {
    Enter(NodeId),
    Leave(NodeId),
}

/// The walk's two stacks: what is left to do, and the values of the nodes done, whose children
/// sit just under them.
#[derive(Default)]
struct Walk {
    stack: Vec<Step>,
    values: Vec<bool>,
}

impl Walk {
    fn push(&mut self, id: NodeId) {
        self.stack.push(Step::Enter(id));
    }
}

/// The distinct tags and facts passed to a match, in the order of their text.
///
/// That order keeps every tag under one key in one run: the keyed tags whose text starts with
/// `key:`, with no other tag between them.
struct Held<'a> {
    sorted: Vec<&'a Tag>,
}

impl<'a> Held<'a> {
    fn new(tags: impl IntoIterator<Item = &'a Tag>, facts: &'a [Fact]) -> Self {
        let mut sorted: Vec<&Tag> = tags
            .into_iter()
            .chain(facts.iter().map(Fact::tag))
            .collect();
        sorted.sort_unstable();
        sorted.dedup();
        Held { sorted }
    }

    /// Whether an atom holds. Never called on "and", "or" or "not".
    fn atom(&self, node: &Node) -> bool {
        match node {
            Node::Tag(tag) => self.sorted.binary_search(&tag).is_ok(),
            Node::Only(tag) => match tag.key_text() {
                Some(key) => matches!(self.under(key), [only] if *only == tag),
                None => false,
            },
            Node::HasAny(key) => !self.under(key.as_str()).is_empty(),
            Node::Compare { key, cmp, operand } => self
                .under(key.as_str())
                .iter()
                .any(|tag| in_range(&tag.kind(), *cmp, operand)),
            Node::And(_) | Node::Or(_) | Node::Not(_) => {
                unreachable!("only atoms are looked up")
            }
        }
    }

    /// The tags under `key`, in order.
    fn under(&self, key: &str) -> &[&'a Tag] {
        let prefix = format!("{key}:");
        let from = self
            .sorted
            .partition_point(|tag| tag.as_str() < prefix.as_str());
        let run =
            self.sorted[from..].partition_point(|tag| tag.as_str().starts_with(prefix.as_str()));
        &self.sorted[from..from + run]
    }
}

/// Whether a value is of the operand's kind and in the range the operator asks for.
fn in_range(value: &ValueKind, cmp: Cmp, operand: &Operand) -> bool {
    let order = match (value, operand) {
        (ValueKind::Number(value), Operand::Number(operand)) => value.cmp(operand),
        (ValueKind::Date(value), Operand::Date(operand)) => value.cmp(operand),
        _ => return false,
    };
    match cmp {
        Cmp::Gt => order == Ordering::Greater,
        Cmp::Ge => order != Ordering::Less,
        Cmp::Lt => order == Ordering::Less,
        Cmp::Le => order != Ordering::Greater,
    }
}
