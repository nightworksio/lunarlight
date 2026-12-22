//! A form in parts that could not be read, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::multipart::{MultipartError, MultipartKind};

/// A body past a bound is the sender's to make smaller, or the reader's
/// to read within wider bounds; a name given twice is the sender's to send
/// once; and any other fault is in how the body is written, which whoever
/// wrote it corrects. The detail says the rule and the place, and nothing
/// of the body.
impl Explain for MultipartError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            MultipartKind::Repeated => (
                "A form names a part more than once.",
                "The part is not used: which one is meant cannot be told.",
                "Send the part once.",
            ),
            MultipartKind::TooLong
            | MultipartKind::TooMany
            | MultipartKind::HeaderTooLong
            | MultipartKind::NameTooLong
            | MultipartKind::PartTooLong => (
                "A form in parts is larger than is read.",
                "Nothing of it is used.",
                "Send a smaller form, or raise the limits it is read within.",
            ),
            _ => (
                "A form in parts is not written as one.",
                "Nothing of it is used.",
                "Send it as RFC 7578 writes multipart/form-data, as the detail says.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::multipart::{Boundary, Limits, Multipart};

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        UNREAD = "ACME-5" { status: 400, title: "Unread", docs: "See the detail." }
    }

    /// One part named `a`, between the lines of the boundary `b`.
    const PART: &str = "--b\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\none\r\n";

    #[test]
    fn a_form_in_parts_not_read_says_whose_it_is_to_mend() {
        let boundary = Boundary::new("b").unwrap();
        let read = |body: &str, limits| Multipart::read(body.as_bytes(), &boundary, limits);
        let whole = format!("{PART}--b--");
        let twice = read(&format!("{PART}{PART}--b--"), Limits::new()).unwrap();
        let larger = "A form in parts is larger than is read.";
        let unwritten = "A form in parts is not written as one.";
        for (error, what, todo) in [
            (
                twice.get("a").unwrap_err(),
                "A form names a part more than once.",
                "Send the part once.",
            ),
            (
                read(&whole, Limits::new().bytes(1)).unwrap_err(),
                larger,
                "Send a smaller form",
            ),
            (
                read(&whole, Limits::new().parts(0)).unwrap_err(),
                larger,
                "Send a smaller form",
            ),
            (
                read(&whole, Limits::new().header_bytes(1)).unwrap_err(),
                larger,
                "Send a smaller form",
            ),
            (
                read(&whole, Limits::new().name_bytes(0)).unwrap_err(),
                larger,
                "Send a smaller form",
            ),
            (
                read(&whole, Limits::new().part_bytes(1)).unwrap_err(),
                larger,
                "Send a smaller form",
            ),
            (
                read("nothing", Limits::new()).unwrap_err(),
                unwritten,
                "Send it as RFC 7578",
            ),
            (
                read("--b ", Limits::new()).unwrap_err(),
                unwritten,
                "Send it as RFC 7578",
            ),
            (
                read(PART, Limits::new()).unwrap_err(),
                unwritten,
                "Send it as RFC 7578",
            ),
        ] {
            let explained = error.explain(UNREAD);
            assert_eq!(explained.code(), UNREAD);
            assert_eq!(explained.what(), what, "{error}");
            assert!(explained.todo().starts_with(todo), "{error}");
            let means = if what == larger || what == unwritten {
                "Nothing of it is used."
            } else {
                "The part is not used: which one is meant cannot be told."
            };
            assert_eq!(explained.means(), means, "{error}");
            assert_eq!(explained.detail(), Some(error.to_string().as_str()));
        }
    }
}
