//! What every writer of a target's markup shares: how text is escaped, how
//! a sigil is broken from what follows it, and the target a link keeps.

use super::mention::mentions;
use super::profile::Profile;
use crate::escape::{SCHEMES, escaped_before, reference_body};

/// What follows a sigil so that it starts no mention: a zero-width space,
/// which a reader does not see and no target reads as part of a name.
pub(crate) const BREAK: char = '\u{200B}';

/// Whether a link to `url` keeps its target: one to the web or mail that
/// the profile does not read as a mention, however the target is spelled.
pub(crate) fn linkable(url: &str, profile: &Profile) -> bool {
    SCHEMES.iter().any(|scheme| url.starts_with(scheme)) && !mentions(url, profile.mentions)
}

/// `url` with a backslash before each `&` that could start a character
/// reference ([`starts_a_reference`]). A Markdown reader decodes a
/// reference in a link's target and in its text alike, so `?a=1&lt;b`
/// would lead to `?a=1<b`, a place its author did not name. Any other `&`
/// is left as it is, so that a query reads as it was written.
pub(crate) fn unreferenced(url: &str) -> String {
    escaped_before(url, starts_a_reference)
}

/// Whether `after`, what follows an `&`, would make it a character
/// reference: a name, a decimal or a hexadecimal number, then a `;`, of
/// any length. Every reference a Markdown dialect reads is one of these,
/// and so is every one a dialect that hands its `&...;` on to HTML leaves
/// to a browser, which reads a number with as many leading zeros as it is
/// written with. That some of them name none does no harm, as a backslash
/// before an `&` reads as the `&` alone.
///
/// It is public as the one rule a reader of what a profile wrote shares
/// with the writers, such as a test's judge of whether a message is inert.
///
/// ```
/// use lunarlight_markdown::chat::starts_a_reference;
///
/// assert!(starts_a_reference("lt;b"));
/// assert!(starts_a_reference("#0060;"));
/// assert!(!starts_a_reference("b"));
/// assert!(!starts_a_reference(";"));
/// ```
#[must_use]
pub fn starts_a_reference(after: &str) -> bool {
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

/// `text` with a backslash before each mark a Markdown dialect could read
/// as emphasis or struck text: every `*` and `~`, which it reads as one
/// inside a word too, and each run of `_` that does not stand between two
/// letters or digits, which is the one place it reads none.
pub(crate) fn unmarked(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    let mut before = None;
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '*' | '~' => escaped.push('\\'),
            '_' => {
                let mut run = 1_usize;
                while characters.next_if_eq(&'_').is_some() {
                    run = run.saturating_add(1);
                }
                let inside = before.as_ref().is_some_and(char::is_ascii_alphanumeric)
                    && characters.peek().is_some_and(char::is_ascii_alphanumeric);
                let mark = if inside { "_" } else { "\\_" };
                escaped.push_str(&mark.repeat(run));
                continue;
            }
            _ => {}
        }
        escaped.push(character);
        before = Some(character);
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
            Profile::new(Escape::Neutral, Links::Spelled).mentions(&["https://chat.example/@"]);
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
            "https://CHAT.example/@someone",
        ] {
            assert!(!linkable(dropped, &profile), "{dropped}");
        }
        assert!(linkable("https://chat.example/other", &profile));
    }

    #[test]
    fn only_what_could_be_read_as_a_mark_is_escaped() {
        assert_eq!(
            unmarked("https://example.org/a_b.c?d=1"),
            "https://example.org/a_b.c?d=1"
        );
        assert_eq!(unmarked("a*b~c"), "a\\*b\\~c");
        // A run of `_` between two letters or digits is no mark; one at
        // either edge of a word, or beside punctuation, could be.
        assert_eq!(unmarked("a__1"), "a__1");
        assert_eq!(unmarked("_a_"), "\\_a\\_");
        assert_eq!(unmarked("/__a"), "/\\_\\_a");
        assert_eq!(unmarked("a__/"), "a\\_\\_/");
        assert_eq!(unmarked("a_b_"), "a_b\\_");
        assert_eq!(unmarked("\\&lt;"), "\\&lt;");
        assert_eq!(unmarked(""), "");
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
