//! Write: apply changes to a `TagSet` and keep the result only if its rulesets accept it.

use std::collections::BTreeSet;

use crate::change::Change;
use crate::check::judge;
use crate::diagnostic::Diagnostic;
use crate::hydrate::{Options, hydrate};
use crate::tag::Tag;
use crate::tagset::TagSet;
use crate::taxonomy::Taxonomy;

impl TagSet {
    /// `TagSet::write(&self, changes: &[Change], taxonomy: &Taxonomy, options: &Options) -> Result<TagSet, Diagnostic>`
    ///
    /// Applies changes to the set and returns the new set only if its rulesets accept it whole.
    ///
    /// In order: aliases are resolved in the starting set and in every change; the changes are
    /// applied in order (add puts a tag in, remove takes it out, "only" removes every other tag
    /// under that key and puts this one in); the result is hydrated with `taxonomy` and
    /// `options`; then every rule of every ruleset judges it once.
    ///
    /// Adding a tag already there, or removing one that is not, changes nothing and is no error.
    /// Changes that conflict are settled by their order. A write with no changes still hydrates
    /// and judges. With `derive` on, removing `mammal` while `lion` stays returns a set still
    /// holding `mammal`.
    ///
    /// The new set carries the same rulesets. A refusal is [`Diagnostic::RuleRefused`], naming
    /// every failing rule. The input set is never changed.
    ///
    /// ```
    /// use dapple::{Change, Limits, Options, Tag, TagSet, Taxonomy, read_changes};
    ///
    /// let limits = Limits::default();
    /// let start = TagSet::new([Tag::read("shiba", &limits)?], []);
    /// let changes = read_changes("harness -shiba", &limits)?;
    /// let written = start.write(&changes, &Taxonomy::empty(), &Options::default())?;
    /// assert_eq!(written.len(), 1);
    /// assert_eq!(start.len(), 1);
    /// # Ok::<(), dapple::Diagnostic>(())
    /// ```
    pub fn write(
        &self,
        changes: &[Change],
        taxonomy: &Taxonomy,
        options: &Options,
    ) -> Result<TagSet, Diagnostic> {
        // 1. Aliases, in the starting set and in every change.
        let mut tags: BTreeSet<Tag> = self
            .iter()
            .map(|tag| taxonomy.resolve(tag).clone())
            .collect();

        // 2. The changes, in order.
        for change in changes {
            match change {
                Change::Add(tag) => {
                    tags.insert(taxonomy.resolve(tag).clone());
                }
                Change::Remove(tag) => {
                    tags.remove(taxonomy.resolve(tag));
                }
                Change::Only(tag) => {
                    let tag = taxonomy.resolve(tag);
                    if let Some(key) = tag.key_text() {
                        tags.retain(|other| other.key_text() != Some(key));
                    }
                    tags.insert(tag.clone());
                }
            }
        }

        // 3. Hydrate the result.
        let written = TagSet::new(
            hydrate(&tags, taxonomy, options),
            self.rulesets().iter().cloned(),
        );

        // 4. Judge it once.
        judge(&written)?;
        Ok(written)
    }
}
