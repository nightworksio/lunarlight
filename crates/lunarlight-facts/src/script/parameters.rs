//! The parameters of the functions of TypeScript and JavaScript, and the
//! names that are them.

use oxc_ast::ast::{
    BindingPattern, Expression, ForStatementLeft, FormalParameters, Statement, VariableDeclaration,
    VariableDeclarationKind,
};
use oxc_ast_visit::Visit;
use oxc_span::{GetSpan, Span};

use super::Reader;
use crate::scope::Sees;
use crate::{Kind, Parameter, Value};

impl<'arena> Reader<'_, '_> {
    /// Keeps what the function that is being read takes, and reads it with
    /// `read`, where a name that is one of its `parameters` is that
    /// parameter. A function sees the names around it.
    pub(super) fn takes(
        &mut self,
        parameters: &FormalParameters<'arena>,
        read: impl FnOnce(&mut Self),
    ) {
        let place = self.within;
        self.scopes.function(place, Sees::Everything);
        let items = parameters.items.iter().map(|item| {
            let default = item.initializer.as_deref();
            (&item.pattern, default, false, item.span)
        });
        let rest = parameters.rest.iter();
        let rest = rest.map(|rest| (&rest.rest.argument, None, true, rest.span));
        let mut kept = Vec::new();
        for (index, (pattern, default, variadic, span)) in items.chain(rest).enumerate() {
            let parameter = self.parameter(place, index, pattern, default, span);
            kept.push(Parameter {
                variadic,
                ..parameter
            });
        }
        let declaration = place.and_then(|place| self.facts.declarations.get_mut(place));
        if let Some(declaration) = declaration {
            declaration.parameters = kept;
        }
        self.visit_formal_parameters(parameters);
        read(self);
        self.scopes.leave();
    }

    /// One parameter, at `index` of the function at `place`. A default may
    /// name the parameters before it, so each is known before the next.
    fn parameter(
        &mut self,
        place: Option<usize>,
        index: usize,
        pattern: &BindingPattern<'arena>,
        default: Option<&Expression<'arena>>,
        span: Span,
    ) -> Parameter {
        let name = pattern.get_identifier_name().map(|name| name.to_string());
        if let Some(name) = &name {
            self.scopes.declare(name, Some(index));
        } else {
            for name in pattern.get_binding_identifiers() {
                self.scopes.declare(&name.name, None);
            }
            let at = self.at(pattern.span());
            let given = place.map(|declaration| Value {
                at,
                kind: Kind::Parameter { declaration, index },
            });
            if let Some(given) = given {
                self.taken(pattern, &given);
            }
        }
        Parameter {
            name,
            default: default.map(|value| self.value(value)),
            reference: false,
            variadic: false,
            at: self.at(span),
        }
    }

    /// Keeps the names `statements` declare as names of the block they are
    /// in, and those of `var` as names of the function.
    pub(super) fn lexical(&mut self, statements: &[Statement<'arena>]) {
        for statement in statements {
            match statement {
                Statement::VariableDeclaration(variables) => self.variable_names(variables),
                Statement::FunctionDeclaration(function) => {
                    if let Some(name) = &function.id {
                        self.scopes.declare(&name.name, None);
                    }
                }
                Statement::ClassDeclaration(class) => {
                    if let Some(name) = &class.id {
                        self.scopes.declare(&name.name, None);
                    }
                }
                _ => {}
            }
        }
    }

    /// Keeps the names `variables` declare.
    pub(super) fn variable_names(&mut self, variables: &VariableDeclaration<'arena>) {
        for variable in &variables.declarations {
            for name in variable.id.get_binding_identifiers() {
                if variables.kind == VariableDeclarationKind::Var {
                    self.scopes.hoist(&name.name);
                } else {
                    self.scopes.declare(&name.name, None);
                }
            }
        }
    }

    /// Keeps the names the head of a loop declares.
    pub(super) fn head(&mut self, left: &ForStatementLeft<'arena>) {
        if let ForStatementLeft::VariableDeclaration(variables) = left {
            self.variable_names(variables);
        }
    }

    /// Keeps the names `pattern` declares in a frame of their own.
    pub(super) fn names(&mut self, pattern: &BindingPattern<'arena>) {
        for name in pattern.get_binding_identifiers() {
            self.scopes.declare(&name.name, None);
        }
    }
}

#[cfg(test)]
mod tests;
