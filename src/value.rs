//! Values a tag can carry: the exact `Number` and the calendar `Date`, and the kind of a value.
//!
//! A value is a number if it matches `'-'? [0-9]+ ( '.' [0-9]+ )?`, a date if it matches
//! `YYYY-MM-DD` and is a real date in the proleptic Gregorian calendar (years 0001 to 9999),
//! otherwise a word. Nothing here uses floating point, so nothing overflows or rounds.

use std::cmp::Ordering;
use std::fmt;

/// The kind of a tag's value: a word, or a number or date handed back as dapple's own value.
///
/// Shape: `dapple::ValueKind { Word, Number(Number), Date(Date) }`, given by `Tag::kind() -> ValueKind`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ValueKind {
    /// Neither a number nor a date, or no value at all (a plain tag).
    Word,
    /// A number such as `7`, `-2.5` or `05`.
    Number(Number),
    /// A real calendar date such as `2026-02-28`.
    Date(Date),
}

/// An exact decimal of any number of digits.
///
/// Numbers compare as decimals: `5`, `05` and `5.0` are equal, `-0` equals `0`, and no
/// floating point is involved. A `Number` is held as sign, integer digits and fraction digits,
/// the integer's leading zeros and the fraction's trailing zeros dropped, so equal values are
/// held identically. It displays in that held form: `05` shows as `5`, `5.0` as `5`.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Number {
    /// Never set for zero.
    negative: bool,
    /// ASCII digits without leading zeros; empty for a zero integer part.
    integer: String,
    /// ASCII digits without trailing zeros; empty for no fraction.
    fraction: String,
}

impl Number {
    fn magnitude_cmp(&self, other: &Number) -> Ordering {
        self.integer
            .len()
            .cmp(&other.integer.len())
            .then_with(|| self.integer.cmp(&other.integer))
            // Trailing zeros are gone, so digit-wise order is numeric order ("25" < "3").
            .then_with(|| self.fraction.cmp(&other.fraction))
    }
}

impl Ord for Number {
    fn cmp(&self, other: &Number) -> Ordering {
        match (self.negative, other.negative) {
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            (false, false) => self.magnitude_cmp(other),
            (true, true) => other.magnitude_cmp(self),
        }
    }
}

impl PartialOrd for Number {
    fn partial_cmp(&self, other: &Number) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.negative {
            f.write_str("-")?;
        }
        f.write_str(if self.integer.is_empty() {
            "0"
        } else {
            &self.integer
        })?;
        if !self.fraction.is_empty() {
            write!(f, ".{}", self.fraction)?;
        }
        Ok(())
    }
}

impl fmt::Debug for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Number({self})")
    }
}

/// A real date in the proleptic Gregorian calendar, years 0001 to 9999.
///
/// Dates compare by calendar order and display as `YYYY-MM-DD`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    // Field order matters for the derived `Ord`: year, then month, then day.
    year: u16,
    month: u8,
    day: u8,
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl fmt::Debug for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Date({self})")
    }
}

/// `value::parse_number(&str)`: reads `'-'? [0-9]+ ( '.' [0-9]+ )?` in full, or `None`.
pub(crate) fn parse_number(text: &str) -> Option<Number> {
    let rest = text.strip_prefix('-');
    let negative = rest.is_some();
    let rest = rest.unwrap_or(text);
    let (integer, fraction) = match rest.split_once('.') {
        Some((integer, fraction)) => (integer, Some(fraction)),
        None => (rest, None),
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(integer) || fraction.is_some_and(|f| !digits(f)) {
        return None;
    }
    let integer = integer.trim_start_matches('0');
    let fraction = fraction.unwrap_or("").trim_end_matches('0');
    let zero = integer.is_empty() && fraction.is_empty();
    Some(Number {
        negative: negative && !zero,
        integer: integer.to_owned(),
        fraction: fraction.to_owned(),
    })
}

/// `value::parse_date(&str)`: reads `YYYY-MM-DD` as a real date in years 0001 to 9999, or `None`.
pub(crate) fn parse_date(text: &str) -> Option<Date> {
    let b = text.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let field = |range: std::ops::Range<usize>| -> Option<u16> {
        let part = &b[range];
        if !part.iter().all(u8::is_ascii_digit) {
            return None;
        }
        Some(part.iter().fold(0u16, |n, d| n * 10 + u16::from(d - b'0')))
    };
    let year = field(0..4)?;
    let month = u8::try_from(field(5..7)?).ok()?;
    let day = u8::try_from(field(8..10)?).ok()?;
    if year == 0 || !(1..=12).contains(&month) || day == 0 || day > days_in_month(year, month) {
        return None;
    }
    Some(Date { year, month, day })
}

fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        _ => 28,
    }
}

/// Tells what a value's text is: a number, else a date, else a word.
pub(crate) fn kind_of(value: &str) -> ValueKind {
    if let Some(number) = parse_number(value) {
        ValueKind::Number(number)
    } else if let Some(date) = parse_date(value) {
        ValueKind::Date(date)
    } else {
        ValueKind::Word
    }
}
