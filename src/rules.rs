//! The ready-made rules: `one_per_key`, `reserved_key` and `max_tags`.
//!
//! Each is a small value implementing [`Rule`]. A consumer writes any other rule as code.

use crate::key::Key;
use crate::rule::Rule;
use crate::tag::Tag;
use crate::tagset::TagSet;

/// The tags of a set that sit under `key`, in set order.
fn under<'a>(key: &'a Key, tags: &'a TagSet) -> Vec<&'a Tag> {
    tags.iter()
        .filter(|tag| tag.key_text() == Some(key.as_str()))
        .collect()
}

fn join(tags: &[&Tag]) -> String {
    let texts: Vec<&str> = tags.iter().map(|tag| tag.as_str()).collect();
    texts.join(", ")
}

struct OnePerKey(Key);

impl Rule for OnePerKey {
    fn name(&self) -> String {
        format!("one_per_key({})", self.0)
    }

    fn scrutinize(&self, tags: &TagSet) -> Result<(), String> {
        let held = under(&self.0, tags);
        if held.len() < 2 {
            return Ok(());
        }
        Err(format!(
            "{} tags under `{}`, at most one allowed: {}",
            held.len(),
            self.0,
            join(&held)
        ))
    }
}

struct ReservedKey(Key);

impl Rule for ReservedKey {
    fn name(&self) -> String {
        format!("reserved_key({})", self.0)
    }

    fn scrutinize(&self, tags: &TagSet) -> Result<(), String> {
        let held = under(&self.0, tags);
        if held.is_empty() {
            return Ok(());
        }
        Err(format!(
            "`{}` is reserved, but the set holds {}",
            self.0,
            join(&held)
        ))
    }
}

struct MaxTags(usize);

impl Rule for MaxTags {
    fn name(&self) -> String {
        format!("max_tags({})", self.0)
    }

    fn scrutinize(&self, tags: &TagSet) -> Result<(), String> {
        if tags.len() <= self.0 {
            return Ok(());
        }
        Err(format!(
            "the set holds {} tags, at most {} allowed",
            tags.len(),
            self.0
        ))
    }
}

/// Refuses a set holding two or more tags under `key`. Named `one_per_key(size)`.
///
/// ```
/// use dapple::rules::one_per_key;
/// use dapple::{Key, Limits, Rule};
///
/// let rule = one_per_key(Key::read("size", &Limits::default())?);
/// assert_eq!(rule.name(), "one_per_key(size)");
/// # Ok::<(), dapple::Diagnostic>(())
/// ```
pub fn one_per_key(key: Key) -> impl Rule + 'static {
    OnePerKey(key)
}

/// Refuses a set holding any tag under `key`. Named `reserved_key(rating)`.
///
/// dapple reserves no key itself; a consumer reserves its own.
pub fn reserved_key(key: Key) -> impl Rule + 'static {
    ReservedKey(key)
}

/// Refuses a set holding more than `n` tags. Named `max_tags(40)`.
///
/// It counts whatever the set holds, so implied tags count when `derive` was on.
pub fn max_tags(n: usize) -> impl Rule + 'static {
    MaxTags(n)
}
