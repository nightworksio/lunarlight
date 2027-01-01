//! `Lunarlight\Codegen\Shown`, a schema that holds a secret whose types are
//! asked for as shapes.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::entries::runtime_exception;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::thrown::thrown_by_factories;

/// The types of a schema that hold a secret, where a `Generator` is asked
/// for shapes: an array and a dict print whole whatever holds them, so it
/// writes no file.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Codegen\\Shown")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
pub struct Shown(pub(super) lunarlight_codegen::Shown);

/// A schema of no such type, which PHP never makes of a final class of an
/// extension with no constructor.
impl Default for Shown {
    fn default() -> Self {
        Self(lunarlight_codegen::Shown::new(Vec::new()))
    }
}

#[php_impl]
impl Shown {
    /// The name of each type that holds a secret, as the language writes it.
    pub fn types(&self) -> Vec<String> {
        self.0.types().to_vec()
    }

    /// Its kind, `shown`, the same in every language.
    pub fn kind(&self) -> &'static str {
        self.0.kind()
    }
}

/// A secret that would be shown turns into the problem its reader sees,
/// under the code the caller gives it, as the crate explains it, with its
/// message as the detail.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for Shown {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.0, code))
    }
}
