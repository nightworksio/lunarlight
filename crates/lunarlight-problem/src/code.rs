//! The codes a project declares, and what is published about each.

use std::fmt;

/// A stable identifier for a kind of problem.
///
/// Stability is the whole point: a reader who searches for a code should find
/// the same answer a year later. So a code is declared once, in the registry
/// [`codes!`](crate::codes) makes, and carries everything that is said about
/// it everywhere. A raise site names the code and nothing else, and cannot
/// disagree with what is published.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Code(&'static Declaration);

impl Code {
    /// The code `declaration` declares.
    ///
    /// For [`codes!`](crate::codes), which also lists the declaration in the
    /// registry. A code made by hand is in no registry, and so in no index.
    #[must_use]
    pub const fn declared(declaration: &'static Declaration) -> Self {
        Self(declaration)
    }

    /// The code as it is shown, logged and searched for.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.0.code
    }

    /// What it means for its reader, whichever problem it is the code of: the
    /// sentence it is declared with, and its docs where it has none.
    ///
    /// It is what a problem says it means where there is nothing more
    /// particular to say, given by name as any other:
    ///
    /// ```
    /// use lunarlight_problem::Problem;
    ///
    /// lunarlight_problem::codes! {
    ///     index: "https://acme.example/errors",
    ///     ACME_E0001 = {
    ///         status: 409,
    ///         title: "Shipped",
    ///         means: "The order cannot be changed.",
    ///         docs: "Return it instead.",
    ///     }
    /// }
    ///
    /// let problem = Problem::new(ACME_E0001, "Order 7 shipped.", ACME_E0001.means(), "Return it.");
    /// assert_eq!(problem.means(), "The order cannot be changed.");
    /// ```
    #[must_use]
    pub const fn means(self) -> &'static str {
        match self.0.means {
            Some(means) => means,
            None => self.0.docs,
        }
    }

    /// Everything published about it.
    #[must_use]
    pub const fn declaration(self) -> &'static Declaration {
        self.0
    }
}

/// The code alone. What is published about it is in the index.
impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Debug for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Code({self})")
    }
}

/// How much a problem matters.
///
/// Four levels, deliberately. More would not be applied consistently, and
/// severity applied inconsistently is worse than severity that is coarse.
/// A code is declared with one, and a problem reads it from there, so what a
/// problem says about itself and what is published about its code cannot
/// differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[cfg_attr(
    feature = "index",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
#[cfg_attr(all(test, feature = "index"), derive(schemars::JsonSchema))]
pub enum Severity {
    /// For the record: nothing has to be done.
    Advisory,
    /// Degraded or risky, and still working.
    Warning,
    /// Something is broken. What a code is unless it says otherwise.
    #[default]
    Error,
    /// The consequences reach outside the machine, or data is at risk.
    Critical,
}

impl Severity {
    /// The level's name, in lower case: the same in every language and in
    /// every document.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Advisory => "advisory",
            Self::Warning => "warning",
            Self::Error => "error",
            Self::Critical => "critical",
        }
    }
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What a process that ends on a problem exits with, unless its code says
/// otherwise: the code every shell reads as a failure and nothing more.
pub const FAILURE: u8 = 1;

/// One code as it is declared, with everything published about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Declaration {
    /// The code.
    pub code: &'static str,
    /// The HTTP status a surface answering requests says a problem with this
    /// code with.
    pub status: u16,
    /// How much a problem with this code matters.
    pub severity: Severity,
    /// What a process that ends on a problem with this code exits with, for
    /// a script that reads nothing else. [`FAILURE`] unless the project gives
    /// the code a number of its own.
    pub exit: u8,
    /// What kind of problem it is, in a few words that are the same every
    /// time.
    pub title: &'static str,
    /// The id of its title in the project's catalog of messages, for whoever
    /// tells a problem in another language. Nothing where the title is told
    /// in English alone.
    pub title_id: Option<&'static str>,
    /// What it means and what to do about it, for a reader who meets the code
    /// with no context. Markdown.
    pub docs: &'static str,
    /// The id of its docs in the project's catalog of messages, for whoever
    /// publishes the error index in another language. Nothing where the docs
    /// are told in English alone.
    pub docs_id: Option<&'static str>,
    /// What a problem with it means for its reader, in a sentence, whatever
    /// happened in particular. Nothing where its docs alone say it.
    pub means: Option<&'static str>,
    /// The URL of the page the code is explained on.
    pub index: &'static str,
    /// When it stopped being raised, as a version or a date. Nothing while it
    /// is raised.
    pub retired: Option<&'static str>,
}

impl Declaration {
    /// The URI that identifies this kind of problem: its place in the error
    /// index, so following it explains the problem.
    #[must_use]
    pub fn uri(&self) -> String {
        format!("{}#{}", self.index, self.code.to_ascii_lowercase())
    }
}

/// Whether what is declared about a code explains it: it can be written in a
/// URL, its status is an error's, and neither its title nor its docs are
/// blank.
///
/// For [`codes!`](crate::codes), which refuses to compile one that is not.
#[must_use]
pub const fn explained(code: &str, status: u16, title: &str, docs: &str) -> bool {
    written_in_a_url(code.as_bytes())
        && matches!(status, 400..=599)
        && !title.trim_ascii().is_empty()
        && !docs.trim_ascii().is_empty()
}

/// Whether what a code is declared to mean says something: where it is given,
/// it is not blank.
///
/// For [`codes!`](crate::codes), which refuses to compile one that is.
#[must_use]
pub const fn means_something(means: Option<&str>) -> bool {
    match means {
        Some(means) => !means.trim_ascii().is_empty(),
        None => true,
    }
}

/// Whether a process may exit with `exit` to say it ended on a problem: from
/// 1 to 125.
///
/// Zero is success, and a problem is not one. A shell answers 126 and 127 for
/// a command it could not run, and 128 and above for one a signal ended, so a
/// script that is handed one of those reads something that did not happen.
///
/// For [`codes!`](crate::codes), which refuses to compile a code that exits
/// with another.
#[must_use]
pub const fn exits_with(exit: u8) -> bool {
    matches!(exit, 1..=125)
}

/// Whether `code` is letters, digits, `-` and `_`, and at least one of them.
const fn written_in_a_url(code: &[u8]) -> bool {
    match code {
        [one] => named_with(*one),
        [one, rest @ ..] => named_with(*one) && written_in_a_url(rest),
        [] => false,
    }
}

/// Whether a code's name may hold `byte`.
const fn named_with(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')
}

/// Declares a project's codes, each with what is published about it.
///
/// ```
/// lunarlight_problem::codes! {
///     index: "https://acme.example/errors",
///     ACME_E0001 = {
///         status: 409,
///         title: "The order has already shipped",
///         docs: "An order can be changed until it ships. Return it instead.",
///     },
///     ACME_E0002 = {
///         status: 503,
///         severity: Warning,
///         exit: 3,
///         title: "The warehouse is closed",
///         docs: "It opens at eight.",
///         retired: "2.0",
///     },
/// }
/// assert_eq!(ACME_E0001.as_str(), "ACME_E0001");
/// assert_eq!(CODES.len(), 2);
/// ```
///
/// This makes a [`Code`](crate::Code) named `ACME_E0001`, and a `CODES` that
/// lists both as [`Declaration`](crate::Declaration)s for the error index.
/// `index` is the URL the index is published at, which each problem's `type`
/// points into.
///
/// A code is never taken out of the list and never given to another problem:
/// a reader who searches for an old one must not land on something else. One
/// that is no longer raised says when it was `retired`. It then has no
/// constant, so nothing can raise it, and it stays in the index.
///
/// A code is an [`Error`](crate::Severity::Error) and ends a process with
/// [`FAILURE`](crate::FAILURE) unless it says otherwise, after its status and
/// in this order: `severity: Warning,` and `exit: 3,`. The exit code is the
/// project's to choose, so that a script that reads nothing but `$?` can tell
/// the problems it cares about apart, and it is from 1 to 125.
///
/// A project that tells its problems in several languages keeps each title
/// in its catalog too, and names its id by `title_id: "…",` after it. Its
/// docs are kept there the same way, named by `docs_id: "…",` after them,
/// and the index publishes both ids. The title and the docs that are
/// declared are their English.
///
/// What it means for its reader is said once for every problem with it by
/// `means: "…",` after those, which [`Code::means`](crate::Code::means)
/// answers.
///
/// A code whose spelling is not a constant's is written after the `=`:
/// `ALREADY_SHIPPED = "ORDER-1" { … }`. A project with codes in several
/// modules declares each module's own, and hands the index every `CODES`.
///
/// A code that explains nothing does not compile: its title and its docs may
/// not be blank, its status is an error's, from 400 to 599, and its exit code
/// is a failure's that a shell does not answer for itself. This one is the
/// first above, with the status of a success:
///
/// ```compile_fail,E0080
/// lunarlight_problem::codes! {
///     index: "https://acme.example/errors",
///     ACME_E0001 = {
///         status: 200,
///         title: "The order has already shipped",
///         docs: "An order can be changed until it ships. Return it instead.",
///     },
/// }
/// ```
///
/// Nor does one that exits as a signal had ended it:
///
/// ```compile_fail,E0080
/// lunarlight_problem::codes! {
///     index: "https://acme.example/errors",
///     ACME_E0001 = {
///         status: 409,
///         exit: 130,
///         title: "The order has already shipped",
///         docs: "An order can be changed until it ships. Return it instead.",
///     },
/// }
/// ```
///
/// Neither does raising a code that is retired:
///
/// ```compile_fail,E0425
/// lunarlight_problem::codes! {
///     index: "https://acme.example/errors",
///     ACME_E0002 = {
///         status: 503,
///         title: "The warehouse is closed",
///         docs: "It opens at eight.",
///         retired: "2.0",
///     },
/// }
/// assert_eq!(ACME_E0002.as_str(), "ACME_E0002");
/// ```
#[macro_export]
macro_rules! codes {
    (
        index: $index:expr,
        $(
            $name:ident = $($code:literal)? {
                status: $status:literal,
                $(severity: $severity:ident,)?
                $(exit: $exit:literal,)?
                title: $title:literal,
                $(title_id: $title_id:literal,)?
                $(means: $means:literal,)?
                docs: $docs:literal
                $(, docs_id: $docs_id:literal)?
                $(, retired: $retired:literal)?
                $(,)?
            }
        ),+
        $(,)?
    ) => {
        $(
            const _: () = assert!(
                $crate::explained($crate::codes!(@spelled $name $($code)?), $status, $title, $docs),
                concat!(
                    stringify!($name),
                    " explains nothing: a code is letters, digits, - and _, its status is from 400 to 599, and its title and docs are not blank",
                ),
            );
            const _: () = assert!(
                $crate::exits_with($crate::codes!(@exit $($exit)?)),
                concat!(
                    stringify!($name),
                    " exits as a success or as a shell would: a code exits with 1 to 125",
                ),
            );
            const _: () = assert!(
                $crate::means_something($crate::codes!(@said $($means)?)),
                concat!(stringify!($name), " is declared to mean something, and a blank says nothing"),
            );
            $crate::codes! {
                @constant [$($retired)?] $name, $title, $crate::Declaration {
                    code: $crate::codes!(@spelled $name $($code)?),
                    status: $status,
                    severity: $crate::codes!(@severity $($severity)?),
                    exit: $crate::codes!(@exit $($exit)?),
                    title: $title,
                    title_id: $crate::codes!(@said $($title_id)?),
                    docs: $docs,
                    docs_id: $crate::codes!(@said $($docs_id)?),
                    means: $crate::codes!(@said $($means)?),
                    index: $index,
                    retired: None,
                }
            }
        )+

        /// Every code declared here, with what is published about each.
        pub const CODES: &[$crate::Declaration] = &[$($crate::Declaration {
            code: $crate::codes!(@spelled $name $($code)?),
            status: $status,
            severity: $crate::codes!(@severity $($severity)?),
            exit: $crate::codes!(@exit $($exit)?),
            title: $title,
            title_id: $crate::codes!(@said $($title_id)?),
            docs: $docs,
            docs_id: $crate::codes!(@said $($docs_id)?),
            means: $crate::codes!(@said $($means)?),
            index: $index,
            retired: $crate::codes!(@said $($retired)?),
        }),+];

        // The index is often made in a test alone, and a code is declared
        // before anything raises it. Neither is dead code.
        const _: &[$crate::Declaration] = CODES;
    };
    (@constant [] $name:ident, $title:literal, $declaration:expr) => {
        #[doc = $title]
        pub const $name: $crate::Code = $crate::Code::declared(&$declaration);

        const _: $crate::Code = $name;
    };
    (@constant [$retired:literal] $name:ident, $title:literal, $declaration:expr) => {};
    (@spelled $name:ident) => { stringify!($name) };
    (@spelled $name:ident $code:literal) => { $code };
    (@severity) => { $crate::Severity::Error };
    (@severity $severity:ident) => { $crate::Severity::$severity };
    (@exit) => { $crate::FAILURE };
    (@exit $exit:literal) => { $exit };
    (@said) => { None };
    (@said $said:literal) => { Some($said) };
}

#[cfg(test)]
mod tests;
