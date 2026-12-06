//! The elements of JSX.

use oxc_ast::ast::{
    JSXAttributeItem, JSXAttributeValue, JSXChild, JSXElement, JSXExpression, StringLiteral,
};
use oxc_span::{GetSpan, Span};

use super::Reader;
use crate::place::{ANYWHERE, Place};
use crate::{Argument, CallKind, Kind, Piece, Position, Quote, Text, Value};

impl<'arena> Reader<'_, '_> {
    /// Keeps an element as a call, and reads what is in it.
    pub(super) fn element(&mut self, element: &JSXElement<'arena>) {
        let opening = &element.opening_element;
        let arguments = opening.attributes.iter();
        let arguments = arguments
            .map(|attribute| self.attribute(attribute))
            .collect();
        let name = Some(self.written(opening.name.span()).to_owned());
        let at = self.at(opening.span);
        let call = self.keep(CallKind::Element, name, None, arguments, at);
        for (index, attribute) in opening.attributes.iter().enumerate() {
            let place = Place::of(Position::Argument { call, index });
            match attribute {
                JSXAttributeItem::SpreadAttribute(more) => self.expression(&more.argument, place),
                JSXAttributeItem::Attribute(attribute) => {
                    if let Some(value) = &attribute.value {
                        self.given(value, place);
                    }
                }
            }
        }
        self.children(&element.children);
    }

    /// What an attribute of an element is.
    fn attribute(&self, attribute: &JSXAttributeItem<'arena>) -> Argument {
        match attribute {
            JSXAttributeItem::SpreadAttribute(more) => Argument {
                name: None,
                value: self.value(&more.argument),
                spread: true,
            },
            JSXAttributeItem::Attribute(attribute) => {
                let at = self.at(attribute.span);
                let value = match &attribute.value {
                    // Without a value, it says that something is so.
                    None => Value {
                        at,
                        kind: Kind::Boolean(true),
                    },
                    Some(JSXAttributeValue::StringLiteral(text)) => Value {
                        at: self.at(text.span),
                        kind: Kind::Text(self.quoted(text)),
                    },
                    Some(JSXAttributeValue::ExpressionContainer(held)) => {
                        match held.expression.as_expression() {
                            Some(value) => self.value(value),
                            None => Value {
                                at: self.at(held.span),
                                kind: Kind::Other,
                            },
                        }
                    }
                    Some(element) => Value {
                        at: self.at(element.span()),
                        kind: Kind::Call,
                    },
                };
                Argument {
                    name: Some(self.written(attribute.name.span()).to_owned()),
                    value,
                    spread: false,
                }
            }
        }
    }

    /// Reads the value of an attribute.
    fn given(&mut self, value: &JSXAttributeValue<'arena>, place: Place) {
        match value {
            JSXAttributeValue::StringLiteral(text) => {
                self.literal(self.quoted(text), place, self.at(text.span));
            }
            JSXAttributeValue::ExpressionContainer(held) => self.held_in(&held.expression, place),
            JSXAttributeValue::Element(element) => self.element(element),
            JSXAttributeValue::Fragment(fragment) => self.children(&fragment.children),
        }
    }

    /// Reads what is between braces.
    fn held_in(&mut self, held: &JSXExpression<'arena>, place: Place) {
        if let Some(value) = held.as_expression() {
            self.expression(value, place);
        }
    }

    /// Reads what is between the tags of an element.
    pub(super) fn children(&mut self, children: &[JSXChild<'arena>]) {
        for child in children {
            match child {
                JSXChild::Text(text) => {
                    let Span { start, end, .. } = text.span;
                    self.shown(
                        self.base.saturating_add(start as usize),
                        self.base.saturating_add(end as usize),
                    );
                }
                JSXChild::Element(element) => self.element(element),
                JSXChild::Fragment(fragment) => self.children(&fragment.children),
                JSXChild::ExpressionContainer(held) => {
                    self.held_in(&held.expression, Place::of(Position::Output));
                }
                JSXChild::Spread(more) => self.expression(&more.expression, ANYWHERE),
            }
        }
    }

    /// Keeps the text between two bytes of the source, if there is any. The
    /// blank space around it is not in it.
    pub(super) fn shown(&mut self, start: usize, end: usize) {
        let text = self.source.get(start..end).unwrap_or_default();
        let shown = text.trim();
        if !shown.is_empty() {
            let start = start
                .saturating_add(text.len())
                .saturating_sub(text.trim_start().len());
            let at = self.lines.locate(start..start.saturating_add(shown.len()));
            self.literal(bare(shown, Quote::Bare), Place::of(Position::Output), at);
        }
    }

    /// The text between the quotes of an attribute, which has no escapes.
    fn quoted(&self, text: &StringLiteral<'arena>) -> Text {
        quoted(self.written(text.span))
    }
}

/// The text `written` is, with its quotes around it or without any.
pub(super) fn quoted(written: &str) -> Text {
    let quote = match written.as_bytes() {
        [b'"', ..] => Quote::Double,
        [b'\'', ..] => Quote::Single,
        _ => return bare(written, Quote::Bare),
    };
    let last = written.len().saturating_sub(1);
    bare(written.get(1..last).unwrap_or_default(), quote)
}

/// The text `written` is, as it stands.
fn bare(written: &str, quote: Quote) -> Text {
    Text {
        quote,
        pieces: Piece::some(written.as_bytes()),
    }
}
