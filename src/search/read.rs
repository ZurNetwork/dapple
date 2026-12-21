//! "Read a search": text, limits and a taxonomy into a closed [`Search`], or a refusal.
//!
//! Two parts. The [`Scanner`] cuts the tidied text into terms by one rule: white
//! space separates terms, `(` and `)` are terms by themselves. The [`Reader`] takes the terms one
//! at a time and builds the nodes with an explicit stack, so nothing here recurses: a million
//! parentheses cost a million small frames in a vector, not a million calls. One term that is an
//! atom is read by the tag grammar and the shape reader in `grammar`.
//!
//! The reading order is the text order. The length check comes first; then every problem is
//! reported when its term is reached, so the first one in the text is the one given. The term
//! and depth limits are reported when the atom or the parenthesis that passes them is reached, and
//! name the number found at that point (the limit plus one).

use crate::diagnostic::{Diagnostic, InvalidTagReason};
use crate::grammar::search::{Shape, shape};
use crate::key::Key;
use crate::limits::Limits;
use crate::tag::Tag;
use crate::taxonomy::Taxonomy;
use crate::tidy::{self, TidyRefusal};
use crate::unicode;
use crate::value::{parse_date, parse_number};

use super::Search;
use super::node::{Node, NodeId, Operand};

/// Reads search text into a [`Search`].
///
/// The text is tidied as a whole (raw text over four times the search limit is refused first),
/// refused when longer than the search limit, split into terms and read:
///
/// - terms are separated by white space; `(` and `)` are terms by themselves, a `(` following the
///   start, white space, another `(` or a term of only `-`s, a `)` followed by the end, white space
///   or `)`;
/// - the exact terms `and`, `or` and `not` are keywords, and each leading `-` of a term is a "not";
///   a term of only `-`s must stand before a `(`;
/// - every other term is one atom: `key::value` ("only"), `key:` cmp operand (a number or a date),
///   `key:*` ("has any value") or a tag, each tag and value passing the tag character and length
///   checks;
/// - "not" binds tightest, then "and", then "or"; terms side by side mean "and".
///
/// A tag term and the tag inside "only" are resolved with `taxonomy`; "has any value" and
/// comparisons are not. The result is flat: lists of "and" and "or", none holding a list of its
/// own kind directly, and a run of "not"s reduced to one or none. Nothing is read, matched or dropped with recursion, whatever the nesting.
///
/// Refuses with [`Diagnostic::SearchTooLong`], [`Diagnostic::SearchTooManyTerms`] (more atoms than
/// the term limit), [`Diagnostic::SearchTooDeep`] (parentheses nested deeper than the depth limit;
/// no parentheses is depth 0) or [`Diagnostic::InvalidSearch`], which carries a position in
/// characters of the tidied text (of the raw text for a character that normalises into white
/// space) and a hint. A problem with a term is reported at the start of the term, one with
/// something missing at the end of the text: just after the last term, so 0 for an empty search.
/// The limits are reported with the number found where the limit is passed.
///
/// ```
/// use dapple::{Diagnostic, Limits, Taxonomy, read_search};
///
/// let limits = Limits::default();
/// assert!(read_search("((anthro or human) and gay) or straight", &limits, &Taxonomy::empty()).is_ok());
/// let refused = read_search("anthro and", &limits, &Taxonomy::empty());
/// assert!(matches!(refused, Err(Diagnostic::InvalidSearch { position: 10, .. })));
/// ```
pub fn read_search(text: &str, limits: &Limits, taxonomy: &Taxonomy) -> Result<Search, Diagnostic> {
    let tidied = tidy::text(text, limits.search_chars()).map_err(|refusal| match refusal {
        TidyRefusal::TooLong { limit, found } => Diagnostic::SearchTooLong { limit, found },
        TidyRefusal::Invalid(diagnostic) => match diagnostic {
            Diagnostic::InvalidTag { position, .. } => {
                invalid(position, "a character is not allowed")
            }
            other => other,
        },
    })?;

    let mut scanner = Scanner::new(&tidied);
    let mut reader = Reader::new(limits, taxonomy);
    while let Some(token) = scanner.next_token() {
        reader.take(token)?;
    }
    reader.finish(scanner.end())
}

fn invalid(position: usize, hint: impl Into<String>) -> Diagnostic {
    Diagnostic::InvalidSearch {
        position,
        hint: hint.into(),
    }
}

// The scanner.

/// A term, and where it starts, in characters of the tidied text.
struct Token<'a> {
    kind: Kind<'a>,
    at: usize,
}

enum Kind<'a> {
    /// `(`; `spaced` is whether it follows the start, white space, a `(` or a term of only `-`s.
    Open { spaced: bool },
    /// `)`; `spaced` is whether it is followed by the end, white space or a `)`.
    Close { spaced: bool },
    /// Any other run of characters, not yet read.
    Word(&'a str),
}

/// What came just before the scanner's place, for the rule about `(`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Before {
    /// The start of the text, or white space.
    Gap,
    Open,
    Close,
    /// A term of only `-`s.
    Dashes,
    /// Any other term.
    Word,
}

struct Scanner<'a> {
    text: &'a str,
    /// Byte offset of the next character.
    byte: usize,
    /// Characters before the next character.
    at: usize,
    before: Before,
    /// Where the last term ended, in characters.
    end: usize,
}

impl<'a> Scanner<'a> {
    fn new(text: &'a str) -> Self {
        Scanner {
            text,
            byte: 0,
            at: 0,
            before: Before::Gap,
            end: 0,
        }
    }

    fn peek(&self) -> Option<char> {
        self.text[self.byte..].chars().next()
    }

    fn advance(&mut self, c: char) {
        self.byte += c.len_utf8();
        self.at += 1;
    }

    /// Where the text ends for a refusal about something missing: just after the last term.
    fn end(&self) -> usize {
        self.end
    }

    fn next_token(&mut self) -> Option<Token<'a>> {
        while let Some(c) = self.peek() {
            if !unicode::is_white_space(c) {
                break;
            }
            self.advance(c);
            self.before = Before::Gap;
        }
        let c = self.peek()?;
        let at = self.at;
        let kind = match c {
            '(' => {
                self.advance(c);
                let spaced = matches!(self.before, Before::Gap | Before::Open | Before::Dashes);
                self.before = Before::Open;
                Kind::Open { spaced }
            }
            ')' => {
                self.advance(c);
                let spaced = self
                    .peek()
                    .is_none_or(|next| next == ')' || unicode::is_white_space(next));
                self.before = Before::Close;
                Kind::Close { spaced }
            }
            _ => {
                let start = self.byte;
                while let Some(c) = self.peek() {
                    if c == '(' || c == ')' || unicode::is_white_space(c) {
                        break;
                    }
                    self.advance(c);
                }
                let word = &self.text[start..self.byte];
                self.before = if is_dashes(word) {
                    Before::Dashes
                } else {
                    Before::Word
                };
                Kind::Word(word)
            }
        };
        self.end = self.at;
        Some(Token { kind, at })
    }
}

/// A term of only `-`s.
fn is_dashes(word: &str) -> bool {
    word.bytes().all(|b| b == b'-')
}

// The reader.

/// One open parenthesis: where its operands begin on the shared stacks, and whether it is
/// negated.
struct Frame {
    ands: usize,
    ors: usize,
    negated: bool,
}

struct Reader<'a> {
    limits: &'a Limits,
    taxonomy: &'a Taxonomy,
    nodes: Vec<Node>,
    /// The operands of the "and" being read, of every open level, one level after another.
    ands: Vec<NodeId>,
    /// The finished "and"s of the "or" being read, of every open level, the same way.
    ors: Vec<NodeId>,
    /// The open parentheses, under one frame for the text itself.
    frames: Vec<Frame>,
    /// A tag, a `(` or a "not" has to come next.
    need_operand: bool,
    /// An odd number of "not"s is waiting for what comes next.
    negate: bool,
    /// Where a term of only `-`s waits for its `(`.
    dashes_at: Option<usize>,
    /// The atoms read so far.
    atoms: usize,
}

impl<'a> Reader<'a> {
    fn new(limits: &'a Limits, taxonomy: &'a Taxonomy) -> Self {
        Reader {
            limits,
            taxonomy,
            nodes: Vec::new(),
            ands: Vec::new(),
            ors: Vec::new(),
            frames: vec![Frame {
                ands: 0,
                ors: 0,
                negated: false,
            }],
            need_operand: true,
            negate: false,
            dashes_at: None,
            atoms: 0,
        }
    }

    fn take(&mut self, token: Token<'_>) -> Result<(), Diagnostic> {
        let at = token.at;
        match token.kind {
            Kind::Open { spaced } => self.open(at, spaced),
            Kind::Close { spaced } => self.close(at, spaced),
            Kind::Word(word) => self.word(word, at),
        }
    }

    fn open(&mut self, at: usize, spaced: bool) -> Result<(), Diagnostic> {
        if !spaced {
            return Err(invalid(at, "expected a space before `(`"));
        }
        // The level the new parenthesis opens: the frame for the text itself is level 0.
        let depth = self.frames.len();
        if depth > self.limits.search_depth() {
            return Err(Diagnostic::SearchTooDeep {
                limit: self.limits.search_depth(),
                found: depth,
            });
        }
        self.frames.push(Frame {
            ands: self.ands.len(),
            ors: self.ors.len(),
            negated: self.negate,
        });
        self.negate = false;
        self.dashes_at = None;
        self.need_operand = true;
        Ok(())
    }

    fn close(&mut self, at: usize, spaced: bool) -> Result<(), Diagnostic> {
        if self.frames.len() == 1 {
            return Err(invalid(at, "no `(` for this `)`"));
        }
        if self.need_operand {
            return Err(invalid(at, "expected a tag"));
        }
        if !spaced {
            return Err(invalid(at, "expected a space or `)` after `)`"));
        }
        let frame = self.frames.pop().expect("a frame is open");
        let mut group = self.finish_level(&frame);
        if frame.negated {
            group = self.negated(group);
        }
        self.ands.push(group);
        Ok(())
    }

    fn word(&mut self, word: &str, at: usize) -> Result<(), Diagnostic> {
        if let Some(dashes) = self.dashes_at {
            return Err(invalid(dashes, "a `-` on its own must stand before `(`"));
        }
        match word {
            "and" | "or" if self.need_operand => {
                return Err(invalid(at, format!("expected a tag, not `{word}`")));
            }
            "and" => self.need_operand = true,
            "or" => {
                let frame = self.frames.last().expect("a frame is open");
                let and = self.make(Node::And, frame.ands);
                self.ors.push(and);
                self.need_operand = true;
            }
            "not" => {
                self.negate = !self.negate;
                self.need_operand = true;
            }
            _ if is_dashes(word) => {
                self.negate ^= word.len() % 2 == 1;
                self.need_operand = true;
                self.dashes_at = Some(at);
            }
            _ => {
                let body = word.trim_start_matches('-');
                let dashes = word.len() - body.len();
                let mut node = self.atom(body, at)?;
                if self.negate ^ (dashes % 2 == 1) {
                    node = self.negated(node);
                }
                self.negate = false;
                self.ands.push(node);
                self.need_operand = false;
            }
        }
        Ok(())
    }

    fn finish(mut self, end: usize) -> Result<Search, Diagnostic> {
        if self.need_operand {
            return Err(invalid(end, "expected a tag"));
        }
        if self.frames.len() > 1 {
            return Err(invalid(end, "expected `and`, `or` or `)`"));
        }
        let frame = self.frames.pop().expect("the text's frame is open");
        let root = self.finish_level(&frame);
        let (nodes, root) = flatten(self.nodes, root);
        Ok(Search { nodes, root })
    }

    /// Builds the node for the "or" of a level whose operands are all in: its "and"s, the last
    /// one just ended, and takes them off the stacks.
    fn finish_level(&mut self, frame: &Frame) -> NodeId {
        let last = self.make(Node::And, frame.ands);
        if self.ors.len() == frame.ors {
            return last;
        }
        self.ors.push(last);
        self.make_or(frame.ors)
    }

    /// An "and" over the operands on the stack from `from`, or the operand itself when it is one.
    fn make(&mut self, node: fn(Vec<NodeId>) -> Node, from: usize) -> NodeId {
        let mut children = self.ands.split_off(from);
        self.list(node, &mut children)
    }

    /// An "or" over the "and"s on the stack from `from`.
    fn make_or(&mut self, from: usize) -> NodeId {
        let mut children = self.ors.split_off(from);
        self.list(Node::Or, &mut children)
    }

    fn list(&mut self, node: fn(Vec<NodeId>) -> Node, children: &mut Vec<NodeId>) -> NodeId {
        if let [only] = children[..] {
            return only;
        }
        self.push(node(std::mem::take(children)))
    }

    fn push(&mut self, node: Node) -> NodeId {
        self.nodes.push(node);
        NodeId(self.nodes.len() - 1)
    }

    /// The "not" of a node; the node itself under another "not", so no "not" holds a "not".
    fn negated(&mut self, id: NodeId) -> NodeId {
        if let Node::Not(inner) = self.nodes[id.index()] {
            // The node just built is the last one; drop it rather than leave it behind.
            if id.index() + 1 == self.nodes.len() {
                self.nodes.pop();
            }
            return inner;
        }
        self.push(Node::Not(id))
    }

    /// Reads one term, its leading `-`s already off, as an atom and counts it.
    fn atom(&mut self, term: &str, at: usize) -> Result<NodeId, Diagnostic> {
        let node = match shape(term) {
            Shape::Only { key, value } => {
                Node::Only(self.tag(&format!("{key}:{value}"), term, at)?)
            }
            Shape::HasAny { key } => {
                self.check(term, at)?;
                Node::HasAny(Key::from_checked(key))
            }
            Shape::Compare { key, cmp, operand } => {
                self.check(term, at)?;
                Node::Compare {
                    key: Key::from_checked(key),
                    cmp,
                    operand: operand_of(operand).ok_or_else(|| {
                        invalid(at, "expected a number or a date after the comparison")
                    })?,
                }
            }
            Shape::Tag => Node::Tag(self.tag(term, term, at)?),
        };
        self.atoms += 1;
        if self.atoms > self.limits.search_terms() {
            return Err(Diagnostic::SearchTooManyTerms {
                limit: self.limits.search_terms(),
                found: self.atoms,
            });
        }
        Ok(self.push(node))
    }

    /// Reads `text` as a tag, as the taxonomy spells it. `term` is what was written, for the hint.
    fn tag(&self, text: &str, term: &str, at: usize) -> Result<Tag, Diagnostic> {
        let tag = Tag::read_term(text, self.limits).map_err(|d| refusal(d, term, at))?;
        Ok(self.taxonomy.resolve(&tag).clone())
    }

    /// The tag character and length checks, for a term that is not read as a tag.
    fn check(&self, term: &str, at: usize) -> Result<(), Diagnostic> {
        tidy::check_term(term, self.limits.tag_chars()).map_err(|d| refusal(d, term, at))
    }
}

/// Gives the children of an "and" held directly in an "and", and of an "or" held directly in an
/// "or", to the list that holds it, in written order and at any depth; the emptied nodes are
/// dropped and the rest renumbered in the same order.
///
/// A child is always built before its parent, so walking the nodes from the last one down meets
/// each parent before its children: each list is gathered once, taking each same-operator
/// descendant with an explicit stack, so the work is linear in the nodes whatever the nesting. A
/// "not" is a list's child like any other and stops the gathering.
fn flatten(mut nodes: Vec<Node>, root: NodeId) -> (Vec<Node>, NodeId) {
    let mut absorbed = vec![false; nodes.len()];
    let mut work: Vec<NodeId> = Vec::new();
    for at in (0..nodes.len()).rev() {
        if absorbed[at] {
            continue;
        }
        let is_and = match &mut nodes[at] {
            Node::And(children) => {
                work.extend(std::mem::take(children).into_iter().rev());
                true
            }
            Node::Or(children) => {
                work.extend(std::mem::take(children).into_iter().rev());
                false
            }
            _ => continue,
        };
        let mut flat = Vec::new();
        while let Some(id) = work.pop() {
            let inner = match &mut nodes[id.index()] {
                Node::And(children) if is_and => children,
                Node::Or(children) if !is_and => children,
                _ => {
                    flat.push(id);
                    continue;
                }
            };
            absorbed[id.index()] = true;
            work.extend(std::mem::take(inner).into_iter().rev());
        }
        nodes[at] = if is_and {
            Node::And(flat)
        } else {
            Node::Or(flat)
        };
    }

    // Drop what was absorbed; a child stays before its parent.
    let mut renumbered = vec![0usize; nodes.len()];
    let mut kept = 0;
    for (at, gone) in absorbed.iter().enumerate() {
        renumbered[at] = kept;
        kept += usize::from(!gone);
    }
    let again = |id: &mut NodeId| id.0 = renumbered[id.0];
    let mut out = Vec::with_capacity(kept);
    for (mut node, gone) in nodes.into_iter().zip(absorbed) {
        if gone {
            continue;
        }
        match &mut node {
            Node::And(children) | Node::Or(children) => children.iter_mut().for_each(again),
            Node::Not(child) => again(child),
            _ => {}
        }
        out.push(node);
    }
    (out, NodeId(renumbered[root.0]))
}

/// The number or the date a comparison compares against.
fn operand_of(text: &str) -> Option<Operand> {
    parse_number(text)
        .map(Operand::Number)
        .or_else(|| parse_date(text).map(Operand::Date))
}

/// A tag's refusal as a search's: at the term, with a hint.
fn refusal(diagnostic: Diagnostic, term: &str, at: usize) -> Diagnostic {
    let Diagnostic::InvalidTag { reason, .. } = diagnostic else {
        return diagnostic;
    };
    let hint = match reason {
        InvalidTagReason::MissingValue => "expected a value".to_owned(),
        InvalidTagReason::NotAllowedAtPosition if term.starts_with(':') => {
            "expected a tag".to_owned()
        }
        InvalidTagReason::NotAllowedAtPosition => shape_hint(term),
        InvalidTagReason::CharacterNotAllowed => {
            "a character is not allowed in a tag; remove it".to_owned()
        }
        InvalidTagReason::TooLong { limit, found } => {
            format!("too long for a tag: {found} characters, the limit is {limit}")
        }
        InvalidTagReason::ReservedWord => {
            format!("`{term}` is a keyword, not a tag; a `-` goes before a tag, as in `-x`")
        }
        other => format!("not a tag: {other}"),
    };
    invalid(at, hint)
}

/// The hint for a term whose shape is not one the search reads: what to write instead.
fn shape_hint(term: &str) -> String {
    if term.starts_with(['<', '>', '=']) {
        return "a comparison goes after a key, as in `key:<3`".to_owned();
    }
    if term.starts_with('*') {
        return "`*` goes after a key, as in `key:*`".to_owned();
    }
    let Some((key, rest)) = term.split_once(':') else {
        return "not allowed at that position; write a tag, `key:value`, `key::value`, `key:*` or a comparison like `key:>3`".to_owned();
    };
    if let Some(value) = rest.strip_prefix('=') {
        return format!("write `{key}:{value}`");
    }
    if rest == ":*" {
        return format!("write `{key}:*` for any value, or `{key}::value` for only that value");
    }
    if rest.starts_with('*') {
        return format!("`*` stands alone after the key: write `{key}:*`");
    }
    if rest.starts_with(':') {
        return format!("too many `:`: write `{key}:value` or `{key}::value`");
    }
    format!(
        "`{term}` is not a shape the search reads; write `key:value`, `key::value`, `key:*` or `key:>3`"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::node::Cmp;

    fn read(text: &str) -> Result<Search, Diagnostic> {
        read_search(text, &Limits::default(), &Taxonomy::empty())
    }

    /// The search as one line, written with an explicit stack: `(and a b)`, `(or a b)`, `(not a)`,
    /// `only(size:m)`, `has(size)`, `cmp(score > 5)`.
    fn render(search: &Search) -> String {
        enum Item {
            Node(NodeId),
            Text(&'static str),
        }
        let mut out = String::new();
        let mut stack = vec![Item::Node(search.root())];
        while let Some(item) = stack.pop() {
            let id = match item {
                Item::Text(text) => {
                    out.push_str(text);
                    continue;
                }
                Item::Node(id) => id,
            };
            match search.node(id) {
                Node::And(children) | Node::Or(children) => {
                    out.push_str(if matches!(search.node(id), Node::And(_)) {
                        "(and "
                    } else {
                        "(or "
                    });
                    stack.push(Item::Text(")"));
                    for (i, child) in children.iter().enumerate().rev() {
                        stack.push(Item::Node(*child));
                        if i > 0 {
                            stack.push(Item::Text(" "));
                        }
                    }
                }
                Node::Not(child) => {
                    out.push_str("(not ");
                    stack.push(Item::Text(")"));
                    stack.push(Item::Node(*child));
                }
                Node::Tag(tag) => out.push_str(tag.as_str()),
                Node::Only(tag) => out.push_str(&format!("only({tag})")),
                Node::HasAny(key) => out.push_str(&format!("has({key})")),
                Node::Compare { key, cmp, operand } => {
                    let cmp = match cmp {
                        Cmp::Gt => ">",
                        Cmp::Ge => ">=",
                        Cmp::Lt => "<",
                        Cmp::Le => "<=",
                    };
                    let operand = match operand {
                        Operand::Number(n) => n.to_string(),
                        Operand::Date(d) => d.to_string(),
                    };
                    out.push_str(&format!("cmp({key} {cmp} {operand})"));
                }
            }
        }
        out
    }

    fn shown(text: &str) -> String {
        render(&read(text).unwrap_or_else(|e| panic!("{text:?}: {e}")))
    }

    #[test]
    fn precedence_is_not_then_and_then_or() {
        assert_eq!(shown("a b or c d"), "(or (and a b) (and c d))");
        assert_eq!(shown("a and b or c"), "(or (and a b) c)");
        assert_eq!(shown("a or b and c"), "(or a (and b c))");
        assert_eq!(shown("not a b"), "(and (not a) b)");
        assert_eq!(shown("-a or -b"), "(or (not a) (not b))");
    }

    #[test]
    fn lists_are_flat_and_one_item_lists_vanish() {
        assert_eq!(shown("a b c d"), "(and a b c d)");
        assert_eq!(shown("a and b and c"), "(and a b c)");
        assert_eq!(shown("a or b or c"), "(or a b c)");
        assert_eq!(shown("((a))"), "a");
        assert_eq!(shown("(a b)"), "(and a b)");
        assert_eq!(
            shown("((anthro or human) and gay) or straight"),
            "(or (and (or anthro human) gay) straight)"
        );
    }

    #[test]
    fn a_run_of_nots_is_one_or_none() {
        assert_eq!(shown("-mammal"), "(not mammal)");
        assert_eq!(shown("not mammal"), "(not mammal)");
        assert_eq!(shown("--mammal"), "mammal");
        assert_eq!(shown("not not mammal"), "mammal");
        assert_eq!(shown("not -not-x"), "not-x");
        assert_eq!(shown("-(anthro gay)"), "(not (and anthro gay))");
        assert_eq!(shown("--(a b)"), "(and a b)");
        assert_eq!(shown("-(-a)"), "a");
        assert_eq!(shown("-(-(-a))"), "(not a)");
    }

    #[test]
    fn atoms_read_as_the_design_says() {
        assert_eq!(shown("size::m"), "only(size:m)");
        assert_eq!(shown("size:*"), "has(size)");
        assert_eq!(shown("a::b::c"), "only(a:b::c)");
        assert_eq!(shown("score:>5"), "cmp(score > 5)");
        assert_eq!(shown("score:>=-5"), "cmp(score >= -5)");
        assert_eq!(shown("score:<2.5"), "cmp(score < 2.5)");
        assert_eq!(shown("score:<=05"), "cmp(score <= 5)");
        assert_eq!(shown("date:>2026-02-28"), "cmp(date > 2026-02-28)");
        assert_eq!(shown("character:did:plc:abc"), "character:did:plc:abc");
        assert_eq!(
            shown("nothing android not-x not:x"),
            "(and nothing android not-x not:x)"
        );
        assert_eq!(shown("Feline  HARNESS"), "(and feline harness)");
        assert_eq!(shown("not (gay or straight)"), "(not (or gay straight))");
        assert_eq!(shown("-score:>5"), "(not cmp(score > 5))");
    }

    #[test]
    fn white_space_may_separate_dashes_from_their_group() {
        assert_eq!(shown("- (a b)"), "(not (and a b))");
        assert_eq!(shown("(a) (b)"), "(and a b)");
    }

    #[test]
    fn aliases_resolve_tags_and_only_but_not_the_rest() {
        let taxonomy = Taxonomy::build(
            [
                (tag("shiba"), tag("shiba_inu")),
                (tag("species:cat"), tag("species:feline")),
            ],
            [],
            [],
        )
        .unwrap();
        let shown = |text: &str| render(&read_search(text, &Limits::default(), &taxonomy).unwrap());
        assert_eq!(shown("shiba"), "shiba_inu");
        assert_eq!(shown("-shiba"), "(not shiba_inu)");
        assert_eq!(shown("species:cat"), "species:feline");
        assert_eq!(shown("species::cat"), "only(species:feline)");
        assert_eq!(shown("species:*"), "has(species)");
        assert_eq!(shown("shiba_inu"), "shiba_inu");
    }

    fn tag(text: &str) -> Tag {
        Tag::read(text, &Limits::default()).unwrap()
    }

    /// Where and why a text is refused.
    fn refused(text: &str) -> (usize, String) {
        match read(text) {
            Err(Diagnostic::InvalidSearch { position, hint }) => (position, hint),
            other => panic!("{text:?}: {other:?}"),
        }
    }

    #[test]
    fn the_refused_row_is_refused() {
        for text in [
            "- x",
            "a(b)",
            "size:*x",
            "size::*",
            "a:::b",
            "score:>5.",
            "score:>abc",
            "date:>2026-02-30",
            "<3",
            "*",
            "key::",
            "key:=5",
            "a-(b)",
            "(a)(b)",
            "a)",
            ")",
            "--",
            "and a",
            "or",
            "a and or b",
            "-not",
            "a \"b\"",
        ] {
            assert!(read(text).is_err(), "{text:?} should be refused");
        }
    }

    #[test]
    fn the_parse_error_table_reports_at_the_stated_place() {
        let (at, hint) = refused("(anthro or human");
        assert_eq!(at, 16);
        assert!(hint.contains("`and`, `or` or `)`"), "{hint}");
        for (text, end) in [
            ("anthro and", 10),
            ("-", 1),
            ("not", 3),
            ("", 0),
            ("  \t ", 0),
        ] {
            let (at, hint) = refused(text);
            assert_eq!((at, hint.as_str()), (end, "expected a tag"), "{text:?}");
        }
        assert_eq!(refused("()"), (1, "expected a tag".to_owned()));
        for text in ["score:>", "score:>abc", "score:>5."] {
            let (at, hint) = refused(text);
            assert_eq!(at, 0);
            assert!(hint.contains("a number or a date after the comparison"));
        }
        assert_eq!(refused("key:"), (0, "expected a value".to_owned()));
        assert_eq!(refused(":x"), (0, "expected a tag".to_owned()));
        assert_eq!(
            refused("a(b)"),
            (1, "expected a space before `(`".to_owned())
        );
    }

    #[test]
    fn a_term_is_reported_at_its_start_in_characters() {
        assert_eq!(refused("ab  :x").0, 4);
        assert_eq!(refused("é É -:x").0, 4);
        assert_eq!(refused("a - x").0, 2);
        assert_eq!(refused("a b) c").0, 3);
    }

    #[test]
    fn a_list_inside_a_list_of_its_own_kind_is_one_list() {
        assert_eq!(shown("a and (b and c)"), "(and a b c)");
        assert_eq!(shown("a (b c)"), "(and a b c)");
        assert_eq!(shown("(a b) c"), "(and a b c)");
        assert_eq!(shown("a or (b or c)"), "(or a b c)");
        assert_eq!(shown("(a or b) or c"), "(or a b c)");
        assert_eq!(shown("a b (c (d e)) f"), "(and a b c d e f)");
        assert_eq!(shown("a and (b or c)"), "(and a (or b c))");
        assert_eq!(shown("a or (b and c)"), "(or a (and b c))");
        assert_eq!(shown("-(a (b c))"), "(not (and a b c))");
        // A double negation gives back a list, which then joins the one around it.
        assert_eq!(shown("x -(-(a b))"), "(and x a b)");
        assert_eq!(shown("x or -(-(a or b))"), "(or x a b)");
    }

    #[test]
    fn flattening_leaves_only_the_nodes_the_search_uses() {
        let search = read("a (b (c d))").unwrap();
        assert_eq!(search.nodes.len(), 5);
    }

    #[test]
    fn a_double_negation_leaves_no_node_behind() {
        let search = read("-(-a)").unwrap();
        assert_eq!(search.nodes.len(), 1);
    }
}
