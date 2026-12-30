//! `Lunarlight\Crypto\RevocationList`, the certificates one authority takes
//! back, which a `Check` holds a chain to.
//!
//! It holds no secret: an authority publishes it to whoever asks, so a dump
//! shows when it is good and how many certificates it takes back.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ClassRef, ZendHashTable, Zval};
use lunarlight_crypto::x509;

use super::{Certificate, Name, X509Error};
use crate::failure;
use crate::thrown::{made_by_factories, unmade_object};
use crate::time::instant;

/// A certificate revocation list, read. It is made by `read()` alone, and
/// says nothing until a `Check` finds its signature its issuer's.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\RevocationList")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct RevocationList(Option<x509::RevocationList>);

#[php_impl]
impl RevocationList {
    /// The most bytes a revocation list is read from.
    const MOST_LIST_BYTES: usize = x509::MOST_LIST_BYTES;

    /// The list `der` is, alone.
    ///
    /// # Errors
    ///
    /// An `X509Error` of `X509Reason::UnreadableList` where it is not one
    /// list read here.
    #[php(sensitive(der))]
    pub fn read(der: BinarySlice<u8>) -> Result<Self, PhpException> {
        x509::RevocationList::read(der.into())
            .map(|read| Self(Some(read)))
            .map_err(X509Error::thrown)
    }

    /// The name of the authority that wrote it.
    ///
    /// # Errors
    ///
    /// An `Error` where the list was not made by the extension.
    pub fn issuer(&self) -> Result<Name, PhpException> {
        Ok(Name::of(self.held()?.issuer().clone()))
    }

    /// The second it was written at, in seconds since the Unix epoch.
    ///
    /// # Errors
    ///
    /// As `issuer()`.
    pub fn this_update(&self) -> Result<i64, PhpException> {
        Ok(self.held()?.this_update())
    }

    /// The second the next one is written by, in seconds since the Unix
    /// epoch: the last one it answers at.
    ///
    /// # Errors
    ///
    /// As `issuer()`.
    pub fn next_update(&self) -> Result<i64, PhpException> {
        Ok(self.held()?.next_update())
    }

    /// Whether it answers at `now`, a `DateTimeInterface`, or at this
    /// moment where it is left out.
    ///
    /// # Errors
    ///
    /// As `issuer()`, and a `TypeError` where `now` is no date.
    pub fn holds_at(&self, now: Option<&Zval>) -> Result<bool, PhpException> {
        Ok(self.held()?.holds_at(instant(now)?))
    }

    /// Whether it holds nothing that changes what it says and is not read
    /// here, marked critical or not: a list that does answers for no
    /// certificate.
    ///
    /// # Errors
    ///
    /// As `issuer()`.
    pub fn understood(&self) -> Result<bool, PhpException> {
        Ok(self.held()?.understood())
    }

    /// How many certificates it takes back.
    ///
    /// # Errors
    ///
    /// As `issuer()`.
    pub fn count(&self) -> Result<usize, PhpException> {
        Ok(self.held()?.len())
    }

    /// Whether it names `certificate`'s serial number, whoever issued that
    /// and whoever signed this.
    ///
    /// # Errors
    ///
    /// As `issuer()`.
    pub fn names(&self, certificate: &Certificate) -> Result<bool, PhpException> {
        Ok(self.held()?.names(certificate.held()?))
    }

    /// What a dump shows of it: when it is good and how many certificates
    /// it takes back.
    ///
    /// # Errors
    ///
    /// As `issuer()`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let held = self.held()?;
        let mut shown = ZendHashTable::new();
        shown.insert("this_update", held.this_update())?;
        shown.insert("next_update", held.next_update())?;
        shown.insert("revoked", held.len())?;
        Ok(shown)
    }
}

impl RevocationList {
    /// The list it holds.
    fn held(&self) -> Result<&x509::RevocationList, PhpException> {
        self.0.as_ref().ok_or_else(unmade_object)
    }

    /// The lists `list` holds, in its order.
    ///
    /// # Errors
    ///
    /// A `TypeError` where one of them is no `RevocationList`.
    pub(super) fn all(list: &ZendHashTable) -> Result<Vec<x509::RevocationList>, PhpException> {
        list.values()
            .map(|one| {
                let one = one.extract::<ClassRef<Self>>().ok_or_else(|| {
                    failure::type_error("a revocation list is a Lunarlight\\Crypto\\RevocationList")
                });
                one?.held().cloned()
            })
            .collect()
    }
}
