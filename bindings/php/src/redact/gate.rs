//! The gate a text passes before anyone is handed it.
//!
//! It is the engine's own `Gate`, which shares no code with the redactor: a
//! fault in what removes a secret must not also hide it. So nothing here
//! reads a text either: it hands the bytes over and answers what the gate
//! found. The proof that a text was checked is a `Checked`, which only a
//! gate makes, and a text that holds a secret is a `Leak`.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_bridge::redact as bridge;
use lunarlight_bridge::secret::Secret;

use super::rules::not_text;
use super::{Checked, Leak, Redactor, invalid};
use crate::php;

/// What looks for known secrets. A dump shows how many it was handed, and
/// none of them.
#[php_class]
#[php(name = "Lunarlight\\Redact\\Gate")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Gate {
    engine: bridge::Gate,
    /// How many secrets it was handed, as PHP counts, or nothing for one a
    /// `Learned` handed out, which looks for what it learned.
    secrets: Option<i64>,
}

impl Gate {
    /// The gate `engine`, which a `Learned` handed out.
    pub(super) const fn learned(engine: bridge::Gate) -> Self {
        Self {
            engine,
            secrets: None,
        }
    }
}

/// `secret`, a `Lunarlight\Secret\Secret` or a text, as the bridge's
/// secret, copied only into it.
///
/// # Errors
///
/// A `TypeError` where it is neither, or not UTF-8.
fn held(secret: &Zval) -> PhpResult<Secret> {
    let text = |bytes: &[u8]| {
        std::str::from_utf8(bytes)
            .map(|_| Secret::new(bytes, None))
            .map_err(|_| not_text("a secret"))
    };
    match secret.extract::<ClassRef<crate::secret::Secret>>() {
        Some(given) => text(given.0.expose()),
        None => text(php::bytes(secret).ok_or_else(|| not_text("a secret"))?),
    }
}

#[php_impl]
impl Gate {
    /// A gate for `secrets`, a list of `Secret`s or of texts. A blank one is
    /// left out: it is in every text.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a secret is neither or not UTF-8, which the
    /// engine's rules cannot look for, and an `InvalidRule`
    /// of kind `known` where they are too many, or too long, to be looked
    /// for at once.
    #[php(sensitive(secrets))]
    pub fn __construct(secrets: &ZendHashTable) -> PhpResult<Self> {
        // Each is lent to the bridge as a secret, copied only into the
        // secret that holds it.
        let given = secrets.values().map(held).collect::<PhpResult<Vec<_>>>()?;
        let lent: Vec<&Secret> = given.iter().collect();
        let engine = bridge::Gate::new(&lent).map_err(invalid)?;
        Ok(Self {
            engine,
            secrets: Some(i64::try_from(given.len()).unwrap_or(i64::MAX)),
        })
    }

    /// What a dump shows of it: how many secrets it was handed, `null` for
    /// one a `Learned` handed out.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> PhpResult<ZBox<ZendHashTable>> {
        let mut shown = ZendHashTable::new();
        shown.insert("secrets", self.secrets)?;
        Ok(shown)
    }

    /// Whether `text` holds a secret, however it is written in it.
    #[php(sensitive(text))]
    pub fn finds(&self, text: BinarySlice<u8>) -> bool {
        self.engine.finds(text.into())
    }

    /// `text`, as checked: the proof that the gate found no secret in it.
    ///
    /// # Errors
    ///
    /// A `Leak` where it holds one, which says nothing of which or where.
    #[php(sensitive(text))]
    pub fn check(&self, text: BinarySlice<u8>) -> PhpResult<Checked> {
        let text: &[u8] = text.into();
        if self.engine.finds(text) {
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
        if self.engine.finds(&written) {
            return Err(Leak::thrown());
        }
        Ok(Checked::of(written))
    }
}
