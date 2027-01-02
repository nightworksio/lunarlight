//! String literals that say exactly the text they are given.

use crate::escape::{hidden, spell};
use crate::language::Language;

#[cfg(test)]
mod tests;

/// A quote a string literal may be written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Quote {
    /// `'`.
    Single,
    /// `"`, which every language here has.
    #[default]
    Double,
}

impl Quote {
    /// The character itself.
    const fn mark(self) -> char {
        match self {
            Self::Single => '\'',
            Self::Double => '"',
        }
    }
}

/// How a literal is written where the language leaves a choice.
///
/// By default in double quotes, with every character that needs no escape
/// written as itself, as Prettier, Black and rustfmt leave a literal.
///
/// ```
/// use lunarlight_codegen::{Language, Quote, Style};
///
/// let style = Style::default().prefer(Quote::Single).ascii(true);
/// assert_eq!(Language::TypeScript.literal("café", style), r"'caf\xe9'");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Style {
    /// The quote to write where the text gives no reason for the other.
    quote: Quote,
    /// Whether every character beyond ASCII is written as an escape.
    ascii: bool,
}

impl Style {
    /// This style, preferring `quote`. Rust, Go, Java and Swift have one
    /// quote for a string, and write it whatever is preferred.
    #[must_use]
    pub const fn prefer(self, quote: Quote) -> Self {
        Self { quote, ..self }
    }

    /// This style, writing every character beyond ASCII as an escape where
    /// `ascii` is true, for a file that must be ASCII.
    #[must_use]
    pub const fn ascii(self, ascii: bool) -> Self {
        Self { ascii, ..self }
    }
}

impl Language {
    /// `text` as a string literal of this language, quotes included, which
    /// the language reads back as exactly `text` and as nothing else.
    ///
    /// - The backslash and the quote are escaped, and so is `$` in PHP's
    ///   double quotes, so that nothing in the text is worked out as a
    ///   variable (`$name`, `{$…}`, `${…}`). No literal is written in a
    ///   form that works anything out (a template literal, an f-string, a
    ///   heredoc), so `${`, `#{` and `{` are text like any other.
    /// - Every control character, every character that shows as nothing or
    ///   ends a line without being a line feed (the bidirectional controls
    ///   of a "Trojan Source" attack, `U+2028` and `U+2029` among them),
    ///   and every space that is not `U+0020` is written as an escape, so
    ///   the literal is one line that shows what it holds, and no lint
    ///   refuses it. With [`Style::ascii`], so is every character beyond
    ///   ASCII; without, each such character is itself.
    /// - The quote is the preferred one unless the other needs fewer
    ///   escapes (PHP's double quotes count each `$` too), as Prettier and
    ///   Black choose. PHP's single quotes have no escape but `\\` and
    ///   `\'`, so a text with a character that needs any other is written
    ///   in double quotes; Rust, Go, Java and Swift have only double quotes.
    ///
    /// The escapes are `\n`, `\r`, `\t` and the character's code point, as
    /// each language spells it: `\u{1b}` in Rust, PHP and Swift, `\x1b`,
    /// `\u2028` and `\u{1f600}` in TypeScript, `\x1b`, `\u2028` and
    /// `\U0001f600` in Python, `\U0000001b` in Go, and in Java the units of
    /// its UTF-16, `\u001b` and `\ud83d\ude00`.
    ///
    /// Each follows its language's grammar of a string literal. The escapes
    /// of ci, markdown, xml, yaml, TOML and shown look alike and each
    /// follows the definition of its own reader, so none is shared with
    /// another.
    ///
    /// ```
    /// use lunarlight_codegen::{Language, Style};
    ///
    /// let text = "Say \"${name}\"\u{202e}\n";
    /// let style = Style::default();
    /// assert_eq!(Language::Rust.literal(text, style), r#""Say \"${name}\"\u{202e}\n""#);
    /// assert_eq!(Language::Php.literal(text, style), r#""Say \"\${name}\"\u{202e}\n""#);
    /// assert_eq!(Language::TypeScript.literal(text, style), r#"'Say "${name}"\u202e\n'"#);
    /// assert_eq!(Language::Python.literal(text, style), r#"'Say "${name}"\u202e\n'"#);
    /// ```
    #[must_use]
    pub fn literal(self, text: &str, style: Style) -> String {
        let quote = self.quote(text, style);
        let mark = quote.mark();
        let mut written = String::with_capacity(text.len().saturating_add(2));
        written.push(mark);
        for character in text.chars() {
            match character {
                '\\' => written.push_str("\\\\"),
                _ if character == mark => {
                    written.push('\\');
                    written.push(mark);
                }
                // In PHP's single quotes `\$` is two characters, and `$`
                // is worked out by nothing.
                '$' if self == Self::Php && quote == Quote::Double => written.push_str("\\$"),
                _ if hidden(character, style.ascii) => spell(self, character, &mut written),
                _ => written.push(character),
            }
        }
        written.push(mark);
        written
    }

    /// The quote `text` is written in: the one that needs fewer escapes,
    /// and the preferred one where both need as many.
    fn quote(self, text: &str, style: Style) -> Quote {
        let count = |wanted: char| {
            text.chars()
                .filter(|&character| character == wanted)
                .count()
        };
        let (single, double) = match self {
            Self::Rust | Self::Go | Self::Java | Self::Swift => return Quote::Double,
            Self::Php if text.chars().any(|character| hidden(character, style.ascii)) => {
                return Quote::Double;
            }
            Self::Php => (count('\''), count('"').saturating_add(count('$'))),
            Self::TypeScript | Self::Python => (count('\''), count('"')),
        };
        match style.quote {
            Quote::Single if double < single => Quote::Double,
            Quote::Double if single < double => Quote::Single,
            preferred => preferred,
        }
    }
}
