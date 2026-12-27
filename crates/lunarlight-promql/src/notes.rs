//! What an answer is said to be worth: Prometheus' warnings and infos.

use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};

use lunarlight_clock::Timestamp;
use lunarlight_exposition::number;

use crate::error::place;

/// The most warnings an answer carries, and the most infos, as many as
/// Prometheus' API gives before it counts the rest.
const MOST_NOTES: usize = 10;

/// The buckets of a histogram that were counted down where a histogram only
/// counts up, and by how much.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Fixed {
    /// The bound of the lowest bucket that was changed.
    pub(crate) lowest: f64,
    /// The bound of the highest.
    pub(crate) highest: f64,
    /// The most a bucket was changed by.
    pub(crate) by: f64,
}

/// Every time a histogram's buckets were changed.
#[derive(Debug, Clone, Copy)]
struct Changed {
    fixed: Fixed,
    first: i64,
    last: i64,
    times: usize,
}

/// One note.
#[derive(Debug)]
struct Note {
    text: String,
    /// The byte of the query it is about.
    at: usize,
    changed: Option<Changed>,
}

/// The notes of one kind, each text once.
#[derive(Debug, Default)]
struct Kept {
    shown: Vec<Note>,
    /// The hash of each text that is not shown: only how many there are is
    /// told.
    others: BTreeSet<u64>,
}

impl Kept {
    /// Keeps the note `text` about byte `at`, or adds it to the one it is.
    fn add(&mut self, text: String, at: usize, changed: Option<Changed>) {
        if let Some(note) = self.shown.iter_mut().find(|note| note.text == text) {
            if let (Some(one), Some(other)) = (&mut note.changed, changed) {
                one.fixed.lowest = one.fixed.lowest.min(other.fixed.lowest);
                one.fixed.highest = one.fixed.highest.max(other.fixed.highest);
                one.fixed.by = one.fixed.by.max(other.fixed.by);
                one.first = one.first.min(other.first);
                one.last = one.last.max(other.last);
                one.times = one.times.saturating_add(1);
            }
        } else if self.shown.len() < MOST_NOTES {
            self.shown.push(Note { text, at, changed });
        } else {
            let mut hasher = DefaultHasher::new();
            text.hash(&mut hasher);
            self.others.insert(hasher.finish());
        }
    }

    /// Each note as Prometheus writes it, and how many more there are.
    fn written(self, kind: &str, query: &str) -> Vec<String> {
        let mut written: Vec<String> = self
            .shown
            .into_iter()
            .map(|note| {
                let (line, column) = place(query, note.at);
                let more = note.changed.map(details).unwrap_or_default();
                format!("PromQL {kind}: {}{more} ({line}:{column})", note.text)
            })
            .collect();
        if !self.others.is_empty() {
            let more = self.others.len();
            written.push(format!("{more} more {kind} annotations omitted"));
        }
        written
    }
}

/// Which buckets were changed, by how much, how often and between when.
fn details(changed: Changed) -> String {
    let fixed = changed.fixed;
    format!(
        ", from buckets {} to {}, with a max diff of {}, over {} samples from {} to {}",
        number::general(fixed.lowest),
        number::general(fixed.highest),
        two_digits(fixed.by),
        changed.times,
        second(changed.first),
        second(changed.last),
    )
}

/// `value` rounded to two digits, as Go's `%.2g` writes it.
fn two_digits(value: f64) -> String {
    let rounded = format!("{value:.1e}").parse().unwrap_or(value);
    number::written(rounded, -4..2)
}

/// The moment `at` in RFC 3339, in whole seconds.
fn second(at: i64) -> String {
    Timestamp::from_second(at / 1000)
        .map(|moment| moment.to_string())
        .unwrap_or_default()
}

/// What is noted while a query is answered.
#[derive(Debug, Default)]
pub(crate) struct Notes {
    warnings: Kept,
    infos: Kept,
}

impl Notes {
    /// Warns that `quantile` is none, about byte `at`.
    pub(crate) fn quantile(&mut self, quantile: f64, at: usize) {
        if (0.0..=1.0).contains(&quantile) {
            return;
        }
        let got = number::general(quantile);
        self.warnings.add(
            format!("quantile value should be between 0 and 1, got {got}"),
            at,
            None,
        );
    }

    /// Warns that a series of the metric `name` has `bound` for the bound of
    /// its bucket, which is no number.
    pub(crate) fn bucket(&mut self, bound: &str, name: &str, at: usize) {
        self.warnings.add(
            named(
                format!("bucket label \"le\" is missing or has a malformed value of {bound:?}"),
                name,
            ),
            at,
            None,
        );
    }

    /// Warns that a query over a range is ordered by labels, whatever is
    /// asked.
    pub(crate) fn sorted(&mut self, at: usize) {
        self.warnings.add(
            "sort is ineffective for range queries since results are always ordered by labels"
                .to_owned(),
            at,
            None,
        );
    }

    /// Says that `name` is not what a counter is called.
    pub(crate) fn counter(&mut self, name: &str, at: usize) {
        let counted = ["_total", "_sum", "_count", "_bucket"];
        if name.is_empty() || counted.iter().any(|ending| name.ends_with(ending)) {
            return;
        }
        self.infos.add(
            format!(
                "metric might not be a counter, name does not end in \
                 _total/_sum/_count/_bucket: {name:?}"
            ),
            at,
            None,
        );
    }

    /// Says that `operator` stands between two numbers, which it does
    /// nothing with.
    pub(crate) fn trimmed(&mut self, operator: &str, at: usize) {
        self.infos.add(
            format!(
                "incompatible sample types encountered for binary operator {operator:?}: \
                 float {operator} float"
            ),
            at,
            None,
        );
    }

    /// Says that the buckets of the metric `name` were changed as `fixed`
    /// says, for the moment `when`.
    pub(crate) fn fixed(&mut self, fixed: Fixed, name: &str, when: i64, at: usize) {
        self.infos.add(
            named(
                "input to histogram_quantile needed to be fixed for monotonicity (see \
                 https://prometheus.io/docs/prometheus/latest/querying/functions/#histogram_quantile)"
                    .to_owned(),
                name,
            ),
            at,
            Some(Changed {
                fixed,
                first: when,
                last: when,
                times: 1,
            }),
        );
    }

    /// The warnings and the infos about `query`, as Prometheus writes them.
    pub(crate) fn written(self, query: &str) -> (Vec<String>, Vec<String>) {
        (
            self.warnings.written("warning", query),
            self.infos.written("info", query),
        )
    }
}

/// `text` about the metric `name`, where it is known.
fn named(text: String, name: &str) -> String {
    if name.is_empty() {
        text
    } else {
        format!("{text} for metric name {name:?}")
    }
}

#[cfg(test)]
mod tests;
