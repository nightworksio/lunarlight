//! A key and a value written as the file writes its own.

use super::Value;
use super::layout::Style;
use super::literal::{self, Quote};
use super::read::integer;

/// Whether `text` holds a control character but the tab, which only an
/// escape writes on one line.
pub(super) fn controlled(text: &str) -> bool {
    text.chars()
        .any(|character| character.is_control() && character != '\t')
}

/// `text` in quotes: in `quote`, or in double quotes where it holds a
/// control character but the tab.
pub(super) fn text(text: &str, quote: Quote) -> String {
    literal::quoted(
        text,
        if controlled(text) {
            Quote::Double
        } else {
            quote
        },
    )
}

/// The key `name`: an integer where PHP reads it as one, and a string in
/// `quote` otherwise.
pub(super) fn key_of(name: &str, quote: Quote) -> String {
    match integer(name) {
        Some(number) => number.to_string(),
        None => text(name, quote),
    }
}

/// Where a value is written: the space its element's line starts with,
/// whether the array it is in has its elements on lines of their own,
/// whether its arrays are written `array(…)`, and whether its `=>` are
/// aligned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Place {
    pub(super) indent: String,
    pub(super) lined: bool,
    pub(super) long: bool,
    pub(super) aligned: bool,
}

/// What is written where, in a file's style.
pub(super) struct Writer<'s> {
    pub(super) style: &'s Style,
}

impl Writer<'_> {
    /// The element of `key` and `value`, the key's `=>` in `column` where
    /// it is aligned, and with a space before it otherwise.
    pub(super) fn element(
        &self,
        key: Option<&str>,
        value: &str,
        indent: usize,
        column: Option<usize>,
    ) -> String {
        let Some(key) = key else {
            return value.to_owned();
        };
        let key = key_of(key, self.style.quote);
        let width = indent.saturating_add(key.chars().count());
        let pad = column.map_or(1, |column| column.saturating_sub(width).max(1));
        format!("{key}{}=> {value}", " ".repeat(pad))
    }

    /// `value` written at `place`, or nothing for one that holds an
    /// expression. An array whose keys are `0`, `1` and so on in order is
    /// written with none.
    pub(super) fn value<'v>(&self, value: &'v Value, place: &Place) -> Option<String> {
        let entries = match value {
            Value::Text(said) => return Some(text(said, self.style.quote)),
            Value::Expression => return None,
            Value::Array(entries) => entries,
        };
        let (open, close) = if place.long {
            ("array(", ")")
        } else {
            ("[", "]")
        };
        if entries.is_empty() {
            return Some(format!("{open}{close}"));
        }
        let listed = entries
            .iter()
            .enumerate()
            .all(|(index, (key, _))| key.as_deref() == Some(index.to_string().as_str()));
        let key = |key: &'v Option<String>| key.as_deref().filter(|_| !listed);
        let inner = Place {
            indent: format!("{}{}", place.indent, self.style.unit),
            ..place.clone()
        };
        let width = inner.indent.chars().count();
        let column = place.aligned.then(|| {
            let widest = entries.iter().filter_map(|(name, _)| key(name));
            let widest = widest.map(|name| key_of(name, self.style.quote).chars().count());
            width
                .saturating_add(widest.max().unwrap_or(0))
                .saturating_add(1)
        });
        let mut written = Vec::with_capacity(entries.len());
        for (name, value) in entries {
            let value = self.value(value, &inner)?;
            let column = column.filter(|_| place.lined);
            written.push(self.element(key(name), &value, width, column));
        }
        if !place.lined {
            return Some(format!("{open}{}{close}", written.join(", ")));
        }
        let end = self.style.end;
        let count = written.len();
        let mut out = vec![open, end];
        for (index, element) in written.iter().enumerate() {
            let last = index.saturating_add(1) == count;
            let comma = if last && !self.style.trailing {
                ""
            } else {
                ","
            };
            out.extend([inner.indent.as_str(), element, comma, end]);
        }
        out.extend([place.indent.as_str(), close]);
        Some(out.concat())
    }
}
