//! The labels of a series.

use std::fmt;
use std::sync::Arc;

/// The label a metric's name is held in.
pub const NAME: &str = "__name__";

/// The labels that say what a metric is, which a function that answers
/// another number than the metric's drops.
pub(crate) const OF_METRIC: [&str; 3] = [NAME, "__type__", "__unit__"];

/// The labels of a series, in the order of their names, each once and none
/// empty: to Prometheus a label with no value is a label that is not there.
///
/// A clone is a count on what they share, so an answer of many steps holds
/// them once.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Labels(Arc<[(String, String)]>);

impl Labels {
    /// `pairs` as labels. Of two with one name the later is kept, and one
    /// with an empty value is left out, whichever it takes the place of.
    ///
    /// ```
    /// use lunarlight_promql::Labels;
    ///
    /// let labels = Labels::new([("job", "api"), ("__name__", "up"), ("zone", "")]);
    /// assert_eq!(labels.metric(), "up");
    /// assert_eq!(labels.get("zone"), "");
    /// assert_eq!(labels.iter().count(), 2);
    /// ```
    #[must_use]
    pub fn new<N: Into<String>, V: Into<String>>(pairs: impl IntoIterator<Item = (N, V)>) -> Self {
        let mut held: Vec<(String, String)> = pairs
            .into_iter()
            .map(|(name, value)| (name.into(), value.into()))
            .collect();
        // The sort keeps those of one name in their order, so the last of
        // them is the later one.
        held.sort_by(|one, other| one.0.cmp(&other.0));
        let mut kept: Vec<(String, String)> = Vec::with_capacity(held.len());
        for pair in held {
            match kept.last_mut() {
                Some(last) if last.0 == pair.0 => *last = pair,
                _ => kept.push(pair),
            }
        }
        kept.retain(|(_, value)| !value.is_empty());
        Self(kept.into())
    }

    /// The value of the label `name`, empty where there is none.
    #[must_use]
    pub fn get(&self, name: &str) -> &str {
        self.0
            .binary_search_by(|(held, _)| held.as_str().cmp(name))
            .ok()
            .and_then(|at| self.0.get(at))
            .map_or("", |(_, value)| value)
    }

    /// The metric's name, empty where there is none.
    #[must_use]
    pub fn metric(&self) -> &str {
        self.get(NAME)
    }

    /// Each label, its name and its value, in the order of their names.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|pair| (&*pair.0, &*pair.1))
    }

    /// How many bytes the names and the values have together.
    pub(crate) fn bytes(&self) -> usize {
        self.iter().fold(0, |sum, (name, value)| {
            sum.saturating_add(name.len()).saturating_add(value.len())
        })
    }

    /// Those that `keeps` keeps, by their names.
    pub(crate) fn that(&self, keeps: impl Fn(&str) -> bool) -> Self {
        if self.0.iter().all(|(name, _)| keeps(name)) {
            return self.clone();
        }
        Self(
            self.0
                .iter()
                .filter(|(name, _)| keeps(name))
                .cloned()
                .collect(),
        )
    }

    /// The same labels without those that say what the metric is.
    pub(crate) fn unnamed(&self) -> Self {
        self.that(|name| !OF_METRIC.contains(&name))
    }

    /// The same labels, with `name` set to `value`, or without it where
    /// `value` is empty.
    pub(crate) fn with(&self, name: &str, value: &str) -> Self {
        Self::new(self.iter().chain([(name, value)]))
    }
}

/// As Prometheus writes a series: `up{job="api"}`. A label may hold
/// anything, so what shows this says so by asking for it.
impl fmt::Display for Labels {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.metric())?;
        let mut others = self.iter().filter(|(name, _)| *name != NAME).peekable();
        if others.peek().is_none() && !self.metric().is_empty() {
            return Ok(());
        }
        f.write_str("{")?;
        for (place, (name, value)) in others.enumerate() {
            if place > 0 {
                f.write_str(", ")?;
            }
            write!(f, "{name}={value:?}")?;
        }
        f.write_str("}")
    }
}

/// The names of the labels, and the value of none but the metric's name.
impl fmt::Debug for Labels {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Labels")
            .field("metric", &self.metric())
            .field(
                "names",
                &self.iter().map(|(name, _)| name).collect::<Vec<_>>(),
            )
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(labels: &Labels) -> Vec<(&str, &str)> {
        labels.iter().collect()
    }

    #[test]
    fn labels_are_in_order_each_once_and_none_empty() {
        let labels = Labels::new([("b", "1"), ("a", "2"), ("b", "3"), ("c", "4"), ("c", "")]);
        assert_eq!(pairs(&labels), [("a", "2"), ("b", "3")]);
        assert_eq!(labels.get("b"), "3");
        assert_eq!(labels.get("c"), "");
        assert_eq!(labels.get("aa"), "");
        assert_eq!(labels, Labels::new([("a", "2"), ("b", "3")]));
        assert!(Labels::default() < labels);
    }

    #[test]
    fn labels_are_kept_set_and_unset() {
        let labels = Labels::new([(NAME, "up"), ("__type__", "gauge"), ("a", "1"), ("b", "2")]);
        assert_eq!(pairs(&labels.unnamed()), [("a", "1"), ("b", "2")]);
        assert_eq!(pairs(&labels.that(|name| name == "a")), [("a", "1")]);
        assert_eq!(labels.that(|_| true), labels);
        let only = labels.unnamed();
        assert_eq!(pairs(&only.with("a", "3")), [("a", "3"), ("b", "2")]);
        assert_eq!(pairs(&only.with("b", "")), [("a", "1")]);
        assert_eq!(pairs(&only.with("0", "x"))[0], ("0", "x"));
        assert_eq!([labels.bytes(), only.bytes()], [27, 4]);
    }

    #[test]
    fn labels_are_written_as_prometheus_writes_a_series() {
        let written = |pairs: &[(&str, &str)]| Labels::new(pairs.iter().copied()).to_string();
        assert_eq!(written(&[(NAME, "up")]), "up");
        assert_eq!(written(&[]), "{}");
        assert_eq!(
            written(&[(NAME, "up"), ("job", "a\"b"), ("zone", "c")]),
            "up{job=\"a\\\"b\", zone=\"c\"}"
        );
        assert_eq!(written(&[("job", "a")]), "{job=\"a\"}");
    }

    #[test]
    fn debug_shows_no_value_but_the_metrics_name() {
        let labels = Labels::new([(NAME, "up"), ("user", "hunter2")]);
        assert_eq!(
            format!("{labels:?}"),
            "Labels { metric: \"up\", names: [\"__name__\", \"user\"] }"
        );
    }
}
