//! The facts of the PHP made from a part of a template, at their places in
//! the template.

use std::ops::Range;

use super::template::Template;
use crate::{Argument, Comment, Element, Facts, Kind, Location, Piece, Text, Value};

/// Where the PHP made from a part of a template came from.
pub(super) struct Origin<'template> {
    /// The template.
    pub(super) template: &'template Template<'template>,
    /// How many bytes were written before the part.
    pub(super) before: usize,
    /// Where the part is in the text of the template.
    pub(super) part: Range<usize>,
}

impl Origin<'_> {
    /// Where the byte at `made` of the PHP is in the text. What was
    /// written around the part is at its edges.
    fn byte(&self, made: usize) -> usize {
        let into = made.saturating_sub(self.before).min(self.part.len());
        self.part.start.saturating_add(into)
    }

    /// Where `at` in the PHP is in the template.
    pub(super) fn at(&self, at: Location) -> Location {
        self.template.locate(self.byte(at.start)..self.byte(at.end))
    }

    /// Takes every location in `facts` to the template.
    pub(super) fn facts(&self, facts: &mut Facts) {
        for declaration in &mut facts.declarations {
            declaration.at = self.at(declaration.at);
            for parent in &mut declaration.parents {
                parent.at = self.at(parent.at);
            }
            for parameter in &mut declaration.parameters {
                parameter.at = self.at(parameter.at);
                if let Some(value) = &mut parameter.default {
                    self.value(value);
                }
            }
        }
        for call in &mut facts.calls {
            call.at = self.at(call.at);
            call.on = call.on.map(|on| self.at(on));
            self.arguments(&mut call.arguments);
        }
        for attribute in &mut facts.attributes {
            attribute.at = self.at(attribute.at);
            self.arguments(&mut attribute.arguments);
        }
        for literal in &mut facts.strings {
            literal.at = self.at(literal.at);
            self.text(&mut literal.text);
        }
        for exit in &mut facts.exits {
            exit.at = self.at(exit.at);
            if let Some(value) = &mut exit.value {
                self.value(value);
            }
        }
        for binding in &mut facts.bindings {
            binding.at = self.at(binding.at);
            for value in [&mut binding.value, &mut binding.default]
                .into_iter()
                .flatten()
            {
                self.value(value);
            }
        }
        for import in &mut facts.imports {
            import.at = self.at(import.at);
        }
        for comment in &mut facts.comments {
            self.trim(comment);
            comment.at = self.at(comment.at);
        }
        for error in &mut facts.errors {
            error.at = self.at(error.at);
        }
    }

    /// Takes what was written after the part out of a comment that nothing
    /// closes, which goes on to the end of the PHP and so holds it.
    fn trim(&self, comment: &mut Comment) {
        let end = self.before.saturating_add(self.part.len());
        let past = comment.at.end.saturating_sub(end);
        let kept = comment.text.len().saturating_sub(past);
        comment.text.truncate(kept);
    }

    fn arguments(&self, arguments: &mut [Argument]) {
        for argument in arguments {
            self.value(&mut argument.value);
        }
    }

    /// Takes a value to the template. It is as deep as the reader lets a
    /// source nest, and as deep as [`MOST_DEPTH`](crate::MOST_DEPTH) lets values
    /// be joined and chosen.
    fn value(&self, value: &mut Value) {
        value.at = self.at(value.at);
        match &mut value.kind {
            Kind::Text(text) => self.text(text),
            Kind::Array(elements) => {
                for element in elements {
                    element.at = self.at(element.at);
                    if let Some(key) = &mut element.key {
                        self.value(key);
                    }
                    self.value(&mut element.value);
                }
            }
            Kind::Joined(values) | Kind::Choice(values) => {
                for value in values {
                    self.value(value);
                }
            }
            _ => {}
        }
    }

    fn text(&self, text: &mut Text) {
        for piece in &mut text.pieces {
            if let Piece::Expression(at) = piece {
                *at = self.at(*at);
            }
        }
    }
}

/// Counts the functions that the values in `facts` are parameters of from
/// `declarations` on, as the facts of a part come after those of the
/// template before it. The values are gone through in a loop, so one inside
/// many others takes no stack.
pub(super) fn shift(facts: &mut Facts, declarations: usize) {
    let mut waiting: Vec<&mut Value> = Vec::new();
    for declaration in &mut facts.declarations {
        let defaults = declaration.parameters.iter_mut();
        waiting.extend(defaults.filter_map(|parameter| parameter.default.as_mut()));
    }
    for call in &mut facts.calls {
        waiting.extend(
            call.arguments
                .iter_mut()
                .map(|argument| &mut argument.value),
        );
    }
    for attribute in &mut facts.attributes {
        waiting.extend(
            attribute
                .arguments
                .iter_mut()
                .map(|argument| &mut argument.value),
        );
    }
    waiting.extend(
        facts
            .exits
            .iter_mut()
            .filter_map(|exit| exit.value.as_mut()),
    );
    // PHP gives no binding a default.
    waiting.extend(
        facts
            .bindings
            .iter_mut()
            .filter_map(|binding| binding.value.as_mut()),
    );
    while let Some(Value { kind, .. }) = waiting.pop() {
        match kind {
            Kind::Parameter { declaration, .. } => {
                *declaration = (*declaration).saturating_add(declarations);
            }
            Kind::Array(elements) => {
                for Element { key, value, .. } in elements {
                    waiting.extend(key.as_mut());
                    waiting.push(value);
                }
            }
            Kind::Joined(values) | Kind::Choice(values) => waiting.extend(values.iter_mut()),
            _ => {}
        }
    }
}
