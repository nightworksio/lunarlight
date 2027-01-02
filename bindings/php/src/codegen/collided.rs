//! `Lunarlight\Codegen\Collided`, a schema two of whose names a language
//! writes alike, and each `Collision` it holds.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::entries::runtime_exception;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::thrown::{made_by_factories, thrown_by_factories};

/// Two names a `Generator`'s language writes alike, so that the second has
/// none of its own, each said as the schema writes it.
#[php_class]
#[php(name = "Lunarlight\\Codegen\\Collision")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Debug, Clone, Default)]
pub struct Collision {
    name: String,
    within: Option<String>,
    first: Option<String>,
    second: String,
}

#[php_impl]
impl Collision {
    /// The name both are written by.
    #[php(getter)]
    pub fn get_name(&self) -> String {
        self.name.clone()
    }

    /// The type both are in, by the name it is written by, where they are
    /// two of its fields or of its values, and null where they are types.
    #[php(getter)]
    pub fn get_within(&self) -> Option<String> {
        self.within.clone()
    }

    /// The one that has the name, and null where the generator keeps it for
    /// a file of its own.
    #[php(getter)]
    pub fn get_first(&self) -> Option<String> {
        self.first.clone()
    }

    /// The one that has none.
    #[php(getter)]
    pub fn get_second(&self) -> String {
        self.second.clone()
    }
}

impl Collision {
    /// The crate's `collision`.
    fn of(collision: &lunarlight_codegen::Collision) -> Self {
        Self {
            name: collision.name().to_owned(),
            within: collision.within().map(str::to_owned),
            first: collision.first().map(str::to_owned),
            second: collision.second().to_owned(),
        }
    }
}

/// Every name of a schema that a `Generator`'s language writes as it writes
/// another, for which it writes no file unless it is told to number them.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Codegen\\Collided")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
pub struct Collided(lunarlight_codegen::Collided);

/// A schema of no collision, which PHP never makes of a final class of an
/// extension with no constructor.
impl Default for Collided {
    fn default() -> Self {
        Self(lunarlight_codegen::Collided::new(Vec::new()))
    }
}

#[php_impl]
impl Collided {
    /// Each two names written alike, in the order they are found: the
    /// schema's own types, then what each holds.
    pub fn collisions(&self) -> Vec<Collision> {
        self.0.collisions().iter().map(Collision::of).collect()
    }

    /// Its kind, `collided`, the same in every language.
    pub fn kind(&self) -> &'static str {
        self.0.kind()
    }
}

impl Collided {
    /// The crate's refusal, to be thrown.
    pub(super) fn thrown(refusal: lunarlight_codegen::Collided) -> PhpException {
        super::thrown(refusal, Self)
    }
}

/// Names written alike turn into the problem their reader sees, under the
/// code the caller gives it, as the crate explains them, with its message
/// as the detail.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for Collided {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.0, code))
    }
}
