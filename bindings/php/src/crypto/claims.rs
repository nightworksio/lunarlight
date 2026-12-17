//! `Lunarlight\Crypto\Claims`: a JWT's claims, written as the bytes a
//! token signs, the same in every language.
//!
//! A subject is often a person and a claim may be a credential, so claims
//! are held as a secret is: a dump shows their names and nothing they say,
//! they have no string, they cannot be serialised, a text a claim is set
//! to is a `SensitiveParameter`, and the payload they write is a `Secret`.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_crypto::jws;

use crate::secret::Secret;

/// A JWT's claims (RFC 7519, section 4), in the order they are added. A
/// claim named twice is read as the first by some readers and the last by
/// others, so claims that name one twice are not written.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Claims")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Claims {
    claims: jws::Claims,
    names: Vec<String>,
}

#[php_impl]
impl Claims {
    /// No claims.
    pub fn __construct() -> Self {
        Self {
            claims: jws::Claims::new(),
            names: Vec::new(),
        }
    }

    /// The same claims, with `name` set to the text `value` after those
    /// they have.
    #[php(sensitive(value))]
    pub fn text(&self, name: &str, value: &str) -> Self {
        self.with(name, self.claims.clone().text(name, value))
    }

    /// The same claims, with `name` set to the whole number `value` after
    /// those they have: such as a time, in seconds since 1970, as RFC
    /// 7519's `NumericDate` counts it.
    #[php(sensitive(value))]
    pub fn number(&self, name: &str, value: i64) -> Self {
        self.with(name, self.claims.clone().number(name, value))
    }

    /// The claims as a token's payload: a JSON object of each claim in the
    /// order it was added, with no space, each text escaped as
    /// `JSON.stringify` escapes it; `null` where a name is given twice. A
    /// claim may be a credential, so it is a `Secret`.
    pub fn written(&self) -> Option<Secret> {
        self.claims
            .written()
            .map(|written| Secret::made(written.as_bytes(), None))
    }

    /// What a dump shows of them: their names, in their order, and nothing
    /// they say.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("names", self.names.clone())?;
        Ok(shown)
    }
}

impl Claims {
    /// `claims`, which are these with `name` after them.
    fn with(&self, name: &str, claims: jws::Claims) -> Self {
        let mut names = self.names.clone();
        names.push(name.to_owned());
        Self { claims, names }
    }
}
