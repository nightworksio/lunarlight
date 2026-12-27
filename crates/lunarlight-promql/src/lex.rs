//! A query cut into its words, signs, numbers and texts, as Prometheus'
//! lexer cuts one.

use lunarlight_unicode::{is_alphabetic, is_mark, is_numeric};

use crate::error::Kind;
use crate::word;

/// The words that mean something of their own, in lower case. A query may
/// write one in any case, and most of them name a metric where one is
/// looked for.
pub(crate) const WORDS: [&str; 40] = [
    "and",
    "or",
    "unless",
    "atan2",
    "bitand",
    "bitor",
    "bitxor",
    "sum",
    "avg",
    "count",
    "min",
    "max",
    "group",
    "stddev",
    "stdvar",
    "topk",
    "bottomk",
    "count_values",
    "quantile",
    "limitk",
    "limit_ratio",
    "offset",
    "smoothed",
    "anchored",
    "by",
    "without",
    "on",
    "ignoring",
    "group_left",
    "group_right",
    "bool",
    "start",
    "end",
    "step",
    "range",
    "max_of",
    "min_of",
    "fill",
    "fill_left",
    "fill_right",
];

/// The words that name no metric: they stand between two operands alone.
pub(crate) const NO_METRIC: [&str; 6] = [
    "bool",
    "on",
    "ignoring",
    "group_left",
    "group_right",
    "atan2",
];

/// The words an expression in the brackets of a range is written with.
const OF_LENGTHS: [&str; 4] = ["step", "range", "max_of", "min_of"];

/// The signs outside braces, a longer one before those it starts with.
const SIGNS: [&str; 23] = [
    "==", "!=", "<=", ">=", "</", ">/", "<", ">", "=", "+", "-", "*", "/", "%", "^", "(", ")", "{",
    "[", "]", "@", ",", ":",
];

/// The signs inside braces.
const INSIDE: [&str; 6] = ["=~", "!~", "!=", "=", ",", "}"];

/// What a token is.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Token {
    /// A name that is none of [`WORDS`].
    Name(String),
    /// One of [`WORDS`].
    Word(&'static str),
    /// One of [`SIGNS`] or [`INSIDE`].
    Sign(&'static str),
    /// A number.
    Number(f64),
    /// A length of time, in milliseconds.
    Length(i64),
    /// What stands between quotes, its escapes read.
    Text(String),
    /// The end of the query.
    End,
}

/// A token and where it is.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Placed {
    /// What it is.
    pub(crate) what: Token,
    /// The byte it starts at.
    pub(crate) at: usize,
    /// The byte after it.
    pub(crate) end: usize,
}

/// What is wrong, and the byte it is at.
pub(crate) type Fault = (Kind, usize);

/// Whether a name may start with `character`.
fn starts_name(character: char) -> bool {
    if character.is_ascii() {
        return character.is_ascii_alphabetic() || character == '_';
    }
    // Go's letters: what is alphabetic but the marks and the numbers.
    is_alphabetic(character) && !is_mark(character) && !is_numeric(character)
}

/// Whether a name may go on with `character`.
fn goes_on(character: char) -> bool {
    starts_name(character) || character.is_ascii_digit() || character == '.'
}

/// What parts two tokens and is none.
const SPACES: [char; 4] = [' ', '\t', '\n', '\r'];

/// What a comment goes on to.
const LINE_ENDS: [char; 2] = ['\n', '\r'];

/// Every token of `query`, and [`Token::End`] after the last.
pub(crate) fn lex(query: &str) -> Result<Vec<Placed>, Fault> {
    let mut lexer = Lexer {
        query,
        at: 0,
        braces: false,
        brackets: false,
    };
    let mut tokens = Vec::new();
    // Each but the last is a byte long at least.
    for _ in 0..=query.len() {
        lexer.space();
        let at = lexer.at;
        let token = lexer.token()?;
        let ended = token == Token::End;
        tokens.push(Placed {
            what: token,
            at,
            end: lexer.at,
        });
        if ended {
            break;
        }
    }
    Ok(tokens)
}

/// A query being cut.
struct Lexer<'q> {
    query: &'q str,
    /// The byte that is read next.
    at: usize,
    /// Whether it is inside braces, where every word is a label's name.
    braces: bool,
    /// Whether it is inside brackets, where a length of time is written.
    brackets: bool,
}

impl<'q> Lexer<'q> {
    /// What is not read yet.
    fn left(&self) -> &'q str {
        self.query.get(self.at..).unwrap_or_default()
    }

    /// The characters `taken` takes, gone past.
    fn take(&mut self, taken: impl Fn(char) -> bool) -> &'q str {
        let left = self.left();
        let length = left
            .find(|character: char| !taken(character))
            .unwrap_or(left.len());
        self.at = self.at.saturating_add(length);
        left.get(..length).unwrap_or_default()
    }

    /// Goes past white space and comments.
    fn space(&mut self) {
        let mut left = self.left().trim_start_matches(SPACES);
        while let Some(comment) = left.strip_prefix('#') {
            let line = comment.trim_start_matches(|character| !LINE_ENDS.contains(&character));
            left = line.trim_start_matches(SPACES);
        }
        self.at = self.query.len().saturating_sub(left.len());
    }

    /// The next token, white space before it gone past.
    fn token(&mut self) -> Result<Token, Fault> {
        let at = self.at;
        let mut coming = self.left().chars();
        let Some(first) = coming.next() else {
            return if self.braces {
                Err((Kind::Syntax, at))
            } else {
                Ok(Token::End)
            };
        };
        if matches!(first, '"' | '\'' | '`') {
            return self.text(first);
        }
        if self.braces {
            if starts_name(first) {
                return Ok(Token::Name(self.take(goes_on).to_owned()));
            }
            return self.sign(&INSIDE);
        }
        let digit = |character: Option<char>| character.is_some_and(|it| it.is_ascii_digit());
        if first.is_ascii_digit() || (first == '.' && digit(coming.next())) {
            return self.number();
        }
        if self.brackets && first != ':' {
            if starts_name(first) {
                let word =
                    self.take(|character| character.is_ascii_alphabetic() || character == '_');
                return word_of(word, &OF_LENGTHS)
                    .map(Token::Word)
                    .ok_or((Kind::Syntax, at));
            }
        } else if !self.brackets && (starts_name(first) || first == ':') {
            return Ok(self.name());
        }
        self.sign(&SIGNS)
    }

    /// One of `signs`.
    fn sign(&mut self, signs: &[&'static str]) -> Result<Token, Fault> {
        let left = self.left();
        let sign = signs
            .iter()
            .copied()
            .find(|sign| left.starts_with(sign))
            .ok_or((Kind::Syntax, self.at))?;
        self.at = self.at.saturating_add(sign.len());
        match sign {
            "{" => self.braces = true,
            "}" => self.braces = false,
            "[" => self.brackets = true,
            "]" => self.brackets = false,
            _ => {}
        }
        Ok(Token::Sign(sign))
    }

    /// A name or one of [`WORDS`], or a number written as a word.
    fn name(&mut self) -> Token {
        let name = self.take(|character| goes_on(character) || character == ':');
        if name.eq_ignore_ascii_case("inf") {
            return Token::Number(f64::INFINITY);
        }
        if name.eq_ignore_ascii_case("nan") {
            return Token::Number(f64::NAN);
        }
        match word_of(name, &WORDS) {
            // A metric may be called as the newest of the words are, and one
            // of them is itself only before a parenthesis.
            Some(word) if word.starts_with("fill") && !self.opens() => Token::Name(name.to_owned()),
            Some(word) => Token::Word(word),
            None => Token::Name(name.to_owned()),
        }
    }

    /// Whether a `(` is what comes next.
    fn opens(&self) -> bool {
        self.left().trim_start_matches(SPACES).starts_with('(')
    }

    /// A number or a length of time.
    fn number(&mut self) -> Result<Token, Fault> {
        let at = self.at;
        let part =
            |character: char| character.is_ascii_alphanumeric() || matches!(character, '_' | '.');
        let mut written = self.take(part);
        let hexadecimal = written.starts_with("0x") || written.starts_with("0X");
        // The sign of an exponent is the number's own.
        if !hexadecimal && written.ends_with(['e', 'E']) && self.left().starts_with(['+', '-']) {
            self.at = self.at.saturating_add(1);
            self.take(part);
            written = self.query.get(at..self.at).unwrap_or_default();
        }
        if let Some(number) = word::number(written) {
            return Ok(Token::Number(number));
        }
        if let Some(length) = word::duration(written) {
            return Ok(Token::Length(length));
        }
        let unit = |character: char| matches!(character, 's' | 'm' | 'h' | 'd' | 'w' | 'y');
        let kind = if !hexadecimal && written.contains(unit) {
            Kind::Duration
        } else {
            Kind::Number
        };
        Err((kind, at))
    }

    /// What stands between two of `quote`, its escapes read unless they are
    /// backticks.
    fn text(&mut self, quote: char) -> Result<Token, Fault> {
        let at = self.at;
        let refused = (Kind::Text, at);
        self.at = self.at.saturating_add(1);
        let mut bytes = Vec::new();
        loop {
            let plain = self.take(|character| {
                character != quote && (quote == '`' || !matches!(character, '\\' | '\n'))
            });
            bytes.extend_from_slice(plain.as_bytes());
            let mut coming = self.left().chars();
            match coming.next() {
                Some(character) if character == quote => {
                    self.at = self.at.saturating_add(1);
                    let text = String::from_utf8(bytes).map_err(|_| refused)?;
                    return Ok(Token::Text(text));
                }
                Some('\\') => {
                    let (escape, length) = escape(coming.as_str(), quote).ok_or(refused)?;
                    self.at = self.at.saturating_add(length).saturating_add(1);
                    match escape {
                        Escape::Byte(byte) => bytes.push(byte),
                        Escape::Character(character) => {
                            bytes.extend_from_slice(character.encode_utf8(&mut [0; 4]).as_bytes());
                        }
                    }
                }
                _ => return Err(refused),
            }
        }
    }
}

/// What an escape stands for.
enum Escape {
    /// One byte, which may be a part of a character.
    Byte(u8),
    /// A character by its number.
    Character(char),
}

/// The escape `after` a `\` in a text between two of `quote`, as Go reads
/// one, and its bytes without the `\`.
fn escape(after: &str, quote: char) -> Option<(Escape, usize)> {
    let first = after.chars().next()?;
    let byte = match first {
        'a' => 0x07,
        'b' => 0x08,
        'f' => 0x0c,
        'n' => b'\n',
        'r' => b'\r',
        't' => b'\t',
        'v' => 0x0b,
        '\\' => b'\\',
        '"' if quote == '"' => b'"',
        '\'' if quote == '\'' => b'\'',
        '0'..='7' => {
            let digits = after.get(..3)?;
            return Some((Escape::Byte(u8::from_str_radix(digits, 8).ok()?), 3));
        }
        'x' => {
            let digits = digits(after, 2)?;
            return Some((Escape::Byte(u8::try_from(digits).ok()?), 3));
        }
        'u' => return Some((Escape::Character(char::from_u32(digits(after, 4)?)?), 5)),
        'U' => return Some((Escape::Character(char::from_u32(digits(after, 8)?)?), 9)),
        _ => return None,
    };
    Some((Escape::Byte(byte), 1))
}

/// The number the `count` hexadecimal digits after the first letter of
/// `after` write.
fn digits(after: &str, count: usize) -> Option<u32> {
    let written = after.get(1..count.saturating_add(1))?;
    // The standard library reads a sign too, which no escape has.
    if !written.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(written, 16).ok()
}

/// The one of `words` that `written` is, in any case.
fn word_of(written: &str, words: &[&'static str]) -> Option<&'static str> {
    words
        .iter()
        .copied()
        .find(|word| word.eq_ignore_ascii_case(written))
}

#[cfg(test)]
mod tests;
