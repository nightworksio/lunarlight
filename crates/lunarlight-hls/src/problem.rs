//! A playlist that cannot be read, or an address that cannot be written
//! into it, explained.

use lunarlight_problem::file::{self, Held, REPAIR, UNREAD};
use lunarlight_problem::{Code, Explain, Problem};

use crate::Kind;

/// What it means that a playlist passes a limit, read or written.
const LARGER: &str = file::larger(Held::ReadAndWritten);

/// What it means that a rewrite was refused: nothing of it was written.
const UNWRITTEN: &str = "The playlist was not rewritten, and nothing of it was served.";

/// A text refused for this reason, explained without the place: an
/// [`Error`](crate::Error) is explained so, with the line it names as the
/// detail.
impl Explain for Kind {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Kind::TooLarge { .. } | Kind::TooManyLines { .. } | Kind::TooExpanded { .. } => (
                "The playlist cannot be read.",
                LARGER,
                "Check that the address is the playlist you meant, or raise the limit if it is.",
            ),
            Kind::NotAPlaylist => (
                "The address does not answer with an HLS playlist.",
                UNREAD,
                "Check that the address is the stream's playlist, and not a page or an error.",
            ),
            Kind::UnimportedVariable => (
                "The media playlist cannot be read.",
                UNREAD,
                "Read it with the variables of the multivariant playlist it was reached from.",
            ),
            Kind::MissingQueryParameter | Kind::BadQueryParameter => (
                "The playlist cannot be read.",
                UNREAD,
                "Read it with the address it was fetched from, the parameters it names included.",
            ),
            Kind::RelativeBase => (
                "The playlist cannot be read.",
                UNREAD,
                "Give the whole address the playlist was fetched from, with its scheme.",
            ),
            Kind::BadReplacement => (
                "The playlist cannot be rewritten.",
                UNWRITTEN,
                "Give each address a replacement that is one line of text with no quote, control character or variable in it.",
            ),
            _ => ("The playlist cannot be read.", UNREAD, REPAIR),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Error, Limits, Options, read};

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_STREAM = "ACME-1" { status: 502, title: "No stream", docs: "Try another stream." }
    }

    fn error(text: &str, options: &Options) -> Error {
        read(text.as_bytes(), options).unwrap_err()
    }

    #[test]
    fn each_kind_says_what_it_means_and_what_to_do() {
        let plain = Options::new();
        let tiny = Options::new().limits(Limits::default().bytes(4).lines(8).expanded(8));
        let relative = Options::new().address("/main.m3u8");
        let rewritten = read(b"#EXTM3U\n#EXTINF:1,\na.ts", &plain)
            .unwrap()
            .rewrite(|_| Some("#".to_owned()))
            .unwrap_err();
        let cases = [
            (
                error("#EXTM3U", &tiny),
                LARGER,
                "Check that the address is the playlist",
            ),
            (
                error("<html>", &plain),
                UNREAD,
                "Check that the address is the stream's",
            ),
            (
                error("#EXTM3U\n#EXT-X-DEFINE:IMPORT=\"a\"", &plain),
                UNREAD,
                "Read it with the variables",
            ),
            (
                error("#EXTM3U\n#EXT-X-DEFINE:QUERYPARAM=\"a\"", &plain),
                UNREAD,
                "Read it with the address",
            ),
            (
                error("#EXTM3U", &relative),
                UNREAD,
                "Give the whole address",
            ),
            (rewritten, UNWRITTEN, "Give each address"),
            (error("#EXTM3U\n#EXT-X-ENDLIST:1", &plain), UNREAD, REPAIR),
        ];
        for (error, means, todo) in cases {
            let problem = error.explain(NO_STREAM);
            assert_eq!(problem.code(), NO_STREAM);
            assert_eq!(problem.means(), means, "{error}");
            assert!(problem.todo().starts_with(todo), "{error}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
        assert_eq!(
            error("<html>", &plain).explain(NO_STREAM).what(),
            "The address does not answer with an HLS playlist."
        );
        assert_eq!(
            error("#EXTM3U\n#EXT-X-DEFINE:IMPORT=\"a\"", &plain)
                .explain(NO_STREAM)
                .what(),
            "The media playlist cannot be read."
        );
        assert_eq!(
            rewritten.explain(NO_STREAM).what(),
            "The playlist cannot be rewritten."
        );
    }
}
