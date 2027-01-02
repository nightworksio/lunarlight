//! Layer 1, values: a tool's directives in comments, read and resolved to
//! the lines each covers.
//!
//! A linter, a checker or a formatter is told in a comment to let a line,
//! a region or a file be: `// lint-ignore-next-line a -- why`. Many tools
//! read theirs in the same few forms, and a tool that reports on code needs
//! to know what each one covers, and which cover nothing. These forms are
//! read and no tool's own beyond them: every word before ` -- ` is a rule,
//! and only the text after it a reason.
//!
//! ```
//! use lunarlight_directive::{Comment, Covers, Nothing, resolve};
//!
//! // `a(); // lint-ignore` on line 1, and a region that is never closed.
//! let comments = [
//!     Comment { text: " lint-ignore", first: 1, last: 1, trailing: true },
//!     Comment { text: " lint-disable b -- generated", first: 3, last: 3, trailing: false },
//!     Comment { text: " lint-enable c", first: 4, last: 4, trailing: false },
//! ];
//! let reaches = resolve("lint", comments, 6);
//! assert_eq!(reaches[0].covers, Covers::Lines { first: 1, last: 1, rules: vec![] });
//! let rules = vec![("b".to_owned(), None)];
//! assert_eq!(reaches[1].covers, Covers::Unclosed { first: 3, rules });
//! assert_eq!(reaches[2].covers, Covers::Nothing(Nothing::Unmatched));
//! ```
//!
//! # What is here, and what is not
//!
//! - [`read`]: the directive for a tool that the text of one comment
//!   holds, in five forms: `<tool>-ignore`, `-ignore-next-line`,
//!   `-ignore-file`, `-disable` and `-enable`, with the rules it names and
//!   its reason after ` -- `.
//! - [`resolve`]: what each directive of a file covers, in lines: the line
//!   it trails, the line after it, a region from a disable to the enable of
//!   its rules or to the file's end, or the file, with the last line of
//!   each rule it names, and of each rule an enable takes out of a region
//!   of every rule. One that covers nothing says why, and none is dropped.
//! - No parser of any language. A comment is handed over as its text and
//!   its lines, by whatever read the file; `lunarlight-facts` hands over
//!   those of the languages it reads.

#![forbid(unsafe_code)]
// A comment and the numbers of its lines are a stranger's, and an overflow
// in a count of them panics in a debug build and wraps in a release one.
// Each sum saturates, as no line of a text in memory is numbered past
// `usize::MAX`.
#![deny(clippy::arithmetic_side_effects)]

mod read;
mod resolve;

pub use read::{Directive, Form, read};
pub use resolve::{Comment, Covers, Nothing, Reach, resolve};
