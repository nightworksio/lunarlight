//! What `concat!` and `format!` join.
//!
//! `concat!("a", b)` joins what it is given. `format!("a {} {c}", b)` joins
//! the text of its format and the values it puts in, each where the source
//! has it: `"a "`, `b`, `" "` and `c`, which is a name inside the format.
//! That is known where every byte of the format is written as itself, so a
//! format with an escape in it is a call like any other macro.

use std::collections::HashMap;

use syn::{Expr, Lit, LitStr, Macro};

use super::Reader;
use crate::{Kind, Piece, Quote, Text, Value};

impl Reader<'_> {
    /// What the macro `called` joins, where it is one that joins.
    pub(super) fn joined_by(&self, called: &Macro, depth: usize) -> Option<Vec<Value>> {
        let name = called.path.segments.last()?.ident.to_string();
        let given = self.given(called.tokens.clone())?;
        match name.as_str() {
            "concat" => {
                let mut found = Vec::new();
                for value in &given {
                    self.join(&mut found, value, depth);
                }
                Some(found)
            }
            "format" => {
                let mut given = given.iter();
                let Some(Expr::Lit(format)) = given.next() else {
                    return None;
                };
                let Lit::Str(format) = &format.lit else {
                    return None;
                };
                self.formatted(format, given.collect(), depth)
            }
            _ => None,
        }
    }

    /// What `format` joins, with `given` as the values after it.
    fn formatted(&self, format: &LitStr, given: Vec<&Expr>, depth: usize) -> Option<Vec<Value>> {
        let mut named = HashMap::new();
        let mut positional = Vec::new();
        for value in given {
            match value {
                Expr::Assign(assign) => {
                    let Expr::Path(name) = &*assign.left else {
                        return None;
                    };
                    named.insert(name.path.get_ident()?.to_string(), &*assign.right);
                }
                value => positional.push(value),
            }
        }
        let text = format.value();
        let written = self.written(format.span());
        let base = self
            .at(format.span())
            .start
            .saturating_add(content(written, &text)?);
        let mut found = Vec::new();
        let mut shown = String::new();
        // Where the text that is being gathered starts, and where the reading is.
        let (mut from, mut at) = (0, 0);
        // The positional value that `{}` puts in next.
        let mut next = 0;
        while let Some(rest) = text.get(at..).filter(|rest| !rest.is_empty()) {
            if rest.starts_with("{{") || rest.starts_with("}}") {
                shown.push_str(rest.get(..1)?);
                at = at.saturating_add(2);
                continue;
            }
            if !rest.starts_with('{') {
                let character = rest.chars().next()?;
                if character == '}' {
                    return None;
                }
                shown.push(character);
                at = at.saturating_add(character.len_utf8());
                continue;
            }
            let close = rest.find('}')?;
            let inside = rest.get(1..close)?;
            let (argument, spec) = inside.split_once(':').unwrap_or((inside, ""));
            if !shown.is_empty() {
                found.push(self.shown(&shown, base.saturating_add(from)..base.saturating_add(at)));
                shown.clear();
            }
            // `.*` takes the precision from the next positional value.
            if spec.contains(".*") {
                positional.get(next)?;
                next = next.saturating_add(1);
            }
            let value = if argument.is_empty() {
                next = next.saturating_add(1);
                positional
                    .get(next.saturating_sub(1))
                    .map(|value| self.value_in(value, depth))
            } else if let Ok(index) = argument.parse::<usize>() {
                positional
                    .get(index)
                    .map(|value| self.value_in(value, depth))
            } else if let Some(value) = named.get(argument) {
                Some(self.value_in(value, depth))
            } else {
                // A name the format takes from where it is written.
                let start = base.saturating_add(at).saturating_add(1);
                Some(Value {
                    at: self
                        .lines
                        .locate(start..start.saturating_add(argument.len())),
                    kind: self.scopes.parameter(argument).unwrap_or(Kind::Name),
                })
            };
            found.push(value?);
            at = at.saturating_add(close.saturating_add(1));
            from = at;
        }
        if !shown.is_empty() {
            found.push(self.shown(&shown, base.saturating_add(from)..base.saturating_add(at)));
        }
        Some(found)
    }

    /// Text of a format, at `bytes`.
    fn shown(&self, text: &str, bytes: std::ops::Range<usize>) -> Value {
        Value {
            at: self.lines.locate(bytes),
            kind: Kind::Text(Text {
                quote: Quote::Bare,
                pieces: Piece::some(text.as_bytes()),
            }),
        }
    }
}

/// Where `text` starts in the literal that is `written`, where every byte of
/// it is written as itself.
fn content(written: &str, text: &str) -> Option<usize> {
    let open = (written.find('"')?).saturating_add(1);
    let hashes = open
        .saturating_sub(1)
        .saturating_sub(usize::from(written.starts_with('r')));
    let end = written.len().checked_sub(hashes.saturating_add(1))?;
    (written.get(open..end)? == text).then_some(open)
}
