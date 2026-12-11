//! What every writer of a target's markup shares: how text is escaped, how
//! a sigil is broken from what follows it, and the target a link keeps.

use std::fmt::Write as _;

use super::profile::Profile;

/// What follows a sigil so that it starts no mention: a zero-width space,
/// which a reader does not see and no target reads as part of a name.
pub(crate) const BREAK: char = '\u{200B}';

/// The schemes a link keeps its target with: the web and mail. Any other,
/// `javascript:` first among them, is no place a message should lead.
pub(crate) const SCHEMES: [&str; 3] = ["https://", "http://", "mailto:"];

/// The bytes of a URL that could end a link, or start markup, in one of
/// the ways a target writes links: a quote, an angle bracket, a backslash,
/// a caret, a backtick, a brace, a pipe, a parenthesis or a square bracket.
const ENDS_A_LINK: &[u8] = b"\"'<>\\^`{|}()[]";

/// Whether a link to `url` keeps its target: one to the web or mail that
/// the profile does not read as a mention.
pub(crate) fn linkable(url: &str, profile: &Profile) -> bool {
    SCHEMES.iter().any(|scheme| url.starts_with(scheme))
        && !profile
            .mentions
            .iter()
            .any(|prefix| url.starts_with(prefix.as_str()))
}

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

/// `url` with a backslash before each `&` that could start a character
/// reference ([`starts_a_reference`]). A Markdown reader decodes a
/// reference in a link's target and in its text alike, so `?a=1&lt;b`
/// would lead to `?a=1<b`, a place its author did not name. Any other `&`
/// is left as it is, so that a query reads as it was written.
pub(crate) fn unreferenced(url: &str) -> String {
    escaped_before(url, starts_a_reference)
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

/// Whether `after`, what follows an `&`, would make it a character
/// reference: a name, a decimal or a hexadecimal number, then a `;`, of
/// any length. Every reference a Markdown dialect reads is one of these,
/// and so is every one a dialect that hands its `&...;` on to HTML leaves
/// to a browser, which reads a number with as many leading zeros as it is
/// written with. That some of them name none does no harm, as a backslash
/// before an `&` reads as the `&` alone.
pub(crate) fn starts_a_reference(after: &str) -> bool {
    reference_body(after, usize::MAX).is_some_and(|body| !body.is_empty())
}

/// The language a code block's info string names: its first word, where
/// that is made of what a language's name is made of, and nothing
/// otherwise. A name that is anything else could carry markup or a mention
/// into the line that opens the fence.
pub(crate) fn language(info: &str) -> String {
    info.split_whitespace()
        .next()
        .filter(|word| {
            word.chars()
                .all(|character| character.is_ascii_alphanumeric() || "_+-.#".contains(character))
        })
        .unwrap_or_default()
        .to_owned()
}

/// `code` with a zero-width space between every two backticks in a row,
/// so that nothing in it closes the fence or the span around it.
pub(crate) fn unfenced(code: &str) -> String {
    let mut unfenced = String::with_capacity(code.len());
    let mut tick = false;
    for character in code.chars() {
        if tick && character == '`' {
            unfenced.push(BREAK);
        }
        tick = character == '`';
        unfenced.push(character);
    }
    unfenced
}

/// `text` with each of `sigils` followed by a [`BREAK`].
pub(crate) fn neutralised(text: &str, sigils: &[char]) -> String {
    let mut neutral = String::with_capacity(text.len());
    for character in text.chars() {
        neutral.push(character);
        if sigils.contains(&character) {
            neutral.push(BREAK);
        }
    }
    neutral
}

/// `text` with every ASCII punctuation mark but `@` behind a backslash,
/// and each of `sigils` followed by a [`BREAK`].
pub(crate) fn backslashed(text: &str, sigils: &[char]) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_ascii_punctuation() && character != '@' {
            escaped.push('\\');
        }
        escaped.push(character);
        if sigils.contains(&character) {
            escaped.push(BREAK);
        }
    }
    escaped
}

/// `text` with `&`, `<` and `>` written as entities.
pub(crate) fn entities(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// `text` as HTML's text or an attribute's value in double quotes.
pub(crate) fn html(text: &str) -> String {
    entities(text).replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::super::profile::{Escape, Links};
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

    #[test]
    fn an_ampersand_that_could_start_a_reference_is_behind_a_backslash() {
        assert_eq!(
            unreferenced("https://x/?a=1&lt;=2&b=3"),
            "https://x/?a=1\\&lt;=2&b=3"
        );
        assert_eq!(
            unreferenced("https://x/?a&#60;b&#x3C;c&#X3c;d"),
            "https://x/?a\\&#60;b\\&#x3C;c\\&#X3c;d"
        );
        assert_eq!(
            unreferenced("https://x/?a=1&b=2;c&;d&e=f;g&"),
            "https://x/?a=1&b=2;c&;d&e=f;g&"
        );
        assert_eq!(unreferenced("https://x/&amp;"), "https://x/\\&amp;");
        assert_eq!(unreferenced(""), "");
    }

    #[test]
    fn a_reference_of_any_length_could_start_at_an_ampersand() {
        // A browser reads a number with every leading zero it is written
        // with, and a name of any length is looked for, so no length ends
        // what could be one.
        let zeros = format!("#{}60;", "0".repeat(100));
        for (after, could) in [
            ("a;", true),
            ("#;", true),
            ("CounterClockwiseContourIntegrals;", true),
            (zeros.as_str(), true),
            (";", false),
            ("a", false),
            ("a ;", false),
            ("a&b;", false),
            ("é;", false),
        ] {
            assert_eq!(starts_a_reference(after), could, "{after}");
        }
        assert_eq!(reference_body("ab;", 2), None);
        assert_eq!(reference_body("ab;", 3), Some("ab"));
        assert_eq!(reference_body("ab;c;", usize::MAX), Some("ab"));
        // The runs after two `&`s never overlap, so a text of many costs
        // what its length does: a million bytes before their one `;`.
        let many = format!("{}a;", "&a".repeat(500_000));
        let escaped = unreferenced(&many);
        assert_eq!(escaped.len(), many.len().saturating_add(1));
        assert!(escaped.ends_with("\\&aa;"));
    }

    #[test]
    fn only_the_web_and_mail_are_linked_and_never_a_mention() {
        let profile =
            Profile::new(Escape::Neutral, Links::Spelled).mentions("https://chat.example/@");
        for kept in [
            "https://a.example",
            "http://a.example",
            "mailto:a@b.example",
        ] {
            assert!(linkable(kept, &profile), "{kept}");
        }
        for dropped in [
            "javascript:alert(1)",
            "HTTPS://a.example",
            "ftp://a.example",
            "/relative",
            "https://chat.example/@someone",
        ] {
            assert!(!linkable(dropped, &profile), "{dropped}");
        }
        assert!(linkable("https://chat.example/other", &profile));
    }

    #[test]
    fn a_language_is_its_first_word_where_it_is_a_name() {
        assert_eq!(language("rust extra words"), "rust");
        assert_eq!(language("c++"), "c++");
        assert_eq!(language("objective-c_2.0#"), "objective-c_2.0#");
        assert_eq!(language("@everyone"), "");
        assert_eq!(language("a\"b"), "");
        assert_eq!(language(""), "");
    }

    #[test]
    fn two_backticks_in_a_row_are_broken_apart() {
        assert_eq!(unfenced("a```b"), "a`\u{200B}`\u{200B}`b");
        assert_eq!(unfenced("`a`b`"), "`a`b`");
        assert_eq!(unfenced(""), "");
    }

    #[test]
    fn each_writer_escapes_what_its_target_reads() {
        let sigils = ['@', '#'];
        assert_eq!(neutralised("a@b#c", &sigils), "a@\u{200B}b#\u{200B}c");
        assert_eq!(neutralised("a@b", &[]), "a@b");
        assert_eq!(
            backslashed("a*b@c#d é", &sigils),
            "a\\*b@\u{200B}c\\#\u{200B}d é"
        );
        assert_eq!(backslashed("@", &[]), "@");
        assert_eq!(entities("a&b<c>d\""), "a&amp;b&lt;c&gt;d\"");
        assert_eq!(html("a&b<c>d\"e"), "a&amp;b&lt;c&gt;d&quot;e");
    }
}
