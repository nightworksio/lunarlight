//! What a type costs to write, which bounds what a model holds.

use crate::error::{Error, Kind};
use crate::model::{Constant, Preset, Rest, Shape, Struct, Type};
use crate::value::characters;

/// The work a model has done, and the most it may.
pub(super) struct Budget {
    pub(super) work: u64,
    pub(super) most: u64,
}

impl Budget {
    /// `cost` more work done, refused past the most.
    pub(super) fn spend(&mut self, cost: u64) -> Result<(), Error> {
        self.work = self.work.saturating_add(cost);
        if self.work > self.most {
            return Err(Error::unfinished(Kind::TooMuch { limit: self.most }));
        }
        Ok(())
    }
}

/// What a type costs to write: one for it and for each type in it, each
/// field, each variant and each constant, and the characters of each name,
/// doc, tag, format and constant it holds. A type is as large as this, so
/// work spent by it bounds what a model holds.
pub(super) fn weight(ty: &Type) -> u64 {
    let text = |text: Option<&str>| text.map_or(0, characters);
    let inner = match ty {
        Type::Any | Type::Null | Type::Boolean => 0,
        Type::Integer(format) | Type::Number(format) | Type::String(format) => {
            text(format.as_deref())
        }
        Type::Enum(values) => values.iter().fold(0_u64, |sum, value| {
            sum.saturating_add(constant_weight(value))
        }),
        Type::List(one) | Type::Map(one) | Type::Nullable(one) | Type::Secret(one) => weight(one),
        Type::Tuple(types) => weights(types),
        Type::Named(name) => characters(name),
        Type::Inline(shape) => match shape.as_ref() {
            Shape::Struct(fields) => struct_weight(fields),
            Shape::Tagged(tagged) => {
                tagged
                    .variants
                    .iter()
                    .fold(characters(&tagged.tag), |sum, variant| {
                        sum.saturating_add(1)
                            .saturating_add(characters(&variant.value))
                            .saturating_add(text(variant.doc.as_deref()))
                            .saturating_add(struct_weight(&variant.fields))
                    })
            }
            Shape::Untagged(types) => weights(types),
            Shape::Alias(one) => weight(one),
        },
    };
    inner.saturating_add(1)
}

/// The weight of a constant: one, and the characters of a number or a
/// string.
fn constant_weight(value: &Constant) -> u64 {
    let written = match value {
        Constant::Null | Constant::Bool(_) => 0,
        Constant::Number(written) | Constant::String(written) => characters(written),
    };
    written.saturating_add(1)
}

/// The weight of a default: that of the value it is, or one.
pub(super) fn preset_weight(preset: Option<&Preset>) -> u64 {
    match preset {
        None => 0,
        Some(Preset::Constant(value)) => constant_weight(value),
        Some(_) => 1,
    }
}

/// The weight of each of `types`, together.
fn weights(types: &[Type]) -> u64 {
    types
        .iter()
        .fold(0_u64, |sum, one| sum.saturating_add(weight(one)))
}

/// The weight of the fields and the rest of a struct: one for each field,
/// with its name's and its doc's characters and its type's weight.
fn struct_weight(shape: &Struct) -> u64 {
    let rest = match &shape.rest {
        Rest::Closed | Rest::Open => 0,
        Rest::Typed(one) => weight(one),
    };
    shape.fields.iter().fold(rest, |sum, field| {
        sum.saturating_add(1)
            .saturating_add(characters(&field.name))
            .saturating_add(field.doc.as_deref().map_or(0, characters))
            .saturating_add(preset_weight(field.preset.as_ref()))
            .saturating_add(weight(&field.ty))
    })
}
