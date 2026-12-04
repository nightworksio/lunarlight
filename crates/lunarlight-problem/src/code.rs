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

/// One code as it is declared, with everything published about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Declaration {
    /// The code.
    pub code: &'static str,
    /// The HTTP status a surface answering requests says a problem with this
    /// code with.
    pub status: u16,
    /// What kind of problem it is, in a few words that are the same every
    /// time.
    pub title: &'static str,
    /// What it means and what to do about it, for a reader who meets the code
    /// with no context. Markdown.
    pub docs: &'static str,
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
/// A code whose spelling is not a constant's is written after the `=`:
/// `ALREADY_SHIPPED = "ORDER-1" { … }`. A project with codes in several
/// modules declares each module's own, and hands the index every `CODES`.
///
/// A code that explains nothing does not compile: its title and its docs may
/// not be blank, and its status is an error's, from 400 to 599. This one is
/// the first above, with the status of a success:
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
                title: $title:literal,
                docs: $docs:literal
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
            $crate::codes! {
                @constant [$($retired)?] $name, $title, $crate::Declaration {
                    code: $crate::codes!(@spelled $name $($code)?),
                    status: $status,
                    title: $title,
                    docs: $docs,
                    index: $index,
                    retired: None,
                }
            }
        )+

        /// Every code declared here, with what is published about each.
        pub const CODES: &[$crate::Declaration] = &[$($crate::Declaration {
            code: $crate::codes!(@spelled $name $($code)?),
            status: $status,
            title: $title,
            docs: $docs,
            index: $index,
            retired: $crate::codes!(@retired $($retired)?),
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
    (@retired) => { None };
    (@retired $retired:literal) => { Some($retired) };
}

#[cfg(test)]
mod tests;
