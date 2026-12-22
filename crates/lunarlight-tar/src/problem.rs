//! An archive that cannot be read, explained.

use lunarlight_problem::file::{self, Held, SPLIT, UNREAD};
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

/// What to do about an archive that is cut short or not written as one.
const WHOLE: &str = "Ask for a copy of the archive that is whole.";

/// What to do about an archive that names a path outside the directory it
/// is unpacked into.
const DISTRUST: &str =
    "Do not unpack it by other means: it names a file outside the directory it is unpacked into.";

/// What to do about an archive with an entry of a type that is not read.
const REPACK: &str = "Pack it again without sparse files and without a format of the writer's own.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (means, todo) = match self.reason() {
            Kind::TooManyEntries { .. }
            | Kind::EntryTooLarge { .. }
            | Kind::TooLarge { .. }
            | Kind::PathTooLong { .. }
            | Kind::TooDeep { .. } => (file::larger(Held::Read), SPLIT),
            Kind::Absolute | Kind::Parent | Kind::Backslash | Kind::Nul => (UNREAD, DISTRUST),
            Kind::Unsupported => (UNREAD, REPACK),
            Kind::EmptyPath | Kind::NotText | Kind::Checksum | Kind::Header | Kind::Truncated => {
                (UNREAD, WHOLE)
            }
        };
        Problem::new(code, "The tar archive cannot be read.", means, todo)
            .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_ARCHIVE = "ACME-1" { status: 422, title: "No archive", docs: "Send another archive." }
    }

    #[test]
    fn each_refusal_says_what_it_means_and_what_to_do() {
        let larger = file::larger(Held::Read);
        let cases = [
            (Kind::TooManyEntries { most: 1 }, larger, SPLIT),
            (Kind::EntryTooLarge { most: 1 }, larger, SPLIT),
            (Kind::TooLarge { most: 1 }, larger, SPLIT),
            (Kind::PathTooLong { most: 1 }, larger, SPLIT),
            (Kind::TooDeep { most: 1 }, larger, SPLIT),
            (Kind::Absolute, UNREAD, DISTRUST),
            (Kind::Parent, UNREAD, DISTRUST),
            (Kind::Backslash, UNREAD, DISTRUST),
            (Kind::Nul, UNREAD, DISTRUST),
            (Kind::Unsupported, UNREAD, REPACK),
            (Kind::EmptyPath, UNREAD, WHOLE),
            (Kind::NotText, UNREAD, WHOLE),
            (Kind::Checksum, UNREAD, WHOLE),
            (Kind::Header, UNREAD, WHOLE),
            (Kind::Truncated, UNREAD, WHOLE),
        ];
        for (kind, means, todo) in cases {
            let error = Error::at(kind, 3);
            let problem = error.explain(NO_ARCHIVE);
            assert_eq!(problem.code(), NO_ARCHIVE);
            assert_eq!(problem.what(), "The tar archive cannot be read.");
            assert_eq!(problem.means(), means, "{kind:?}");
            assert_eq!(problem.todo(), todo, "{kind:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
        assert_eq!(WHOLE, "Ask for a copy of the archive that is whole.");
    }
}
