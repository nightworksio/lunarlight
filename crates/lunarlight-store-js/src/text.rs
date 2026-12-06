//! How many statements a text of SQLite's holds.

use lunarlight_store::StoreError;

/// Whether `sql` is one statement.
pub(super) fn one_statement(sql: &str) -> Result<(), StoreError> {
    let mut tokens = Tokens { rest: sql }.skip_while(|token| *token == Token::End);
    if !ended(&mut tokens) {
        return Err(StoreError::refused("the text holds no statement"));
    }
    if tokens.any(|token| token != Token::End) {
        return Err(StoreError::refused(
            "the text holds more than one statement",
        ));
    }
    Ok(())
}

/// Reads one statement to its end, and answers whether there was one.
///
/// The body of a trigger has statements of its own, each with its own end, and is
/// closed by an `END` that follows one.
fn ended<'a>(tokens: &mut impl Iterator<Item = Token<'a>>) -> bool {
    let first = tokens.next();
    let mut creates = first.is_some_and(|token| token.is("CREATE"));
    let mut trigger = false;
    let mut after_end = false;
    let mut closed = false;
    for token in tokens {
        if token == Token::End && (closed || !trigger) {
            return true;
        }
        trigger |= creates && token.is("TRIGGER");
        creates &= token.is("TEMP") || token.is("TEMPORARY");
        closed = after_end && token.is("END");
        after_end = token == Token::End;
    }
    first.is_some()
}

/// What tells where a statement ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Token<'a> {
    /// A semicolon.
    End,
    /// A keyword, a name or a number.
    Word(&'a str),
    /// Anything else, a string and a quoted name among it.
    Other,
}

impl Token<'_> {
    fn is(self, keyword: &str) -> bool {
        matches!(self, Token::Word(word) if word.eq_ignore_ascii_case(keyword))
    }
}

/// The tokens of a text, without its space and its comments.
struct Tokens<'a> {
    rest: &'a str,
}

impl<'a> Iterator for Tokens<'a> {
    type Item = Token<'a>;

    fn next(&mut self) -> Option<Token<'a>> {
        loop {
            self.rest = self.rest.trim_start();
            let first = self.rest.chars().next()?;
            if self.rest.starts_with("--") {
                self.past(0, "\n");
            } else if self.rest.starts_with("/*") {
                self.past(2, "*/");
            } else {
                return Some(self.token(first));
            }
        }
    }
}

impl<'a> Tokens<'a> {
    /// The token that begins with `first`.
    fn token(&mut self, first: char) -> Token<'a> {
        match first {
            ';' => self.past(0, ";"),
            '\'' => self.past(1, "'"),
            '"' => self.past(1, "\""),
            '`' => self.past(1, "`"),
            '[' => self.past(1, "]"),
            _ => {
                let part = |char: char| char.is_alphanumeric() || char == '_';
                let end = self.rest.find(|char| !part(char));
                let (word, rest) = self.rest.split_at(end.unwrap_or(self.rest.len()));
                if word.is_empty() {
                    self.rest = self.rest.strip_prefix(first).unwrap_or_default();
                    return Token::Other;
                }
                self.rest = rest;
                return Token::Word(word);
            }
        }
        if first == ';' {
            Token::End
        } else {
            Token::Other
        }
    }

    /// Goes on past the first `end` that is after `opening` bytes, or past the
    /// text where there is none. A quote that is written twice closes a string and
    /// opens the next, and there is no end of a statement between the two.
    fn past(&mut self, opening: usize, end: &str) {
        let inside = self.rest.get(opening..).unwrap_or_default();
        self.rest = inside.split_once(end).map_or("", |(_, rest)| rest);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_statement_is_one_whatever_is_written_in_it() {
        for sql in [
            "SELECT 1",
            "SELECT 1;",
            ";; SELECT 1 ; ; -- done",
            "SELECT 'a;b', 'it''s; fine', \"c;d\", `e;f`, [g;h]",
            "SELECT 1 -- one; two\n, 2 /* three; 'four */ ; /* five",
            "SELECT 3 - 1 / 2",
            "SELECT 'unclosed; text",
            "SELECT a AS trigger; ",
            "SELECT h\u{e9}llo;",
            "UPDATE notes SET end = 1;",
            "CREATE TRIGGER t AFTER INSERT ON notes BEGIN DELETE FROM a; DELETE FROM b; END",
            "CREATE TEMPORARY TRIGGER t AFTER INSERT ON notes BEGIN DELETE FROM a; END;",
            "create temp trigger t after insert on notes begin delete from a; end;",
            "CREATE TRIGGER t AFTER INSERT ON notes BEGIN SELECT CASE 1 WHEN 1 THEN 2 END; END;",
        ] {
            assert_eq!(one_statement(sql), Ok(()), "{sql}");
        }
    }

    #[test]
    fn a_second_statement_is_found() {
        for sql in [
            "DELETE FROM notes; DELETE FROM notes",
            "DELETE FROM notes;;x",
            "SELECT '' ; SELECT ''",
            "SELECT 1 -- one\n; SELECT 2",
            "SELECT 1 /* one */ ; SELECT 2",
            "SELECT 1 / 2; SELECT 2",
            "SELECT a, b, c, trigger; SELECT 2",
            "DROP TRIGGER t; SELECT 2",
            "CREATE TABLE trigger (id); SELECT 2",
            "SELECT 1; END; SELECT 2",
            "CREATE TRIGGER t AFTER INSERT ON notes BEGIN DELETE FROM a; END; DELETE FROM notes",
            "CREATE TRIGGER t AFTER INSERT ON notes BEGIN DELETE FROM a; end ; DELETE FROM notes",
        ] {
            let error = one_statement(sql).unwrap_err();
            assert_eq!(
                error.reason(),
                "the text holds more than one statement",
                "{sql}"
            );
        }
    }

    #[test]
    fn a_text_without_a_statement_is_refused() {
        for sql in ["", " \n", ";", "-- nothing", "/* nothing */ ;"] {
            let error = one_statement(sql).unwrap_err();
            assert_eq!(error.reason(), "the text holds no statement", "{sql}");
        }
    }
}
