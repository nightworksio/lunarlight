//! Where a secret stands in a text and which rule found it, for whoever
//! has to say what leaked without leaking it again.

use lunarlight_lines::Place;

/// A secret found in a text: the rule that found it, and where it starts.
///
/// It holds nothing of the secret, neither a part of it nor how long it is,
/// so it may be printed and logged. The rule is named as a
/// [`Report`](crate::Report) names it, `known:SMTP_PASSWORD` by the name
/// the caller gave the secret, or `shape:jwt`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sighting {
    rule: String,
    place: Place,
}

impl Sighting {
    /// What the rule `rule` found at `place`.
    pub(crate) const fn new(rule: String, place: Place) -> Self {
        Self { rule, place }
    }

    /// The rule that found it, as a [`Report`](crate::Report) names it.
    #[must_use]
    pub fn rule(&self) -> &str {
        &self.rule
    }

    /// Where it starts: the byte, and the line as an editor counts them.
    #[must_use]
    pub const fn place(&self) -> Place {
        self.place
    }
}

#[cfg(test)]
mod tests;
