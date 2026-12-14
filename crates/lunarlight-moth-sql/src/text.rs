//! Where a statement ends, and where it names a parameter, in a text of SQL.
//!
//! A migration is a file of statements, and the port runs one statement at
//! a time, so the file is cut where each ends. A statement an application
//! writes names its parameters `$1`, `$2` and on, which SQLite is handed as
//! `?1`, `?2`. Both need to know what is not code: a `;` or a `$1` inside a
//! string, a quoted name, a comment or a body between dollar quotes is
//! text, and ends nothing.

use std::collections::BTreeSet;

use lunarlight_store::Dialect;

/// The words that begin or end a transaction. A migration runs in the one
/// its runner gives it, so one of its own would end that one early.
const CONTROLS: &[&str] = &[
    "ABORT", "BEGIN", "COMMIT", "END", "RELEASE", "ROLLBACK", "SAVEPOINT", "START",
];

/// What a token is, of what the rest of the crate reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind<'a> {
    /// A `;`.
    End,
    /// A keyword, a name or a number.
    Word(&'a str),
    /// `$` and a number: a parameter, with that number.
    Parameter(usize),
    /// Anything else, a string and a quoted name among it.
    Other,
}

/// A token, and the bytes of the text it covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Token<'a> {
    /// Where it begins.
    pub(crate) start: usize,
    /// Where it ends.
    pub(crate) end: usize,
    /// What it is.
    pub(crate) kind: Kind<'a>,
}

impl Token<'_> {
    /// Whether it is the keyword `keyword`, in any case.
    fn is(self, keyword: &str) -> bool {
        matches!(self.kind, Kind::Word(word) if word.eq_ignore_ascii_case(keyword))
    }
}

/// The tokens of a text, without its space and its comments.
pub(crate) struct Tokens<'a> {
    text: &'a str,
    rest: &'a str,
    dialect: Dialect,
}

impl<'a> Tokens<'a> {
    /// The tokens of `text`, as `dialect` reads it.
    pub(crate) const fn new(text: &'a str, dialect: Dialect) -> Self {
        Self {
            text,
            rest: text,
            dialect,
        }
    }

    /// How far into the text the rest begins.
    fn place(&self) -> usize {
        self.text.len().saturating_sub(self.rest.len())
    }

    /// Reads the token that begins with `first`, and answers what it is.
    fn token(&mut self, first: char) -> Kind<'a> {
        let postgres = self.dialect == Dialect::Postgres;
        let (kind, rest) = match first {
            ';' => (Kind::End, after_first(self.rest)),
            '\'' | '"' => (Kind::Other, quoted(self.rest, first, false)),
            '`' if !postgres => (Kind::Other, quoted(self.rest, '`', false)),
            '[' if !postgres => (Kind::Other, quoted(self.rest, ']', false)),
            '$' => dollar(self.rest, postgres),
            _ if starts_a_word(first) || first.is_ascii_digit() => {
                let (word, after) = split_where(self.rest, |char| !goes_on_a_word(char));
                // `E'…'` is a string of Postgres's in which a backslash
                // takes the character after it as its own.
                if postgres && word.eq_ignore_ascii_case("e") && after.starts_with('\'') {
                    (Kind::Other, quoted(after, '\'', true))
                } else {
                    (Kind::Word(word), after)
                }
            }
            _ => (Kind::Other, after_first(self.rest)),
        };
        self.rest = rest;
        kind
    }

    /// What follows the comment the rest begins with, or nothing where it
    /// is not closed. A comment of SQLite's ends at the first `*/`, and
    /// one of Postgres's may hold comments of its own.
    fn uncommented(&self) -> &'a str {
        let inside = self.rest.strip_prefix("/*").unwrap_or_default();
        if self.dialect == Dialect::Sqlite {
            return inside.split_once("*/").map_or("", |(_, after)| after);
        }
        let mut open: usize = 1;
        let mut rest = inside;
        loop {
            if let Some(after) = rest.strip_prefix("*/") {
                open = open.saturating_sub(1);
                rest = after;
                if open == 0 {
                    return rest;
                }
            } else if let Some(after) = rest.strip_prefix("/*") {
                open = open.saturating_add(1);
                rest = after;
            } else if rest.is_empty() {
                return rest;
            } else {
                rest = after_first(rest);
            }
        }
    }
}

impl<'a> Iterator for Tokens<'a> {
    type Item = Token<'a>;

    fn next(&mut self) -> Option<Token<'a>> {
        loop {
            self.rest = self.rest.trim_start();
            let first = self.rest.chars().next()?;
            if self.rest.starts_with("--") {
                self.rest = self.rest.split_once('\n').map_or("", |(_, line)| line);
            } else if self.rest.starts_with("/*") {
                self.rest = self.uncommented();
            } else {
                let start = self.place();
                let kind = self.token(first);
                return Some(Token {
                    start,
                    end: self.place(),
                    kind,
                });
            }
        }
    }
}

/// `text` without its first character.
fn after_first(text: &str) -> &str {
    let mut chars = text.chars();
    chars.next();
    chars.as_str()
}

/// `text` cut before the first character `ends` holds of, or whole where
/// none does.
fn split_where(text: &str, ends: impl Fn(char) -> bool) -> (&str, &str) {
    text.split_at(text.find(ends).unwrap_or(text.len()))
}

/// Whether `char` begins a name or a keyword: a letter, an underscore, or
/// any character past ASCII, as both dialects read one.
fn starts_a_word(char: char) -> bool {
    char.is_ascii_alphabetic() || char == '_' || !char.is_ascii()
}

/// Whether `char` goes on with a name, a keyword or a number. A name may
/// hold a `$` in both dialects, so `a$1` is one name and no parameter.
fn goes_on_a_word(char: char) -> bool {
    char.is_ascii_alphanumeric() || matches!(char, '_' | '$') || !char.is_ascii()
}

/// What follows the quoted text `text` begins with, whose opening is its
/// first character and which `close` closes, or nothing where it is not
/// closed. A closing character written twice is one of its own inside, but
/// for a name in brackets, and with `escapes` a backslash takes the
/// character after it as its own.
fn quoted(text: &str, close: char, escapes: bool) -> &str {
    let doubled = close != ']';
    let mut chars = after_first(text).chars();
    loop {
        match chars.next() {
            None => return "",
            Some('\\') if escapes => {
                chars.next();
            }
            Some(char) if char == close => {
                let after = chars.as_str();
                match after.strip_prefix(close) {
                    Some(again) if doubled => chars = again.chars(),
                    _ => return after,
                }
            }
            Some(_) => {}
        }
    }
}

/// The token that `text`, which begins with `$`, begins, and what follows
/// it: `$` and digits is a parameter in both dialects; in Postgres's, `$$`
/// or `$tag$` opens a body that the same closes, and is text to its end.
/// Any other `$` is a character of its own.
fn dollar(text: &str, postgres: bool) -> (Kind<'_>, &str) {
    let after = after_first(text);
    let (digits, rest) = split_where(after, |char| !char.is_ascii_digit());
    if !digits.is_empty() {
        return (Kind::Parameter(number(digits)), rest);
    }
    let (tag, rest) = split_where(after, |char| char == '$' || !goes_on_a_word(char));
    match rest.strip_prefix('$') {
        Some(body) if postgres => {
            let closing = format!("${tag}$");
            let end = body.split_once(closing.as_str()).map_or("", |(_, end)| end);
            (Kind::Other, end)
        }
        _ => (Kind::Other, after),
    }
}

/// The number `digits` writes, or the largest there is where it is past
/// that, which names a parameter no statement is given.
fn number(digits: &str) -> usize {
    let mut number: usize = 0;
    for digit in digits.bytes() {
        let value = usize::from(digit.saturating_sub(b'0'));
        number = number.saturating_mul(10).saturating_add(value);
    }
    number
}

/// The statements of `text`, each without the `;` that ends it and
/// without the comments around it, in order. A text between two ends
/// that holds nothing but comments is no statement.
///
/// The body of a trigger of SQLite's, and of a function of Postgres's
/// written `BEGIN ATOMIC`, has statements of its own, each with its own
/// end, and is closed by an `END` that follows one: its ends do not end
/// the statement that holds it.
pub(crate) fn statements(text: &str, dialect: Dialect) -> Vec<&str> {
    let mut found = Vec::new();
    let mut reading = Reading::default();
    for token in Tokens::new(text, dialect) {
        if token.kind != Kind::End {
            reading.read(token, dialect);
        } else if reading.ends() {
            found.extend(reading.span.and_then(|(start, end)| text.get(start..end)));
            reading = Reading::default();
        } else {
            reading.inner_end();
        }
    }
    found.extend(reading.span.and_then(|(start, end)| text.get(start..end)));
    found
}

/// What the token before was, of what tells where a body ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Last {
    /// Anything else.
    #[default]
    Other,
    /// `BEGIN`.
    Begin,
    /// An end inside a body, or what stands for one.
    End,
    /// An `END` right after an end inside a body, which closes the body.
    Closing,
}

/// What is known of the statement being read.
#[derive(Debug, Default)]
struct Reading {
    /// Where its first token begins and its last ends.
    span: Option<(usize, usize)>,
    /// Whether every token so far is `CREATE`, `TEMP` or `TEMPORARY`, so
    /// that a `TRIGGER` next makes a trigger.
    creates: bool,
    /// Whether it holds a body of statements.
    body: bool,
    /// What the token before was.
    last: Last,
}

impl Reading {
    /// Reads `token`, which is no `;`.
    fn read(&mut self, token: Token<'_>, dialect: Dialect) {
        let Some((start, _)) = self.span else {
            self.span = Some((token.start, token.end));
            self.creates = token.is("CREATE");
            return;
        };
        self.span = Some((start, token.end));
        let sqlite = dialect == Dialect::Sqlite;
        self.body |= sqlite && self.creates && token.is("TRIGGER");
        self.creates &= token.is("TEMP") || token.is("TEMPORARY");
        // A body of Postgres's may hold no statement, so `BEGIN ATOMIC`
        // stands where an end inside it does: an `END` next closes it.
        let atomic = !sqlite && self.last == Last::Begin && token.is("ATOMIC");
        self.body |= atomic;
        self.last = if atomic {
            Last::End
        } else if self.last == Last::End && token.is("END") {
            Last::Closing
        } else if token.is("BEGIN") {
            Last::Begin
        } else {
            Last::Other
        };
    }

    /// Whether a `;` read now ends the statement: where it holds no body,
    /// or its body was closed by the token before.
    fn ends(&self) -> bool {
        !self.body || self.last == Last::Closing
    }

    /// Reads a `;` that ends a statement inside the body.
    const fn inner_end(&mut self) {
        self.last = Last::End;
    }
}

/// Whether `statement` begins or ends a transaction, or a part of one.
pub(crate) fn controls(statement: &str, dialect: Dialect) -> bool {
    Tokens::new(statement, dialect)
        .next()
        .is_some_and(|first| CONTROLS.iter().any(|control| first.is(control)))
}

/// `text` with each parameter written as `dialect` names it, and the
/// numbers of the parameters it names.
pub(crate) fn numbered(text: &str, dialect: Dialect) -> (String, BTreeSet<usize>) {
    let mut written = String::with_capacity(text.len());
    let mut named = BTreeSet::new();
    let mut copied = 0;
    for token in Tokens::new(text, dialect) {
        let Kind::Parameter(number) = token.kind else {
            continue;
        };
        written.push_str(text.get(copied..token.start).unwrap_or_default());
        written.push_str(&dialect.at(number));
        named.insert(number);
        copied = token.end;
    }
    written.push_str(text.get(copied..).unwrap_or_default());
    (written, named)
}

#[cfg(test)]
mod tests;
