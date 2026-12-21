//! "Limits and safety": the 41-term and 17-level refusals, and the million-input cases on a small
//! stack.

use std::convert::Infallible;

use dapple::{
    Comparison, Diagnostic, Key, Limits, Operand, Options, Tag, TagSet, Taxonomy, Translator,
    hydrate, read_search,
};

use crate::kennel::{limits, tag};

const SMALL_STACK: usize = 256 * 1024;
const MILLION: usize = 1_000_000;

#[test]
fn forty_one_tags_side_by_side_are_too_many_terms() {
    let text = (0..41)
        .map(|i| format!("t{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    let refused = read_search(&text, &limits(), &Taxonomy::empty()).unwrap_err();
    assert!(
        matches!(refused, Diagnostic::SearchTooManyTerms { .. }),
        "{refused:?}"
    );
}

#[test]
fn forty_tags_side_by_side_are_read() {
    let text = (0..40)
        .map(|i| format!("t{i}"))
        .collect::<Vec<_>>()
        .join(" ");
    assert!(read_search(&text, &limits(), &Taxonomy::empty()).is_ok());
}

fn nested(levels: usize) -> String {
    format!("{}a{}", "(".repeat(levels), ")".repeat(levels))
}

#[test]
fn sixteen_levels_of_parentheses_are_read() {
    assert!(read_search(&nested(16), &limits(), &Taxonomy::empty()).is_ok());
}

#[test]
fn seventeen_levels_of_parentheses_are_too_deep() {
    let refused = read_search(&nested(17), &limits(), &Taxonomy::empty()).unwrap_err();
    assert!(
        matches!(refused, Diagnostic::SearchTooDeep { .. }),
        "{refused:?}"
    );
}

/// The limits raised so that nothing in a million-input case is refused.
fn raised() -> Limits {
    Limits::default()
        .with_search_chars(usize::MAX / 8)
        .with_search_terms(usize::MAX)
        .with_search_depth(usize::MAX)
        .0
}

/// The consumer's translator: it counts the pieces it is handed and builds no query.
struct Counting;

impl Translator for Counting {
    type Fragment = usize;
    type Error = Infallible;

    fn tag(&mut self, _: &Tag) -> Result<usize, Infallible> {
        Ok(1)
    }
    fn only(&mut self, _: &Tag) -> Result<usize, Infallible> {
        Ok(1)
    }
    fn has_any(&mut self, _: &Key) -> Result<usize, Infallible> {
        Ok(1)
    }
    fn compare(&mut self, _: &Key, _: Comparison, _: &Operand) -> Result<usize, Infallible> {
        Ok(1)
    }
    fn and(&mut self, fragments: Vec<usize>) -> Result<usize, Infallible> {
        Ok(fragments.iter().sum())
    }
    fn or(&mut self, fragments: Vec<usize>) -> Result<usize, Infallible> {
        Ok(fragments.iter().sum())
    }
    fn not(&mut self, fragment: usize) -> Result<usize, Infallible> {
        Ok(fragment)
    }
}

/// Reads, matches, translates and discards `text` on a small stack; gives back whether the
/// snapshot `a` matched and what the translator counted.
fn run_on_a_small_stack(text: String) -> (bool, usize) {
    std::thread::Builder::new()
        .stack_size(SMALL_STACK)
        .spawn(move || {
            let search = read_search(&text, &raised(), &Taxonomy::empty()).unwrap();
            drop(text);
            let set = TagSet::new([tag("a")], []);
            let matched = search.matches(&set, &[]);
            let counted = search.translate(&mut Counting).unwrap();
            drop(search);
            (matched, counted)
        })
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn a_million_minus_signs_before_a_tag_are_handled_on_a_small_stack() {
    // An even run of "not"s cancels; an odd one does not.
    assert_eq!(
        run_on_a_small_stack(format!("{}a", "-".repeat(MILLION))),
        (true, 1)
    );
    assert_eq!(
        run_on_a_small_stack(format!("{}a", "-".repeat(MILLION + 1))),
        (false, 1)
    );
}

#[test]
fn a_million_nested_parentheses_around_a_tag_are_handled_on_a_small_stack() {
    assert_eq!(run_on_a_small_stack(nested(MILLION)), (true, 1));
}

#[test]
fn a_million_link_chain_of_implications_is_built_and_hydrated_on_a_small_stack() {
    let chain: Vec<Tag> = (0..=MILLION).map(|i| tag(&format!("t{i}"))).collect();
    let links: Vec<(Tag, Tag)> = chain
        .windows(2)
        .map(|pair| (pair[0].clone(), pair[1].clone()))
        .collect();
    let start = [chain[0].clone()];
    let total = chain.len();

    let (on, off) = std::thread::Builder::new()
        .stack_size(SMALL_STACK)
        .spawn(move || {
            let taxonomy = Taxonomy::build([], links, []).unwrap();
            let on = hydrate(&start, &taxonomy, &Options::default().with_derive(true));
            let off = hydrate(&start, &taxonomy, &Options::default());
            (on.len(), off.len())
        })
        .unwrap()
        .join()
        .unwrap();
    assert_eq!((on, off), (total, 1));
}
