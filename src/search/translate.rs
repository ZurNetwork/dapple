//! "Translate": walk a [`Search`] and call the consumer's [`Translator`] for each piece.
//!
//! The walk is post-order over the search's nodes with an explicit stack and a vector of the
//! fragments built so far, so a million nested parentheses cost two vectors and no calls.

use crate::key::Key;
use crate::tag::Tag;

use super::Search;
use super::node::{Cmp as Comparison, Node, NodeId, Operand};

/// What a consumer implements to turn a [`Search`] into a query for its own storage.
///
/// `dapple` calls one method for each piece of the search and hands back what the translator
/// builds for the whole. It never runs the query: the consumer does that. The trait is
/// synchronous.
///
/// # Correctness
///
/// A translation is correct when it finds what [`Search::matches`] would find in the same tags
/// and facts:
///
/// - a tag piece finds a tag or a fact;
/// - "only", "has any value" and comparisons read tags and facts together;
/// - a comparison applies only to values `dapple` calls numbers or dates, compared exactly (a
///   word value never matches, and a number operand never matches a date).
///
/// [`Tag::kind`] exists so a consumer can record the kind of a value in its own storage.
///
/// # Safety of the query
///
/// A translator **must hand tag text and values to its storage as data** (bound parameters,
/// escaped arguments, structured values), **never pasted into query text**. A search is read
/// from untrusted text; a tag may hold quotes, wildcards, or anything else a query language
/// treats as syntax.
///
/// # Order and errors
///
/// Inner pieces are translated before the piece that holds them, left to right as written. A
/// translator may refuse any piece its storage cannot express by returning its own error;
/// translation stops there and [`Search::translate`] returns that error. No later piece is
/// translated.
pub trait Translator {
    /// What the translator builds for a piece: a query fragment of the consumer's own kind.
    type Fragment;
    /// The translator's own refusal.
    type Error;

    /// A tag piece. The tag is as the taxonomy spells it: aliases are already resolved.
    fn tag(&mut self, tag: &Tag) -> Result<Self::Fragment, Self::Error>;

    /// "Only": the one tag under this keyed tag's key is this tag.
    fn only(&mut self, tag: &Tag) -> Result<Self::Fragment, Self::Error>;

    /// "Has any value": some tag or fact has this key.
    fn has_any(&mut self, key: &Key) -> Result<Self::Fragment, Self::Error>;

    /// A comparison of the values under `key` with `operand`, which is `dapple`'s own number or
    /// date.
    fn compare(
        &mut self,
        key: &Key,
        comparison: Comparison,
        operand: &Operand,
    ) -> Result<Self::Fragment, Self::Error>;

    /// "And": every one of two or more fragments holds, in written order. Nested "and"s arrive
    /// already flattened into one list.
    fn and(&mut self, fragments: Vec<Self::Fragment>) -> Result<Self::Fragment, Self::Error>;

    /// "Or": at least one of two or more fragments holds, in written order. Nested "or"s arrive
    /// already flattened into one list.
    fn or(&mut self, fragments: Vec<Self::Fragment>) -> Result<Self::Fragment, Self::Error>;

    /// "Not": the fragment does not hold. A run of "not"s arrives already reduced, so the
    /// fragment is never itself the result of a `not` call made for the same run.
    fn not(&mut self, fragment: Self::Fragment) -> Result<Self::Fragment, Self::Error>;
}

/// One step of the walk: reaching a node, or having translated all of its children.
enum Step {
    Enter(NodeId),
    Leave(NodeId),
}

impl Search {
    /// Translates this search by calling `translator` for each piece, inner pieces first, and
    /// returns what it builds for the whole, or the translator's own error.
    ///
    /// The walk uses no recursion, however deeply the search nests. See [`Translator`] for what
    /// each call is handed and what a correct translation is.
    ///
    /// ```
    /// use dapple::{Comparison, Key, Limits, Operand, Tag, Taxonomy, Translator, read_search};
    ///
    /// struct Text;
    /// impl Translator for Text {
    ///     type Fragment = String;
    ///     type Error = std::convert::Infallible;
    ///     fn tag(&mut self, t: &Tag) -> Result<String, Self::Error> { Ok(t.as_str().into()) }
    ///     fn only(&mut self, t: &Tag) -> Result<String, Self::Error> { Ok(format!("only {t}")) }
    ///     fn has_any(&mut self, k: &Key) -> Result<String, Self::Error> { Ok(format!("{k}:*")) }
    ///     fn compare(&mut self, k: &Key, c: Comparison, o: &Operand)
    ///         -> Result<String, Self::Error> { Ok(format!("{k} {c:?} {o:?}")) }
    ///     fn and(&mut self, f: Vec<String>) -> Result<String, Self::Error> {
    ///         Ok(format!("({})", f.join(" and ")))
    ///     }
    ///     fn or(&mut self, f: Vec<String>) -> Result<String, Self::Error> {
    ///         Ok(format!("({})", f.join(" or ")))
    ///     }
    ///     fn not(&mut self, f: String) -> Result<String, Self::Error> { Ok(format!("not {f}")) }
    /// }
    ///
    /// let search = read_search("anthro gay", &Limits::default(), &Taxonomy::empty())?;
    /// assert_eq!(search.translate(&mut Text), Ok("(anthro and gay)".to_owned()));
    /// # Ok::<(), dapple::Diagnostic>(())
    /// ```
    pub fn translate<T: Translator>(&self, translator: &mut T) -> Result<T::Fragment, T::Error> {
        let mut stack = vec![Step::Enter(self.root())];
        let mut fragments: Vec<T::Fragment> = Vec::new();
        while let Some(step) = stack.pop() {
            match step {
                Step::Enter(id) => match self.node(id) {
                    Node::And(children) | Node::Or(children) => {
                        stack.push(Step::Leave(id));
                        // Pushed in reverse, so the first child is translated first.
                        stack.extend(children.iter().rev().map(|child| Step::Enter(*child)));
                    }
                    Node::Not(child) => {
                        stack.push(Step::Leave(id));
                        stack.push(Step::Enter(*child));
                    }
                    Node::Tag(tag) => fragments.push(translator.tag(tag)?),
                    Node::Only(tag) => fragments.push(translator.only(tag)?),
                    Node::HasAny(key) => fragments.push(translator.has_any(key)?),
                    Node::Compare { key, cmp, operand } => {
                        fragments.push(translator.compare(key, *cmp, operand)?)
                    }
                },
                Step::Leave(id) => {
                    let fragment = match self.node(id) {
                        Node::And(children) => {
                            let from = fragments.len() - children.len();
                            translator.and(fragments.split_off(from))?
                        }
                        Node::Or(children) => {
                            let from = fragments.len() - children.len();
                            translator.or(fragments.split_off(from))?
                        }
                        Node::Not(_) => {
                            let inner = fragments.pop().expect("a child has a fragment");
                            translator.not(inner)?
                        }
                        _ => unreachable!("only a piece with children is left"),
                    };
                    fragments.push(fragment);
                }
            }
        }
        Ok(fragments.pop().expect("the root has a fragment"))
    }
}
