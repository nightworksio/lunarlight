//! Bytes that are not read as gzip, explained.

use lunarlight_problem::Unread;
use lunarlight_said::Sentence;

use crate::{Kind, messages};

/// Every refusal that is no limit is of a file that is not whole, or not
/// gzip: a whole copy is what to ask for.
impl Unread for Kind {
    fn what() -> Sentence<'static> {
        messages::explained_what()
    }

    fn todo(self) -> Sentence<'static> {
        messages::explained_todo_whole()
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_problem::Explain as _;
    use lunarlight_said::Says as _;

    use super::*;
    use crate::Error;

    const WHOLE: &str = "Ask for a copy of the file that is whole.";
    const LARGER: &str = "The file is larger in one place than this application reads.";
    const SPLIT: &str = "Check that it is the file you meant, and split it if it is.";
    const UNREAD: &str = "Nothing in the file was read.";

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_GZIP = "ACME-1" { status: 422, title: "No gzip", docs: "Send another file." }
    }

    #[test]
    fn each_refusal_says_what_it_means_and_what_to_do() {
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
            .map(|kind| (kind, LARGER, SPLIT))
            .chain(others.into_iter().map(|kind| (kind, UNREAD, WHOLE)));
        for (kind, means, todo) in cases {
            let error = Error::new(kind, 3);
            let problem = error.explain(NO_GZIP);
            assert_eq!(problem.code(), NO_GZIP);
            assert_eq!(problem.what(), "The gzip file cannot be read.");
            assert_eq!(problem.means(), means, "{kind:?}");
            assert_eq!(problem.todo(), todo, "{kind:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
            let id = format!("gzip.kind.{}", kind.name());
            assert_eq!(kind.said().id(), id);
            assert_eq!(error.said().id(), "gzip.at_byte");
        }
        assert_eq!(
            Error::new(Kind::Truncated, 3).said().json(),
            r#"{"id":"gzip.at_byte","arguments":{"at":3,"fault":{"id":"gzip.kind.truncated","arguments":{}}}}"#
        );
        assert_eq!(WHOLE, "Ask for a copy of the file that is whole.");
    }
}
