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

/// What is written where, in a file's style, and the bytes past which it
/// is written no further.
pub(super) struct Writer<'s> {
    pub(super) style: &'s Style,
    pub(super) most: usize,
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
        let mut out = String::new();
        self.keyed(key, indent, column, &mut out);
        out.push_str(value);
        out
    }

    /// What comes before an element's value: its key and `=>`, as
    /// [`element`](Self::element) writes them, onto `out`; nothing where it
    /// has no key.
    fn keyed(&self, key: Option<&str>, indent: usize, column: Option<usize>, out: &mut String) {
        let Some(key) = key else {
            return;
        };
        let key = key_of(key, self.style.quote);
        let width = indent.saturating_add(key.chars().count());
        let pad = column.map_or(1, |column| column.saturating_sub(width).max(1));
        out.push_str(&key);
        out.push_str(&" ".repeat(pad));
        out.push_str("=> ");
    }

    /// `value` written at `place`, or nothing for one that holds an
    /// expression. An array whose keys are `0`, `1` and so on in order is
    /// written with none.
    ///
    /// It is written only until it passes the writer's bytes. Each level
    /// of an array on lines of its own is indented a step deeper than the
    /// one it is in, by as much as the file indents, so what a file of wide
    /// indentation is given grows with the square of how deep it nests:
    /// what passes the bytes a file may have is refused for them when it is
    /// read back, so it is written no further. An expression is looked for
    /// first, so that one is refused wherever it is.
    pub(super) fn value(&self, value: &Value, place: &Place) -> Option<String> {
        if expressed(value) {
            return None;
        }
        let mut out = String::new();
        self.write(value, place, &mut out);
        Some(out)
    }

    /// `value`, which holds no expression, written at `place` onto `out`,
    /// as [`value`](Self::value) writes it.
    fn write<'v>(&self, value: &'v Value, place: &Place, out: &mut String) {
        let Value::Array(entries) = value else {
            // A text is written in its quotes. An expression is refused
            // before anything is written, so it writes nothing.
            if let Value::Text(said) = value {
                out.push_str(&text(said, self.style.quote));
            }
            return;
        };
        let (open, close) = if place.long {
            ("array(", ")")
        } else {
            ("[", "]")
        };
        out.push_str(open);
        if entries.is_empty() {
            out.push_str(close);
            return;
        }
        let listed = entries
            .iter()
            .enumerate()
            .all(|(index, (key, _))| key.as_deref() == Some(index.to_string().as_str()));
        let key = |key: &'v Option<String>| key.as_deref().filter(|_| !listed);
        if !place.lined {
            // An array on one line is written with no indentation, so its
            // place is the one it is in, and it is no longer than the value.
            for (index, (name, value)) in entries.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                self.keyed(key(name), 0, None, out);
                self.write(value, place, out);
            }
            out.push_str(close);
            return;
        }
        let end = self.style.end;
        out.push_str(end);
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
        let count = entries.len();
        for (index, (name, value)) in entries.iter().enumerate() {
            if out.len() > self.most {
                return;
            }
            out.push_str(&inner.indent);
            self.keyed(key(name), width, column, out);
            self.write(value, &inner, out);
            let last = index.saturating_add(1) == count;
            if !last || self.style.trailing {
                out.push(',');
            }
            out.push_str(end);
        }
        out.push_str(&place.indent);
        out.push_str(close);
    }
}

/// Whether `value` holds an expression anywhere: looked for on a stack of
/// its own, as a value is as deep as its caller makes it.
fn expressed(value: &Value) -> bool {
    let mut open = vec![value];
    while let Some(value) = open.pop() {
        match value {
            Value::Expression => return true,
            Value::Array(entries) => open.extend(entries.iter().map(|(_, inner)| inner)),
            Value::Text(_) => {}
        }
    }
    false
}
