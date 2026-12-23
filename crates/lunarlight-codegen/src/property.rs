//! A property's name, as TypeScript and JavaScript write one.

use crate::language::Language;
use crate::literal::Style;
use crate::reserved::Place;

/// `name` as the name of a property of TypeScript or JavaScript, where an
/// object, an interface, a type or a class names a member: bare where the
/// name is one both read as itself, and otherwise as a string literal in
/// `style`, which is the same name.
///
/// - A name of ASCII letters, digits, `_` and `$` that no digit starts is
///   written bare. A word the language keeps is too: a property may be
///   named by any `IdentifierName`, so `class`, `default` and `new` are
///   names here.
/// - A name beyond ASCII is quoted, though the grammar would read many
///   bare. Which letters it reads depends on the version of Unicode a
///   compiler was built with, and it reads a zero-width joiner in a name,
///   which nobody sees.
/// - A name of digits is quoted. Bare it is a number, and a number names
///   the property its value is spelled as: `1.0` is `1`, `0x10` is `16`,
///   and `9007199254740993` is the number beside it.
/// - `__proto__`, `constructor` and `prototype` are written as a computed
///   name, `["__proto__"]`. In an object literal `__proto__: v` sets the
///   prototype and makes no property, quoted or not (ECMAScript, Annex
///   B.3.1), and in a class `constructor` is the constructor either way;
///   between brackets each is the name alone. A class has no static
///   member called `prototype`, however it is written.
///
/// ```
/// use lunarlight_codegen::{Style, property};
///
/// let style = Style::default();
/// assert_eq!(property("userId", style), "userId");
/// assert_eq!(property("class", style), "class");
/// assert_eq!(property("user-id", style), "\"user-id\"");
/// assert_eq!(property("1", style), "\"1\"");
/// assert_eq!(property("__proto__", style), "[\"__proto__\"]");
/// ```
#[must_use]
pub fn property(name: &str, style: Style) -> String {
    let quoted = Language::TypeScript.literal(name, style);
    if Language::TypeScript.is_reserved(name, Place::Member) {
        format!("[{quoted}]")
    } else if bare(name) {
        name.to_owned()
    } else {
        quoted
    }
}

/// Whether `name` is written bare: ASCII letters, digits, `_` and `$`, of
/// which the first is no digit.
fn bare(name: &str) -> bool {
    let mark = |one: char| one == '_' || one == '$';
    let mut characters = name.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || mark(first))
        && characters.all(|next| next.is_ascii_alphanumeric() || mark(next))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::literal::Quote;

    /// `name` as a property's name in the style nothing else is asked of.
    fn named(name: &str) -> String {
        property(name, Style::default())
    }

    #[test]
    fn a_name_of_letters_digits_and_marks_is_bare() {
        for name in [
            "a",
            "A",
            "z",
            "Z",
            "_",
            "$",
            "userId",
            "user_id",
            "$ref",
            "_id",
            "a1",
            "a_",
            "a$",
            "A0z9_$",
            "__proto",
            "__proto__x",
            "proto__",
            "Constructor",
            "__PROTO__",
            "prototypes",
        ] {
            assert_eq!(named(name), name);
        }
    }

    #[test]
    fn a_word_the_language_keeps_is_a_name_here() {
        for word in Language::TypeScript.reserved(Place::Variable) {
            assert_eq!(named(word), word);
        }
        for word in [
            "class", "default", "delete", "new", "null", "true", "in", "typeof",
        ] {
            assert_eq!(named(word), word);
        }
    }

    #[test]
    fn a_name_a_digit_starts_is_quoted() {
        for name in [
            "0",
            "1",
            "9",
            "10",
            "01",
            "1.0",
            "1.5",
            "1e3",
            "0x10",
            "1_000",
            "9007199254740993",
            "1a",
            "9z",
        ] {
            assert_eq!(named(name), format!("\"{name}\""));
        }
        assert_eq!(named("-1"), "\"-1\"");
        // A line that ends is no end of a name.
        assert_eq!(named("a\n"), "\"a\\n\"");
        assert_eq!(named("\na"), "\"\\na\"");
    }

    #[test]
    fn a_name_of_anything_else_is_quoted() {
        for name in [
            "",
            " ",
            "user-id",
            "user.name",
            "a b",
            "a-",
            "-a",
            "a.b",
            "a:b",
            "a/b",
            "@a",
            "a@",
            "#a",
            "a#",
            "a/",
            "a:",
            "a[",
            "a`",
            "a{",
            "a{}",
            "a~",
            "[a]",
            "a+b",
            "a!",
            "a?",
        ] {
            assert_eq!(named(name), format!("\"{name}\""));
        }
        // The characters beside the letters, the digits, `_` and `$` in ASCII.
        for mark in ['@', '[', '`', '{', '/', ':', '#', '%', '^'] {
            assert_eq!(named(&format!("a{mark}")), format!("\"a{mark}\""));
            assert_eq!(named(&format!("{mark}a")), format!("\"{mark}a\""));
        }
    }

    #[test]
    fn a_name_beyond_ascii_is_quoted() {
        assert_eq!(named("größe"), "\"größe\"");
        assert_eq!(named("é"), "\"é\"");
        assert_eq!(named("aé"), "\"aé\"");
        assert_eq!(named("名前"), "\"名前\"");
        assert_eq!(named("a\u{200d}b"), "\"a\\u200db\"");
        assert_eq!(named("\u{202e}a"), "\"\\u202ea\"");
        assert_eq!(named("a١"), "\"a١\"");
        assert_eq!(named("١"), "\"١\"");
    }

    #[test]
    fn a_name_ecmascript_gives_a_meaning_is_computed() {
        assert_eq!(named("__proto__"), "[\"__proto__\"]");
        assert_eq!(named("constructor"), "[\"constructor\"]");
        assert_eq!(named("prototype"), "[\"prototype\"]");
        let single = Style::default().prefer(Quote::Single);
        assert_eq!(property("__proto__", single), "['__proto__']");
        for word in Language::TypeScript.reserved(Place::Member) {
            assert_eq!(named(word), format!("[\"{word}\"]"));
        }
    }

    #[test]
    fn a_quoted_name_is_a_literal_in_the_style() {
        let single = Style::default().prefer(Quote::Single);
        assert_eq!(property("user-id", single), "'user-id'");
        assert_eq!(property("userId", single), "userId");
        assert_eq!(named("a\"b"), "'a\"b'");
        assert_eq!(named("a\\b\n"), "\"a\\\\b\\n\"");
        let ascii = Style::default().ascii(true);
        assert_eq!(property("café", ascii), "\"caf\\xe9\"");
        assert_eq!(property("cafe", ascii), "cafe");
    }
}
