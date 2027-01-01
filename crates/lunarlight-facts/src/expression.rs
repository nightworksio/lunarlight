//! What reading an expression comes down to, whatever its language.
//!
//! An expression starts with another one, and that with another: `a` starts
//! `a.b()`, which starts `a.b().c()`. A value joins others, which join
//! others. Neither has an end, and a function that calls itself for each
//! would run out of stack, so both are followed in a loop, here alone. A
//! language says what its own tree holds.

#[cfg(any(feature = "php", feature = "script"))]
use crate::place::Place;
use crate::{Kind, MOST_DEPTH, Value};

/// What is left to read of an expression once its first part is read.
#[cfg(any(feature = "php", feature = "script"))]
pub(crate) enum Rest<'tree, Tree, Call> {
    Nothing,
    /// One more part.
    Part(&'tree Tree, Place),
    /// Two more parts, in the same place.
    Parts([&'tree Tree; 2], Place),
    /// What a call is given, whose own place is kept.
    Called(Call),
}

/// The expression that another one starts with, what it is there for, and what
/// comes after it.
#[cfg(any(feature = "php", feature = "script"))]
pub(crate) type First<'tree, Tree, Call> = (&'tree Tree, Place, Rest<'tree, Tree, Call>);

/// A reader of the expressions of a `Tree`.
#[cfg(any(feature = "php", feature = "script"))]
pub(crate) trait Reads<'tree, Tree> {
    /// What is left to read of a call.
    type Call;

    /// The expression that `expression` starts with, and what comes after
    /// it. One that starts with no other is read here and answers `None`.
    fn first(
        &mut self,
        expression: &'tree Tree,
        place: Place,
    ) -> Option<First<'tree, Tree, Self::Call>>;

    /// Reads what a call is given.
    fn rest(&mut self, call: Self::Call);
}

/// Reads `expression`, which is there for `place`, by `reader`: what it starts
/// with, from the innermost out, and then what comes after each of those.
#[cfg(any(feature = "php", feature = "script"))]
pub(crate) fn read<'tree, Tree, Reader>(reader: &mut Reader, expression: &'tree Tree, place: Place)
where
    Reader: Reads<'tree, Tree>,
{
    let mut rests = Vec::new();
    let mut next = Some((expression, place));
    while let Some((expression, place)) = next {
        next = reader.first(expression, place).map(|(first, place, rest)| {
            rests.push(rest);
            (first, place)
        });
    }
    for rest in rests.into_iter().rev() {
        match rest {
            Rest::Nothing => {}
            Rest::Part(part, place) => read(reader, part, place),
            Rest::Parts(parts, place) => {
                for part in parts {
                    read(reader, part, place);
                }
            }
            Rest::Called(call) => reader.rest(call),
        }
    }
}

/// An expression, by the values it is made of.
pub(crate) trait Made: Sized {
    /// The expression without what is around it that changes no value, such
    /// as parentheses.
    fn bare(&self) -> &Self;

    /// What it joins, where it joins text.
    fn joins(&self) -> Option<Vec<&Self>>;

    /// The values it chooses among, where it is one of several.
    fn chooses(&self) -> Option<Vec<&Self>>;
}

/// What `expression` is that joins values or chooses among them, inside
/// `depth` others that do, or nothing where it does neither. `value` says what
/// each of those is, inside how many.
///
/// A joined value or a choice makes `value` call this again, and
/// [`MOST_DEPTH`] bounds those: deeper than that, one is something else.
pub(crate) fn made<'tree, Tree: Made>(
    expression: &'tree Tree,
    depth: usize,
    value: impl Fn(&'tree Tree, usize) -> Value,
) -> Option<Kind> {
    if depth >= MOST_DEPTH {
        return None;
    }
    let value = |part| value(part, depth.saturating_add(1));
    if let Some(parts) = expression.joins() {
        let parts = operands(parts, Tree::joins).into_iter();
        // What a macro joins is found only once it is read.
        return Some(Kind::Joined(
            parts.flat_map(|part| value(part).parts()).collect(),
        ));
    }
    let parts = operands(expression.chooses()?, Tree::chooses).into_iter();
    Some(Kind::Choice(parts.map(value).collect()))
}

/// What `parts` are made of, in their order, where `of` says what one is made
/// of. They are taken apart in a loop, so a long row of them takes no stack.
fn operands<'tree, Tree: Made>(
    parts: Vec<&'tree Tree>,
    of: fn(&'tree Tree) -> Option<Vec<&'tree Tree>>,
) -> Vec<&'tree Tree> {
    let mut found = Vec::new();
    let mut waiting = parts;
    waiting.reverse();
    while let Some(next) = waiting.pop() {
        let next = next.bare();
        match of(next) {
            Some(more) => waiting.extend(more.into_iter().rev()),
            None => found.push(next),
        }
    }
    found
}
