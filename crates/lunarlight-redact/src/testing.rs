//! What the tests of more than one module share.

use std::cell::Cell;

use lunarlight_secret::Secret;

use crate::{Builder, Redactor};

/// `text` without its seams.
///
/// A test needs text with the shape of a credential, and a scanner that never
/// runs the test reads one as real. So it is written with a `<>` in it, as in
/// the vectors, and put together here.
pub(crate) fn joined(text: &str) -> String {
    text.replace("<>", "")
}

/// What each marker `redactor` writes in `text` stands for, as texts.
pub(crate) fn taken(redactor: &Redactor, text: &str) -> Vec<String> {
    let taken = redactor.taken(text).into_iter();
    taken.map(|secret| secret.expose().clone()).collect()
}

/// Known values without names.
pub(crate) fn known(values: &[&str]) -> Vec<Secret<String>> {
    values.iter().copied().map(Secret::new).collect()
}

/// A redactor that names the known `values`, each a name and what it names.
pub(crate) fn named(values: &[(&str, &str)]) -> Builder {
    let known = values
        .iter()
        .map(|&(name, value)| Secret::named(name, value))
        .collect();
    Redactor::builder().named_known(true).known(known)
}

thread_local! {
    /// How many bytes the rules have looked at on this thread.
    pub(crate) static LOOKED: Cell<usize> = const { Cell::new(0) };
}

/// What a rule may start at, stop at or look past. Every one of them, and every
/// two of them together, is what a line is made of to slow a rule down.
pub(crate) const PARTS: [&str; 73] = [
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
    "sk-",
    "sk-ant-ab01-",
    "SG.",
    "cfoat_",
    "NL91 ",
    "0",
    "/",
    "\\/",
    "%2F",
    "%3D",
    "\\u003d",
    "hooks.sl<>ack.com/services/",
    "disc<>ord.com/api/webhooks/1/",
    "/bot1:",
    "/key/",
    "password: !a ",
    "password=$(a <<b ",
    "password=`a ",
    "password: '''a",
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
