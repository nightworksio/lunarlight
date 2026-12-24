//! What the tests of both derives read a source, a fault and an `impl`
//! by.
//!
//! Outside a compiler, `proc-macro2` keeps where each token of a text it
//! read stands, so a test reads the very text a fault points at.

use proc_macro2::TokenStream;

/// `source` as the tokens a derive is handed.
pub(crate) fn tokens(source: &str) -> TokenStream {
    source.parse().expect("the source is tokens")
}

/// Each fault of `fault`, in order: what it says, and the text it points
/// at.
pub(crate) fn faults(fault: syn::Error) -> Vec<(String, String)> {
    fault
        .into_iter()
        .map(|one| {
            let at = one.span().source_text().unwrap_or_default();
            (one.to_string(), at)
        })
        .collect()
}

/// `written` with no white space, so that two runs of the same tokens are
/// the same text however each was spaced.
pub(crate) fn flat(written: &TokenStream) -> String {
    written.to_string().split_whitespace().collect()
}

/// What `read` was refused with, each fault as [`faults`] says it, or
/// nothing where it was not refused.
pub(crate) fn refusal<T>(read: syn::Result<T>) -> Vec<(String, String)> {
    read.err().map(faults).unwrap_or_default()
}

/// One fault that says `says` and points at the text `at`.
pub(crate) fn one(says: &str, at: &str) -> Vec<(String, String)> {
    vec![(says.to_owned(), at.to_owned())]
}
