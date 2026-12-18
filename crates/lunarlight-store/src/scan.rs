//! Where a statement ends, and where it names a parameter, in a text of
//! SQL, as the [`Dialect`] it is written in reads it.
//!
//! A file of statements is cut where each ends, a backend over SQLite holds
//! a text to being one statement, a backend over Postgres counts the
//! parameters a statement has, and a caller that writes its parameters
//! `$1`, `$2` and on hands SQLite `?1`, `?2`. Each needs to know what is
//! not code: a `;` or a `$1` inside a string, a quoted name, a comment or
//! a body between dollar quotes is text, and ends nothing. So they read a
//! text through this one scanner, and read it alike.
//!
//! A text is read as each database reads it with its defaults. Postgres's
//! strings take a backslash as their own (`standard_conforming_strings`
//! on), but in an `E'…'` string, where it takes the character after it;
//! its comments may hold comments of their own, a `--` comment ends at a
//! carriage return as at a line feed, and `$$` or `$tag$` opens a body
//! that the same closes. SQLite's comments end at the first `*/`, a `--`
//! one at a line feed alone, a backquote and a bracket quote a name, and a
//! `$` opens no body. Both close a string or a quoted name at a quote that
//! is not written twice, but a name in brackets, which ends at its first
//! `]`. A quote or a comment that is not closed runs to the end of the
//! text. Space is ASCII's, a space, a tab, a line feed, a carriage return,
//! a form feed or a vertical tab: both read any character past ASCII as
//! one of a name, but for a byte order mark, which SQLite reads as space
//! where a token would begin.
//!
//! SQLite reads a parameter begun by `$`, `@`, `:` or `#` as a name of
//! Tcl's: the characters of a name, with `::` among them, and after those a
//! `(` that runs to the first `)`, whatever it holds but space. So in
//! `$a(') ; SELECT 2`, the quote and the end are the parameter's, and
//! nothing opens a string there; a scanner that read them otherwise would
//! hold that text to be one statement where SQLite runs two.
//!
//! The scanner reads what it is given and never fails: a text that is no
//! SQL is read as tokens all the same, and what it says of one is what the
//! database would find where it read that text so.

use std::collections::BTreeSet;
use std::fmt;

use crate::Dialect;

/// The words that begin or end a transaction, or a part of one.
const CONTROLS: &[&str] = &[
    "ABORT",
    "BEGIN",
    "COMMIT",
    "END",
    "RELEASE",
    "ROLLBACK",
    "SAVEPOINT",
    "START",
];

/// What a token is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lexeme<'a> {
    /// A `;`.
    End,
    /// A keyword, a name or a number.
    Word(&'a str),
    /// `$` and digits: a parameter in both dialects, with the number the
    /// digits write. It is how Postgres numbers its parameters; SQLite
    /// reads it as a parameter named so, and numbers it by its place among
    /// the names, so a statement that counts on its number is handed
    /// [`numbered`] text. In SQLite's, nothing of a name follows the
    /// digits: `$1a` and `$1(x)` are names of their own, and [`Lexeme::Other`].
    Dollar(usize),
    /// `?` and digits, SQLite's numbered parameter, with that number. In
    /// Postgres a `?` is an operator, and a `?` with no digits is a
    /// parameter of SQLite's that no number names; both are [`Other`].
    ///
    /// [`Other`]: Lexeme::Other
    Question(usize),
    /// Anything else: a string, a quoted name, a body between dollar
    /// quotes, an operator.
    Other,
}

/// A token, and the bytes of the text it covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token<'a> {
    /// Where it begins, in bytes from the start of the text.
    pub start: usize,
    /// Where it ends, in bytes from the start of the text.
    pub end: usize,
    /// What it is.
    pub kind: Lexeme<'a>,
}

impl Token<'_> {
    /// Whether it is the keyword `keyword`, in any case.
    #[must_use]
    pub fn is(self, keyword: &str) -> bool {
        matches!(self.kind, Lexeme::Word(word) if word.eq_ignore_ascii_case(keyword))
    }
}

/// The tokens of a text, without its space and its comments, as a
/// [`Dialect`] reads them.
#[derive(Clone)]
pub struct Tokens<'a> {
    text: &'a str,
    rest: &'a str,
    dialect: Dialect,
}

/// The text is not shown: a migration may seed a table with what it holds,
/// a credential among it.
impl fmt::Debug for Tokens<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tokens")
            .field("dialect", &self.dialect)
            .field("at", &self.place())
            .finish_non_exhaustive()
    }
}

impl<'a> Tokens<'a> {
    /// The tokens of `text`, as `dialect` reads it.
    #[must_use]
    pub const fn new(text: &'a str, dialect: Dialect) -> Self {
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
    fn token(&mut self, first: char) -> Lexeme<'a> {
        let postgres = self.dialect == Dialect::Postgres;
        let (kind, rest) = match first {
            ';' => (Lexeme::End, after_first(self.rest)),
            '\'' | '"' => (Lexeme::Other, quoted(self.rest, first, false)),
            '`' if !postgres => (Lexeme::Other, quoted(self.rest, '`', false)),
            '[' if !postgres => (Lexeme::Other, quoted(self.rest, ']', false)),
            '$' if postgres => dollar(self.rest),
            '$' | '@' | ':' | '#' if !postgres => variable(self.rest),
            '?' if !postgres => question(self.rest),
            _ if starts_a_word(first) || first.is_ascii_digit() => {
                // A word runs on from its first character, which it holds
                // whatever that is, so it is never empty and the token
                // always moves past it.
                let (_, after) = split_where(after_first(self.rest), |char| !goes_on_a_word(char));
                let word = self
                    .rest
                    .get(..self.rest.len().saturating_sub(after.len()))
                    .unwrap_or_default();
                // `E'…'` is a string of Postgres's in which a backslash
                // takes the character after it as its own.
                if postgres && word.eq_ignore_ascii_case("e") && after.starts_with('\'') {
                    (Lexeme::Other, quoted(after, '\'', true))
                } else {
                    (Lexeme::Word(word), after)
                }
            }
            _ => (Lexeme::Other, after_first(self.rest)),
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
        let postgres = self.dialect == Dialect::Postgres;
        loop {
            // Space is ASCII's alone: both read any character past it as
            // one of a name, but SQLite, which reads a byte order mark as
            // space where a token would begin.
            let space = |char: char| is_space(char) || (!postgres && char == '\u{feff}');
            self.rest = self.rest.trim_start_matches(space);
            let first = self.rest.chars().next()?;
            if self.rest.starts_with("--") {
                // Postgres ends a line at a carriage return as well; SQLite
                // at a line feed alone.
                let ends = |char: char| char == '\n' || (postgres && char == '\r');
                self.rest = self.rest.split_once(ends).map_or("", |(_, line)| line);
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

/// The token that `text`, which begins with `$`, begins in Postgres, and
/// what follows it: `$` and digits is a parameter, and `$$` or `$tag$`
/// opens a body that the same closes, and is text to its end. Any other
/// `$` is a character of its own.
fn dollar(text: &str) -> (Lexeme<'_>, &str) {
    let after = after_first(text);
    let (digits, rest) = split_where(after, |char| !char.is_ascii_digit());
    if !digits.is_empty() {
        return (Lexeme::Dollar(number(digits)), rest);
    }
    let (tag, rest) = split_where(after, |char| char == '$' || !goes_on_a_word(char));
    match rest.strip_prefix('$') {
        Some(body) => {
            let closing = format!("${tag}$");
            let end = body.split_once(closing.as_str()).map_or("", |(_, end)| end);
            (Lexeme::Other, end)
        }
        None => (Lexeme::Other, after),
    }
}

/// The token that `text`, which begins with `$`, `@`, `:` or `#`, begins
/// in SQLite, and what follows it: a parameter, named by the characters of
/// a name after it, with `::` among them, and, where a character of a name
/// came first, by a `(` after them that runs to the first `)`. The `(`
/// part may hold anything but space, a quote and an end among it. Where
/// space comes before a `)`, or the text ends, SQLite refuses what was
/// read up to there as no token, and reads no further, so the parameter
/// ends there too.
///
/// It is [`Lexeme::Dollar`] where it is `$` and digits alone, and
/// [`Lexeme::Other`] otherwise: SQLite reads `$1(x)` or `$1a` as one name,
/// which [`numbered`] leaves as it is.
fn variable(text: &str) -> (Lexeme<'_>, &str) {
    let after = after_first(text);
    let mut rest = after;
    let mut named = false;
    loop {
        if rest.starts_with(goes_on_a_word) {
            named = true;
            rest = after_first(rest);
        } else if let Some(more) = rest.strip_prefix("::") {
            rest = more;
        } else {
            if named && rest.starts_with('(') {
                // SQLite reads a text no further than a NUL either.
                let ends = |char: char| char == ')' || char == '\0' || is_space(char);
                let (_, end) = split_where(after_first(rest), ends);
                rest = end.strip_prefix(')').unwrap_or(end);
            }
            break;
        }
    }
    let name = after
        .get(..after.len().saturating_sub(rest.len()))
        .unwrap_or_default();
    let digits = !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_digit());
    if text.starts_with('$') && digits {
        return (Lexeme::Dollar(number(name)), rest);
    }
    (Lexeme::Other, rest)
}

/// Whether `char` is space to both dialects: Postgres's `[ \t\n\r\f\v]`,
/// and what SQLite reads as space. Neither reads a character past ASCII as
/// space, `U+00A0` and `U+3000` among them, but as a character of a name.
/// A byte order mark is space to SQLite only where a token would begin,
/// which [`Tokens`] reads for itself.
const fn is_space(char: char) -> bool {
    matches!(char, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c')
}

/// The token that `text`, which begins with `?`, begins in SQLite, and
/// what follows it: `?` and digits is a numbered parameter, and a `?`
/// alone one that no number names.
fn question(text: &str) -> (Lexeme<'_>, &str) {
    let after = after_first(text);
    let (digits, rest) = split_where(after, |char| !char.is_ascii_digit());
    if digits.is_empty() {
        return (Lexeme::Other, after);
    }
    (Lexeme::Question(number(digits)), rest)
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
/// that holds nothing but comments is no statement, so a text that holds
/// one statement answers one, however many `;` it has around it.
///
/// The body of a trigger of SQLite's, and of a function of Postgres's
/// written `BEGIN ATOMIC`, has statements of its own, each with its own
/// end, and is closed by an `END` that follows one: its ends do not end
/// the statement that holds it.
#[must_use]
pub fn statements(text: &str, dialect: Dialect) -> Vec<&str> {
    let mut found = Vec::new();
    let mut reading = Reading::default();
    for token in Tokens::new(text, dialect) {
        if token.kind != Lexeme::End {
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
    /// Whether every token so far is `CREATE`, with `TEMP` or `TEMPORARY`
    /// in SQLite's and `OR REPLACE` in Postgres's, so that a `TRIGGER` next
    /// makes a trigger of SQLite's, and a `FUNCTION` or a `PROCEDURE` a
    /// routine of Postgres's.
    creates: bool,
    /// Whether it makes a function or a procedure of Postgres's, whose
    /// body alone may be begun `BEGIN ATOMIC`.
    routine: bool,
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
        self.routine |= !sqlite && self.creates && (token.is("FUNCTION") || token.is("PROCEDURE"));
        self.creates &= if sqlite {
            token.is("TEMP") || token.is("TEMPORARY")
        } else {
            token.is("OR") || token.is("REPLACE")
        };
        // A body of Postgres's may hold no statement, so `BEGIN ATOMIC`
        // stands where an end inside it does: an `END` next closes it.
        // Anywhere else, `begin` may be a column and `atomic` a label, as
        // in `SELECT begin atomic FROM t`, which opens nothing.
        let atomic = self.routine && self.last == Last::Begin && token.is("ATOMIC");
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

/// Whether `statement` begins or ends a transaction, or a part of one, as
/// its first words say. A statement run in a transaction it is given ends
/// that one early where it does.
///
/// Postgres's `PREPARE TRANSACTION` ends one too, as it takes the
/// transaction away from the session; a `PREPARE` alone makes a prepared
/// statement, which ends nothing.
#[must_use]
pub fn controls(statement: &str, dialect: Dialect) -> bool {
    let mut tokens = Tokens::new(statement, dialect);
    let Some(first) = tokens.next() else {
        return false;
    };
    CONTROLS.iter().any(|control| first.is(control))
        || (first.is("PREPARE") && tokens.next().is_some_and(|second| second.is("TRANSACTION")))
}

/// `text`, which names its parameters `$1`, `$2` and on, with each written
/// as `dialect` names it ([`Dialect::at`]), and the numbers of the
/// parameters it names.
///
/// So one text serves every dialect: SQLite is handed `?1` where the text
/// says `$1`, and numbers it so. A `?` the text holds is left as it is, and
/// named by no number here.
#[must_use]
pub fn numbered(text: &str, dialect: Dialect) -> (String, BTreeSet<usize>) {
    let mut written = String::with_capacity(text.len());
    let mut named = BTreeSet::new();
    let mut copied = 0;
    for token in Tokens::new(text, dialect) {
        let Lexeme::Dollar(number) = token.kind else {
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
