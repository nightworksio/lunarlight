//! Whether a text is written as hexadecimal digits in lower case.

/// Whether every character of `text` is a hexadecimal digit in lower case,
/// as a digest's and a commit's names are written and W3C Trace Context
/// writes a `traceparent`'s fields: where a value has one spelling, a digit
/// in upper case is another value's, or none. An empty text is, as it holds
/// no other; a caller that wants a length asks for it beside.
#[must_use]
pub fn is_lower_hex(text: &str) -> bool {
    text.bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[cfg(test)]
mod tests;
