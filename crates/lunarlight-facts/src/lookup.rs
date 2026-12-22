//! Facts looked up many times, each found without a scan of them all.
//!
//! A source may have as many calls as texts and names. Looking through every
//! call for each text takes the square of their number, so each list is put
//! in order once, and every lookup after that takes the logarithm of it.

use std::collections::BTreeMap;

use crate::{Binding, Call, Declaration, DeclarationKind, Facts, Literal, Value};

impl Facts {
    /// The declarations the declaration at `within` is in, from that one
    /// out: the [`within`](Declaration::within) of a fact, and each
    /// declaration with its place among the
    /// [`declarations`](Self::declarations).
    ///
    /// There are no more of them than declarations, though a `within` that
    /// leads back to itself, which no reader writes, would lead on for ever.
    pub fn around(&self, within: Option<usize>) -> impl Iterator<Item = (usize, &Declaration)> {
        let declarations = &self.declarations;
        let at = |within: Option<usize>| {
            within.and_then(|at| declarations.get(at).map(|declaration| (at, declaration)))
        };
        std::iter::successors(at(within), move |(_, inner)| at(inner.within))
            .take(declarations.len())
    }

    /// The facts put in order to be looked up: see [`Lookup`].
    #[must_use]
    pub fn lookup(&self) -> Lookup<'_> {
        Lookup::of(self)
    }
}

/// The facts of a source, each list in the order it is looked up in.
///
/// It is made once, by [`Facts::lookup`], in time that grows with the number
/// of facts times its logarithm, and each lookup takes the logarithm.
#[derive(Debug, Clone)]
pub struct Lookup<'f> {
    facts: &'f Facts,
    /// Each call by its bytes. Of two at the same bytes, the first.
    calls: BTreeMap<(usize, usize), &'f Call>,
    /// Each literal by where it starts, then by its place in the facts.
    strings: BTreeMap<(usize, usize), &'f Literal>,
    /// Each binding by its name, the declaration whose code sees it, where
    /// it starts and its place in the facts.
    bindings: BTreeMap<(&'f str, Option<usize>, usize, usize), &'f Binding>,
}

impl<'f> Lookup<'f> {
    /// The lookups of `facts`.
    fn of(facts: &'f Facts) -> Self {
        let mut calls = BTreeMap::new();
        for call in &facts.calls {
            calls.entry((call.at.start, call.at.end)).or_insert(call);
        }
        let strings = facts.strings.iter().enumerate();
        let bindings = facts.bindings.iter().enumerate().map(|(index, binding)| {
            let key = (binding.name.as_str(), seen(facts, binding));
            ((key.0, key.1, binding.at.start, index), binding)
        });
        Self {
            facts,
            calls,
            strings: strings
                .map(|(index, literal)| ((literal.at.start, index), literal))
                .collect(),
            bindings: bindings.collect(),
        }
    }

    /// The call that `value` is: the one at its bytes, where its kind is
    /// [`Kind::Call`](crate::Kind::Call). Of two calls at the same bytes,
    /// which a reader writes only for a call that is the whole of another,
    /// the first, the outer one.
    #[must_use]
    pub fn call(&self, value: &Value) -> Option<&'f Call> {
        self.calls.get(&(value.at.start, value.at.end)).copied()
    }

    /// The literals that start inside `value`, in the order they start: the
    /// text of a value that is joined or chosen, and any text deeper in it,
    /// in the arguments of a call too.
    pub fn literals(&self, value: &Value) -> impl Iterator<Item = &'f Literal> {
        let inside = (value.at.start, 0)..(value.at.end, 0);
        self.strings.range(inside).map(|(_, literal)| *literal)
    }

    /// The binding of `name` that holds where `call` is made: the last one
    /// before the call, in the innermost declaration around it that has
    /// one, and among those of the module where none has.
    ///
    /// A binding in a variable or a constant of a module, `const t =
    /// useT()`, is one of the code that sees it: the module's, or the
    /// declaration's around it. Whether the language lets a function see
    /// the names around it is the caller's to ask: a function of PHP sees
    /// none of them, and is a [`Declaration`] of its own still.
    #[must_use]
    pub fn binding(&self, name: &str, call: &Call) -> Option<&'f Binding> {
        let outside = self
            .facts
            .around(call.within)
            .map(|(_, outer)| outer.within);
        let mut scopes = std::iter::once(call.within).chain(outside);
        scopes.find_map(|within| {
            let before = (name, within, 0, 0)..(name, within, call.at.start, 0);
            self.bindings
                .range(before)
                .next_back()
                .map(|(_, binding)| *binding)
        })
    }
}

/// The declaration whose code sees the name `binding` gives: the one it is
/// in, past those that are the variable or the constant it is given in.
fn seen(facts: &Facts, binding: &Binding) -> Option<usize> {
    let variable = [DeclarationKind::Variable, DeclarationKind::Constant];
    let mut around = facts.around(binding.within);
    let sees = around.find(|(_, declaration)| !variable.contains(&declaration.kind));
    sees.map(|(at, _)| at)
}

#[cfg(test)]
mod tests;
