//! An archive that cannot be read, explained.

use lunarlight_problem::file::{Held, said};
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind, messages};

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (means, todo) = match self.reason() {
            Kind::TooManyEntries { .. }
            | Kind::EntryTooLarge { .. }
            | Kind::TooLarge { .. }
            | Kind::PathTooLong { .. }
            | Kind::TooDeep { .. } => (said::larger(Held::Read), said::split()),
            Kind::Absolute | Kind::Parent | Kind::Backslash | Kind::Nul => {
                (said::unread(), messages::explained_todo_distrust())
            }
            Kind::Unsupported => (said::unread(), messages::explained_todo_repack()),
            Kind::EmptyPath | Kind::NotText | Kind::Checksum | Kind::Header | Kind::Truncated => {
                (said::unread(), messages::explained_todo_whole())
            }
        };
        Problem::saying(code, &messages::explained_what(), &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;

    use super::*;

    const WHOLE: &str = "Ask for a copy of the archive that is whole.";
    const DISTRUST: &str = "Do not unpack it by other means: it names a file outside the directory it is unpacked into.";
    const REPACK: &str =
        "Pack it again without sparse files and without a format of the writer's own.";
    const LARGER: &str = "The file is larger in one place than this application reads.";
    const SPLIT: &str = "Check that it is the file you meant, and split it if it is.";
    const UNREAD: &str = "Nothing in the file was read.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_ARCHIVE = "ACME-1" { status: 422, title: "No archive", docs: "Send another archive." }
    }

    #[test]
    fn each_refusal_says_what_it_means_and_what_to_do() {
        let cases = [
            (Kind::TooManyEntries { most: 1 }, LARGER, SPLIT),
            (Kind::EntryTooLarge { most: 1 }, LARGER, SPLIT),
            (Kind::TooLarge { most: 1 }, LARGER, SPLIT),
            (Kind::PathTooLong { most: 1 }, LARGER, SPLIT),
            (Kind::TooDeep { most: 1 }, LARGER, SPLIT),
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
            let id = format!("tar.kind.{}", kind.name());
            assert_eq!(kind.said().id(), id);
            assert_eq!(error.said().id(), "tar.at_header");
        }
        assert_eq!(
            Error::at(Kind::Truncated, 3).said().json(),
            r#"{"id":"tar.at_header","arguments":{"header":3,"fault":{"id":"tar.kind.truncated","arguments":{}}}}"#
        );
        assert_eq!(WHOLE, "Ask for a copy of the archive that is whole.");
    }
}
