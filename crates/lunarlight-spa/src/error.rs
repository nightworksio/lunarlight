//! Why an app is not served as it was handed over.

use std::fmt;

/// What is wrong with an app, a page of it, a file of it or its list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The page is not UTF-8, or cannot be read as HTML to its end.
    Html,
    /// The page has a `<base>`, which its policy lets name nothing.
    Base,
    /// An element of the page has a script in an attribute, `onclick` say,
    /// or a style in one, which its policy lets run or apply in no page.
    Inline,
    /// The page names a file by an address that does not begin with `/`,
    /// which leads elsewhere from each path the page is answered at.
    Relative,
    /// The page or the list names a file nobody gave.
    Missing,
    /// The page loads a script, a style, an image or another file from
    /// another origin, or one that a `data:` address holds, and the policy
    /// it is sent with does not let it in.
    /// [`Spa::outside`](crate::Spa::outside) names such a source.
    ///
    /// It is looked for last: an app that is refused for it is wrong in
    /// nothing else.
    Outside,
    /// A file's path is not one that names a file: a path from the root,
    /// with no parameter, that ends in no `/`.
    Path,
    /// A path of the app's own is no path template.
    Template,
    /// The app has no path the page is answered at.
    Pathless,
    /// A file is kept for a year, and its name holds no hash of what it is.
    Unhashed,
    /// What a file is said to be is no media type.
    Media,
    /// A path, a template or a coding of one file is given twice.
    Repeated,
    /// What is handed over as the gzip of a file is not one of its length.
    Packed,
    /// The list is not one this version reads.
    List,
    /// A file is not as long as the list says it is.
    Length,
}

impl Kind {
    /// The kind's name, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Html => "html",
            Self::Base => "base",
            Self::Inline => "inline",
            Self::Relative => "relative",
            Self::Missing => "missing",
            Self::Outside => "outside",
            Self::Path => "path",
            Self::Template => "template",
            Self::Pathless => "pathless",
            Self::Unhashed => "unhashed",
            Self::Media => "media",
            Self::Repeated => "repeated",
            Self::Packed => "packed",
            Self::List => "list",
            Self::Length => "length",
        }
    }
}

/// What is wrong, as a sentence without its full stop.
impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Html => "the page cannot be read as HTML in UTF-8",
            Self::Base => "the page has a `<base>`, which its policy refuses",
            Self::Inline => {
                "an element of the page has a script or a style in an attribute, which its policy refuses"
            }
            Self::Relative => "the page names a file by an address that does not begin with `/`",
            Self::Missing => "a file is named that nobody gave",
            Self::Outside => {
                "the page loads what is not of its own origin, from a source the application did not name"
            }
            Self::Path => "a file's path is not one that names a file from the root",
            Self::Template => "a path of the app's own is no path template",
            Self::Pathless => "the app names no path its page is answered at",
            Self::Unhashed => "a file is kept for a year, and its name holds no hash",
            Self::Media => "what a file is said to be is no media type",
            Self::Repeated => "a path or a coding is given twice",
            Self::Packed => "what is handed over as a file's gzip is not the gzip of its length",
            Self::List => "the list of the app's files is not one this version reads",
            Self::Length => "a file is not as long as the list says",
        })
    }
}

/// Why an app is not served: what is wrong, and which file, path or element
/// it is wrong with.
///
/// All of it is the application's own, so it is shown: no request writes
/// any of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    kind: Kind,
    subject: String,
}

impl Error {
    /// The error of `kind` with `subject`.
    pub(crate) fn new(kind: Kind, subject: impl Into<String>) -> Self {
        Self {
            kind,
            subject: subject.into(),
        }
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.kind
    }

    /// The kind's name, as [`Kind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// What it is wrong with: a path, an address the page names, an
    /// element, or a field of the list. Empty where it is the whole.
    #[must_use]
    pub fn subject(&self) -> &str {
        &self.subject
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.kind)?;
        if self.subject.is_empty() {
            return Ok(());
        }
        write!(f, ": `{}`", self.subject)
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_says_what_is_wrong_and_with_what() {
        let error = Error::new(Kind::Missing, "/app.js");
        assert_eq!(error.reason(), Kind::Missing);
        assert_eq!((error.kind(), error.subject()), ("missing", "/app.js"));
        assert_eq!(
            error.to_string(),
            "a file is named that nobody gave: `/app.js`"
        );
        let whole = Error::new(Kind::Pathless, "");
        assert_eq!(
            whole.to_string(),
            "the app names no path its page is answered at"
        );
    }

    #[test]
    fn each_kind_has_a_name_and_a_sentence_of_its_own() {
        let kinds = [
            (Kind::Html, "html", "HTML"),
            (Kind::Base, "base", "`<base>`"),
            (Kind::Inline, "inline", "attribute"),
            (Kind::Relative, "relative", "begin with `/`"),
            (Kind::Missing, "missing", "nobody gave"),
            (Kind::Outside, "outside", "did not name"),
            (Kind::Path, "path", "from the root"),
            (Kind::Template, "template", "no path template"),
            (Kind::Pathless, "pathless", "names no path"),
            (Kind::Unhashed, "unhashed", "holds no hash"),
            (Kind::Media, "media", "no media type"),
            (Kind::Repeated, "repeated", "given twice"),
            (Kind::Packed, "packed", "gzip"),
            (Kind::List, "list", "this version"),
            (Kind::Length, "length", "as long"),
        ];
        for (kind, name, said) in kinds {
            assert_eq!(kind.name(), name);
            assert!(kind.to_string().contains(said), "{kind}");
        }
    }
}
