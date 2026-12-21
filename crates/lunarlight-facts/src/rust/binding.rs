//! The names Rust gives values: `let`, `=`, the patterns of both, and the
//! variable of a `for` loop.

use std::cmp::Ordering;

use proc_macro2::Ident;
use syn::punctuated::Punctuated;
use syn::{Expr, Member, Pat, Token};

use super::Reader;
use crate::bind::Bound;
use crate::{Step, Value};

impl Reader<'_> {
    /// Keeps the names `pattern` declares, each given its part of `value`.
    pub(super) fn declared(&mut self, pattern: &Pat, value: Option<&Expr>) {
        let value = value.map(|value| self.value(value));
        self.pattern(pattern, &mut Vec::new(), value.as_ref());
    }

    /// Keeps the names `pattern` declares, each given its part of `value`,
    /// which is worked out already.
    pub(super) fn taken(&mut self, pattern: &Pat, value: &Value) {
        self.pattern(pattern, &mut Vec::new(), Some(value));
    }

    /// Keeps the names `target` is given from `value`.
    pub(super) fn assigned(&mut self, target: &Expr, value: &Expr) {
        let value = self.value(value);
        self.target(target, &mut Vec::new(), &value);
    }

    /// Keeps the names `pattern` takes from what is at `path` in `value`. A
    /// pattern inside a pattern makes this call itself, and
    /// [`depth`](super::depth) bounds those.
    fn pattern(&mut self, pattern: &Pat, path: &mut Vec<Step>, value: Option<&Value>) {
        match pattern {
            Pat::Ident(name) => {
                self.one(&name.ident, path, value);
                if let Some((_, inner)) = &name.subpat {
                    self.pattern(inner, path, value);
                }
            }
            Pat::Tuple(list) => self.patterns(&list.elems, path, value),
            Pat::TupleStruct(list) => self.patterns(&list.elems, path, value),
            Pat::Slice(list) => self.patterns(&list.elems, path, value),
            Pat::Struct(made) => {
                for field in &made.fields {
                    path.push(step(&field.member));
                    self.pattern(&field.pat, path, value);
                    path.pop();
                }
            }
            Pat::Reference(inner) => self.pattern(&inner.pat, path, value),
            Pat::Type(inner) => self.pattern(&inner.pat, path, value),
            Pat::Paren(inner) => self.pattern(&inner.pat, path, value),
            _ => {}
        }
    }

    /// Keeps the names of the elements of a tuple or a slice. Those after
    /// the `..` are counted from the end.
    fn patterns(
        &mut self,
        elements: &Punctuated<Pat, Token![,]>,
        path: &mut Vec<Step>,
        value: Option<&Value>,
    ) {
        let gap = elements.iter().position(rest);
        for (index, element) in elements.iter().enumerate() {
            let step = match gap.map(|gap| index.cmp(&gap)) {
                Some(Ordering::Equal) => Step::Rest,
                Some(Ordering::Greater) => Step::Back(elements.len().saturating_sub(index)),
                Some(Ordering::Less) | None => Step::Index(index),
            };
            path.push(step);
            self.pattern(element, path, value);
            path.pop();
        }
    }

    /// Keeps the names `target` takes from what is at `path` in `value`. A
    /// target inside a target makes this call itself, and
    /// [`depth`](super::depth) bounds those.
    fn target(&mut self, target: &Expr, path: &mut Vec<Step>, value: &Value) {
        match target {
            // The path of `<A>::a` starts with `::`, so it is no name.
            Expr::Path(name) => {
                if let Some(name) = name.path.get_ident() {
                    self.one(name, path, Some(value));
                }
            }
            Expr::Tuple(list) => self.targets(&list.elems, path, value),
            Expr::Array(list) => self.targets(&list.elems, path, value),
            Expr::Call(list) => self.targets(&list.args, path, value),
            Expr::Struct(made) => {
                for field in &made.fields {
                    path.push(step(&field.member));
                    self.target(&field.expr, path, value);
                    path.pop();
                }
            }
            Expr::Paren(inner) => self.target(&inner.expr, path, value),
            _ => {}
        }
    }

    /// Keeps the names of the elements of a tuple or a slice that is
    /// assigned to. Those after the `..` are counted from the end, and the
    /// `..` itself binds nothing, so it is passed over.
    fn targets(
        &mut self,
        elements: &Punctuated<Expr, Token![,]>,
        path: &mut Vec<Step>,
        value: &Value,
    ) {
        let mut after = false;
        for (index, element) in elements.iter().enumerate() {
            if everything(element) {
                after = true;
                continue;
            }
            let step = if after {
                Step::Back(elements.len().saturating_sub(index))
            } else {
                Step::Index(index)
            };
            path.push(step);
            self.target(element, path, value);
            path.pop();
        }
    }

    /// Keeps one name.
    fn one(&mut self, name: &Ident, path: &[Step], value: Option<&Value>) {
        let bound = Bound {
            name: name.to_string(),
            at: self.at(name.span()),
            default: None,
            within: self.within,
        };
        self.facts.bind(bound, path, value);
    }
}

/// The names `pattern` declares, in their order. Each case of `a | b`
/// declares the same names, so the first one says them. A pattern inside a
/// pattern makes this call itself, and [`depth`](super::depth) bounds those.
pub(super) fn names<'pattern>(pattern: &'pattern Pat, found: &mut Vec<&'pattern Ident>) {
    match pattern {
        Pat::Ident(name) => {
            found.push(&name.ident);
            if let Some((_, inner)) = &name.subpat {
                names(inner, found);
            }
        }
        Pat::Tuple(list) => list.elems.iter().for_each(|one| names(one, found)),
        Pat::TupleStruct(list) => list.elems.iter().for_each(|one| names(one, found)),
        Pat::Slice(list) => list.elems.iter().for_each(|one| names(one, found)),
        Pat::Struct(made) => made
            .fields
            .iter()
            .for_each(|field| names(&field.pat, found)),
        Pat::Reference(inner) => names(&inner.pat, found),
        Pat::Type(inner) => names(&inner.pat, found),
        Pat::Paren(inner) => names(&inner.pat, found),
        Pat::Or(cases) => {
            if let Some(first) = cases.cases.first() {
                names(first, found);
            }
        }
        _ => {}
    }
}

/// Whether `element` is the `..` of a pattern, with a name, `rest @ ..`,
/// or without one.
fn rest(element: &Pat) -> bool {
    match element {
        Pat::Rest(_) => true,
        Pat::Ident(name) => {
            let inner = name.subpat.as_ref().map(|(_, inner)| &**inner);
            matches!(inner, Some(Pat::Rest(_)))
        }
        _ => false,
    }
}

/// Whether `element` is the `..` of a tuple that is assigned to.
fn everything(element: &Expr) -> bool {
    matches!(element, Expr::Range(range) if range.start.is_none() && range.end.is_none())
}

/// The step into a field.
fn step(member: &Member) -> Step {
    match member {
        Member::Named(name) => Step::Property(name.to_string()),
        Member::Unnamed(index) => Step::Index(index.index as usize),
    }
}

#[cfg(test)]
mod tests;
