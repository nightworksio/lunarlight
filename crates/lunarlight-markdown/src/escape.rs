//! What every writer of Markdown here escapes alike, the chat's and the
//! HTML reader's: the target a link keeps, and an `&` that could start a
//! character reference. And a text written as Markdown that shows it as
//! it is, for a caller that writes Markdown of its own, which needs
//! neither the parser nor the HTML reader.

#[cfg(any(feature = "parse", feature = "html"))]
use std::fmt::Write as _;

/// `text` as Markdown that shows it as it is: a backslash before every
/// ASCII punctuation character, which `CommonMark` reads as the character
/// itself, so no mark, link, list, heading, entity or HTML starts in it
/// ([`CommonMark` 0.31.2, §2.4](https://spec.commonmark.org/0.31.2/#backslash-escapes)).
/// For a name or a title a caller puts into Markdown it writes, such as a
/// template's.
///
/// Spaces and line ends are left as they are, and read as Markdown reads
/// them: a line end within a paragraph is read as a space, and a line
/// indented four spaces or more as code. A text of one line that starts
/// with no spaces reads exactly as it is written.
///
/// ```
/// let name = "*Release* [1.0](https://x.example) <b>#1</b>";
/// assert_eq!(
///     lunarlight_markdown::escaped(name),
///     r"\*Release\* \[1\.0\]\(https\:\/\/x\.example\) \<b\>\#1\<\/b\>"
/// );
/// ```
#[must_use]
pub fn escaped(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_ascii_punctuation() {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

/// The schemes a link keeps its target with: the web and mail. Any other,
/// `javascript:` first among them, is no place a message should lead.
#[cfg(any(feature = "parse", feature = "html"))]
pub(crate) const SCHEMES: [&str; 3] = ["https://", "http://", "mailto:"];

/// The bytes of a URL that could end a link, or start markup, in one of
/// the ways a target writes links: a quote, an angle bracket, a backslash,
/// a caret, a backtick, a brace, a pipe, a parenthesis or a square bracket.
#[cfg(any(feature = "parse", feature = "html"))]
const ENDS_A_LINK: &[u8] = b"\"'<>\\^`{|}()[]";

/// `url` with every byte that could end a link or start markup, and every
/// byte that is not visible ASCII, percent-encoded. An encoding already in
/// it is kept, so a URL that was encoded reads as it did.
#[cfg(any(feature = "parse", feature = "html"))]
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
#[cfg(any(feature = "parse", feature = "html"))]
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
#[cfg(any(feature = "parse", feature = "html"))]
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
    fn every_mark_is_behind_a_backslash_and_nothing_else_is() {
        assert_eq!(escaped(""), "");
        assert_eq!(escaped("plain words é 1"), "plain words é 1");
        let marks: String = (0_u8..128)
            .map(char::from)
            .filter(char::is_ascii_punctuation)
            .collect();
        assert_eq!(marks.len(), 32);
        let expected: String = marks.chars().flat_map(|mark| ['\\', mark]).collect();
        assert_eq!(escaped(&marks), expected);
        assert_eq!(escaped("a\nb\tc"), "a\nb\tc");
        assert_eq!(escaped("＠＃"), "＠＃");
    }

    #[cfg(feature = "parse")]
    #[test]
    fn markdown_reads_what_is_escaped_as_the_text_it_is() {
        use crate::chat::{Escape, Links, Profile};

        let profile = Profile::new(Escape::Neutral, Links::Spelled).sigils(&[]);
        for text in [
            "*a* _b_ **c** ~~d~~ `e`",
            "[f](https://x.example) ![g](h) <https://i.example>",
            "# j",
            "- k",
            "1. l",
            "> m",
            "&amp; &#60; <b>n</b>",
            "o\\p\\",
            "---",
            "===",
            "[q]: https://r.example",
        ] {
            let read = profile.convert(&escaped(text)).unwrap();
            assert_eq!(read.body(), text, "{text:?}");
        }
    }

    #[cfg(any(feature = "parse", feature = "html"))]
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
