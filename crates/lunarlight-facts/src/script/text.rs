//! The string literals of TypeScript and JavaScript.

use oxc_ast::ast::{Expression, PropertyKey, StringLiteral, TemplateLiteral};
use oxc_span::GetSpan;
use oxc_str::JSStr;

use super::Reader;
use crate::{Kind, Piece, Quote, Text, Value};

impl Reader<'_, '_> {
    /// The text a literal is.
    pub(super) fn text(&self, literal: &StringLiteral<'_>) -> Text {
        let double = self.written(literal.span).starts_with('"');
        Text {
            quote: if double { Quote::Double } else { Quote::Single },
            pieces: Piece::some(literal.value.as_bytes()),
        }
    }

    /// The text a template literal is.
    pub(super) fn template(&self, literal: &TemplateLiteral<'_>) -> Text {
        let mut inserted = literal.expressions.iter();
        let pieces = literal.quasis.iter().flat_map(|part| {
            // A tag may be given an escape that means nothing.
            let value = part.value.cooked.map(JSStr::as_bytes);
            let mut pieces = Piece::some(value.unwrap_or(part.value.raw.as_bytes()));
            let next = inserted.next();
            pieces.extend(next.map(|next| Piece::Expression(self.at(next.span()))));
            pieces
        });
        Text {
            quote: Quote::Backtick,
            pieces: pieces.collect(),
        }
    }

    /// What the key of a property is. One without quotes or brackets is a text
    /// that has none, and one in quotes is the text it writes, in brackets or
    /// not.
    pub(super) fn key(&self, key: &PropertyKey<'_>) -> Value {
        let kind = match key {
            PropertyKey::StaticStringLiteral(text) => Kind::Text(self.text(text)),
            PropertyKey::StaticNumericLiteral(_) | PropertyKey::StaticBigIntLiteral(_) => {
                Kind::Number
            }
            key => match key.as_expression() {
                Some(key) => return self.value(key),
                None => Kind::Text(Text {
                    quote: Quote::Bare,
                    pieces: Piece::some(self.written(key.span()).as_bytes()),
                }),
            },
        };
        Value {
            at: self.at(key.span()),
            kind,
        }
    }

    /// The name a property has, where the source says it. A number is named
    /// by its value written out in full, without an exponent.
    pub(super) fn key_name(&self, key: &PropertyKey<'_>) -> Option<String> {
        match key {
            PropertyKey::PrivateIdentifier(_) => Some(self.written(key.span()).to_owned()),
            PropertyKey::StaticNumericLiteral(number) | PropertyKey::NumericLiteral(number) => {
                Some(number.value.to_string())
            }
            key => key.static_name().map(|name| string(name.as_js_str())),
        }
    }
}

/// The text `expression` is, where it is a literal.
pub(super) fn literal<'tree, 'arena>(
    expression: &'tree Expression<'arena>,
) -> Option<Literal<'tree, 'arena>> {
    match expression {
        Expression::StringLiteral(literal) => Some(Literal::String(literal)),
        Expression::TemplateLiteral(literal) => Some(Literal::Template(literal)),
        _ => None,
    }
}

/// A string literal, of either kind.
pub(super) enum Literal<'tree, 'arena> {
    String(&'tree StringLiteral<'arena>),
    Template(&'tree TemplateLiteral<'arena>),
}

/// The text of a name or a module that `value` writes. Half of a surrogate
/// pair is no text, so it is written as a replacement character and its four
/// digits, and a replacement character itself as one followed by `fffd`: no
/// two values give the same text.
pub(super) fn string(value: JSStr<'_>) -> String {
    if let Some(text) = value.as_str() {
        return text.to_owned();
    }
    let mut text = String::new();
    for one in value.chars() {
        match one.to_char() {
            Some('\u{fffd}') => text.push_str("\u{fffd}fffd"),
            Some(character) => text.push(character),
            None => {
                let unit = one.to_u32();
                let digits = [12, 8, 4, 0].map(|shift| char::from_digit(unit >> shift & 0xf, 16));
                text.push('\u{fffd}');
                text.extend(digits.into_iter().flatten());
            }
        }
    }
    text
}
