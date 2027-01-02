//! `Lunarlight\Crypto\Pem`, the armour of RFC 7468 keys and certificates
//! travel in, and `PemError` and its `PemReason`, why a block is not read or
//! written. A block of anything public is written and read as a string; a
//! block whose label names a private key is refused both ways, since its
//! bytes would sit in a string, and `armourPrivate()` writes a PKCS#8 key's
//! block from one `Secret` into another.

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_crypto::pem;

use crate::entries::invalid_argument_exception;
use crate::failure;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::secret::Secret;
use crate::thrown::{Made, made_by_factories, thrown_by_factories};

/// One PEM block that was read: its label and the DER it holds. Nothing in
/// it is a secret, so both are shown.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Pem")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Pem {
    label: String,
    der: Vec<u8>,
}

#[php_impl]
impl Pem {
    /// The block of `der` labelled `label`, such as `CERTIFICATE` or
    /// `PUBLIC KEY`, in lines of 64 characters, each ending with `\n`.
    /// A private key's DER is refused, and a caller may hand one, so no
    /// trace shows `der`.
    ///
    /// # Errors
    ///
    /// A `PemError` of `label` where the label is not one RFC 7468 allows,
    /// and of `private` where it names a private key.
    #[php(sensitive(der))]
    pub fn armour(label: &str, der: BinarySlice<u8>) -> Result<String, PhpException> {
        pem::armour(label, <&[u8]>::from(der)).map_err(PemError::thrown)
    }

    /// The one block that is the whole of `text`, with nothing around it but
    /// whitespace. A private key's block is refused, and a caller may hand
    /// one, so no trace shows `text`.
    ///
    /// # Errors
    ///
    /// A `PemError` of `armour` where the text is not one block or its body
    /// is not base64, of `label` where the label is not one RFC 7468
    /// allows, and of `private` where it names a private key.
    #[php(sensitive(text))]
    pub fn unarmour(text: &str) -> Result<Self, PhpException> {
        let read = pem::unarmour(text).map_err(PemError::thrown)?;
        Ok(Self {
            label: read.label().to_owned(),
            der: read.into_der(),
        })
    }

    /// The `PRIVATE KEY` block of the PKCS#8 key of any algorithm `der`
    /// holds, in a secret of the same name, bound to the hosts `der` is
    /// bound to: it is never a string, so nothing prints it.
    #[php(sensitive(der))]
    pub fn armour_private(der: &Secret) -> Secret {
        Secret::of_text(&pem::armour_private(&der.0))
    }

    /// The label, as the `BEGIN` and `END` lines write it.
    #[php(getter)]
    pub fn get_label(&self) -> String {
        self.label.clone()
    }

    /// The DER the block holds.
    #[php(getter)]
    pub fn get_der(&self) -> Binary<u8> {
        Binary::from(self.der.clone())
    }
}

/// Why a block is not read or written, by the name each has in every
/// language. An object PHP makes with no constructor holds the first,
/// which PHP never makes of a final class of an extension.
#[php_enum]
#[php(name = "Lunarlight\\Crypto\\PemReason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PemReason {
    /// The text is not one PEM block with nothing but whitespace around it,
    /// or its body is not base64.
    #[default]
    #[php(value = "armour")]
    Armour,
    /// The label is not one RFC 7468 allows.
    #[php(value = "label")]
    Label,
    /// The label names a private key, which `PrivateKey` reads and writes.
    #[php(value = "private")]
    PrivateKey,
}

/// A block that is not read or written: why. It names what is wrong and
/// never a part of the block, so it may be printed.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Crypto\\PemError")]
#[php(extends(ce = invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
pub struct PemError {
    reason: PemReason,
    refusal: pem::PemError,
}

/// A text of no armour, which PHP never makes of a final class of an
/// extension with no constructor.
impl Default for PemError {
    fn default() -> Self {
        Self {
            reason: PemReason::default(),
            refusal: pem::PemError::Armour,
        }
    }
}

#[php_impl]
impl PemError {
    /// Why the block is not read or written.
    #[php(getter)]
    pub fn get_reason(&self) -> PemReason {
        self.reason
    }

    /// Why the block is not read or written.
    pub fn reason(&self) -> PemReason {
        self.reason
    }

    /// Why, in `snake_case`: the name of the reason, the same in every
    /// language.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }
}

impl PemError {
    /// The crate's refusal, to be thrown. One of a kind PHP has no case for yet
    /// is an `Error` that names it, which no build of the extension's own crate
    /// makes.
    fn thrown(error: pem::PemError) -> ext_php_rs::exception::PhpException {
        let unknown = error.kind();
        let made = PemReason::try_from(error.kind()).ok().map(|reason| {
            Made::of(
                Self {
                    reason,
                    refusal: error,
                },
                &error,
            )
        });
        made.map(Made::thrown)
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }
}

/// A block that is not read or written turns into the problem its reader
/// sees, under the code the caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for PemError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.refusal, code))
    }
}
