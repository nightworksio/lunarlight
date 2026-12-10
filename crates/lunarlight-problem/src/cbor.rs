//! CBOR that could not be read, explained.
//!
//! Here and not beside the error, because `lunarlight-cbor` is in the base
//! layer, below this crate, and names nothing above itself (SPEC 2.1,
//! principle 5).

use lunarlight_cbor::{Error, Reason};

use crate::code::Code;
use crate::problem::{Explain, Problem};

/// The error holds nothing of the bytes, so its own sentence, with the
/// byte it names, is the detail. Bytes past a bound may be sound and only
/// larger than this caller reads; every other refusal is of bytes that are
/// not written as they must be, which only their writer can mend.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (means, todo) = match self.reason() {
            Reason::TooLong | Reason::Depth | Reason::Items => (
                "Nothing in it is read: it is larger than is read here.",
                "Send less, or raise the limit where the bytes are known to be this large.",
            ),
            _ => (
                "Nothing in it is read: CBOR is read in the one form CTAP2 writes it.",
                "Send it as its writer wrote it, unchanged; a writer that wrote it so has a fault to mend.",
            ),
        };
        Problem::new(code, "CBOR could not be read.", means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_cbor::{Document, Limits};

    use super::*;

    crate::codes! {
        index: "https://acme.example/errors",
        UNREADABLE = "ACME-1" { status: 422, title: "Unreadable", docs: "Send it again." }
    }

    fn refusal(bytes: &[u8], limits: Limits) -> Error {
        Document::read(bytes, limits).unwrap_err()
    }

    #[test]
    fn bytes_past_a_bound_are_told_apart_from_bytes_written_wrong() {
        let large = "Send less, or raise the limit where the bytes are known to be this large.";
        let wrong = "Send it as its writer wrote it, unchanged; a writer that wrote it so has a fault to mend.";
        for (error, todo) in [
            (refusal(&[0x01, 0x02], Limits::new().bytes(1)), large),
            (refusal(&[0x81, 0x01], Limits::new().depth(0)), large),
            (refusal(&[0x81, 0x01], Limits::new().items(1)), large),
            (refusal(&[0x18, 0x01], Limits::new()), wrong),
            (refusal(&[0x01, 0x02], Limits::new()), wrong),
        ] {
            let problem = error.explain(UNREADABLE);
            assert_eq!(problem.code(), UNREADABLE);
            assert_eq!(problem.what(), "CBOR could not be read.");
            assert_eq!(problem.todo(), todo, "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
        assert_eq!(
            refusal(&[0x01, 0x02], Limits::new())
                .explain(UNREADABLE)
                .means(),
            "Nothing in it is read: CBOR is read in the one form CTAP2 writes it."
        );
        assert_eq!(
            refusal(&[0x01, 0x02], Limits::new().bytes(1))
                .explain(UNREADABLE)
                .means(),
            "Nothing in it is read: it is larger than is read here."
        );
    }
}
