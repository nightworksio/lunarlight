//! `Lunarlight\Http\Retirement`: what an answer says of a route that is
//! going, its `Deprecation` (RFC 9745), its `Sunset` (RFC 8594) and the
//! links to what follows it and to where the change is explained.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;

use super::held;
use super::security::pairs;
use crate::entries::invalid_argument_exception;
#[cfg(feature = "problem")]
use crate::problem::{Explain, PhpInterfaceExplain};
use crate::refusal::{Refusal as _, kinds, refusal};
use crate::thrown::{made_by_factories, thrown_by_factories};

kinds!(
    /// Why a route's retirement cannot be said.
    RetirementFault = "Lunarlight\\Http\\RetirementFault", default Moment, [
        /// A moment is no RFC 3339 timestamp from 1970 on.
        Moment = "Moment": "moment",
        /// The route goes before it is deprecated.
        Order = "Order": "order",
        /// A link's target is empty, or holds a character no target does.
        Target = "Target": "target",
    ]
);

refusal!(
    /// A route's retirement that cannot be said: why.
    RetirementError = "Lunarlight\\Http\\RetirementError" extends invalid_argument_exception "\\InvalidArgumentException",
    of lunarlight_http::RetirementError, reason RetirementFault
);

/// A route that is going: since when it is deprecated, when it goes, what
/// follows it, and where the change is explained. Each change answers a new
/// one. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\Retirement")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Retirement(Option<lunarlight_http::Retirement>);

#[php_impl]
impl Retirement {
    /// Deprecated since `since`, which may be to come, and gone at
    /// `sunset` where that is decided, each an RFC 3339 timestamp and kept
    /// to its second.
    ///
    /// # Errors
    ///
    /// A `RetirementError` of `moment` or `order`.
    pub fn read(since: &str, sunset: Option<&str>) -> Result<Self, PhpException> {
        lunarlight_http::Retirement::read(since, sunset)
            .map(|route| Self(Some(route)))
            .map_err(RetirementError::thrown)
    }

    /// The same, followed by what is at `target`, a URL or a path.
    ///
    /// # Errors
    ///
    /// A `RetirementError` of `target`.
    pub fn followed_by(&self, target: &str) -> Result<Self, PhpException> {
        let route = held(self.0.as_ref())?.clone();
        route
            .followed_by(target)
            .map(|route| Self(Some(route)))
            .map_err(RetirementError::thrown)
    }

    /// The same, explained to a person at `target`, a URL or a path.
    ///
    /// # Errors
    ///
    /// As `followedBy()`.
    pub fn explained_at(&self, target: &str) -> Result<Self, PhpException> {
        let route = held(self.0.as_ref())?.clone();
        route
            .explained_at(target)
            .map(|route| Self(Some(route)))
            .map_err(RetirementError::thrown)
    }

    /// Each header, its name in lower case and its value, in one order.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does, and memory for the list.
    pub fn write(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        pairs(held(self.0.as_ref())?.write())
    }
}
