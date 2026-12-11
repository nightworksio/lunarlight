//! What every writer of Markdown here escapes alike, the chat's and the
//! HTML reader's: the target a link keeps, and an `&` that could start a
//! character reference.

use std::fmt::Write as _;

/// The schemes a link keeps its target with: the web and mail. Any other,
/// `javascript:` first among them, is no place a message should lead.
pub(crate) const SCHEMES: [&str; 3] = ["https://", "http://", "mailto:"];

/// The bytes of a URL that could end a link, or start markup, in one of
/// the ways a target writes links: a quote, an angle bracket, a backslash,
/// a caret, a backtick, a brace, a pipe, a parenthesis or a square bracket.
const ENDS_A_LINK: &[u8] = b"\"'<>\\^`{|}()[]";

/// `url` with every byte that could end a link or start markup, and every
/// byte that is not visible ASCII, percent-encoded. An encoding already in
/// it is kept, so a URL that was encoded reads as it did.
pub(crate) fn safe_url(url: &str) -> String {
    url.bytes()
        .fold(String::with_capacity(url.len()), |mut safe, byte| {
            if byte.is_ascii_graphic() && !ENDS_A_LINK.contains(&byte) {
                safe.push(char::from(byte));
            } else {
                let _ = write!(safe, "%{byte:02X}");
            }
            safe
        })
}

/// `text` with a backslash before each `&` that `starts` says begins a
/// reference, given what follows the `&`.
pub(crate) fn escaped_before(text: &str, starts: fn(&str) -> bool) -> String {
    let mut escaped = String::with_capacity(text.len());
    for (at, character) in text.char_indices() {
        let after = text.get(at..).and_then(|rest| rest.strip_prefix('&'));
        if after.is_some_and(starts) {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

/// The letters, digits and `#` that follow an `&`, among the first `most`
/// bytes of `after`, where a `;` ends them: what a character reference is
/// written with before its `;`, or nothing where no `;` ends them. A run
/// ends at the next `&`, so the runs of a text's `&`s never overlap, and
/// looking for each of them reads the text once.
pub(crate) fn reference_body(after: &str, most: usize) -> Option<&str> {
    let end = after
        .bytes()
        .take(most)
        .position(|byte| !(byte.is_ascii_alphanumeric() || byte == b'#'))?;
    after
        .as_bytes()
        .get(end)
        .filter(|byte| **byte == b';')
        .and_then(|_| after.get(..end))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_keeps_what_a_url_writes_and_escapes_what_ends_markup() {
        assert_eq!(
            safe_url("https://example.org/a?b=c#d%20"),
            "https://example.org/a?b=c#d%20"
        );
        assert_eq!(safe_url("https://x/(a) [b]"), "https://x/%28a%29%20%5Bb%5D");
        assert_eq!(
            safe_url("https://x/é\"'<>\\^`{|}\n"),
            "https://x/%C3%A9%22%27%3C%3E%5C%5E%60%7B%7C%7D%0A"
        );
        assert_eq!(safe_url("~!*_@$&+,;=:/?#-."), "~!*_@$&+,;=:/?#-.");
    }
}
