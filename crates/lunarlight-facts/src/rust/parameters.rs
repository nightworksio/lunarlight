//! The parameters of the functions and closures of Rust, and the names that
//! are them.

use proc_macro2::{Ident, Span};
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::{Expr, ExprPath, FnArg, Pat, Signature, Token};

use super::Reader;
use super::binding::names;
use crate::scope::Sees;
use crate::{Kind, Parameter, Value};

impl Reader<'_> {
    /// Keeps what the function that is being read takes, by its
    /// `signature`, and reads it with `read`, where a name that is one of
    /// its parameters is that parameter. A function item sees no name
    /// around it.
    pub(super) fn takes(&mut self, signature: &Signature, read: impl FnOnce(&mut Self)) {
        let place = self.within;
        self.scopes.function(place, Sees::Nothing);
        let mut kept = Vec::new();
        for (index, input) in signature.inputs.iter().enumerate() {
            let parameter = match input {
                FnArg::Receiver(receiver) => {
                    self.scopes.declare("self", Some(index));
                    plain(Some("self".to_owned()), self.at(receiver.span()))
                }
                FnArg::Typed(typed) => self.parameter(place, index, &typed.pat, typed.span()),
            };
            kept.push(parameter);
        }
        if let Some(variadic) = &signature.variadic {
            let (index, span) = (kept.len(), variadic.span());
            let parameter = match &variadic.pat {
                Some((pattern, _)) => self.parameter(place, index, pattern, span),
                None => plain(None, self.at(span)),
            };
            kept.push(Parameter {
                variadic: true,
                ..parameter
            });
        }
        self.taking(place, kept, read);
    }

    /// Keeps what the closure that is being read takes, its `inputs`, and
    /// reads it with `read`. A closure sees the names around it.
    pub(super) fn closure_takes(
        &mut self,
        inputs: &Punctuated<Pat, Token![,]>,
        read: impl FnOnce(&mut Self),
    ) {
        let place = self.within;
        self.scopes.function(place, Sees::Everything);
        let mut kept = Vec::new();
        for (index, input) in inputs.iter().enumerate() {
            kept.push(self.parameter(place, index, input, input.span()));
        }
        self.taking(place, kept, read);
    }

    /// Keeps `parameters` as those of the function at `place`, reads it with
    /// `read`, and leaves it.
    fn taking(
        &mut self,
        place: Option<usize>,
        parameters: Vec<Parameter>,
        read: impl FnOnce(&mut Self),
    ) {
        let declaration = place.and_then(|place| self.facts.declarations.get_mut(place));
        if let Some(declaration) = declaration {
            declaration.parameters = parameters;
        }
        read(self);
        self.scopes.leave();
    }

    /// One parameter, at `index` of the function at `place`, written as
    /// `pattern` in `span`. The names in a pattern that is not one name are
    /// bound to the parameter.
    fn parameter(
        &mut self,
        place: Option<usize>,
        index: usize,
        pattern: &Pat,
        span: Span,
    ) -> Parameter {
        let name = named(pattern).map(ToString::to_string);
        if let Some(name) = &name {
            self.scopes.declare(name, Some(index));
        } else {
            let mut found = Vec::new();
            names(pattern, &mut found);
            for name in found {
                self.scopes.declare(&name.to_string(), None);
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
        plain(name, self.at(span))
    }

    /// What a path is: a parameter where it is the name of one. The path
    /// of `<A>::a` starts with `::`, so it is no name.
    pub(super) fn path(&self, path: &ExprPath) -> Kind {
        let name = path.path.get_ident();
        let parameter = name.and_then(|name| self.scopes.parameter(&name.to_string()));
        parameter.unwrap_or(Kind::Name)
    }

    /// Keeps the names `pattern` declares as names of the innermost frame,
    /// from here on.
    pub(super) fn shadow(&mut self, pattern: &Pat) {
        let mut found = Vec::new();
        names(pattern, &mut found);
        for name in found {
            self.scopes.shadow(&name.to_string());
        }
    }

    /// Keeps the names the `let`s of a condition declare, as in
    /// `if let Some(a) = b && let Some(c) = d`. Rust takes a `let` only as a
    /// part of such a row, never inside parentheses. A long row of
    /// conditions takes no stack.
    pub(super) fn shadow_lets(&mut self, condition: &Expr) {
        let mut waiting = vec![condition];
        while let Some(next) = waiting.pop() {
            match next {
                Expr::Let(bound) => self.shadow(&bound.pat),
                Expr::Binary(both) => waiting.extend([&*both.right, &*both.left]),
                _ => {}
            }
        }
    }
}

/// A parameter without a default, by value, that takes one argument.
fn plain(name: Option<String>, at: crate::Location) -> Parameter {
    Parameter {
        name,
        default: None,
        reference: false,
        variadic: false,
        at,
    }
}

/// The one name `pattern` is, with its type or without.
fn named(pattern: &Pat) -> Option<&Ident> {
    match pattern {
        Pat::Ident(name) if name.subpat.is_none() => Some(&name.ident),
        Pat::Type(typed) => named(&typed.pat),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
