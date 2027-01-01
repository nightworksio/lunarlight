//! Why a cassette is not read, not handed over or not what was asked for:
//! `ReadError`, `Refused` and `Strayed`, each made by the extension alone,
//! in the engine's words, which name no credential.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_said::Says as _;

use crate::entries::{runtime_exception, unexpected_value_exception};
#[cfg(feature = "problem")]
use crate::failure;
use crate::number::whole;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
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
    meant: Option<&'static str>,
    /// The crate's error, which explains itself.
    #[cfg(feature = "problem")]
    error: Option<lunarlight_cassette::ReadError>,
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
    pub fn get_meant(&self) -> Option<&'static str> {
        self.meant
    }
}

impl ReadError {
    /// The crate's refusal, to be thrown.
    pub(super) fn thrown(error: lunarlight_cassette::ReadError) -> PhpException {
        let message = error.to_string();
        let said = error.said().into_owned();
        let fields = Self {
            kind: error.kind(),
            meant: error.meant(),
            #[cfg(feature = "problem")]
            error: Some(error),
        };
        Made {
            said: Some(said),
            ..Made::new(fields, message)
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
        under(self.error.as_ref(), code)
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
    /// The crate's refusal, which explains itself.
    #[cfg(feature = "problem")]
    error: Option<lunarlight_cassette::Refused>,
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
    /// The crate's refusal, to be thrown.
    pub(super) fn thrown(error: lunarlight_cassette::Refused) -> PhpException {
        let message = error.to_string();
        let said = error.said().into_owned();
        let places = match &error {
            lunarlight_cassette::Refused::Leak(leaks) => leaks.places().to_vec(),
            _ => Vec::new(),
        };
        let fields = Self {
            kind: error.kind(),
            places,
            #[cfg(feature = "problem")]
            error: Some(error),
        };
        Made {
            said: Some(said),
            ..Made::new(fields, message)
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
        under(self.error.as_ref(), code)
    }
}

/// An exchange that had to be asked for and was not.
#[php_class]
#[php(name = "Lunarlight\\Cassette\\Unused")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default, Clone)]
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
    /// The crate's name of it.
    kind: &'static str,
    unmatched: Vec<String>,
    unused: Vec<Unused>,
    /// What the crate says strayed, which explains itself.
    #[cfg(feature = "problem")]
    error: Option<lunarlight_cassette::Strayed>,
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
    /// What the crate says strayed, to be thrown.
    pub(super) fn thrown(strayed: lunarlight_cassette::Strayed) -> PhpException {
        let message = strayed.to_string();
        let said = strayed.said().into_owned();
        let unused = strayed.unused().iter().map(|(place, request)| Unused {
            place: whole(*place),
            request: request.clone(),
        });
        let fields = Self {
            kind: strayed.kind(),
            unmatched: strayed.unmatched().to_vec(),
            unused: unused.collect(),
            #[cfg(feature = "problem")]
            error: Some(strayed),
        };
        Made {
            said: Some(said),
            ..Made::new(fields, message)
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
        under(self.error.as_ref(), code)
    }
}

/// The problem the crate makes of `error`, under `code`.
///
/// # Errors
///
/// An `Error` where there is none, as PHP made the exception with no
/// constructor, which it never does of a final class of an extension.
#[cfg(feature = "problem")]
fn under(
    error: Option<&impl lunarlight_problem::Explain>,
    code: &Code,
) -> Result<Problem, PhpException> {
    error
        .map(|error| explained(error, code))
        .ok_or(("the engine explained nothing", "the error is no engine's"))
        .map_err(failure::unmet)
}
