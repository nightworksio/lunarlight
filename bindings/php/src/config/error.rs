//! `Lunarlight\Config\ConfigError`: why a file is not read or not changed,
//! and where.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_config::Error;

use crate::entries::runtime_exception;
use crate::number::whole;
#[cfg(feature = "problem")]
use crate::problem::made::explained_if_made;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem};
use crate::thrown::{Made, made_by_factories};

/// Why a file is not read or not changed: what is wrong, by the name every
/// language has for it, and where, as an editor counts.
///
/// It holds nothing of the file but the key path of the setting it is about,
/// which is behind a method: neither its message nor a dump says it, and
/// `with_path()` says both to the file's author.
#[php_class]
#[php(name = "Lunarlight\\Config\\ConfigError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct ConfigError {
    /// None where PHP made it with no constructor, which it never does of a
    /// final class of an extension.
    refusal: Option<Error>,
}

#[php_impl]
impl ConfigError {
    /// What is wrong, such as `no_path`, `key_exists` or `too_large`: a name
    /// of this component's, or the one the reader of the file's own format,
    /// YAML's, TOML's or JSON's, has for its refusal.
    #[php(getter)]
    pub fn get_kind(&self) -> &'static str {
        self.refusal.as_ref().map_or("", Error::kind)
    }

    /// Where it is, in bytes from the start of the file, or nothing where
    /// what was asked is the reason.
    #[php(getter)]
    pub fn get_at(&self) -> Option<i64> {
        self.refusal.as_ref()?.at().map(whole)
    }

    /// The line of the file it is on, counted from 1. It is no `$line`, which
    /// an exception holds for the line of PHP it was made on.
    #[php(getter)]
    pub fn get_file_line(&self) -> Option<i64> {
        self.refusal.as_ref()?.line().map(whole)
    }

    /// The column it is in, counted from 1 in characters.
    #[php(getter)]
    pub fn get_column(&self) -> Option<i64> {
        self.refusal.as_ref()?.column().map(whole)
    }

    /// How to put it right, for the file's author, where a refusal of the
    /// TOML says how.
    #[php(getter)]
    pub fn get_fix(&self) -> Option<&'static str> {
        self.refusal.as_ref()?.fix()
    }

    /// The key path of the setting it is about, as the steps `Path::get()`
    /// reaches it by, where it is about one.
    pub fn path(&self) -> Option<Vec<String>> {
        self.refusal.as_ref()?.path().map(<[String]>::to_vec)
    }

    /// The message with the key path of the setting it is about, for the
    /// file's author: `line 3, column 5, setting server.port: …`.
    pub fn with_path(&self) -> String {
        let refusal = self.refusal.as_ref();
        refusal.map_or_else(String::new, |refusal| refusal.with_path().to_string())
    }
}

impl ConfigError {
    /// The crate's refusal, to be thrown.
    pub(super) fn thrown(refusal: Error) -> PhpException {
        let message = refusal.to_string();
        let refusal = Some(refusal);
        Made::new(Self { refusal }, message).thrown()
    }
}

/// A refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for ConfigError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        explained_if_made(self.refusal.as_ref(), code)
    }
}
