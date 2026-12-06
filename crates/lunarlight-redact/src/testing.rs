//! What the tests of more than one module share.

use std::cell::Cell;

use lunarlight_secret::Secret;

/// `text` without its seams.
///
/// A test needs text with the shape of a credential, and a scanner that never
/// runs the test reads one as real. So it is written with a `<>` in it, as in
/// the vectors, and put together here.
pub(crate) fn joined(text: &str) -> String {
    text.replace("<>", "")
}

/// Known values without names.
pub(crate) fn known(values: &[&str]) -> Vec<Secret<String>> {
    values.iter().copied().map(Secret::new).collect()
}

/// Numbers that look random and are the same on every run, so a text that
/// fails a test fails it again.
pub(crate) struct Numbers(pub(crate) u64);

impl Numbers {
    /// The next number below `most`.
    pub(crate) fn below(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0.checked_rem(most as u64).unwrap()).unwrap()
    }
}

thread_local! {
    /// How many bytes the rules have looked at on this thread.
    pub(crate) static LOOKED: Cell<usize> = const { Cell::new(0) };
}

/// What a rule may start at, stop at or look past. Every one of them, and every
/// two of them together, is what a line is made of to slow a rule down.
pub(crate) const PARTS: [&str; 54] = [
    "password",
    "api_key",
    "dek",
    "pwd",
    "authorization",
    "Authorization: ",
    "Bearer ",
    "Token ",
    "=",
    ":",
    " = ",
    ": ",
    "=>",
    "\"",
    "'",
    "\\\"",
    "\\",
    "[",
    "{",
    "]",
    "}",
    "<",
    "</password>",
    "<password>",
    ">",
    "--password",
    " -u ",
    " -p",
    "curl",
    "mysql",
    " ",
    "\t",
    ",",
    ";",
    "&",
    "?code=",
    "code=",
    "a=b",
    "a",
    "1a",
    "[REDACTED]",
    "-----BEGIN PRIV<>ATE KEY",
    "-----END PRIV<>ATE KEY",
    "-----",
    "Version: ",
    "eyJ",
    ".",
    "AKIA",
    "gh<>p_",
    "://",
    "@",
    "machine ",
    "login ",
    "|",
];

/// [`PARTS`], alone and in pairs.
pub(crate) fn pairs() -> impl Iterator<Item = String> {
    let firsts = std::iter::once("").chain(PARTS);
    firsts.flat_map(|first| {
        PARTS
            .iter()
            .map(move |second| joined(first) + &joined(second))
    })
}

/// How many bytes the rules look at while `read` runs.
pub(crate) fn looks(read: impl FnOnce()) -> usize {
    LOOKED.set(0);
    read();
    LOOKED.get()
}
