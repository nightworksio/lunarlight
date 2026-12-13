//! `Lunarlight\Redact\Checked`: a text the gate found no secret in.
//!
//! Only a gate makes one, so a type that holds its texts as `Checked` holds
//! nothing that was not checked. It is written, as a string and as JSON, as
//! the text, and it is neither serialised nor unserialised: a serialised
//! text could say anything.

use ext_php_rs::binary::Binary;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::refused::made_by_factories;
use crate::entries::json_serializable;

/// A text the gate found no secret in.
#[php_class]
#[php(name = "Lunarlight\\Redact\\Checked")]
#[php(implements(ce = json_serializable, stub = "\\JsonSerializable"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Checked {
    text: Vec<u8>,
}

#[php_impl]
impl Checked {
    /// The text.
    #[php(getter)]
    pub fn get_text(&self) -> Binary<u8> {
        Binary::from(self.text.clone())
    }

    /// The text.
    pub fn __to_string(&self) -> Binary<u8> {
        Binary::from(self.text.clone())
    }

    /// The text, as JSON writes it.
    pub fn json_serialize(&self) -> Binary<u8> {
        Binary::from(self.text.clone())
    }
}

impl Checked {
    /// `text`, which a gate found no secret in.
    pub(crate) fn of(text: Vec<u8>) -> Self {
        Self { text }
    }
}
