//! Which rules fired, for a log that must say so without the values.

use std::collections::BTreeMap;

use serde::{Serialize, Serializer};

/// Which rule fired, and how often.
///
/// An audit log wants to know that a credential was about to be written, and
/// by which rule it was recognised, and it must not learn the credential to
/// say so. So a report holds names and counts and has nowhere to put a value.
///
/// A rule is named by its kind and its own name:
///
/// - `key:client_secret`, the entry of the [`Keys`](crate::Keys) that matched;
/// - `shape:jwt`, the [`Shape`](crate::Shape) that matched;
/// - `known:SMTP_PASSWORD`, the name the known value's secret carries, or
///   `known` where it has none;
/// - `overlong`, a line a [`Stream`](crate::Stream) could not read whole, or a
///   list or an object deeper than [`MOST_DEPTH`](crate::MOST_DEPTH).
///
/// Each marker written is counted once. Where several rules matched the same
/// text it counts for the one whose match starts first, and then for a known
/// value before a shape, and an earlier rule before a later one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report(BTreeMap<String, u64>);

impl Report {
    /// How often the rule named `rule` fired.
    #[must_use]
    pub fn count(&self, rule: &str) -> u64 {
        self.0.get(rule).copied().unwrap_or_default()
    }

    /// How many markers were written in all.
    #[must_use]
    pub fn total(&self) -> u64 {
        self.0.values().sum()
    }

    /// Whether nothing was redacted.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Each rule that fired and how often, in the order of their names.
    pub fn iter(&self) -> impl Iterator<Item = (&str, u64)> {
        self.0.iter().map(|(rule, count)| (rule.as_str(), *count))
    }

    /// Counts one marker written for `rule`.
    pub(crate) fn add(&mut self, rule: &str) {
        *self.0.entry(rule.to_owned()).or_default() =
            (*self.0.entry(rule.to_owned()).or_default()).saturating_add(1);
    }
}

/// An object of the rules' names and their counts.
impl Serialize for Report {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

#[cfg(test)]
mod tests;
