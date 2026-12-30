//! `Lunarlight\MessageFormat\Unreadable`: a message, or a `Plural-Forms`
//! header, that cannot be read, with every error of it.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_bridge::Failure;
use serde_json::Value as Json;

use crate::bridged;
use crate::entries::invalid_argument_exception;
use crate::explanation::Explanation;
use crate::failure::refused;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::thrown::{Made, thrown_by_factories};

/// A message that cannot be read. Its message names the first error, and
/// its `errors` every one. Only the extension makes one.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\MessageFormat\\Unreadable")]
#[php(extends(ce = invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct Unreadable {
    kind: &'static str,
    errors: Json,
    explanation: Explanation,
}

#[php_impl]
impl Unreadable {
    /// Every error, each `['kind' => …, 'line' => …, 'start' => …, 'end' =>
    /// …]`, its place the first byte of the message in UTF-8, the line that
    /// byte is on, from 1, and the byte after the last.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the arrays.
    #[php(getter)]
    pub fn get_errors(&self) -> Result<Zval, PhpException> {
        bridged::php(&self.errors)
    }

    /// The kind of the first error, in `snake_case`: the name it has in
    /// every language, which every refusal answers.
    pub fn kind(&self) -> &'static str {
        self.kind
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the engine explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for Unreadable {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        self.explanation.under(code)
    }
}

/// The `Unreadable` of `failure`, with the errors under `errors` in its
/// detail, or the `ValueError` of one that names no error: a syntax there
/// is not.
pub(super) fn unreadable(failure: &Failure) -> PhpException {
    let Some(errors) = failure.detail.get("errors") else {
        return refused(failure);
    };
    let fields = Unreadable {
        kind: failure.kind,
        errors: errors.clone(),
        explanation: Explanation::of(failure),
    };
    Made {
        said: failure.said.as_deref().cloned(),
        ..Made::new(fields, failure.message.clone())
    }
    .thrown()
}
