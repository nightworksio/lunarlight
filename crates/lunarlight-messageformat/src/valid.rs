//! What must be true of a whole message, however it was written.

use std::collections::BTreeSet;

use crate::place::Starts;
use crate::tree::{Declaration, Expression, Key, Operand, Part, Pattern, Select, Setting, Span};
use crate::{ErrorKind, MessageError};

/// Everything the message breaks of the rules of MF2 for a whole message,
/// each at its place in the message whose lines start at `starts`.
pub(crate) fn check(
    declarations: &[Declaration],
    pattern: &Pattern,
    starts: &Starts,
) -> Result<(), Vec<MessageError>> {
    let mut checker = Checker {
        errors: Vec::new(),
        seen: BTreeSet::new(),
        annotated: BTreeSet::new(),
        starts,
    };
    for declaration in declarations {
        checker.declaration(declaration);
    }
    checker.pattern(pattern);
    if checker.errors.is_empty() {
        Ok(())
    } else {
        Err(checker.errors)
    }
}

struct Checker<'m> {
    errors: Vec<MessageError>,
    /// The variables that were declared, or used before they could be.
    seen: BTreeSet<&'m str>,
    /// The variables something can be chosen by.
    annotated: BTreeSet<&'m str>,
    /// Where the lines of the message start.
    starts: &'m Starts,
}

impl<'m> Checker<'m> {
    fn declaration(&mut self, declaration: &'m Declaration) {
        let Declaration { name, value, .. } = declaration;
        self.expression(value);
        let options = value.function.iter().flat_map(|function| &function.options);
        let operand = value.operand.iter().filter(|_| !declaration.input);
        for used in options.map(|option| &option.value).chain(operand) {
            if let Operand::Variable(used) = used {
                self.seen.insert(used);
            }
        }
        if !self.seen.insert(name) {
            self.error(ErrorKind::DuplicateDeclaration, &declaration.span);
        }
        if self.is_annotated(value) {
            self.annotated.insert(name);
        }
    }

    fn is_annotated(&self, expression: &Expression) -> bool {
        let Expression {
            operand, function, ..
        } = expression;
        let declared = matches!(operand, Some(Operand::Variable(name)) if self.annotated.contains(name.as_str()));
        declared || function.is_some()
    }

    fn pattern(&mut self, pattern: &'m Pattern) {
        for part in pattern {
            match part {
                Part::Text(_) => {}
                Part::Expression(expression) => self.expression(expression),
                Part::Markup(markup) => self.options(&markup.options),
                Part::Select(select) => self.select(select),
            }
        }
    }

    fn expression(&mut self, expression: &'m Expression) {
        if let Some(function) = &expression.function {
            self.options(&function.options);
        }
    }

    fn options(&mut self, options: &'m [Setting]) {
        let mut names = BTreeSet::new();
        for option in options {
            if !names.insert(&option.name) {
                self.error(ErrorKind::DuplicateOptionName, &option.span);
            }
        }
    }

    fn select(&mut self, select: &'m Select) {
        for selector in &select.selectors {
            if !self.is_annotated(selector) {
                self.error(ErrorKind::MissingSelectorAnnotation, &selector.span);
            }
        }
        let mut known = BTreeSet::new();
        for variant in &select.variants {
            if variant.keys.len() != select.selectors.len() {
                self.error(ErrorKind::VariantKeyMismatch, &variant.span);
            }
            if !known.insert(&variant.keys) {
                self.error(ErrorKind::DuplicateVariant, &variant.span);
            }
            self.pattern(&variant.pattern);
        }
        if !known
            .iter()
            .any(|keys| keys.iter().all(|key| *key == Key::Any))
        {
            self.error(ErrorKind::MissingFallbackVariant, &select.span);
        }
    }

    fn error(&mut self, kind: ErrorKind, span: &Span) {
        let error = MessageError::new(kind, span, self.starts);
        self.errors.push(error);
    }
}
