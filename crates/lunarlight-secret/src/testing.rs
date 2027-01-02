//! What the tests of more than one module share.

use std::future::Future;

/// What `future` answers, for a future that answers at once, as every one
/// in this crate does: nothing here waits, so no runtime is brought in to
/// wait for it.
pub(crate) fn now<F: Future>(future: F) -> F::Output {
    lunarlight_testkit::answered(future).unwrap()
}

/// A stand-in for a credential, assembled rather than written out so no
/// value that reads as one sits in this source.
pub(crate) fn a_credential() -> String {
    ["abcdef", "1234", "567890"].concat()
}

/// What a text is made of to come near a JWT and not be one, or be one: a
/// header, a payload and a signature of the shortest and of a usual length,
/// one a character too short, the dots between them, the escapes and bytes
/// that may stand before one, words that may be glued to one, and a whole
/// token at its shortest, which leaves room for what is glued in front.
/// Every text of up to four of them, read by the JWT rule's pattern and by
/// the withholder's scanner, finds the same tokens; the twins read the list
/// from `tables.json` and do the same.
pub(crate) const JWT_PIECES: [&str; 20] = [
    "eyJ",
    "eyJhbGciOiIifQ",
    "eyJhbGciOiIif",
    "eyJhbGciOiJIUzI1NiJ9",
    "eyJzdWIiOiJ4In0",
    "c2ln",
    ".",
    "..",
    "\\n",
    "\\x",
    "%0A",
    "%0",
    "a",
    " ",
    "-",
    "_",
    "\\u0022",
    "\\u002",
    "x_y-z",
    "eyJhbGciOiIifQ.eyJ.",
];
