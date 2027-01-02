//! `Lunarlight\Http\ShownHeaders`: which headers of a message that came from
//! elsewhere are shown where it is dumped. A name that is refused is not
//! repeated, as it may be a value given by mistake.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::entries::invalid_argument_exception;
#[cfg(feature = "problem")]
use crate::problem::{Explain, PhpInterfaceExplain};
use crate::refusal::{Refusal as _, kinds, refusal};
use crate::thrown::thrown_by_factories;

kinds!(
    /// Why a header is not added to those that are shown, or taken from
    /// them.
    ShownHeadersFault = "Lunarlight\\Http\\ShownHeadersFault", default Name, [
        /// The name is no token of RFC 9110.
        Name = "Name": "name",
        /// A header of this name carries a credential.
        Credential = "Credential": "credential",
    ]
);

refusal!(
    /// A header that is not added to those that are shown, or taken from
    /// them: why, and never the name.
    ShownHeadersError = "Lunarlight\\Http\\ShownHeadersError" extends invalid_argument_exception "\\InvalidArgumentException",
    of lunarlight_http::ShownHeadersError, reason ShownHeadersFault
);

/// The headers received from elsewhere whose values are shown where the
/// message is dumped, each other redacted: those that say something of the
/// message itself, such as `Content-Type`, and which format and language its
/// sender asks for, unless a name is added or taken away. A value that reads
/// as a credential is redacted under any name.
#[php_class]
#[php(name = "Lunarlight\\Http\\ShownHeaders")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct ShownHeaders(pub(crate) lunarlight_http::ShownHeaders);

#[php_impl]
impl ShownHeaders {
    /// The ones shown where nobody says which.
    pub fn __construct() -> Self {
        Self(lunarlight_http::ShownHeaders::STANDARD)
    }

    /// No header at all.
    pub fn none() -> Self {
        Self(lunarlight_http::ShownHeaders::NONE)
    }

    /// The same, and the header `name`, read in any case.
    ///
    /// # Errors
    ///
    /// A `ShownHeadersError` of `name` where it is no token of RFC 9110, and
    /// of `credential` where a header of that name carries one.
    #[php(sensitive(name))]
    pub fn with(&self, name: &str) -> Result<Self, PhpException> {
        let shown = self.0.clone().with(name);
        shown.map(Self).map_err(ShownHeadersError::thrown)
    }

    /// The same, but the header `name`, where it was among them.
    ///
    /// # Errors
    ///
    /// A `ShownHeadersError` of `name` where it is no token of RFC 9110.
    #[php(sensitive(name))]
    pub fn without(&self, name: &str) -> Result<Self, PhpException> {
        let shown = self.0.clone().without(name);
        shown.map(Self).map_err(ShownHeadersError::thrown)
    }

    /// Whether the header `name` is one of them, in any case.
    pub fn shows(&self, name: &str) -> bool {
        self.0.shows(name)
    }

    /// Their names, in lower case.
    #[php(getter)]
    pub fn get_names(&self) -> Vec<String> {
        self.0.names().map(str::to_owned).collect()
    }
}
