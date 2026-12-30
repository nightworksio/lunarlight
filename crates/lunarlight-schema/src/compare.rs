//! Two models of one contract compared: what was added, removed or
//! changed, and whether each change breaks a client.
//!
//! A contract changes under clients that were written against it, and
//! which changes those clients absorb depends on which way the values go.
//! A client that reads a value parses what arrives: something new arriving
//! is its to ignore, and something it reads failing to arrive, or arriving
//! as another type, is not. A client that writes a value sends what it was
//! written to send: a field it never sent becoming required, or a value it
//! sends no longer being taken, is refused. So each [`Change`] says both,
//! and the caller asks the one that holds for how a type is used, or
//! either for a type that goes both ways.
//!
//! Only what a client codes against is compared: names, types, whether a
//! field is required or may be null, the values of a closed set and the
//! variants of a union. A description reworded moves nothing. A reference
//! is compared by the name it names, since the named type is compared on
//! its own, with one exception: a string that comes to name a closed set of
//! strings still delivers a string, so it is narrowed rather than retyped.
//!
//! A value added to a closed set, or a variant added to a tagged union,
//! breaks neither: a client reads a value it does not know as one it was
//! not written with, as a generated client does, rather than failing on
//! it. A value taken out breaks both, since a client may be matching on it
//! or sending it. An untagged union is compared option by option, and one
//! with an option more or fewer is retyped, breaking both: nothing names
//! its options, so an option added can change which one a value it held
//! is read as.

use std::cmp::Ordering;

use lunarlight_json::quoted;

use crate::model::{Constant, Model, Rest, Shape, Struct, Type};
use crate::number::Decimal;

/// How a part of a contract changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum What {
    /// It is new: a type, a field or a variant.
    Added,
    /// It is gone: a type, a field or a variant.
    Removed,
    /// It holds another type.
    Retyped,
    /// It holds fewer values of the same kind: a string that became a
    /// closed set of strings, a number that became a whole one, an object
    /// whose other members became typed.
    Narrowed,
    /// It holds more values of the same type: the other way round.
    Widened,
    /// A field that was always there may be left out.
    NowOptional,
    /// A field that could be left out is always there.
    NowRequired,
    /// It may be null.
    NowNullable,
    /// It may no longer be null.
    NoLongerNullable,
    /// A closed set holds a value more.
    ValueAdded,
    /// A closed set no longer holds a value.
    ValueRemoved,
    /// An object may hold members beside its fields.
    Opened,
    /// An object may no longer hold members beside its fields.
    Closed,
}

impl What {
    /// Its name, in `snake_case`, as a vector writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Added => "added",
            Self::Removed => "removed",
            Self::Retyped => "retyped",
            Self::Narrowed => "narrowed",
            Self::Widened => "widened",
            Self::NowOptional => "now_optional",
            Self::NowRequired => "now_required",
            Self::NowNullable => "now_nullable",
            Self::NoLongerNullable => "no_longer_nullable",
            Self::ValueAdded => "value_added",
            Self::ValueRemoved => "value_removed",
            Self::Opened => "opened",
            Self::Closed => "closed",
        }
    }
}

/// One change, where it is, and whom it breaks.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Change {
    /// Where it is, as a client addresses it: a type's name, `.` and a
    /// field's, `[]` for a list's items, `{}` for a map's values, `[n]` for
    /// a tuple's place, `|n` for an untagged union's option, `(value)` for
    /// a tagged union's variant, and ` = value` for a value of a closed
    /// set. `#` is the type of the document the schema checks.
    pub at: String,
    /// How it changed.
    pub what: What,
    /// Whether a client that reads values of this type is broken by it.
    pub breaks_reader: bool,
    /// Whether a client that writes values of this type is broken by it.
    pub breaks_writer: bool,
}

/// Every change from `before` to `after`: each named type of `before` in
/// the order of their names, then each that is new, then the type of the
/// document the schema checks, at `#`. Within a type, a struct's fields in
/// the order `before` writes them, then each that is new.
#[must_use]
pub fn compare(before: &Model, after: &Model) -> Vec<Change> {
    let mut comparer = Comparer {
        before,
        after,
        changes: Vec::new(),
    };
    for definition in before.definitions() {
        match after.definition(&definition.name) {
            None => comparer.push(&definition.name, What::Removed, true, true),
            Some(now) => comparer.shape(&definition.name, &definition.shape, &now.shape),
        }
    }
    for definition in after.definitions() {
        if before.definition(&definition.name).is_none() {
            comparer.push(&definition.name, What::Added, false, false);
        }
    }
    comparer.ty("#", before.entry(), after.entry());
    comparer.changes
}

/// What compares two models.
struct Comparer<'m> {
    before: &'m Model,
    after: &'m Model,
    changes: Vec<Change>,
}

impl Comparer<'_> {
    fn push(&mut self, at: &str, what: What, breaks_reader: bool, breaks_writer: bool) {
        self.changes.push(Change {
            at: at.to_owned(),
            what,
            breaks_reader,
            breaks_writer,
        });
    }

    fn shape(&mut self, at: &str, before: &Shape, after: &Shape) {
        match (before, after) {
            (Shape::Struct(was), Shape::Struct(now)) => self.fields(at, was, now),
            (Shape::Tagged(was), Shape::Tagged(now)) if was.tag == now.tag => {
                for variant in &was.variants {
                    let place = format!("{at}({})", variant.value);
                    match now.variants.iter().find(|one| one.value == variant.value) {
                        None => self.push(&place, What::Removed, true, true),
                        Some(kept) => self.fields(&place, &variant.fields, &kept.fields),
                    }
                }
                for variant in &now.variants {
                    if !was.variants.iter().any(|one| one.value == variant.value) {
                        self.push(
                            &format!("{at}({})", variant.value),
                            What::Added,
                            false,
                            false,
                        );
                    }
                }
            }
            (Shape::Untagged(was), Shape::Untagged(now)) if was.len() == now.len() => {
                for (place, (one, other)) in was.iter().zip(now).enumerate() {
                    self.ty(&format!("{at}|{place}"), one, other);
                }
            }
            (Shape::Alias(was), Shape::Alias(now)) => self.ty(at, was, now),
            _ => self.push(at, What::Retyped, true, true),
        }
    }

    fn fields(&mut self, at: &str, before: &Struct, after: &Struct) {
        for field in &before.fields {
            let place = format!("{at}.{}", field.name);
            let Some(now) = after.fields.iter().find(|one| one.name == field.name) else {
                // A writer that still sends it has it held to what the other
                // members may be: refused where they are closed, and held to
                // their type where they are typed.
                let held = match &after.rest {
                    Rest::Open => false,
                    Rest::Typed(rest) => **rest != Type::Any,
                    Rest::Closed => true,
                };
                self.push(&place, What::Removed, true, held);
                continue;
            };
            if field.required && !now.required {
                self.push(&place, What::NowOptional, true, false);
            }
            if !field.required && now.required {
                self.push(&place, What::NowRequired, false, true);
            }
            self.ty(&place, &field.ty, &now.ty);
        }
        for field in &after.fields {
            if !before.fields.iter().any(|one| one.name == field.name) {
                self.push(
                    &format!("{at}.{}", field.name),
                    What::Added,
                    false,
                    field.required,
                );
            }
        }
        match (&before.rest, &after.rest) {
            (Rest::Typed(was), Rest::Typed(now)) => self.ty(&format!("{at}{{}}"), was, now),
            (Rest::Closed, Rest::Closed) | (Rest::Open, Rest::Open) => {}
            (_, Rest::Closed) => self.push(at, What::Closed, false, true),
            (Rest::Closed, _) => self.push(at, What::Opened, false, false),
            (Rest::Open, Rest::Typed(_)) => self.push(at, What::Narrowed, false, true),
            (Rest::Typed(_), Rest::Open) => self.push(at, What::Widened, true, false),
        }
    }

    fn ty(&mut self, at: &str, before: &Type, after: &Type) {
        if before == after {
            return;
        }
        match (before, after) {
            (Type::Nullable(was), Type::Nullable(now)) => self.ty(at, was, now),
            (Type::Nullable(was), now) => {
                self.push(at, What::NoLongerNullable, false, true);
                self.ty(at, was, now);
            }
            (was, Type::Nullable(now)) => {
                self.push(at, What::NowNullable, true, false);
                self.ty(at, was, now);
            }
            (Type::List(was), Type::List(now)) => self.ty(&format!("{at}[]"), was, now),
            (Type::Map(was), Type::Map(now)) => self.ty(&format!("{at}{{}}"), was, now),
            (Type::Tuple(was), Type::Tuple(now)) if was.len() == now.len() => {
                for (place, (one, other)) in was.iter().zip(now).enumerate() {
                    self.ty(&format!("{at}[{place}]"), one, other);
                }
            }
            (Type::Inline(was), Type::Inline(now)) => self.shape(at, was, now),
            (Type::Enum(was), Type::Enum(now)) => {
                for value in was {
                    if !now.iter().any(|one| same(one, value)) {
                        self.push(
                            &format!("{at} = {}", written(value)),
                            What::ValueRemoved,
                            true,
                            true,
                        );
                    }
                }
                for value in now {
                    if !was.iter().any(|one| same(one, value)) {
                        self.push(
                            &format!("{at} = {}", written(value)),
                            What::ValueAdded,
                            false,
                            false,
                        );
                    }
                }
            }
            (Type::Number(_), Type::Integer(_)) => self.push(at, What::Narrowed, false, true),
            (Type::Integer(_), Type::Number(_)) => self.push(at, What::Widened, true, false),
            (Type::String(_), now) if Self::strings(self.after, now) => {
                self.push(at, What::Narrowed, false, true);
            }
            (was, Type::String(_)) if Self::strings(self.before, was) => {
                self.push(at, What::Widened, true, false);
            }
            _ => self.push(at, What::Retyped, true, true),
        }
    }

    /// Whether `ty` is a closed set of strings, in place or by the name of
    /// an alias of one in `model`.
    fn strings(model: &Model, ty: &Type) -> bool {
        match ty {
            Type::Named(name) => model.definition(name).is_some_and(
                |definition| matches!(&definition.shape, Shape::Alias(alias) if alias.is_strings()),
            ),
            other => other.is_strings(),
        }
    }
}

/// Whether two values of a closed set are one: numbers as numbers.
fn same(one: &Constant, other: &Constant) -> bool {
    match (one, other) {
        (Constant::Number(one), Constant::Number(other)) => {
            match (Decimal::read(one), Decimal::read(other)) {
                (Some(one), Some(other)) => one.compare(&other) == Ordering::Equal,
                _ => one == other,
            }
        }
        _ => one == other,
    }
}

/// A value of a closed set as JSON writes it.
fn written(value: &Constant) -> String {
    match value {
        Constant::Null => "null".to_owned(),
        Constant::Bool(one) => one.to_string(),
        Constant::Number(written) => written.clone(),
        Constant::String(text) => quoted(text),
    }
}

#[cfg(test)]
mod tests;
