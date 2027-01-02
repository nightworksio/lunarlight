//! `Lunarlight\OpenId\Refused`: why a token is refused.
//!
//! A refusal says what is wrong in the engine's words, and nothing an
//! attacker can use: never which byte of a signature differed, and never a
//! value a token says. A claim is named only by the name its pattern was
//! given under. Each holds the crate's refusal, which explains it.

use ext_php_rs::builders::ClassBuilder;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::enums::{Reason, Timing};
use super::refusing::{self, Refusing};
use crate::entries;
#[cfg(feature = "problem")]
use crate::problem::made::explained_if_made;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};

/// Why a token is refused. Answer every one the same way, such as with a
/// 401, and keep the reason for your own log.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\OpenId\\Refused")]
#[php(extends(ce = entries::runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = CONSTRUCTED)]
#[derive(Default)]
pub struct Refused {
    reason: Reason,
    what: Option<String>,
    timing: Option<Timing>,
    /// The crate's refusal, which explains it. None where PHP made the
    /// object with no constructor, which it never does of a final class of
    /// an extension.
    refusal: Option<lunarlight_openid::TokenError>,
}

#[php_impl]
impl Refused {
    /// Why.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// What it is about: the token that is not in its form, or the claim
    /// whose pattern it does not match. Nothing where the reason names
    /// nothing.
    #[php(getter)]
    pub fn get_what(&self) -> Option<String> {
        self.what.clone()
    }

    /// Which time is not accepted, where that is the reason.
    #[php(getter)]
    pub fn get_timing(&self) -> Option<Timing> {
        self.timing
    }

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, which every refusal answers.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }
}

/// How PHP constructs it, which the extension adds to its class with
/// `said()`.
const CONSTRUCTED: fn(ClassBuilder) -> ClassBuilder = refusing::constructor::<Refused>;

impl Refusing for Refused {
    type Reason = Reason;

    fn holding(
        reason: Reason,
        what: Option<String>,
        timing: Option<Timing>,
        refusal: lunarlight_openid::TokenError,
    ) -> Self {
        Self {
            reason,
            what,
            timing,
            refusal: Some(refusal),
        }
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the engine explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for Refused {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        explained_if_made(self.refusal.as_ref(), code)
    }
}
