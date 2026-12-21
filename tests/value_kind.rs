//! Kind of a value: word, number or date, with exact `Number` and `Date` values.

use dapple::{Date, Limits, Number, Tag, ValueKind};

fn kind(text: &str) -> ValueKind {
    // Room for a 255-digit value behind a key.
    Tag::read(text, &Limits::default().with_tag_chars(1000))
        .expect("a valid tag")
        .kind()
}

fn number(text: &str) -> Number {
    match kind(&format!("n:{text}")) {
        ValueKind::Number(n) => n,
        other => panic!("{text} is not a number: {other:?}"),
    }
}

fn date(text: &str) -> Date {
    match kind(&format!("d:{text}")) {
        ValueKind::Date(d) => d,
        other => panic!("{text} is not a date: {other:?}"),
    }
}

fn is_word(text: &str) -> bool {
    kind(text) == ValueKind::Word
}

#[test]
fn a_plain_tag_is_a_word() {
    assert!(is_word("fox"));
    assert!(is_word("2026-02-28"));
    assert!(is_word("7"));
}

#[test]
fn numbers_are_numbers() {
    for text in [
        "score:7",
        "score:-2.5",
        "score:0",
        "score:05",
        "score:5.0",
        "score:-0",
        "score:0.50",
    ] {
        assert!(matches!(kind(text), ValueKind::Number(_)), "{text}");
    }
}

#[test]
fn near_numbers_are_words() {
    for text in [
        "score:5.",
        "score:abc",
        "score:.5",
        "score:-",
        "score:--5",
        "score:+5",
        "score:1e5",
        "score:1,5",
        "score:5.5.5",
        "score:1_000",
        "score:-.5",
        "score:5-",
        "score:0x10",
    ] {
        assert!(is_word(text), "{text}");
    }
}

#[test]
fn dates_are_dates() {
    for text in [
        "date:2026-02-28",
        "date:0001-01-01",
        "date:9999-12-31",
        "date:2024-02-29",
    ] {
        assert!(matches!(kind(text), ValueKind::Date(_)), "{text}");
    }
}

#[test]
fn unreal_dates_are_words() {
    for text in [
        "date:2026-02-30",
        "date:0000-01-01",
        "date:2026-13-01",
        "date:2026-00-10",
        "date:2026-01-00",
        "date:2026-04-31",
        "date:2026-1-1",
        "date:26-01-01",
        "date:2026-01-011",
        "date:2026/01/01",
        "date:10000-01-01",
    ] {
        assert!(is_word(text), "{text}");
    }
}

#[test]
fn leap_years() {
    assert!(matches!(kind("d:2024-02-29"), ValueKind::Date(_)));
    assert!(matches!(kind("d:2000-02-29"), ValueKind::Date(_)));
    assert!(matches!(kind("d:0004-02-29"), ValueKind::Date(_)));
    assert!(is_word("d:2023-02-29"));
    assert!(is_word("d:1900-02-29"));
    assert!(is_word("d:2100-02-29"));
    assert!(is_word("d:0001-02-29"));
}

#[test]
fn year_range() {
    assert!(is_word("d:0000-12-31"));
    assert!(matches!(kind("d:0001-01-01"), ValueKind::Date(_)));
    assert!(matches!(kind("d:9999-12-31"), ValueKind::Date(_)));
}

#[test]
fn number_ordering_is_exact() {
    let ordered = ["-5", "2.5", "05", "100000000000000000000000000001"].map(number);
    assert!(ordered[0] < ordered[1]);
    assert!(ordered[1] < ordered[2]);
    assert!(ordered[2] < ordered[3]);
    assert_eq!(number("05"), number("5"));
    assert_eq!(number("5"), number("5.0"));
    assert_eq!(number("5.0"), number("05"));
    assert_eq!(number("05").cmp(&number("5.00")), std::cmp::Ordering::Equal);
}

#[test]
fn number_ordering_edge_cases() {
    assert_eq!(number("0"), number("-0"));
    assert_eq!(number("0"), number("-0.000"));
    assert!(number("-1") < number("0"));
    assert!(number("-2") < number("-1"));
    assert!(number("-2.5") < number("-2.25"));
    assert!(number("-10") < number("-9"));
    assert!(number("0.25") < number("0.3"));
    assert!(number("0.3") < number("0.30001"));
    assert!(number("9") < number("10"));
    assert!(number("0.1") > number("0.01"));
    // Not representable in a float: these differ only in the last digit.
    assert!(number("0.1000000000000000000000000001") > number("0.1"));
    assert!(number("-0.1000000000000000000000000001") < number("-0.1"));
    assert!(number("9007199254740993") > number("9007199254740992"));
}

#[test]
fn numbers_stay_distinct_tags() {
    let limits = Limits::default();
    let a = Tag::read("score:5", &limits).unwrap();
    let b = Tag::read("score:05", &limits).unwrap();
    let c = Tag::read("score:5.0", &limits).unwrap();
    assert_ne!(a, b);
    assert_ne!(a, c);
    assert_eq!(a.kind(), b.kind());
    assert_eq!(a.kind(), c.kind());
}

#[test]
fn very_long_numbers_neither_overflow_nor_round() {
    let nines = "9".repeat(255);
    let mut bigger = String::from("1");
    bigger.push_str(&"0".repeat(255));
    assert!(number(&nines) < number(&bigger));
    assert_eq!(number(&nines), number(&format!("0{nines}.000")));
    assert!(number(&format!("-{bigger}")) < number(&format!("-{nines}")));
    let tail = format!("{}1", "0".repeat(254));
    assert!(number(&format!("1.{tail}")) > number("1"));
    assert!(number(&format!("1.{tail}")) < number("1.0000000000000000000000000001"));
}

#[test]
fn dates_compare_by_calendar_order() {
    assert!(date("2026-02-28") < date("2026-03-01"));
    assert!(date("2026-12-31") < date("2027-01-01"));
    assert!(date("0999-12-31") < date("1000-01-01"));
    assert!(date("2024-02-29") < date("2024-03-01"));
    assert_eq!(date("2026-02-28"), date("2026-02-28"));
}

#[test]
fn display() {
    assert_eq!(date("0042-01-05").to_string(), "0042-01-05");
    assert_eq!(number("-2.5").to_string(), "-2.5");
    assert_eq!(number("05").to_string(), "5");
    assert_eq!(number("5.0").to_string(), "5");
    assert_eq!(number("-0").to_string(), "0");
    assert_eq!(number("0.50").to_string(), "0.5");
}

#[test]
fn a_value_after_the_first_colon_is_the_whole_value() {
    // `a:b:5`: the key is `a`, the value is `b:5`, a word.
    assert!(is_word("a:b:5"));
    assert!(is_word("a:b:2026-02-28"));
}
