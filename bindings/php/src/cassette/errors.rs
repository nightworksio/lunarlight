//! Why a cassette is not read, not handed over or not what was asked for:
//! `ReadError`, `Refused` and `Strayed`, each made by the extension alone,
//! in the engine's words, which name no credential.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_bridge::Failure;
use serde::Deserialize;
use serde_json::Value;

use crate::entries::{runtime_exception, unexpected_value_exception};
use crate::explanation::Explanation;
use crate::failure;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::thrown::{Made, made_by_factories, thrown_by_factories};

/// A text that is no cassette, by its kind, `not_json`, `too_long`,
/// `version` or `invalid`, with the name of the format it most likely meant
/// where one is misspelt.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Cassette\\ReadError")]
#[php(extends(ce = unexpected_value_exception, stub = "\\UnexpectedValueException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct ReadError {
    kind: &'static str,
    meant: Option<String>,
    explanation: Explanation,
}

#[php_impl]
impl ReadError {
    /// The name of the refusal in every language, such as `invalid`.
    #[php(getter)]
    pub fn get_reason(&self) -> &'static str {
        self.kind
    }

    /// The same name, which every refusal answers as its kind.
    pub fn kind(&self) -> &'static str {
        self.kind
    }

    /// The name of the format that a misspelt one most likely meant, where
    /// that is what is wrong.
    #[php(getter)]
    pub fn get_meant(&self) -> Option<String> {
        self.meant.clone()
    }
}

impl ReadError {
    /// The refusal the bridge answered, to be thrown.
    pub(super) fn thrown(failure: &Failure) -> PhpException {
        let meant = failure.detail.get("meant").and_then(Value::as_str);
        let meant = meant.map(str::to_owned);
        let fields = Self {
            kind: failure.kind,
            meant,
            explanation: Explanation::of(failure),
        };
        Made {
            said: failure.said.as_deref().cloned(),
            ..Made::new(fields, failure.message.clone())
        }
        .thrown()
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the engine explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for ReadError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        self.explanation.under(code)
    }
}

/// A scrub that hands nothing over, by its kind: `leak` where a credential
/// is still in the cassette, at the places it names, and any other where
/// the rules make no redactor or what is left cannot be written. Neither it
/// nor its message says the credential.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Cassette\\Refused")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct Refused {
    kind: &'static str,
    places: Vec<String>,
    explanation: Explanation,
}

#[php_impl]
impl Refused {
    /// The name of the refusal in every language, such as `leak`.
    #[php(getter)]
    pub fn get_reason(&self) -> &'static str {
        self.kind
    }

    /// The same name, which every refusal answers as its kind.
    pub fn kind(&self) -> &'static str {
        self.kind
    }

    /// Where a credential still is, and nothing where that is not why.
    #[php(getter)]
    pub fn get_places(&self) -> Vec<String> {
        self.places.clone()
    }
}

impl Refused {
    /// The refusal the bridge answered, to be thrown: a `ValueError` where
    /// what it was handed is not what it takes, a secret that is no text.
    pub(super) fn thrown(failure: &Failure) -> PhpException {
        if failure.kind == Failure::REQUEST {
            return failure::refused(failure);
        }
        let fields = Self {
            kind: failure.kind,
            places: told(failure, "places"),
            explanation: Explanation::of(failure),
        };
        Made {
            said: failure.said.as_deref().cloned(),
            ..Made::new(fields, failure.message.clone())
        }
        .thrown()
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the engine explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for Refused {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        self.explanation.under(code)
    }
}

/// An exchange that had to be asked for and was not.
#[php_class]
#[php(name = "Lunarlight\\Cassette\\Unused")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default, Clone, Deserialize)]
pub struct Unused {
    place: i64,
    request: String,
}

#[php_impl]
impl Unused {
    /// Its place in the cassette, the first being 0.
    #[php(getter)]
    pub fn get_place(&self) -> i64 {
        self.place
    }

    /// Its request in a line, without its credentials.
    #[php(getter)]
    pub fn get_request(&self) -> String {
        self.request.clone()
    }
}

/// A replay that strayed from its cassette: a request that was none it
/// holds, or an exchange that had to be asked for and was not. It names
/// each without its credentials.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Cassette\\Strayed")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
#[derive(Default)]
pub struct Strayed {
    unmatched: Vec<String>,
    unused: Vec<Unused>,
    explanation: Explanation,
}

#[php_impl]
impl Strayed {
    /// Each request the cassette holds no answer to, in a line, in the
    /// order they were sent.
    #[php(getter)]
    pub fn get_unmatched(&self) -> Vec<String> {
        self.unmatched.clone()
    }

    /// Each exchange that had to be asked for and was not.
    #[php(getter)]
    pub fn get_unused(&self) -> Vec<Unused> {
        self.unused.clone()
    }

    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, which every refusal answers.
    pub fn kind(&self) -> &'static str {
        self.kind
    }
}

impl Strayed {
    /// What the bridge says strayed, to be thrown.
    pub(super) fn thrown(failure: &Failure) -> PhpException {
        let strayed = Self {
            unmatched: told(failure, "unmatched"),
            unused: told(failure, "unused"),
            explanation: Explanation::of(failure),
        };
        Made {
            said: failure.said.as_deref().cloned(),
            ..Made::new(strayed, failure.message.clone())
        }
        .thrown()
    }
}

/// The refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the engine explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for Strayed {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        self.explanation.under(code)
    }
}

/// The list `failure` says under `name` in its detail, or an empty one
/// where it says none.
fn told<T: for<'a> Deserialize<'a>>(failure: &Failure, name: &str) -> Vec<T> {
    let list = failure.detail.get(name).cloned().unwrap_or_default();
    serde_json::from_value(list).unwrap_or_default()
}
