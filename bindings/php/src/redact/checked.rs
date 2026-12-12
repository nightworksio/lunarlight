//! `Lunarlight\Redact\Checked`: a text the gate found no secret in.
//!
//! Only a gate makes one, so a type that holds its texts as `Checked` holds
//! nothing that was not checked. It is written, as a string and as JSON, as
//! the text, and it is neither serialised nor unserialised: a serialised
//! text could say anything.

use ext_php_rs::binary::Binary;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::zend::ClassEntry;

use super::refused::made_by_factories;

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

/// PHP's `JsonSerializable`, which `json_encode` asks a `Checked` for its
/// text through.
fn json_serializable() -> &'static ClassEntry {
    // SAFETY: ext/json is part of every PHP since 8.0, and starts before
    // any extension php.ini loads, so this has been written before the
    // extension reads it.
    let entry = unsafe { php_json_serializable_ce };
    // SAFETY: ext/json points it at the interface it registered, which
    // lives until PHP shuts down, and nothing writes it again.
    unsafe { &*entry }
}

// The interface ext/json exports, as PHP's own extensions read it.
unsafe extern "C" {
    static php_json_serializable_ce: *mut ClassEntry;
}
