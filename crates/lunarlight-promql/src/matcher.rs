//! What a selector asks of one label.

use std::fmt;
use std::iter::{once, successors};

use regex::{Captures, Regex, RegexBuilder};

use crate::error::Kind;
use crate::labels::Labels;

/// How much memory an expression that weighs one takes compiled, at most:
/// 16 KiB. What it takes is looked for from here up, four times as much each
/// time, which comes to an end from any size but none.
const LIGHT: usize = 16_384;

/// How a label's value is compared with a matcher's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Comparison {
    /// It is the value, `=`.
    Equal,
    /// It is another, `!=`.
    NotEqual,
    /// The whole of it matches the regular expression, `=~`.
    Matches,
    /// The whole of it does not match, `!~`.
    MatchesNot,
}

/// What a selector asks of one label of a series.
///
/// A series without the label is asked as one whose label is empty, as
/// Prometheus reads it.
#[derive(Clone)]
pub struct Matcher {
    name: String,
    comparison: Comparison,
    value: String,
    /// The value compiled, for the two comparisons that match one.
    expression: Option<Expression>,
}

impl Matcher {
    /// The matcher that asks for the label `name` to compare with `value`,
    /// an expression taking at most `most` bytes compiled.
    pub(crate) fn new(
        name: String,
        comparison: Comparison,
        value: String,
        most: usize,
    ) -> Result<Self, Kind> {
        let expression = match comparison {
            Comparison::Equal | Comparison::NotEqual => None,
            Comparison::Matches | Comparison::MatchesNot => {
                Some(Expression::of_label(&value, most)?)
            }
        };
        Ok(Self {
            name,
            comparison,
            value,
            expression,
        })
    }

    /// The matcher for a metric's name.
    pub(crate) fn metric(name: String) -> Self {
        Self {
            name: crate::labels::NAME.to_owned(),
            comparison: Comparison::Equal,
            value: name,
            expression: None,
        }
    }

    /// The label it asks about.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// How it compares.
    #[must_use]
    pub const fn comparison(&self) -> Comparison {
        self.comparison
    }

    /// What it compares with, a regular expression as RE2 writes one for the
    /// two comparisons that match one.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }

    /// Whether it compares with a regular expression.
    pub(crate) const fn is_expression(&self) -> bool {
        self.expression.is_some()
    }

    /// Whether a label with `value` is what it asks for.
    #[must_use]
    pub fn takes(&self, value: &str) -> bool {
        let matched = self
            .expression
            .as_ref()
            .is_some_and(|expression| expression.regex.is_match(value));
        match self.comparison {
            Comparison::Equal => value == self.value,
            Comparison::NotEqual => value != self.value,
            Comparison::Matches => matched,
            Comparison::MatchesNot => !matched,
        }
    }

    /// How much work it is to ask it of a series with `labels`, as
    /// [`Expression::work`] counts it; none where it has no expression.
    pub(crate) fn work(&self, labels: &Labels) -> usize {
        self.expression
            .as_ref()
            .map_or(0, |expression| expression.work(labels.get(&self.name)))
    }

    /// Whether a series with `labels` is what it asks for.
    #[must_use]
    pub fn selects(&self, labels: &Labels) -> bool {
        self.takes(labels.get(&self.name))
    }
}

/// The label and the comparison, and not the value, which may be anything
/// whoever wrote the query looked for.
impl fmt::Debug for Matcher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Matcher")
            .field("name", &self.name)
            .field("comparison", &self.comparison)
            .finish_non_exhaustive()
    }
}

/// A regular expression compiled, and how much asking it costs.
#[derive(Debug, Clone)]
pub(crate) struct Expression {
    regex: Regex,
    /// The name Go gives each group, the whole match's first, for
    /// `label_replace`'s `$name`; none where the expression only matches.
    names: Vec<Option<String>>,
    /// How many times [`LIGHT`] it takes compiled. An expression may be in
    /// each of its places at once, so a byte costs as much as it is large.
    weight: usize,
}

impl Expression {
    /// `expression` compiled to match the whole of a label, line ends among
    /// its characters. At most `most` bytes.
    ///
    /// It is read on its own before anything is put around it, as Prometheus
    /// reads it: `a)|(b` would otherwise close the group that holds it to
    /// both ends, and match every label that starts with an `a`.
    fn of_label(expression: &str, most: usize) -> Result<Self, Kind> {
        let read = lunarlight_re2::rust(expression).map_err(|_| Kind::Regex)?;
        Self::compiled(&format!("^(?s:{read})$"), most)
    }

    /// `expression`, one of RE2's, compiled to match a whole text, line ends
    /// among its characters, as `label_replace` does, which reads it with
    /// what is put around it. At most `most` bytes.
    pub(crate) fn whole(expression: &str, most: usize) -> Result<Self, Kind> {
        let read =
            lunarlight_re2::written(&format!("^(?s:{expression})$")).map_err(|_| Kind::Regex)?;
        let compiled = Self::compiled(read.text(), most)?;
        Ok(Self {
            names: read.names().to_vec(),
            ..compiled
        })
    }

    /// `written`, an expression of Rust's, compiled to at most `most` bytes.
    ///
    /// What it takes is asked by building it within a small size first and
    /// then within four times that, up to half of `most`: a build stops
    /// where it passes its size, so all of them cost little more than the
    /// last.
    fn compiled(written: &str, most: usize) -> Result<Self, Kind> {
        let smaller = successors(Some(LIGHT), |size| size.checked_mul(4));
        let half = most.div_euclid(2);
        for size in smaller.take_while(|size| *size <= half).chain(once(most)) {
            let built = RegexBuilder::new(written)
                .size_limit(size)
                .dfa_size_limit(most)
                .build();
            match built {
                Ok(regex) => {
                    let weight = size.div_ceil(LIGHT);
                    let names = Vec::new();
                    return Ok(Self {
                        regex,
                        names,
                        weight,
                    });
                }
                Err(regex::Error::CompiledTooBig(_)) => {}
                Err(_) => return Err(Kind::Regex),
            }
        }
        Err(Kind::RegexTooLarge { most })
    }

    /// How much work it is to ask it of `text`: its bytes and one more, as
    /// an empty one is asked too, each as often as the expression weighs.
    pub(crate) fn work(&self, text: &str) -> usize {
        text.len().saturating_add(1).saturating_mul(self.weight)
    }

    /// What its groups match of `text`, where it matches.
    pub(crate) fn captures<'t>(&self, text: &'t str) -> Option<Matched<'_, 't>> {
        let groups = self.regex.captures(text)?;
        Some(Matched {
            groups,
            names: &self.names,
        })
    }
}

/// What an expression's groups matched of a text, with the names Go gives
/// them.
#[derive(Debug)]
pub(crate) struct Matched<'e, 't> {
    groups: Captures<'t>,
    names: &'e [Option<String>],
}

impl<'t> Matched<'_, 't> {
    /// What the group of this number matched, where it took part.
    pub(crate) fn numbered(&self, number: usize) -> Option<&'t str> {
        self.groups.get(number).map(|group| group.as_str())
    }

    /// What the group of this name matched, as Go's `Expand` finds it: the
    /// first group of the name that took part, as one name may be given to
    /// several groups.
    pub(crate) fn named(&self, name: &str) -> Option<&'t str> {
        self.names
            .iter()
            .enumerate()
            .filter(|(_, given)| given.as_deref() == Some(name))
            .find_map(|(number, _)| self.numbered(number))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOST: usize = 1024 * 1024;

    fn matcher(comparison: Comparison, value: &str) -> Matcher {
        Matcher::new("job".to_owned(), comparison, value.to_owned(), MOST).unwrap()
    }

    #[test]
    fn each_comparison_takes_what_it_says() {
        for (comparison, value, taken, left) in [
            (Comparison::Equal, "api", "api", "apis"),
            (Comparison::NotEqual, "api", "apis", "api"),
            (Comparison::Matches, "a.i|b", "api", "xb"),
            (Comparison::Matches, "a.*", "a\nb", "ba"),
            (Comparison::Matches, "\\Qa.b", "a.b", "axb"),
            (Comparison::MatchesNot, "a.i|b", "xb", "b"),
        ] {
            let matcher = matcher(comparison, value);
            assert!(matcher.takes(taken), "{comparison:?} {value} {taken}");
            assert!(!matcher.takes(left), "{comparison:?} {value} {left}");
        }
    }

    #[test]
    fn a_series_without_the_label_is_asked_as_an_empty_one() {
        let labels = Labels::new([("zone", "a")]);
        assert!(matcher(Comparison::Equal, "").selects(&labels));
        assert!(matcher(Comparison::Matches, ".*").selects(&labels));
        assert!(!matcher(Comparison::Matches, ".+").selects(&labels));
        assert!(matcher(Comparison::NotEqual, "api").selects(&labels));
    }

    #[test]
    fn an_expression_is_re2s_and_no_larger_than_it_may_be() {
        let new = |value: &str, most| {
            Matcher::new("a".to_owned(), Comparison::Matches, value.to_owned(), most)
                .map(|_| ())
                .unwrap_err()
        };
        assert_eq!(new("a**", MOST), Kind::Regex);
        assert_eq!(new("(", MOST), Kind::Regex);
        assert_eq!(new("a)|(b", MOST), Kind::Regex);
        assert_eq!(new("a{1000}", 100), Kind::RegexTooLarge { most: 100 });
        // One that is none of Rust's either is no larger one.
        let refused = Expression::compiled("(", MOST).map(|_| ());
        assert_eq!(refused, Err(Kind::Regex));
    }

    #[test]
    fn an_expression_weighs_what_it_takes_compiled() {
        let work = |value: &str, most, text| {
            Expression::of_label(value, most).map(|expression| expression.work(text))
        };
        assert_eq!(work("a|b", MOST, ""), Ok(1));
        assert_eq!(work("a|b", MOST, "abc"), Ok(4));
        // A thousand places take more than 16 KiB, and less than 64.
        assert_eq!(work("a{1000}", MOST, "abc"), Ok(16));
        assert_eq!(work("a{1000}", 64 * 1024, "abc"), Ok(16));
        let most = 16 * 1024;
        assert_eq!(work("a{1000}", most, ""), Err(Kind::RegexTooLarge { most }));
        assert_eq!(work("a|b", most, "abc"), Ok(4));

        let labels = Labels::new([("job", "abc")]);
        assert_eq!(matcher(Comparison::Matches, "a.*").work(&labels), 4);
        assert_eq!(matcher(Comparison::Equal, "abc").work(&labels), 0);
    }

    #[test]
    fn a_matcher_answers_what_it_asks_and_shows_no_value() {
        let matcher = matcher(Comparison::Equal, "hunter2");
        assert_eq!(matcher.name(), "job");
        assert_eq!(matcher.comparison(), Comparison::Equal);
        assert_eq!(matcher.value(), "hunter2");
        assert_eq!(
            format!("{matcher:?}"),
            "Matcher { name: \"job\", comparison: Equal, .. }"
        );
        let metric = Matcher::metric("up".to_owned());
        assert_eq!((metric.name(), metric.value()), ("__name__", "up"));
    }
}
