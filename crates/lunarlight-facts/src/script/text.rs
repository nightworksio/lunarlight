//! The string literals of TypeScript and JavaScript.

use oxc_ast::ast::{Expression, PropertyKey, StringLiteral, TemplateLiteral};
use oxc_span::GetSpan;

use super::Reader;
use crate::{Kind, Piece, Quote, Text, Value};

impl Reader<'_, '_> {
    /// The text a literal is.
    pub(super) fn text(&self, literal: &StringLiteral<'_>) -> Text {
        let double = self.written(literal.span).starts_with('"');
        let value = literal.value.as_str();
        Text {
            quote: if double { Quote::Double } else { Quote::Single },
            pieces: pieces(value, literal.lone_surrogates),
        }
    }

    /// The text a template literal is.
    pub(super) fn template(&self, literal: &TemplateLiteral<'_>) -> Text {
        let mut inserted = literal.expressions.iter();
        let pieces = literal.quasis.iter().flat_map(|part| {
            // A tag may be given an escape that means nothing.
            let value = part.value.cooked.unwrap_or(part.value.raw);
            let mut pieces = pieces(value.as_str(), part.lone_surrogates);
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
    /// that has none.
    pub(super) fn key(&self, key: &PropertyKey<'_>) -> Value {
        match key.as_expression() {
            Some(key) => self.value(key),
            None => Value {
                at: self.at(key.span()),
                kind: Kind::Text(Text {
                    quote: Quote::Bare,
                    pieces: pieces(self.written(key.span()), false),
                }),
            },
        }
    }

    /// The name a property has, where the source says it.
    pub(super) fn key_name(&self, key: &PropertyKey<'_>) -> Option<String> {
        match key {
            PropertyKey::PrivateIdentifier(_) => Some(self.written(key.span()).to_owned()),
            key => key.static_name().map(String::from),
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

/// The pieces of `value`. Half of a surrogate pair is no text. With `halves`,
/// the parser writes each one as a replacement character and four digits, and
/// the character itself the same way.
fn pieces(value: &str, halves: bool) -> Vec<Piece> {
    if !halves {
        return Piece::some(value.as_bytes());
    }
    let mut parts = value.split('\u{fffd}');
    let mut bytes = parts.next().unwrap_or_default().as_bytes().to_vec();
    for part in parts {
        let (digits, rest) = part.split_at_checked(4).unwrap_or_default();
        let unit = u32::from_str_radix(digits, 16).unwrap_or_default();
        let [high, low] = [unit >> 6 & 0x3f, unit & 0x3f];
        let encoded = [0xe0 | unit >> 12, 0x80 | high, 0x80 | low];
        bytes.extend(encoded.iter().filter_map(|byte| u8::try_from(*byte).ok()));
        bytes.extend(rest.as_bytes());
    }
    Piece::some(&bytes)
}
