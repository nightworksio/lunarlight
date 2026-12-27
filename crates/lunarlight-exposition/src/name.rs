//! The names of metrics and labels, as every reader takes them.

/// `text` as a metric's name that every reader takes: each character but an
/// ASCII letter, a digit, `_` and `:` written as `_`, and a `_` before a
/// digit that begins it.
///
/// ```
/// use lunarlight_exposition::name;
///
/// assert_eq!(name::metric("http.server.duration"), "http_server_duration");
/// assert_eq!(name::metric("3xx"), "_3xx");
/// ```
#[must_use]
pub fn metric(text: &str) -> String {
    underscored(text, |character| character == ':')
}

/// `text` as a label's name that every reader takes: each character but an
/// ASCII letter, a digit and `_` written as `_`, and a `_` before a digit
/// that begins it.
#[must_use]
pub fn label(text: &str) -> String {
    underscored(text, |_| false)
}

/// Whether `text` is a metric's name every reader takes without quotes: a
/// letter, `_` or `:`, and then letters, digits, `_` and `:`.
#[must_use]
pub fn is_metric(text: &str) -> bool {
    text.starts_with(|first| begins(first) || first == ':')
        && text
            .chars()
            .all(|character| goes_on(character) || character == ':')
}

/// Whether `text` is a label's name every reader takes without quotes: a
/// letter or `_`, and then letters, digits and `_`.
#[must_use]
pub fn is_label(text: &str) -> bool {
    text.starts_with(begins) && text.chars().all(goes_on)
}

/// Whether `character` begins a name.
const fn begins(character: char) -> bool {
    character.is_ascii_alphabetic() || character == '_'
}

/// Whether `character` stands in a name after its first.
const fn goes_on(character: char) -> bool {
    begins(character) || character.is_ascii_digit()
}

/// `text`, each character neither [`goes_on`] nor `besides` takes written as
/// `_`, with a `_` before a digit that begins it.
fn underscored(text: &str, besides: impl Fn(char) -> bool) -> String {
    let mut out = String::with_capacity(text.len());
    if text.starts_with(|first: char| first.is_ascii_digit()) {
        out.push('_');
    }
    out.extend(text.chars().map(|character| {
        if goes_on(character) || besides(character) {
            character
        } else {
            '_'
        }
    }));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_written_as_every_reader_takes_it() {
        assert_eq!(metric("a.b:c-é"), "a_b:c__");
        assert_eq!(metric("9a"), "_9a");
        assert_eq!(metric(""), "");
        assert_eq!(label("a.b:c"), "a_b_c");
        assert_eq!(label("0"), "_0");
        assert_eq!(label("_A1"), "_A1");
    }

    #[test]
    fn a_name_is_told_from_one_that_needs_quotes() {
        for name in ["a", "_", ":", "a:b_9", "Z"] {
            assert!(is_metric(name), "{name}");
        }
        for name in ["", "9a", "a.b", "é", "a b"] {
            assert!(!is_metric(name), "{name}");
        }
        for name in ["a", "_9", "le"] {
            assert!(is_label(name), "{name}");
        }
        for name in ["", ":", "a:b", "9", "a.b"] {
            assert!(!is_label(name), "{name}");
        }
    }
}
