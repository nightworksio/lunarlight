//! The rules together, over text and over JSON.

use std::borrow::Cow;
use std::sync::Arc;

use lunarlight_secret::{REDACTED, Secret};
use serde_json::{Map, Value};

use crate::error::RuleError;
use crate::keys::{Keys, is_count, means_otherwise};
use crate::report::Report;
use crate::rules::Rules;
use crate::shape::Shape;
use crate::stream::Stream;

/// What a [`Redactor`] is made of.
///
/// It starts with everything that ships: the marker `[REDACTED]`, the keys of
/// [`Keys::credentials`] and [`Keys::private_content`], and the shapes of
/// [`Shape::standard`]. Forgetting to ask for a rule must not be how a token
/// is logged. Only the known values start empty, since they are the caller's.
///
/// Keep one and [`build`](Self::build) it again when a secret changes: a
/// redactor does not change, and building shares the shapes it was given.
#[derive(Debug, Clone)]
pub struct Builder {
    marker: String,
    keys: Keys,
    shapes: Option<Vec<Shape>>,
    known: Vec<Secret<String>>,
}

impl Default for Builder {
    fn default() -> Self {
        Redactor::builder()
    }
}

impl Builder {
    /// Writes `marker` in place of what is removed.
    ///
    /// One spelling per redactor, because a reader searches a log for it to
    /// check that the log was scrubbed.
    #[must_use]
    pub fn marker(mut self, marker: &str) -> Self {
        marker.clone_into(&mut self.marker);
        self
    }

    /// Removes the values under `keys`, and under no others, in JSON and in
    /// text.
    #[must_use]
    pub fn keys(mut self, keys: Keys) -> Self {
        self.keys = keys;
        self
    }

    /// Removes what has one of `shapes`, and no other shape.
    #[must_use]
    pub fn shapes(mut self, shapes: Vec<Shape>) -> Self {
        self.shapes = Some(shapes);
        self
    }

    /// Removes these exact values, and no others, wherever they are written.
    ///
    /// Hand over credentials and nothing beside them. An account's provider or
    /// its address is not a secret, and looking for it takes an ordinary word
    /// out of every line. A blank value is left out.
    #[must_use]
    pub fn known(mut self, known: Vec<Secret<String>>) -> Self {
        self.known = known;
        self
    }

    /// The redactor these rules make.
    ///
    /// # Errors
    ///
    /// [`RuleError`] where the marker cannot stand for a credential, or the
    /// known values are too many to look for.
    pub fn build(&self) -> Result<Redactor, RuleError> {
        let shapes = self.shapes.clone().map_or_else(Shape::standard, Ok)?;
        Ok(Redactor {
            rules: Arc::new(Rules::new(
                &self.marker,
                &self.known,
                self.keys.clone(),
                shapes,
            )?),
        })
    }
}

/// Removes credentials, by every rule it was made with at once.
///
/// Cloning one is cheap and shares its rules. Its `Debug` names the rules and
/// shows no value.
#[derive(Debug, Clone)]
pub struct Redactor {
    rules: Arc<Rules>,
}

impl Redactor {
    /// The rules of a new redactor, starting with everything that ships.
    #[must_use]
    pub fn builder() -> Builder {
        Builder {
            marker: REDACTED.to_owned(),
            keys: Keys::credentials().and(Keys::private_content()),
            shapes: None,
            known: Vec::new(),
        }
    }

    /// `text` without what its rules match, borrowed where there is nothing to
    /// remove.
    ///
    /// The keys are looked for as text writes them: `password=…`,
    /// `client_secret: "…"`, a query, a form, and JSON, also within a string.
    /// Use [`Redactor::value`] for a document that can be parsed. It knows
    /// where a value ends, and this has to read it.
    #[must_use]
    pub fn text<'t>(&self, text: &'t str) -> Cow<'t, str> {
        self.text_reported(text, &mut Report::default())
    }

    /// The same as [`Redactor::text`], adding what fired to `report`.
    #[must_use]
    pub fn text_reported<'t>(&self, text: &'t str, report: &mut Report) -> Cow<'t, str> {
        // Lossy, because a caller's shape may match half a character.
        self.rules
            .redacted(text.as_bytes(), 0, report)
            .map_or(Cow::Borrowed(text), |redacted| {
                Cow::Owned(String::from_utf8_lossy(&redacted).into_owned())
            })
    }

    /// Removes from `value` whatever is under one of its keys, at any depth,
    /// and what the rules over text match in every other string.
    ///
    /// What is under a key goes whole, a list or an object included: a client
    /// logs a header's value as a list of one. A number or a boolean under any
    /// other key is left as it is.
    pub fn value(&self, value: &mut Value) {
        self.value_reported(value, &mut Report::default());
    }

    /// The same as [`Redactor::value`], adding what fired to `report`.
    pub fn value_reported(&self, value: &mut Value, report: &mut Report) {
        match value {
            Value::String(text) => {
                if let Cow::Owned(redacted) = self.text_reported(text, report) {
                    *text = redacted;
                }
            }
            Value::Array(items) => {
                for item in items {
                    self.value_reported(item, report);
                }
            }
            Value::Object(fields) => self.fields(fields, report),
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
    }

    /// A stream that answers as [`Redactor::text`] does, for text that arrives
    /// in pieces.
    #[must_use]
    pub fn stream(&self) -> Stream {
        Stream::new(Arc::clone(&self.rules))
    }

    /// The names of fields are text like any other: a map may be keyed by the
    /// very token it is about. Where two of them come out the same, what is
    /// under them is removed too, since which was whose cannot be said.
    fn fields(&self, fields: &mut Map<String, Value>, report: &mut Report) {
        for (name, mut value) in std::mem::take(fields) {
            let shown = self.text_reported(&name, report).into_owned();
            let rule = self
                .rules
                .key(&name)
                .or_else(|| self.rules.key(&shown))
                .filter(|_| match &value {
                    Value::String(text) => !means_otherwise(name.as_bytes(), text),
                    Value::Number(number) => !number
                        .as_f64()
                        .is_some_and(|number| is_count(name.as_bytes(), number)),
                    other => !means_otherwise(name.as_bytes(), &other.to_string()),
                });
            if let Some(rule) = rule {
                self.replace(&mut value, &rule, report);
            } else {
                self.value_reported(&mut value, report);
            }
            if fields.contains_key(&shown) {
                value = Value::from(self.rules.marker());
            }
            fields.insert(shown, value);
        }
    }

    /// Replaces `value` with the marker, unless it already is.
    fn replace(&self, value: &mut Value, rule: &str, report: &mut Report) {
        if *value != self.rules.marker() {
            *value = Value::from(self.rules.marker());
            report.add(rule);
        }
    }
}

#[cfg(test)]
mod tests;
