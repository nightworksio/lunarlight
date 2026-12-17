//! `Lunarlight\Http\HostName`: a DNS host name as RFC 1123 writes it,
//! and the special-use and customary names that lead nowhere on the
//! internet.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::refusal::Refusal as _;
use super::{HostNameError, held, text_from};
use crate::thrown::made_by_factories;

/// A host name, checked: ASCII letters, digits and hyphens in labels of
/// at most 63 bytes, at most 253 in all, no label starting or ending with
/// a hyphen, and a last label that is no number, which a URL parser would
/// read as an address. It is kept as written, and compared in lower case
/// without its root's dot. A host name carries no credential, so it is
/// shown.
#[php_class]
#[php(name = "Lunarlight\\Http\\HostName")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct HostName(pub(crate) Option<lunarlight_http::HostName>);

#[php_impl]
impl HostName {
    /// The most bytes of a host name.
    const MOST_BYTES: i64 = 253;

    /// The most bytes of one label.
    const MOST_LABEL_BYTES: i64 = 63;

    /// `text`, where it is a host name.
    ///
    /// # Errors
    ///
    /// A `HostNameError` naming the first fault from the left and the byte
    /// it is at.
    #[php(sensitive(text))]
    pub fn of(text: &str) -> Result<Self, PhpException> {
        lunarlight_http::HostName::new(text)
            .map(|name| Self(Some(name)))
            .map_err(HostNameError::thrown)
    }

    /// The name of IANA's registry of special-use domain names, or
    /// `internal`, that `name` is or is under, in lower case, or `null`:
    /// such a name leads nowhere on the internet.
    pub fn special_use_of(name: &str) -> Option<&'static str> {
        lunarlight_http::host::special_use(name)
    }

    /// The customary name of a local network, `lan` or `localdomain`, that
    /// `name` is or is under, or `null`. A caller asks for these apart from
    /// the special-use names, as no registry names them.
    pub fn customary_of(name: &str) -> Option<&'static str> {
        lunarlight_http::host::customary(name)
    }

    /// The name as it was written.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_name(&self) -> Result<String, PhpException> {
        text_from(self.0.as_ref(), lunarlight_http::HostName::as_str)
    }

    /// The name in lower case, without its root's dot: what it is
    /// compared by.
    ///
    /// # Errors
    ///
    /// As `name`.
    #[php(getter)]
    pub fn get_folded(&self) -> Result<String, PhpException> {
        Ok(held(self.0.as_ref())?.folded())
    }

    /// Whether it was written with its root's dot, as `example.com.` is.
    ///
    /// # Errors
    ///
    /// As `name`.
    #[php(getter)]
    pub fn get_rooted(&self) -> Result<bool, PhpException> {
        Ok(held(self.0.as_ref())?.is_rooted())
    }

    /// Its labels as written, the root left out.
    ///
    /// # Errors
    ///
    /// As `name`.
    #[php(getter)]
    pub fn get_labels(&self) -> Result<Vec<String>, PhpException> {
        Ok(held(self.0.as_ref())?.labels().map(str::to_owned).collect())
    }

    /// The special-use name it is or is under, as `specialUseOf()` says.
    ///
    /// # Errors
    ///
    /// As `name`.
    #[php(getter)]
    pub fn get_special_use(&self) -> Result<Option<&'static str>, PhpException> {
        Ok(held(self.0.as_ref())?.special_use())
    }

    /// The customary name it is or is under, as `customaryOf()` says.
    ///
    /// # Errors
    ///
    /// As `name`.
    #[php(getter)]
    pub fn get_customary(&self) -> Result<Option<&'static str>, PhpException> {
        Ok(held(self.0.as_ref())?.customary())
    }

    /// Whether `other` names the same host: the same in lower case, with
    /// or without the root's dot.
    ///
    /// # Errors
    ///
    /// As `name`.
    pub fn same(&self, other: &HostName) -> Result<bool, PhpException> {
        Ok(held(self.0.as_ref())? == held(other.0.as_ref())?)
    }
}
