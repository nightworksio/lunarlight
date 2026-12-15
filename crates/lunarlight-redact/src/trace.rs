//! A redactor as what a trace's attributes, a log record's body and a
//! metric's attributes pass through before they are kept, so that nothing
//! a service says of its work carries a credential.

use std::borrow::Cow;

use lunarlight_trace::Scrub;
use serde_json::Value;

use crate::redactor::Redactor;

/// Each text as [`Redactor::text`] takes a credential out of it, and each
/// value as [`Redactor::value`] does.
impl Scrub for Redactor {
    fn text<'t>(&self, text: &'t str) -> Cow<'t, str> {
        Self::text(self, text)
    }

    fn value(&self, value: &mut Value) {
        // A value of more values than a redactor reads is left as its
        // marker alone, which is what is kept then.
        Self::value(self, value).unwrap_or_default();
    }
}

#[cfg(test)]
mod tests;
