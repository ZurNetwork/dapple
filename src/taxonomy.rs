//! The `Taxonomy`: aliases, implications and protected keys, built once and sound.
//!
//! Every search here is iterative, with an explicit stack or a loop over indices, so a
//! million-link chain builds on a small thread stack.

use std::collections::{HashMap, HashSet};

use crate::diagnostic::Diagnostic;
use crate::key::Key;
use crate::tag::Tag;

/// A sound set of aliases and implications.
///
/// Built only by [`Taxonomy::build`], which refuses everything unsound, so a `Taxonomy`
/// holds no loop, no alias with two targets, no alias that changes its key, and nothing that uses
/// a protected key. Alias chains are collapsed to their end, and every implication is stored
/// against the alias targets, never against a spelling.
///
/// Two taxonomies are equal when they resolve and imply the same tags: the order the
/// implications were given in does not matter, though it is kept for `Taxonomy::implied_by`.
#[derive(Debug, Clone, Default)]
pub struct Taxonomy {
    /// Alias source to the end of its chain. Holds only sources; a target is never a key.
    aliases: HashMap<Tag, Tag>,
    /// A resolved tag to the resolved tags it implies directly, in the order first given.
    implications: HashMap<Tag, Vec<Tag>>,
}

impl PartialEq for Taxonomy {
    /// Aliases compare as they are; each tag's implied tags compare as a set.
    fn eq(&self, other: &Taxonomy) -> bool {
        self.aliases == other.aliases
            && self.implications.len() == other.implications.len()
            && self.implications.iter().all(|(tag, implied)| {
                other.implications.get(tag).is_some_and(|theirs| {
                    // Each list holds a tag once (`build` dedups), so equal length plus
                    // containment is set equality.
                    implied.len() == theirs.len() && implied.iter().all(|p| theirs.contains(p))
                })
            })
    }
}

impl Eq for Taxonomy {}

impl Taxonomy {
    /// The taxonomy with no aliases and no implications.
    ///
    /// ```
    /// use dapple::Taxonomy;
    ///
    /// assert_eq!(Taxonomy::empty(), Taxonomy::build([], [], [])?);
    /// # Ok::<(), dapple::Diagnostic>(())
    /// ```
    pub fn empty() -> Taxonomy {
        Taxonomy::default()
    }

    /// `dapple::Taxonomy::build(aliases, implications, protected_keys) -> Result<Taxonomy, Diagnostic>`
    ///
    /// Builds a taxonomy from aliases `(source, target)`, implications `(q, p)` meaning "`q`
    /// implies `p`", and protected keys. Returns the first refusal found, checking in this order:
    ///
    /// 1. an implication loop of any length, a tag implying itself included
    ///    ([`Diagnostic::TaxonomyLoop`]);
    /// 2. an alias loop, a tag aliased to itself included ([`Diagnostic::TaxonomyLoop`]);
    /// 3. one alias source with two targets ([`Diagnostic::AliasConflict`]);
    /// 4. an alias whose sides differ in key; both plain, or both the same key, is allowed
    ///    ([`Diagnostic::AliasChangesKey`]);
    /// 5. an alias with a protected key on either side ([`Diagnostic::ProtectedKey`]);
    /// 6. an implication with a protected key on either side ([`Diagnostic::ProtectedKey`]).
    ///
    /// An implication written with an alias's name is stored against the alias's target, so
    /// check 1 reads the implications as stored whenever the aliases can be resolved (they have
    /// no loop and no source with two targets), and as written otherwise. Alias chains resolve
    /// to their end. The same entry given twice is accepted once. Within a check, the first
    /// problem in the order the entries were given is the one reported. An entry is named in a
    /// diagnostic as `source -> target` (or `q -> p`).
    ///
    /// ```
    /// use dapple::{Diagnostic, Key, Limits, Tag, Taxonomy};
    ///
    /// let tag = |text| Tag::read(text, &Limits::default());
    /// let taxonomy = Taxonomy::build(
    ///     [(tag("shiba")?, tag("shiba_inu")?)],
    ///     [(tag("lion")?, tag("feline")?)],
    ///     [Key::read("rating", &Limits::default())?],
    /// );
    /// assert!(taxonomy.is_ok());
    ///
    /// let looped = Taxonomy::build([], [(tag("a")?, tag("a")?)], []);
    /// assert!(matches!(looped, Err(Diagnostic::TaxonomyLoop { .. })));
    /// # Ok::<(), Diagnostic>(())
    /// ```
    pub fn build<A, I, K>(
        aliases: A,
        implications: I,
        protected_keys: K,
    ) -> Result<Taxonomy, Diagnostic>
    where
        A: IntoIterator<Item = (Tag, Tag)>,
        I: IntoIterator<Item = (Tag, Tag)>,
        K: IntoIterator<Item = Key>,
    {
        let aliases: Vec<(Tag, Tag)> = aliases.into_iter().collect();
        let implications: Vec<(Tag, Tag)> = implications.into_iter().collect();
        let protected: HashSet<String> = protected_keys
            .into_iter()
            .map(|key| key.as_str().to_owned())
            .collect();

        // Every tag gets an index; the entries become index pairs, the same entry once.
        let mut interner = Interner::default();
        let alias_edges = dedup(aliases.iter().map(|(s, t)| interner.edge(s, t)));
        let written = dedup(implications.iter().map(|(q, p)| interner.edge(q, p)));
        let tags = interner.tags;

        let alias_loop = find_cycle(tags.len(), &alias_edges);
        let conflict = find_conflict(&alias_edges);

        // Resolvable aliases: the implications are judged as they are stored.
        let end = if alias_loop.is_none() && conflict.is_none() {
            Some(resolve_ends(tags.len(), &alias_edges))
        } else {
            None
        };
        let stored = match &end {
            Some(end) => dedup(written.iter().map(|&(q, p)| (end[q], end[p]))),
            None => written.clone(),
        };

        // 1. An implication loop.
        if let Some(cycle) = find_cycle(tags.len(), &stored) {
            return Err(loop_of(&tags, &cycle));
        }
        // 2. An alias loop.
        if let Some(cycle) = alias_loop {
            return Err(loop_of(&tags, &cycle));
        }
        // 3. One alias source with two targets.
        if let Some((source, first, second)) = conflict {
            return Err(Diagnostic::AliasConflict {
                source: tags[source].to_string(),
                first_target: tags[first].to_string(),
                second_target: tags[second].to_string(),
            });
        }
        // 4. An alias that changes the key.
        if let Some(&(s, t)) = alias_edges
            .iter()
            .find(|&&(s, t)| tags[s].key_text() != tags[t].key_text())
        {
            return Err(Diagnostic::AliasChangesKey {
                alias: entry(&tags, s, t),
            });
        }
        // 5 and 6. A protected key, in an alias and then in an implication. Aliases keep their
        // key, so an implication as stored has the keys it was written with.
        let uses_protected = |&&(a, b): &&(usize, usize)| {
            [a, b].into_iter().any(|i| {
                tags[i]
                    .key_text()
                    .is_some_and(|key| protected.contains(key))
            })
        };
        for edges in [&alias_edges, &written] {
            if let Some(&(a, b)) = edges.iter().find(uses_protected) {
                return Err(Diagnostic::ProtectedKey {
                    entry: entry(&tags, a, b),
                });
            }
        }

        // Sound: store it collapsed. Without a loop or a conflict, `end` exists.
        let end = end.expect("aliases without a loop or a conflict resolve");
        let aliases = alias_edges
            .iter()
            .map(|&(s, _)| (tags[s].clone(), tags[end[s]].clone()))
            .collect();
        let mut implied: HashMap<Tag, Vec<Tag>> = HashMap::new();
        for &(q, p) in &stored {
            implied
                .entry(tags[q].clone())
                .or_default()
                .push(tags[p].clone());
        }
        Ok(Taxonomy {
            aliases,
            implications: implied,
        })
    }

    /// `Taxonomy::resolve(&Tag) -> &Tag`: the tag a tag is spelled as: its alias chain's end, or the tag itself.
    pub(crate) fn resolve<'a>(&'a self, tag: &'a Tag) -> &'a Tag {
        self.aliases.get(tag).unwrap_or(tag)
    }

    /// `Taxonomy::implied_by(&Tag) -> impl Iterator<Item = &Tag>`: what a resolved tag implies directly (not what that implies in turn), in the order the
    /// implications were first given. Pass a tag already resolved: implications are stored
    /// against alias targets.
    pub(crate) fn implied_by(&self, tag: &Tag) -> impl Iterator<Item = &Tag> {
        self.implications.get(tag).into_iter().flatten()
    }
}

/// Gives each distinct tag an index, in the order first seen.
#[derive(Default)]
struct Interner<'a> {
    ids: HashMap<&'a Tag, usize>,
    tags: Vec<&'a Tag>,
}

impl<'a> Interner<'a> {
    fn id(&mut self, tag: &'a Tag) -> usize {
        *self.ids.entry(tag).or_insert_with(|| {
            self.tags.push(tag);
            self.tags.len() - 1
        })
    }

    fn edge(&mut self, from: &'a Tag, to: &'a Tag) -> (usize, usize) {
        (self.id(from), self.id(to))
    }
}

/// The edges with each one kept once, in the order first given.
fn dedup(edges: impl Iterator<Item = (usize, usize)>) -> Vec<(usize, usize)> {
    let mut seen = HashSet::new();
    edges.filter(|edge| seen.insert(*edge)).collect()
}

fn entry(tags: &[&Tag], from: usize, to: usize) -> String {
    format!("{} -> {}", tags[from], tags[to])
}

fn loop_of(tags: &[&Tag], cycle: &[usize]) -> Diagnostic {
    Diagnostic::TaxonomyLoop {
        tags: cycle.iter().map(|&i| tags[i].to_string()).collect(),
    }
}

/// The first loop found by a depth-first search with an explicit stack, as the nodes along it in
/// edge order (each once). Nodes are tried in index order and edges in the order given, so the
/// answer is deterministic. A node with an edge to itself is a loop of one.
fn find_cycle(nodes: usize, edges: &[(usize, usize)]) -> Option<Vec<usize>> {
    // Adjacency in compressed form, edges kept in the order given.
    let mut start = vec![0usize; nodes + 1];
    for &(from, _) in edges {
        start[from + 1] += 1;
    }
    for i in 0..nodes {
        start[i + 1] += start[i];
    }
    let mut fill = start.clone();
    let mut to = vec![0usize; edges.len()];
    for &(from, target) in edges {
        to[fill[from]] = target;
        fill[from] += 1;
    }

    const WHITE: u8 = 0;
    const ON_STACK: u8 = 1;
    const DONE: u8 = 2;
    let mut state = vec![WHITE; nodes];
    let mut position = vec![0usize; nodes];
    // The path from the search's root: each node and the next of its edges to try.
    let mut stack: Vec<(usize, usize)> = Vec::new();

    for root in 0..nodes {
        if state[root] != WHITE {
            continue;
        }
        state[root] = ON_STACK;
        position[root] = 0;
        stack.push((root, start[root]));
        while let Some(top) = stack.last_mut() {
            let (node, next) = *top;
            if next == start[node + 1] {
                state[node] = DONE;
                stack.pop();
                continue;
            }
            top.1 += 1;
            let target = to[next];
            match state[target] {
                WHITE => {
                    state[target] = ON_STACK;
                    position[target] = stack.len();
                    stack.push((target, start[target]));
                }
                ON_STACK => {
                    return Some(stack[position[target]..].iter().map(|&(n, _)| n).collect());
                }
                _ => {}
            }
        }
    }
    None
}

/// The first alias source seen with a second target: the source, its first target, the second.
fn find_conflict(alias_edges: &[(usize, usize)]) -> Option<(usize, usize, usize)> {
    let mut first: HashMap<usize, usize> = HashMap::new();
    alias_edges.iter().find_map(|&(source, target)| {
        let seen = *first.entry(source).or_insert(target);
        (seen != target).then_some((source, seen, target))
    })
}

/// For each tag, the end of its alias chain. The aliases must have no loop and no source with two
/// targets.
fn resolve_ends(nodes: usize, alias_edges: &[(usize, usize)]) -> Vec<usize> {
    const UNKNOWN: usize = usize::MAX;
    let mut next = vec![UNKNOWN; nodes];
    for &(source, target) in alias_edges {
        next[source] = target;
    }
    let mut end = vec![UNKNOWN; nodes];
    let mut path = Vec::new();
    for node in 0..nodes {
        let mut at = node;
        while end[at] == UNKNOWN {
            if next[at] == UNKNOWN {
                end[at] = at;
            } else {
                path.push(at);
                at = next[at];
            }
        }
        let last = end[at];
        for visited in path.drain(..) {
            end[visited] = last;
        }
    }
    end
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Limits;

    fn tag(text: &str) -> Tag {
        Tag::read(text, &Limits::default()).unwrap()
    }

    fn pairs(entries: &[(&str, &str)]) -> Vec<(Tag, Tag)> {
        entries.iter().map(|&(a, b)| (tag(a), tag(b))).collect()
    }

    fn texts<'a>(iter: impl Iterator<Item = &'a Tag>) -> Vec<&'a str> {
        iter.map(Tag::as_str).collect()
    }

    #[test]
    fn resolve_follows_a_chain_to_its_end() {
        let taxonomy =
            Taxonomy::build(pairs(&[("a", "b"), ("b", "c"), ("x", "c")]), [], []).unwrap();
        for from in ["a", "b", "c", "x"] {
            assert_eq!(taxonomy.resolve(&tag(from)).as_str(), "c");
        }
        assert_eq!(taxonomy.resolve(&tag("other")).as_str(), "other");
    }

    #[test]
    fn an_implication_from_an_alias_is_stored_against_its_target() {
        let taxonomy = Taxonomy::build(
            pairs(&[("shiba", "shiba_inu"), ("pup", "dog")]),
            pairs(&[("shiba", "pup"), ("lion", "feline")]),
            [],
        )
        .unwrap();
        assert_eq!(texts(taxonomy.implied_by(&tag("shiba_inu"))), ["dog"]);
        assert_eq!(
            texts(taxonomy.implied_by(&tag("shiba"))),
            Vec::<&str>::new()
        );
        assert_eq!(texts(taxonomy.implied_by(&tag("lion"))), ["feline"]);
        assert_eq!(
            texts(taxonomy.implied_by(&tag("feline"))),
            Vec::<&str>::new()
        );
    }

    #[test]
    fn implications_that_meet_after_resolving_are_kept_once() {
        let taxonomy = Taxonomy::build(
            pairs(&[("shiba", "shiba_inu")]),
            pairs(&[("shiba", "dog"), ("shiba_inu", "dog"), ("shiba_inu", "pet")]),
            [],
        )
        .unwrap();
        assert_eq!(
            texts(taxonomy.implied_by(&tag("shiba_inu"))),
            ["dog", "pet"]
        );
    }

    #[test]
    fn the_empty_taxonomy_resolves_and_implies_nothing() {
        let taxonomy = Taxonomy::empty();
        assert_eq!(taxonomy.resolve(&tag("a")).as_str(), "a");
        assert_eq!(taxonomy.implied_by(&tag("a")).count(), 0);
    }
}
