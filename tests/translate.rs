//! "Translate": a search walked piece by piece into a consumer's own fragments.
//!
//! The translators here are the tests' own: one builds a string and logs its calls, one refuses
//! comparisons, one evaluates every piece against the five snapshots of the written sample.

use std::collections::BTreeSet;
use std::convert::Infallible;

use dapple::{
    Comparison, Date, Fact, Key, Limits, Number, Operand, Search, Tag, Taxonomy, Translator,
    ValueKind, read_search,
};

fn tag(text: &str) -> Tag {
    Tag::read(text, &Limits::default()).unwrap()
}

fn read(text: &str) -> Search {
    read_search(text, &Limits::default(), &Taxonomy::empty()).unwrap()
}

// A translator that builds a string and logs what it was called with.

#[derive(Default)]
struct Text {
    calls: Vec<String>,
}

impl Translator for Text {
    type Fragment = String;
    type Error = Infallible;

    fn tag(&mut self, tag: &Tag) -> Result<String, Infallible> {
        self.calls.push(format!("tag {tag}"));
        Ok(tag.to_string())
    }

    fn only(&mut self, tag: &Tag) -> Result<String, Infallible> {
        self.calls.push(format!("only {tag}"));
        Ok(format!("only({tag})"))
    }

    fn has_any(&mut self, key: &Key) -> Result<String, Infallible> {
        self.calls.push(format!("has_any {key}"));
        Ok(format!("any({key})"))
    }

    fn compare(
        &mut self,
        key: &Key,
        cmp: Comparison,
        operand: &Operand,
    ) -> Result<String, Infallible> {
        let operand = match operand {
            Operand::Number(n) => format!("number {n}"),
            Operand::Date(d) => format!("date {d}"),
        };
        self.calls.push(format!("compare {key} {cmp:?} {operand}"));
        Ok(format!("cmp({key} {cmp:?} {operand})"))
    }

    fn and(&mut self, fragments: Vec<String>) -> Result<String, Infallible> {
        self.calls.push(format!("and {}", fragments.len()));
        Ok(format!("and({})", fragments.join(" ")))
    }

    fn or(&mut self, fragments: Vec<String>) -> Result<String, Infallible> {
        self.calls.push(format!("or {}", fragments.len()));
        Ok(format!("or({})", fragments.join(" ")))
    }

    fn not(&mut self, fragment: String) -> Result<String, Infallible> {
        self.calls.push("not".to_owned());
        Ok(format!("not({fragment})"))
    }
}

fn text_of(search: &str) -> (String, Vec<String>) {
    let mut translator = Text::default();
    let built = read(search).translate(&mut translator).unwrap();
    (built, translator.calls)
}

#[test]
fn inner_pieces_come_first_and_and_or_get_flat_lists() {
    let (built, calls) = text_of("((anthro or human) and gay) or straight");
    assert_eq!(built, "or(and(or(anthro human) gay) straight)");
    assert_eq!(
        calls,
        [
            "tag anthro",
            "tag human",
            "or 2",
            "tag gay",
            "and 2",
            "tag straight",
            "or 2",
        ]
    );
}

#[test]
fn a_list_of_three_is_one_call_with_three_fragments() {
    let (built, calls) = text_of("a b c");
    assert_eq!(built, "and(a b c)");
    assert_eq!(calls, ["tag a", "tag b", "tag c", "and 3"]);
    let (built, calls) = text_of("a or b or c or d");
    assert_eq!(built, "or(a b c d)");
    assert_eq!(calls.last().unwrap(), "or 4");
}

#[test]
fn a_nested_and_arrives_flattened_into_one_call() {
    for text in ["a and (b and c)", "a (b c)", "(a b) c"] {
        let (built, calls) = text_of(text);
        assert_eq!(built, "and(a b c)", "{text}");
        assert_eq!(calls, ["tag a", "tag b", "tag c", "and 3"], "{text}");
    }
}

#[test]
fn a_nested_or_arrives_flattened_into_one_call() {
    for text in ["a or (b or c)", "(a or b) or c"] {
        let (built, calls) = text_of(text);
        assert_eq!(built, "or(a b c)", "{text}");
        assert_eq!(calls, ["tag a", "tag b", "tag c", "or 3"], "{text}");
    }
}

#[test]
fn other_nestings_are_left_alone() {
    let (built, calls) = text_of("a and (b or c)");
    assert_eq!(built, "and(a or(b c))");
    assert_eq!(calls, ["tag a", "tag b", "tag c", "or 2", "and 2"]);
    let (built, calls) = text_of("-(a (b c))");
    assert_eq!(built, "not(and(a b c))");
    assert_eq!(calls, ["tag a", "tag b", "tag c", "and 3", "not"]);
}

#[test]
fn a_million_levels_of_one_operator_are_one_list_on_a_small_stack() {
    const MILLION: usize = 1_000_000;
    let limits = Limits::default()
        .with_search_chars(usize::MAX / 8)
        .with_search_terms(usize::MAX)
        .with_search_depth(usize::MAX)
        .0;
    for (open, close, call) in [("(a ", ")", "and"), ("(a or ", ")", "or")] {
        let text = format!("{}a{}", open.repeat(MILLION), close.repeat(MILLION));
        let call = format!("{call} {}", MILLION + 1);
        std::thread::Builder::new()
            .stack_size(256 * 1024)
            .spawn(move || {
                let search = read_search(&text, &limits, &Taxonomy::empty()).unwrap();
                let mut translator = Text::default();
                search.translate(&mut translator).unwrap();
                assert_eq!(translator.calls.last(), Some(&call));
                assert_eq!(translator.calls.len(), MILLION + 2);
            })
            .unwrap()
            .join()
            .unwrap();
    }
}

#[test]
fn a_run_of_nots_arrives_reduced() {
    let (built, calls) = text_of("--anthro");
    assert_eq!(built, "anthro");
    assert_eq!(calls, ["tag anthro"]);
    let (built, calls) = text_of("---anthro");
    assert_eq!(built, "not(anthro)");
    assert_eq!(calls, ["tag anthro", "not"]);
}

#[test]
fn a_not_of_a_group_is_one_not_of_one_and() {
    let (built, calls) = text_of("-(anthro gay)");
    assert_eq!(built, "not(and(anthro gay))");
    assert_eq!(calls, ["tag anthro", "tag gay", "and 2", "not"]);
}

#[test]
fn each_piece_is_handed_its_own_value() {
    let (built, calls) = text_of("Size::m size:* score:>5 score:<=-2.50 born:>=2026-02-28");
    assert_eq!(
        built,
        "and(only(size:m) any(size) cmp(score Gt number 5) cmp(score Le number -2.5) \
         cmp(born Ge date 2026-02-28))"
    );
    assert_eq!(calls.len(), 6);
    assert_eq!(calls[0], "only size:m");
    assert_eq!(calls[1], "has_any size");
    assert_eq!(calls[4], "compare born Ge date 2026-02-28");
    let (_, calls) = text_of("score:<7");
    assert_eq!(calls, ["compare score Lt number 7"]);
}

#[test]
fn aliases_are_resolved_before_the_translator_is_handed_the_tag() {
    let taxonomy = Taxonomy::build([(tag("shiba"), tag("shiba_inu"))], [], []).unwrap();
    let search = read_search("shiba", &Limits::default(), &taxonomy).unwrap();
    assert_eq!(search.translate(&mut Text::default()).unwrap(), "shiba_inu");
}

// A translator that refuses comparisons.

#[derive(Default)]
struct NoComparisons {
    calls: Vec<&'static str>,
}

#[derive(Debug, PartialEq, Eq)]
struct Refused(String);

impl Translator for NoComparisons {
    type Fragment = ();
    type Error = Refused;

    fn tag(&mut self, _: &Tag) -> Result<(), Refused> {
        self.calls.push("tag");
        Ok(())
    }
    fn only(&mut self, _: &Tag) -> Result<(), Refused> {
        self.calls.push("only");
        Ok(())
    }
    fn has_any(&mut self, _: &Key) -> Result<(), Refused> {
        self.calls.push("has_any");
        Ok(())
    }
    fn compare(&mut self, key: &Key, _: Comparison, _: &Operand) -> Result<(), Refused> {
        self.calls.push("compare");
        Err(Refused(format!("no comparison on {key}")))
    }
    fn and(&mut self, _: Vec<()>) -> Result<(), Refused> {
        self.calls.push("and");
        Ok(())
    }
    fn or(&mut self, _: Vec<()>) -> Result<(), Refused> {
        self.calls.push("or");
        Ok(())
    }
    fn not(&mut self, _: ()) -> Result<(), Refused> {
        self.calls.push("not");
        Ok(())
    }
}

#[test]
fn a_refused_comparison_stops_translation_and_returns_the_translators_error() {
    let mut translator = NoComparisons::default();
    let result = read("anthro (score:>5 or gay) straight").translate(&mut translator);
    assert_eq!(result, Err(Refused("no comparison on score".to_owned())));
    // Everything before the refusal was translated; nothing after it, and no piece holding it.
    assert_eq!(translator.calls, ["tag", "compare"]);
}

#[test]
fn a_translator_that_is_not_asked_to_refuse_is_not_refused() {
    let mut translator = NoComparisons::default();
    assert_eq!(
        read("anthro -(gay or size:*)").translate(&mut translator),
        Ok(())
    );
}

// A translator that evaluates every piece against the five snapshots of the written sample.

/// One truth value per snapshot, A to E.
type Truths = [bool; 5];

struct Snapshots {
    /// Each snapshot's tags and facts together, as one set of distinct tags.
    held: Vec<BTreeSet<Tag>>,
}

impl Snapshots {
    fn sample() -> Snapshots {
        let limits = Limits::default();
        let rows = [
            ("anthro gay character:zuri size:m", "rating:safe"),
            ("human gay score:7", "rating:adult"),
            (
                "anthro straight lion feline mammal size:m size:l",
                "rating:safe",
            ),
            ("feral harness shiba_inu score:3", "rating:safe"),
            ("lion", "rating:safe"),
        ];
        let held = rows
            .iter()
            .map(|(tags, fact)| {
                let fact = Fact::read(fact, &limits).unwrap();
                tags.split(' ')
                    .map(tag)
                    .chain([fact.tag().clone()])
                    .collect()
            })
            .collect();
        Snapshots { held }
    }

    fn each(&self, f: impl Fn(&BTreeSet<Tag>) -> bool) -> Truths {
        let mut out = [false; 5];
        for (slot, held) in out.iter_mut().zip(&self.held) {
            *slot = f(held);
        }
        out
    }
}

impl Translator for Snapshots {
    type Fragment = Truths;
    type Error = Infallible;

    fn tag(&mut self, tag: &Tag) -> Result<Truths, Infallible> {
        Ok(self.each(|held| held.contains(tag)))
    }

    fn only(&mut self, tag: &Tag) -> Result<Truths, Infallible> {
        let key = tag.key_text().unwrap();
        Ok(self.each(|held| {
            let mut under = held.iter().filter(|t| t.key_text() == Some(key));
            under.next() == Some(tag) && under.next().is_none()
        }))
    }

    fn has_any(&mut self, key: &Key) -> Result<Truths, Infallible> {
        Ok(self.each(|held| held.iter().any(|t| t.key_text() == Some(key.as_str()))))
    }

    fn compare(
        &mut self,
        key: &Key,
        cmp: Comparison,
        operand: &Operand,
    ) -> Result<Truths, Infallible> {
        let holds = |ord: std::cmp::Ordering| match cmp {
            Comparison::Gt => ord.is_gt(),
            Comparison::Ge => ord.is_ge(),
            Comparison::Lt => ord.is_lt(),
            Comparison::Le => ord.is_le(),
        };
        Ok(self.each(|held| {
            held.iter()
                .filter(|t| t.key_text() == Some(key.as_str()))
                .any(|t| match (t.kind(), operand) {
                    (ValueKind::Number(n), Operand::Number(o)) => holds(n.cmp(o)),
                    (ValueKind::Date(d), Operand::Date(o)) => holds(d.cmp(o)),
                    _ => false,
                })
        }))
    }

    fn and(&mut self, fragments: Vec<Truths>) -> Result<Truths, Infallible> {
        Ok(std::array::from_fn(|i| fragments.iter().all(|f| f[i])))
    }

    fn or(&mut self, fragments: Vec<Truths>) -> Result<Truths, Infallible> {
        Ok(std::array::from_fn(|i| fragments.iter().any(|f| f[i])))
    }

    fn not(&mut self, fragment: Truths) -> Result<Truths, Infallible> {
        Ok(fragment.map(|v| !v))
    }
}

/// The snapshots (by letter) a translation that finds what Match finds selects.
fn found(search: &Search) -> String {
    let truths = search.translate(&mut Snapshots::sample()).unwrap();
    "ABCDE"
        .chars()
        .zip(truths)
        .filter_map(|(letter, yes)| yes.then_some(letter))
        .collect()
}

/// Every sample search of the written sample, with the snapshots Match finds for it.
const SAMPLE: &[(&str, &str)] = &[
    ("((anthro or human) and gay) or straight", "ABC"),
    ("anthro gay", "A"),
    ("-anthro", "BDE"),
    ("not (gay or straight)", "DE"),
    ("not not anthro", "AC"),
    ("--anthro", "AC"),
    ("-(anthro gay)", "BCDE"),
    ("character:zuri", "A"),
    ("zuri", ""),
    ("size::m", "A"),
    ("size:*", "AC"),
    ("score:>5", "B"),
    ("score:>=3", "BD"),
    ("feline", "C"),
    ("lion -mammal", "E"),
    ("rating:safe", "ACDE"),
    ("safe", ""),
    ("rating::safe", "ACDE"),
    ("nothing", ""),
    ("not-x", ""),
];

#[test]
fn an_evaluating_translator_finds_what_match_finds_for_every_sample_search() {
    for (text, expected) in SAMPLE {
        assert_eq!(found(&read(text)), *expected, "{text}");
    }
    let taxonomy = Taxonomy::build([(tag("shiba"), tag("shiba_inu"))], [], []).unwrap();
    let shiba = read_search("shiba", &Limits::default(), &taxonomy).unwrap();
    assert_eq!(found(&shiba), "D");
}

#[test]
fn comparisons_apply_only_to_values_of_the_operands_kind() {
    // A word value never matches, and a number operand never matches a date.
    let mut one = Snapshots {
        held: vec![BTreeSet::from([tag("score:high"), tag("born:2026-01-01")])],
    };
    one.held.resize(5, BTreeSet::new());
    for text in ["score:>0", "score:<=0", "born:>0", "born:>=2025-01-01"] {
        let truths = read(text).translate(&mut one).unwrap();
        assert_eq!(truths[0], text == "born:>=2025-01-01", "{text}");
    }
    let _: (Number, Date); // the operand's two kinds are dapple's own types
}

// Huge nesting, on a small stack.

#[test]
fn a_million_nested_parentheses_translate_on_a_small_stack() {
    const MILLION: usize = 1_000_000;
    let limits = Limits::default()
        .with_search_chars(usize::MAX / 8)
        .with_search_terms(usize::MAX)
        .with_search_depth(usize::MAX)
        .0;
    let text = format!("{}a{}", "(".repeat(MILLION), ")".repeat(MILLION));
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || {
            let search = read_search(&text, &limits, &Taxonomy::empty()).unwrap();
            let mut translator = Text::default();
            assert_eq!(search.translate(&mut translator).unwrap(), "a");
            assert_eq!(translator.calls, ["tag a"]);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn a_million_nots_around_groups_translate_reduced_on_a_small_stack() {
    const MILLION: usize = 1_000_000;
    let limits = Limits::default()
        .with_search_chars(usize::MAX / 8)
        .with_search_terms(usize::MAX)
        .with_search_depth(usize::MAX)
        .0;
    for nots in [MILLION, MILLION + 1] {
        let text = format!("{}a b{}", "-(".repeat(nots), ")".repeat(nots));
        std::thread::Builder::new()
            .stack_size(256 * 1024)
            .spawn(move || {
                let search = read_search(&text, &limits, &Taxonomy::empty()).unwrap();
                // The "not"s reduce across the groups: an even run is none, an odd run is one.
                let expected = if nots % 2 == 0 {
                    "and(a b)"
                } else {
                    "not(and(a b))"
                };
                assert_eq!(search.translate(&mut Text::default()).unwrap(), expected);
            })
            .unwrap()
            .join()
            .unwrap();
    }
}
