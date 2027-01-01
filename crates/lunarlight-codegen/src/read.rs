//! Readers of each language's string literals, written from each
//! language's grammar and not from the writer, so that a test holds what
//! is written to what the language reads. Each refuses what its language
//! would read otherwise than as plain text between the quotes: a quote or
//! a backslash that ends it early, a line break, or what PHP works out in
//! double quotes. A form the writer never uses may be refused too.

use crate::language::Language;

#[cfg(test)]
mod tests;

/// What `written`, a whole literal of `language`, reads as.
pub(crate) fn literal(language: Language, written: &str) -> Option<String> {
    match language {
        Language::Rust => rust(written),
        Language::TypeScript => typescript(written),
        Language::Php => php(written),
        Language::Python => python(written, false),
        Language::Go => go(written),
        Language::Java => java(written),
        Language::Swift => swift(written),
    }
}

/// The text between the quotes of `written`, and the quote.
fn inside<'a>(written: &'a str, quotes: &[char]) -> Option<(char, &'a str)> {
    let mark = written
        .chars()
        .next()
        .filter(|mark| quotes.contains(mark))?;
    let inside = written.strip_prefix(mark)?.strip_suffix(mark)?;
    Some((mark, inside))
}

/// The number `digits` writes in `radix`, if they are all digits of it.
fn number(digits: &str, radix: u32) -> Option<u32> {
    (!digits.is_empty() && digits.chars().all(|digit| digit.is_digit(radix)))
        .then(|| u32::from_str_radix(digits, radix).ok())
        .flatten()
}

/// The next `length` characters of `characters`, if there are as many.
fn fixed(characters: &mut impl Iterator<Item = char>, length: usize) -> Option<String> {
    let taken: String = characters.take(length).collect();
    (taken.chars().count() == length).then_some(taken)
}

/// The characters of `characters` up to a closing `}`, which must be
/// there: an escape `\u{…}` left open is refused.
fn braced(characters: &mut impl Iterator<Item = char>) -> Option<String> {
    let mut taken = String::new();
    for character in characters {
        if character == '}' {
            return Some(taken);
        }
        taken.push(character);
    }
    None
}

/// The Rust Reference's string literal: a bare CR is refused, as are
/// escapes other than its quote, ASCII and Unicode ones.
fn rust(written: &str) -> Option<String> {
    let (_, inside) = inside(written, &['"'])?;
    let mut read = String::new();
    let mut characters = inside.chars();
    while let Some(character) = characters.next() {
        match character {
            '"' | '\r' => return None,
            '\\' => {
                let escape = characters.next()?;
                read.push(match escape {
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    '0' => '\0',
                    '\\' | '\'' | '"' => escape,
                    'x' => {
                        let digits = fixed(&mut characters, 2)?;
                        char::from_u32(number(&digits, 16).filter(|code| *code <= 0x7f)?)?
                    }
                    'u' => {
                        if characters.next()? != '{' {
                            return None;
                        }
                        let digits = braced(&mut characters)?;
                        if digits.len() > 6 {
                            return None;
                        }
                        char::from_u32(number(&digits, 16)?)?
                    }
                    _ => return None,
                });
            }
            _ => read.push(character),
        }
    }
    Some(read)
}

/// ECMAScript 2025's `StringLiteral` (section 12.9.4), in strict mode
/// code: a line feed or carriage return is refused, and so is a legacy
/// octal escape.
fn typescript(written: &str) -> Option<String> {
    let (mark, inside) = inside(written, &['\'', '"'])?;
    let mut read = String::new();
    let mut characters = inside.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\n' | '\r' => return None,
            _ if character == mark => return None,
            '\\' => {
                let escape = characters.next()?;
                match escape {
                    'b' => read.push('\u{8}'),
                    'f' => read.push('\u{c}'),
                    'n' => read.push('\n'),
                    'r' => read.push('\r'),
                    't' => read.push('\t'),
                    'v' => read.push('\u{b}'),
                    '0' if !characters.peek().is_some_and(char::is_ascii_digit) => read.push('\0'),
                    '0'..='9' => return None,
                    'x' => {
                        let digits = fixed(&mut characters, 2)?;
                        read.push(char::from_u32(number(&digits, 16)?)?);
                    }
                    'u' if characters.peek() == Some(&'{') => {
                        characters.next();
                        let digits = braced(&mut characters)?;
                        read.push(char::from_u32(
                            number(&digits, 16).filter(|code| *code <= 0x10_ffff)?,
                        )?);
                    }
                    'u' => {
                        let digits = fixed(&mut characters, 4)?;
                        // A surrogate stands for half a character, which a
                        // Rust text cannot hold; the writer writes none.
                        read.push(char::from_u32(number(&digits, 16)?)?);
                    }
                    // A line continuation.
                    '\n' | '\u{2028}' | '\u{2029}' => {}
                    '\r' => {
                        if characters.peek() == Some(&'\n') {
                            characters.next();
                        }
                    }
                    _ => read.push(escape),
                }
            }
            _ => read.push(character),
        }
    }
    Some(read)
}

/// Python's string literal (the reference's "String and Bytes
/// literals"), not raw: in `raw_lines` the lines of a triple-quoted one
/// may break, otherwise a line break is refused. An escape Python does not
/// know keeps its backslash; `\N{…}` is refused.
pub(crate) fn python(written: &str, raw_lines: bool) -> Option<String> {
    let (mark, inside) = if raw_lines {
        ('"', written.strip_prefix("\"\"\"")?.strip_suffix("\"\"\"")?)
    } else {
        inside(written, &['\'', '"'])?
    };
    let mut read = String::new();
    let mut characters = inside.chars().peekable();
    let mut quotes = 0_u8;
    while let Some(character) = characters.next() {
        quotes = if character == '"' {
            quotes.saturating_add(1)
        } else {
            0
        };
        match character {
            '\n' | '\r' if !raw_lines => return None,
            _ if character == mark && (!raw_lines || quotes >= 3) => return None,
            '\\' => {
                let escape = characters.next()?;
                match escape {
                    '\n' => {}
                    '\\' | '\'' | '"' => read.push(escape),
                    'a' => read.push('\u{7}'),
                    'b' => read.push('\u{8}'),
                    'f' => read.push('\u{c}'),
                    'n' => read.push('\n'),
                    'r' => read.push('\r'),
                    't' => read.push('\t'),
                    'v' => read.push('\u{b}'),
                    '0'..='7' => {
                        let mut digits = escape.to_string();
                        while digits.len() < 3 && characters.peek().is_some_and(|c| c.is_digit(8)) {
                            digits.extend(characters.next());
                        }
                        read.push(char::from_u32(number(&digits, 8)?)?);
                    }
                    'x' | 'u' | 'U' => {
                        let length = match escape {
                            'x' => 2,
                            'u' => 4,
                            _ => 8,
                        };
                        let digits = fixed(&mut characters, length)?;
                        read.push(char::from_u32(number(&digits, 16)?)?);
                    }
                    'N' => return None,
                    _ => {
                        read.push('\\');
                        read.push(escape);
                    }
                }
            }
            _ => read.push(character),
        }
    }
    // A quote at the end would stand against the closing ones.
    (!raw_lines || quotes == 0).then_some(read)
}

/// PHP's single- and double-quoted strings, as the language scanner reads
/// them. A double-quoted one that works anything out (`$name`, `{$…}`,
/// `${…}`) is refused, and so is a character that is no part of UTF-8 on
/// its own.
fn php(written: &str) -> Option<String> {
    let (mark, inside) = inside(written, &['\'', '"'])?;
    let mut read = String::new();
    let mut rest = inside;
    while let Some(character) = rest.chars().next() {
        let next = rest.chars().nth(1);
        // A quote would end the literal, and a backslash last would take
        // the closing quote as its own.
        let ends = character == mark || (character == '\\' && next.is_none());
        // PHP works out `$name`, `{$…}` and `${…}`, and runs what is inside.
        let works_out = mark == '"'
            && match (character, next) {
                ('$', Some(next)) => interpolates(next),
                ('{', Some(next)) => next == '$',
                _ => false,
            };
        if ends || works_out {
            return None;
        }
        let (length, text) = match (mark, character, next) {
            ('\'', '\\', Some(next @ ('\\' | '\''))) => (2, next.to_string()),
            ('"', '\\', Some(next)) => php_escape(rest, next)?,
            _ => (character.len_utf8(), character.to_string()),
        };
        read.push_str(&text);
        rest = rest.get(length..)?;
    }
    Some(read)
}

/// Whether PHP reads a `$` before `next` in double quotes as the start of
/// something it works out: a variable, or `${…}`.
fn interpolates(next: char) -> bool {
    next == '{' || next == '_' || next.is_ascii_alphabetic() || !next.is_ascii()
}

/// How long the escape at the start of `rest` is, whose second character
/// is `next`, and what it stands for. A backslash that starts no escape is
/// itself.
fn php_escape(rest: &str, next: char) -> Option<(usize, String)> {
    let simple = match next {
        'n' => Some('\n'),
        't' => Some('\t'),
        'r' => Some('\r'),
        'v' => Some('\u{b}'),
        'e' => Some('\u{1b}'),
        'f' => Some('\u{c}'),
        '\\' | '$' | '"' => Some(next),
        _ => None,
    };
    if let Some(simple) = simple {
        return Some((2, simple.to_string()));
    }
    let digits = |radix: u32, skip: usize, most: usize| {
        let digits = rest.get(skip..).unwrap_or_default();
        let length = digits
            .chars()
            .take(most)
            .take_while(|digit| digit.is_digit(radix))
            .count();
        let value = u32::from_str_radix(digits.get(..length)?, radix).ok()?;
        Some((skip.checked_add(length)?, value))
    };
    let code = match next {
        '0'..='7' => digits(8, 1, 3),
        'x' => digits(16, 2, 2),
        'u' if rest.get(2..3) == Some("{") => {
            let close = rest.find('}')?;
            let value = u32::from_str_radix(rest.get(3..close)?, 16).ok()?;
            return Some((close.checked_add(1)?, char::from_u32(value)?.to_string()));
        }
        _ => None,
    };
    match code {
        // PHP keeps the last byte of an octal escape that is too large.
        Some((length, value)) => {
            let byte = u8::try_from(value & 0xff).ok()?;
            byte.is_ascii()
                .then(|| (length, char::from(byte).to_string()))
        }
        None => Some((1, "\\".to_owned())),
    }
}

/// The text between the double quotes of `written`, each escape of a letter
/// `\\`, `\"`, `\n`, `\r` and `\t` read, and any other by `other`, which is
/// handed the letter after the backslash and what follows it.
fn escaped(
    written: &str,
    other: fn(char, &mut std::str::Chars<'_>) -> Option<char>,
) -> Option<String> {
    let (_, inside) = inside(written, &['"'])?;
    let mut read = String::new();
    let mut characters = inside.chars();
    while let Some(character) = characters.next() {
        read.push(match character {
            '"' | '\n' | '\r' => return None,
            '\\' => match characters.next()? {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                escape @ ('\\' | '"') => escape,
                escape => other(escape, &mut characters)?,
            },
            _ => character,
        });
    }
    Some(read)
}

/// Go's interpreted string literal (its specification's "String literals").
fn go(written: &str) -> Option<String> {
    escaped(written, |escape, characters| {
        let length = match escape {
            'u' => 4,
            'U' => 8,
            _ => return None,
        };
        char::from_u32(number(&fixed(characters, length)?, 16)?)
    })
}

/// Java's string literal (section 3.10.5 of its specification), once the
/// Unicode escapes are read, which section 3.3 has come first: a `\u` after
/// an even number of backslashes is one, and stands for a unit of UTF-16.
/// `opened` is whether the character before is such a backslash.
fn java(written: &str) -> Option<String> {
    let mut units: Vec<u16> = Vec::new();
    let mut characters = written.chars();
    let mut opened = false;
    while let Some(character) = characters.next() {
        if character == 'u' && opened {
            units.pop();
            let digits = fixed(&mut characters, 4)?;
            units.push(u16::try_from(number(&digits, 16)?).ok()?);
            opened = false;
            continue;
        }
        opened = character == '\\' && !opened;
        units.extend(character.encode_utf16(&mut [0; 2]).iter());
    }
    escaped(&String::from_utf16(&units).ok()?, |_, _| None)
}

/// Swift's string literal of one line (its reference's "String Literals"):
/// `\(` would work out a value, and is refused.
fn swift(written: &str) -> Option<String> {
    escaped(written, |escape, characters| match escape {
        'u' if characters.next()? == '{' => {
            let digits = braced(characters)?;
            if digits.len() > 8 {
                return None;
            }
            char::from_u32(number(&digits, 16)?)
        }
        _ => None,
    })
}
