//! The plain values a name like a credential's may hold and still hold
//! no credential.
//!
//! A name is read as a credential's by its words, and a word says what a
//! value is about, not what it is. `max_tokens: u32` is about tokens and
//! is a count of them, which a log may show. So a value of a type too
//! plain to be a credential passes, where its name says so too:
//!
//! - A `bool`, alone or in an `Option`, is one bit, and passes under any
//!   name: no credential is a bit.
//! - A number up to 64 bits, alone or in an `Option`, passes where each run
//!   of a credential's words in the name is plural, `tokens`, or is
//!   followed by a word of [`MEASURES`], `token_count` and `key_len`: the
//!   name then counts or measures credentials. Under any other such name,
//!   `token`, `secret` or `pin_token`, a number may be the credential
//!   itself, as a PIN or a one-time code is.
//! - A number of 128 bits holds a key, and passes under no such name.
//!
//! Every other type stays refused: bytes in an array, a slice or a vector
//! are a key as often as not, and a type this cannot read whole, such as
//! a path to `u32` or a tuple, is refused because it cannot tell.

use proc_macro2::TokenTree;

use super::{CREDENTIALS, about, is_ident, is_punct, listed, words};

/// The words that, straight after a credential's words in a name, say the
/// name counts or measures credentials rather than holds one.
const MEASURES: &[&str] = &[
    "count", "counts", "len", "length", "size", "bytes", "chars", "bits", "limit", "max", "min",
    "ttl", "age", "budget", "quota",
];

/// The numbers a credential does not fit in: 128 bits is a key's length.
const NUMBERS: &[&str] = &[
    "u8", "u16", "u32", "u64", "usize", "i8", "i16", "i32", "i64", "isize", "f32", "f64",
];

/// Each run of the words of `name` that names a credential, as whether
/// the name counts or measures what it names: the run is plural, or a word
/// of [`MEASURES`] follows it.
pub(super) fn credentials(name: &str) -> Vec<bool> {
    let words = words(name.trim_start_matches("r#"));
    let about = about(CREDENTIALS);
    let mut runs = Vec::new();
    for entry in listed(CREDENTIALS) {
        for at in 0..words.len() {
            let end = at.saturating_add(entry.len());
            let run = words.get(at..end);
            let named =
                run.is_some_and(|run| run.iter().map(String::as_str).eq(entry.iter().copied()));
            let after = words.get(end).map(String::as_str);
            // A word that says what a credential is called ends no run.
            if named && !after.is_some_and(|after| about.contains(&after)) {
                let plural = entry.last().is_some_and(|last| last.ends_with('s'));
                runs.push(plural || after.is_some_and(|after| MEASURES.contains(&after)));
            }
        }
    }
    runs
}

/// Whether a field or a variant named `name`, which names a credential,
/// holds no credential, as the type `kept` it holds says with its name. A
/// `Type` is what a schema says of a value, and holds none.
pub(super) fn holds_none(name: &str, kept: &[TokenTree]) -> bool {
    match plain(kept).as_deref() {
        Some("bool" | "Type") => true,
        Some(number) => NUMBERS.contains(&number) && credentials(name).iter().all(|counts| *counts),
        None => false,
    }
}

/// The type `kept` is, where it is one word alone, in an `Option` or in a
/// `Box`.
fn plain(kept: &[TokenTree]) -> Option<String> {
    let inner = match kept {
        [one] => one,
        [option, open, one, close]
            if (is_ident(Some(option), "Option") || is_ident(Some(option), "Box"))
                && is_punct(Some(open), '<')
                && is_punct(Some(close), '>') =>
        {
            one
        }
        _ => return None,
    };
    match inner {
        TokenTree::Ident(ident) => Some(ident.to_string()),
        _ => None,
    }
}
