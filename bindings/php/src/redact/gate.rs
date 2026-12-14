//! The gate a text passes before anyone is handed it.
//!
//! It is the engine's own `Gate`, which shares no code with the redactor: a
//! fault in what removes a secret must not also hide it. So nothing here
//! reads a text either: it hands the bytes over and answers what the gate
//! found. The proof that a text was checked is a `Checked`, which only a
//! gate makes, and a text that holds a secret is a `Leak`.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_bridge::redact as bridge;
use lunarlight_bridge::secret::Secret;

use super::redactor::not_text;
use super::{Checked, Leak, Redactor, invalid};
use crate::php;

/// What looks for known secrets.
#[php_class]
#[php(name = "Lunarlight\\Native\\Redact\\Gate")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Gate(bridge::Gate);

#[php_impl]
impl Gate {
    /// A gate for `secrets`, a list of texts. A blank one is left out: it
    /// is in every text.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a secret is no text or not UTF-8, which the
    /// engine's rules cannot look for, and an `InvalidRule`
    /// of kind `known` where they are too many, or too long, to be looked
    /// for at once.
    #[php(sensitive(secrets))]
    pub fn __construct(secrets: &ZendHashTable) -> PhpResult<Self> {
        // Each is lent to the bridge as a secret, copied only into the
        // secret that holds it.
        let mut held = Vec::with_capacity(secrets.len());
        for secret in secrets.values() {
            let bytes = php::bytes(secret).ok_or_else(|| not_text("a secret"))?;
            if std::str::from_utf8(bytes).is_err() {
                return Err(not_text("a secret"));
            }
            held.push(Secret::new(bytes, None));
        }
        let lent: Vec<&Secret> = held.iter().collect();
        bridge::Gate::new(&lent).map(Self).map_err(invalid)
    }

    /// Whether `text` holds a secret, however it is written in it.
    #[php(sensitive(text))]
    pub fn finds(&self, text: BinarySlice<u8>) -> bool {
        self.0.finds(text.into())
    }

    /// `text`, as checked: the proof that the gate found no secret in it.
    ///
    /// # Errors
    ///
    /// A `Leak` where it holds one, which says nothing of which or where.
    #[php(sensitive(text))]
    pub fn check(&self, text: BinarySlice<u8>) -> PhpResult<Checked> {
        let text: &[u8] = text.into();
        if self.0.finds(text) {
            return Err(Leak::thrown());
        }
        Ok(Checked::of(text.to_vec()))
    }

    /// `text` as `redactor` writes it, and then checked: what a caller that
    /// writes a text where others read it does.
    ///
    /// # Errors
    ///
    /// A `Leak` where the redactor left a secret in it.
    #[php(sensitive(text))]
    pub fn redacted(&self, redactor: &Redactor, text: BinarySlice<u8>) -> PhpResult<Checked> {
        let written = redactor.written(text.into())?;
        if self.0.finds(&written) {
            return Err(Leak::thrown());
        }
        Ok(Checked::of(written))
    }
}
