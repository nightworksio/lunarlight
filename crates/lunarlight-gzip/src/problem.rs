//! Bytes that are not read as gzip, explained.

use lunarlight_problem::file::{self, Held, SPLIT, UNREAD};
use lunarlight_problem::{Code, Explain, Problem};

use crate::{Error, Kind};

/// What to do about bytes that are cut short or not packed as gzip packs.
const WHOLE: &str = "Ask for a copy of the file that is whole.";

impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (means, todo) = match self.reason() {
            Kind::TooLarge { .. }
            | Kind::Ratio { .. }
            | Kind::TooManyMembers { .. }
            | Kind::TooManyEmptyBlocks { .. }
            | Kind::NameTooLong { .. }
            | Kind::CommentTooLong { .. }
            | Kind::ExtraTooLong { .. } => (file::larger(Held::Read), SPLIT),
            Kind::Magic
            | Kind::Method
            | Kind::Flags
            | Kind::HeaderChecksum
            | Kind::BlockType
            | Kind::StoredLength
            | Kind::Lengths
            | Kind::OverSubscribed
            | Kind::Incomplete
            | Kind::Symbol
            | Kind::Distance
            | Kind::Checksum
            | Kind::Size
            | Kind::Truncated => (UNREAD, WHOLE),
        };
        Problem::new(code, "The gzip file cannot be read.", means, todo)
            .with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_GZIP = "ACME-1" { status: 422, title: "No gzip", docs: "Send another file." }
    }

    #[test]
    fn each_refusal_says_what_it_means_and_what_to_do() {
        let larger = file::larger(Held::Read);
        let bounds = [
            Kind::TooLarge { most: 1 },
            Kind::Ratio { most: 1 },
            Kind::TooManyMembers { most: 1 },
            Kind::TooManyEmptyBlocks { most: 1 },
            Kind::NameTooLong { most: 1 },
            Kind::CommentTooLong { most: 1 },
            Kind::ExtraTooLong { most: 1 },
        ];
        let others = [
            Kind::Magic,
            Kind::Method,
            Kind::Flags,
            Kind::HeaderChecksum,
            Kind::BlockType,
            Kind::StoredLength,
            Kind::Lengths,
            Kind::OverSubscribed,
            Kind::Incomplete,
            Kind::Symbol,
            Kind::Distance,
            Kind::Checksum,
            Kind::Size,
            Kind::Truncated,
        ];
        let cases = bounds
            .into_iter()
            .map(|kind| (kind, larger, SPLIT))
            .chain(others.into_iter().map(|kind| (kind, UNREAD, WHOLE)));
        for (kind, means, todo) in cases {
            let error = Error::at(kind, 3);
            let problem = error.explain(NO_GZIP);
            assert_eq!(problem.code(), NO_GZIP);
            assert_eq!(problem.what(), "The gzip file cannot be read.");
            assert_eq!(problem.means(), means, "{kind:?}");
            assert_eq!(problem.todo(), todo, "{kind:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
        assert_eq!(WHOLE, "Ask for a copy of the file that is whole.");
    }
}
