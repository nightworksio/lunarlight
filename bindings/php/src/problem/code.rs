//! `Lunarlight\Problem\Code`: a kind of problem, as a registry declares it.

use std::sync::{Mutex, PoisonError};

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_problem::{Declaration, FAILURE};

use super::Severity;
use crate::failure;
use crate::thrown::made_by_factories;

/// Every declaration PHP made, each kept once for the life of the process,
/// as the crate holds a code's: declaring the same code again finds it, so
/// a process that declares its codes on every request keeps one of each.
static DECLARED: Mutex<Vec<&Declaration>> = Mutex::new(Vec::new());

/// A kind of problem, with everything published about it: its status, its
/// severity, what a process that ends on it exits with, its title, its docs
/// and the index that explains it. A raise site names the code and nothing
/// else, so it cannot disagree with what is published. Only
/// `Code::declare()` makes one.
#[php_class]
#[php(name = "Lunarlight\\Problem\\Code")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Code(pub(super) lunarlight_problem::Code);

/// A code no application declares, which PHP never makes of a final class
/// of an extension with no constructor.
impl Default for Code {
    fn default() -> Self {
        static NONE: Declaration = Declaration {
            code: "",
            status: 500,
            severity: lunarlight_problem::Severity::Error,
            exit: FAILURE,
            title: "",
            title_id: None,
            docs: "",
            docs_id: None,
            means: None,
            index: "",
            retired: None,
        };
        Self(lunarlight_problem::Code::declared(&NONE))
    }
}

#[php_impl]
impl Code {
    /// What a process that ends on a problem exits with where its code
    /// names nothing else: the code every shell reads as a failure.
    const FAILURE: i64 = 1;

    /// The code `code` in the index `index`, answered with `status`, titled
    /// `title`, explained by `docs`, of `severity`, `Severity::Error` where
    /// it is left out, and exiting with `exit`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where what is declared explains nothing: the code is
    /// not letters, digits, `-` and `_`, the status is not from 400 to 599,
    /// the exit code not from 1 to 125, or the title or docs are blank.
    #[php(defaults(exit = 1))]
    pub fn declare(
        code: &str,
        status: i64,
        title: &str,
        docs: &str,
        index: &str,
        severity: Option<Severity>,
        exit: i64,
    ) -> Result<Self, PhpException> {
        let status = u16::try_from(status).ok();
        let exit = u8::try_from(exit).ok();
        let (Some(status), Some(exit)) = (status, exit) else {
            return Err(unexplained(code));
        };
        if !lunarlight_problem::explained(code, status, title, docs)
            || !lunarlight_problem::exits_with(exit)
        {
            return Err(unexplained(code));
        }
        let declared = Declared {
            code,
            status,
            severity: severity.unwrap_or(Severity::Error).read(),
            exit,
            title,
            docs,
            means: None,
            index,
            retired: None,
        };
        Ok(Self(lunarlight_problem::Code::declared(kept(&declared))))
    }

    /// The same code, saying it was retired in `when`, a version or a date:
    /// it stays in the index, so a reader who searches for it still finds
    /// it, and nothing raises it any more. A code is retired with
    /// `Code::declare(…)->retiredIn('2.0')`, so that `declare()` keeps the
    /// arguments every code has.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `when` is blank, which says nothing of when.
    pub fn retired_in(&self, when: &str) -> Result<Self, PhpException> {
        if when.trim_ascii().is_empty() {
            return Err(failure::value_error(
                "a code is retired in a version or a date, and a blank says neither",
            ));
        }
        let was = self.0.declaration();
        let declared = Declared {
            code: was.code,
            status: was.status,
            severity: was.severity,
            exit: was.exit,
            title: was.title,
            docs: was.docs,
            means: was.means,
            index: was.index,
            retired: Some(when),
        };
        Ok(Self(lunarlight_problem::Code::declared(kept(&declared))))
    }

    /// The same code, saying what a problem with it `means` for its reader,
    /// whatever happened in particular: a sentence, which the index publishes
    /// and which `means` answers. `Code::declare(…)->meaning('…')` declares
    /// one, so that `declare()` keeps the arguments every code has.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `means` is blank, which says nothing.
    pub fn meaning(&self, means: &str) -> Result<Self, PhpException> {
        if !lunarlight_problem::means_something(Some(means)) {
            return Err(failure::value_error(
                "a code is declared to mean something, and a blank says nothing",
            ));
        }
        let was = self.0.declaration();
        let declared = Declared {
            code: was.code,
            status: was.status,
            severity: was.severity,
            exit: was.exit,
            title: was.title,
            docs: was.docs,
            means: Some(means),
            index: was.index,
            retired: was.retired,
        };
        Ok(Self(lunarlight_problem::Code::declared(kept(&declared))))
    }

    /// Whether what is declared about a code explains it: it can be written
    /// in a URL, its status is an error's, and neither its title nor its
    /// docs are blank.
    pub fn explained(code: &str, status: i64, title: &str, docs: &str) -> bool {
        u16::try_from(status)
            .is_ok_and(|status| lunarlight_problem::explained(code, status, title, docs))
    }

    /// Whether a process may exit with `exit` to say it ended on a problem:
    /// from 1 to 125, as a shell answers others for what did not happen.
    pub fn exits_with(exit: i64) -> bool {
        u8::try_from(exit).is_ok_and(lunarlight_problem::exits_with)
    }

    /// The code.
    #[php(getter)]
    pub fn get_code(&self) -> &'static str {
        self.0.as_str()
    }

    /// The status a problem with this code is answered with.
    #[php(getter)]
    pub fn get_status(&self) -> i64 {
        i64::from(self.0.declaration().status)
    }

    /// How much a problem with this code matters.
    #[php(getter)]
    pub fn get_severity(&self) -> Severity {
        Severity::of(self.0.declaration().severity)
    }

    /// What a process that ends on a problem with this code exits with.
    #[php(getter)]
    pub fn get_exit(&self) -> i64 {
        i64::from(self.0.declaration().exit)
    }

    /// Its title, the same every time.
    #[php(getter)]
    pub fn get_title(&self) -> &'static str {
        self.0.declaration().title
    }

    /// What is published about it.
    #[php(getter)]
    pub fn get_docs(&self) -> &'static str {
        self.0.declaration().docs
    }

    /// What a problem with this code means for its reader: the sentence
    /// `meaning()` gave it, and its docs where there is none.
    #[php(getter)]
    pub fn get_means(&self) -> &'static str {
        self.0.means()
    }

    /// The error index that explains it.
    #[php(getter)]
    pub fn get_index(&self) -> &'static str {
        self.0.declaration().index
    }

    /// When it stopped being raised, as a version or a date, or `null` while
    /// it is raised.
    #[php(getter)]
    pub fn get_retired(&self) -> Option<&'static str> {
        self.0.declaration().retired
    }

    /// Its place in the error index, which a problem document's `type` is.
    pub fn uri(&self) -> String {
        self.0.declaration().uri()
    }

    /// The code alone.
    pub fn __to_string(&self) -> &'static str {
        self.0.as_str()
    }
}

/// The `ValueError` of `code`, a declaration that explains nothing. It is
/// cold, so a declaration that explains makes nothing of it.
#[cold]
pub(crate) fn unexplained(code: &str) -> PhpException {
    failure::value_error(format!(
        "{code:?} explains nothing; a code is letters, digits, - and _, its status is from 400 to 599, its exit code from 1 to 125, and its title and docs are not blank"
    ))
}

#[cfg(any(
    feature = "codegen",
    feature = "codeowners",
    feature = "crawl",
    feature = "crypto",
    feature = "csv",
    feature = "http",
    feature = "ical",
    feature = "ident",
    feature = "json",
    feature = "jsonld",
    feature = "locale",
    feature = "merge",
    feature = "messageformat",
    feature = "redact",
    feature = "schedule",
    feature = "sse",
    feature = "statement",
    feature = "webhook",
    feature = "yaml"
))]
impl Code {
    /// The crate's code this is.
    pub(crate) const fn held(&self) -> lunarlight_problem::Code {
        self.0
    }
}

/// What a declaration holds, its texts borrowed from PHP's strings.
struct Declared<'a> {
    code: &'a str,
    status: u16,
    severity: lunarlight_problem::Severity,
    exit: u8,
    title: &'a str,
    docs: &'a str,
    means: Option<&'a str>,
    index: &'a str,
    retired: Option<&'a str>,
}

impl Declared<'_> {
    /// Whether `kept` declares the same.
    fn is(&self, kept: &Declaration) -> bool {
        (self.code, self.status, self.severity, self.exit)
            == (kept.code, kept.status, kept.severity, kept.exit)
            && (self.title, self.docs, self.index) == (kept.title, kept.docs, kept.index)
            && (self.means, self.retired) == (kept.means, kept.retired)
    }
}

/// `declared`, kept for the life of the process: the one kept before where
/// it declares the same, so its texts are kept once.
fn kept(declared: &Declared<'_>) -> &'static Declaration {
    let mut kept = DECLARED.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(found) = kept.iter().find(|found| declared.is(found)) {
        return found;
    }
    let declaration: &'static Declaration = Box::leak(Box::new(Declaration {
        code: leaked(declared.code),
        status: declared.status,
        severity: declared.severity,
        exit: declared.exit,
        title: leaked(declared.title),
        title_id: None,
        docs: leaked(declared.docs),
        docs_id: None,
        means: declared.means.map(leaked),
        index: leaked(declared.index),
        retired: declared.retired.map(leaked),
    }));
    kept.push(declaration);
    declaration
}

/// `text`, kept for the life of the process, as a declaration's texts are.
fn leaked(text: &str) -> &'static str {
    Box::leak(text.into())
}
