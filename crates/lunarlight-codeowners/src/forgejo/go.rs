//! A Go regular expression, parsed as Go's `regexp/syntax` parses it with
//! the flags `regexp.Compile` gives it, written as the Rust expression
//! that matches the same text.
//!
//! The two are both RE2's syntax and differ at the edges, so each part is
//! written out rather than passed through:
//!
//! - `\d`, `\s`, `\w` and `\b` are ASCII in Go and Unicode in Rust, so they
//!   are written as their ASCII classes, and `\b` as Rust's ASCII word
//!   boundary;
//! - inside a class, Go reads `[`, `&&`, `--` and `~~` as characters, which
//!   Rust reads as a nested class and set operations, so every member is
//!   written as an escape;
//! - Go reads `\Q…\E`, octal escapes and a `{` that opens no repetition,
//!   and Rust does not, so each is written as the characters it stands for;
//! - Rust reads `a**`, `x{2}{3}`, `\<` and the flags `x`, `u` and `R`, which
//!   Go refuses, so they are refused here too;
//! - Go repeats the item before flags set alone, as `a(?i)*`, and Rust
//!   repeats nothing after them, so such flags are written after the
//!   repetition that follows them.
//!
//! What this does not read is refused with a reason, never read another
//! way: a Unicode class, `\pL` or `\p{Greek}`, is refused, as its tables
//! are not carried.

use std::fmt::Write as _;

/// The most times Go lets a counted repetition repeat.
const MOST_REPEAT: u32 = 1000;

/// The POSIX classes Go reads inside a class, each also Rust's.
const NAMED: [&str; 14] = [
    "alnum", "alpha", "ascii", "blank", "cntrl", "digit", "graph", "lower", "print", "punct",
    "space", "upper", "word", "xdigit",
];

/// What the expression so far ends with, which says whether a repetition
/// may follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Last {
    /// Nothing to repeat: the start, `(` or `|`.
    Nothing,
    /// Something to repeat.
    Item,
    /// A repetition, which Go refuses to repeat again.
    Repeat,
}

/// The Rust expression that matches what Go's `expression` matches.
///
/// # Errors
///
/// What Go says is wrong with it, in Go's words, where Go refuses it, and
/// where it holds a Unicode class, which is not read.
pub(super) fn rust(expression: &str) -> Result<String, String> {
    let characters: Vec<char> = expression.chars().collect();
    let mut parser = Parser {
        characters: &characters,
        at: 0,
        out: String::with_capacity(expression.len().saturating_mul(2)),
        open: 0,
        last: Last::Nothing,
        held: String::new(),
    };
    parser.parse()?;
    Ok(parser.out)
}

struct Parser<'text> {
    characters: &'text [char],
    at: usize,
    out: String,
    /// How many groups are open.
    open: usize,
    last: Last,
    /// Flags set alone, `(?i)`, not yet written: a repetition after them
    /// repeats the item before them, so they are written after it.
    held: String,
}

impl Parser<'_> {
    fn get(&self, at: usize) -> Option<char> {
        self.characters.get(at).copied()
    }

    /// The characters from `from` to `to`, as Go quotes them in an error.
    fn quoted(&self, from: usize, to: usize) -> String {
        self.characters
            .get(from..to.min(self.characters.len()))
            .unwrap_or_default()
            .iter()
            .collect()
    }

    fn parse(&mut self) -> Result<(), String> {
        while let Some(character) = self.get(self.at) {
            if !self.repeats(character)? {
                self.release();
            }
            match character {
                '(' => self.group()?,
                '|' => {
                    self.out.push('|');
                    self.last = Last::Nothing;
                    self.at = self.at.saturating_add(1);
                }
                ')' => {
                    self.open = self
                        .open
                        .checked_sub(1)
                        .ok_or_else(|| "unexpected ): `)`".to_owned())?;
                    self.out.push(')');
                    self.last = Last::Item;
                    self.at = self.at.saturating_add(1);
                }
                '^' | '$' | '.' => {
                    self.out.push(character);
                    self.last = Last::Item;
                    self.at = self.at.saturating_add(1);
                }
                '[' => {
                    let class = self.class()?;
                    self.out.push_str(&class);
                    self.last = Last::Item;
                }
                '*' | '+' | '?' => self.repeat(self.at.saturating_add(1))?,
                '{' => {
                    if let Some(after) = self.counted()? {
                        self.repeat(after)?;
                    } else {
                        literal(&mut self.out, '{');
                        self.last = Last::Item;
                        self.at = self.at.saturating_add(1);
                    }
                }
                '\\' => self.escape()?,
                other => {
                    literal(&mut self.out, other);
                    self.last = Last::Item;
                    self.at = self.at.saturating_add(1);
                }
            }
        }
        self.release();
        if self.open > 0 {
            return Err(format!(
                "missing closing ): `{}`",
                self.quoted(0, self.characters.len())
            ));
        }
        Ok(())
    }

    /// Whether `character`, at `self.at`, starts a repetition.
    fn repeats(&self, character: char) -> Result<bool, String> {
        match character {
            '*' | '+' | '?' => Ok(true),
            '{' => Ok(self.counted()?.is_some()),
            _ => Ok(false),
        }
    }

    /// Writes the flags that are held.
    fn release(&mut self) {
        self.out.push_str(&std::mem::take(&mut self.held));
    }

    /// A repetition operator, from `self.at` up to `after`, and the `?`
    /// after it that makes it lazy.
    fn repeat(&mut self, mut after: usize) -> Result<(), String> {
        if self.get(after) == Some('?') {
            after = after.saturating_add(1);
        }
        let written = self.quoted(self.at, after);
        match self.last {
            Last::Repeat => {
                return Err(format!("invalid nested repetition operator: `{written}`"));
            }
            Last::Nothing => {
                return Err(format!(
                    "missing argument to repetition operator: `{written}`"
                ));
            }
            Last::Item => {}
        }
        self.out.push_str(&written);
        self.last = Last::Repeat;
        self.at = after;
        Ok(())
    }

    /// Where a counted repetition at `self.at`, `{n}`, `{n,}` or `{n,m}`,
    /// ends, as Go's `parseRepeat` reads one; `None` where the `{` opens
    /// none and is a character.
    ///
    /// # Errors
    ///
    /// Where it repeats more than a thousand times, or its most is below its
    /// least, which Go refuses.
    fn counted(&self) -> Result<Option<usize>, String> {
        let Some((least, most, after)) = self.count() else {
            return Ok(None);
        };
        let past = |count: u32| count > MOST_REPEAT;
        if past(least) || most.is_some_and(|most| past(most) || most < least) {
            return Err(format!(
                "invalid repeat count: `{}`",
                self.quoted(self.at, after)
            ));
        }
        Ok(Some(after))
    }

    /// A counted repetition's least, its most where it has one, and where
    /// it ends.
    fn count(&self) -> Option<(u32, Option<u32>, usize)> {
        let (least, mut at) = self.integer(self.at.saturating_add(1))?;
        let most = match self.get(at)? {
            ',' => {
                at = at.saturating_add(1);
                if self.get(at)? == '}' {
                    None
                } else {
                    let (most, after) = self.integer(at)?;
                    at = after;
                    Some(most)
                }
            }
            _ => Some(least),
        };
        (self.get(at)? == '}').then_some((least, most, at.saturating_add(1)))
    }

    /// The decimal number at `at`, at most `u32::MAX`, and where it ends;
    /// `None` where there is none, or it starts with a `0` that is not all
    /// of it, as Go reads no leading zero.
    fn integer(&self, at: usize) -> Option<(u32, usize)> {
        let digits: Vec<u32> = self
            .characters
            .get(at..)?
            .iter()
            .map_while(|character| character.to_digit(10))
            .collect();
        if digits.is_empty() || (digits.len() > 1 && digits.first() == Some(&0)) {
            return None;
        }
        let value = digits.iter().fold(0_u32, |read, digit| {
            read.saturating_mul(10).saturating_add(*digit)
        });
        Some((value, at.saturating_add(digits.len())))
    }

    /// A `(`: a group, a named group, or flags.
    fn group(&mut self) -> Result<(), String> {
        let from = self.at;
        if self.get(from.saturating_add(1)) != Some('?') {
            self.out.push('(');
            self.open = self.open.saturating_add(1);
            self.last = Last::Nothing;
            self.at = from.saturating_add(1);
            return Ok(());
        }
        let named = match (
            self.get(from.saturating_add(2)),
            self.get(from.saturating_add(3)),
        ) {
            (Some('P'), Some('<')) => Some(from.saturating_add(4)),
            (Some('<'), _) => Some(from.saturating_add(3)),
            _ => None,
        };
        if let Some(begin) = named {
            return self.named(begin);
        }
        self.flags()
    }

    /// A named group, its name starting at `begin`.
    fn named(&mut self, begin: usize) -> Result<(), String> {
        let rest = self.characters.get(begin..).unwrap_or_default();
        let Some(length) = rest.iter().position(|character| *character == '>') else {
            return Err(format!(
                "invalid named capture: `{}`",
                self.quoted(self.at, self.characters.len())
            ));
        };
        let name: String = rest.get(..length).unwrap_or_default().iter().collect();
        let end = begin.saturating_add(length).saturating_add(1);
        if name.is_empty()
            || !name
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '_')
        {
            return Err(format!(
                "invalid named capture: `{}`",
                self.quoted(self.at, end)
            ));
        }
        let _ = write!(self.out, "(?P<{name}>");
        self.open = self.open.saturating_add(1);
        self.last = Last::Nothing;
        self.at = end;
        Ok(())
    }

    /// Flags, `(?i)`, or a group that sets them, `(?i:…)`, as Go's
    /// `parsePerlFlags` reads them: `i`, `m`, `s` and `U`, and after one
    /// `-` the flags to clear, at least one.
    fn flags(&mut self) -> Result<(), String> {
        let mut set: Vec<char> = Vec::new();
        let mut cleared: Vec<char> = Vec::new();
        let mut clearing = false;
        let mut flagged = false;
        let mut at = self.at.saturating_add(2);
        let refused = |at: usize, parser: &Self| {
            format!(
                "invalid or unsupported Perl syntax: `{}`",
                parser.quoted(parser.at, at.saturating_add(1))
            )
        };
        loop {
            let Some(character) = self.get(at) else {
                return Err(refused(at, self));
            };
            match character {
                'i' | 'm' | 's' | 'U' => {
                    let into = if clearing { &mut cleared } else { &mut set };
                    if !into.contains(&character) {
                        into.push(character);
                    }
                    flagged = true;
                }
                '-' if !clearing => {
                    clearing = true;
                    flagged = false;
                }
                ':' | ')' if !clearing || flagged => {
                    set.retain(|flag| !cleared.contains(flag));
                    let mut flags: String = set.iter().collect();
                    if !cleared.is_empty() {
                        flags.push('-');
                        flags.extend(cleared.iter());
                    }
                    if character == ':' {
                        let _ = write!(self.out, "(?{flags}:");
                        self.open = self.open.saturating_add(1);
                        self.last = Last::Nothing;
                    } else {
                        if !flags.is_empty() {
                            let _ = write!(self.held, "(?{flags})");
                        }
                        if self.last == Last::Repeat {
                            self.last = Last::Item;
                        }
                    }
                    self.at = at.saturating_add(1);
                    return Ok(());
                }
                _ => return Err(refused(at, self)),
            }
            at = at.saturating_add(1);
        }
    }

    /// A `\` outside a class.
    fn escape(&mut self) -> Result<(), String> {
        let from = self.at;
        let after = from.saturating_add(2);
        let written = match self.get(from.saturating_add(1)) {
            Some('A') => Some("\\A"),
            Some('z') => Some("\\z"),
            Some('b') => Some("(?-u:\\b)"),
            Some('B') => Some("(?-u:\\B)"),
            _ => None,
        };
        if let Some(written) = written {
            self.out.push_str(written);
            self.last = Last::Item;
            self.at = after;
            return Ok(());
        }
        match self.get(from.saturating_add(1)) {
            Some('C') => Err("invalid escape sequence: `\\C`".to_owned()),
            Some('Q') => {
                self.quote(after);
                Ok(())
            }
            Some('p' | 'P') => Err(unicode(&self.quoted(from, after))),
            Some(group) if perl(group, false).is_some() => {
                self.out.push_str(&perl(group, false).unwrap_or_default());
                self.last = Last::Item;
                self.at = after;
                Ok(())
            }
            _ => {
                let (character, end) = self.escaped(from)?;
                literal(&mut self.out, character);
                self.last = Last::Item;
                self.at = end;
                Ok(())
            }
        }
    }

    /// `\Q…\E` from `from`: every character up to `\E`, or to the end,
    /// stands for itself.
    fn quote(&mut self, from: usize) {
        let mut at = from;
        while let Some(character) = self.get(at) {
            if character == '\\' && self.get(at.saturating_add(1)) == Some('E') {
                at = at.saturating_add(2);
                break;
            }
            literal(&mut self.out, character);
            self.last = Last::Item;
            at = at.saturating_add(1);
        }
        if self.last == Last::Repeat {
            self.last = Last::Item;
        }
        self.at = at;
    }

    /// The character the escape at `from` stands for, as Go's `parseEscape`
    /// reads one, and where it ends.
    fn escaped(&self, from: usize) -> Result<(char, usize), String> {
        let Some(written) = self.get(from.saturating_add(1)) else {
            return Err("trailing backslash at end of expression: ``".to_owned());
        };
        let mut at = from.saturating_add(2);
        let invalid = |to: usize| format!("invalid escape sequence: `{}`", self.quoted(from, to));
        let octal = |at: usize| self.get(at).and_then(|digit| digit.to_digit(8));
        let value = match written {
            '1'..='7' if octal(at).is_none() => return Err(invalid(at)),
            '0'..='7' => {
                let mut value = written.to_digit(8).unwrap_or_default();
                for _ in 0..2 {
                    let Some(digit) = octal(at) else { break };
                    value = value.saturating_mul(8).saturating_add(digit);
                    at = at.saturating_add(1);
                }
                value
            }
            'x' => {
                let (value, end) = self.hex(at).ok_or_else(|| invalid(at.saturating_add(1)))?;
                at = end;
                value
            }
            'a' => 0x07,
            'f' => 0x0c,
            'n' => 0x0a,
            'r' => 0x0d,
            't' => 0x09,
            'v' => 0x0b,
            punctuation if punctuation.is_ascii() && !punctuation.is_ascii_alphanumeric() => {
                u32::from(punctuation)
            }
            _ => return Err(invalid(at)),
        };
        let character = char::from_u32(value).ok_or_else(|| invalid(at))?;
        Ok((character, at))
    }

    /// The hexadecimal escape after `\x` at `at`: two digits, or any number
    /// of them in braces, at least one, at most `10FFFF`.
    fn hex(&self, at: usize) -> Option<(u32, usize)> {
        if self.get(at)? != '{' {
            let high = self.get(at)?.to_digit(16)?;
            let low = self.get(at.saturating_add(1))?.to_digit(16)?;
            return Some((
                high.saturating_mul(16).saturating_add(low),
                at.saturating_add(2),
            ));
        }
        let mut value = 0_u32;
        let mut digits = 0_usize;
        let mut at = at.saturating_add(1);
        loop {
            let character = self.get(at)?;
            at = at.saturating_add(1);
            if character == '}' {
                return (digits > 0).then_some((value, at));
            }
            value = value
                .saturating_mul(16)
                .saturating_add(character.to_digit(16)?);
            if value > u32::from(char::MAX) {
                return None;
            }
            digits = digits.saturating_add(1);
        }
    }

    /// A class from `self.at`, as Go's `parseClass` reads one, written as a
    /// Rust class whose every member is an escape.
    fn class(&mut self) -> Result<String, String> {
        let from = self.at;
        let mut at = from.saturating_add(1);
        let mut class = String::from("[");
        if self.get(at) == Some('^') {
            class.push('^');
            at = at.saturating_add(1);
        }
        let missing = |parser: &Self| {
            format!(
                "missing closing ]: `{}`",
                parser.quoted(from, parser.characters.len())
            )
        };
        let mut first = true;
        loop {
            let Some(character) = self.get(at) else {
                return Err(missing(self));
            };
            if character == ']' && !first {
                class.push(']');
                self.at = at.saturating_add(1);
                return Ok(class);
            }
            first = false;
            let named = character == '[' && self.get(at.saturating_add(1)) == Some(':');
            if let Some(end) = if named { self.named_class(at)? } else { None } {
                class.push_str(&self.quoted(at, end));
                at = end;
                continue;
            }
            let next = self.get(at.saturating_add(1));
            if character == '\\' {
                if let Some('p' | 'P') = next {
                    return Err(unicode(&self.quoted(at, at.saturating_add(2))));
                }
                if let Some(within) = next.and_then(|group| perl(group, true)) {
                    class.push_str(&within);
                    at = at.saturating_add(2);
                    continue;
                }
            }
            let (low, after) = self.member(at).ok_or_else(|| missing(self))??;
            at = after;
            let mut high = low;
            let dash = self.get(at) == Some('-');
            if dash && self.get(at.saturating_add(1)).is_some_and(|end| end != ']') {
                let (end, after) = self
                    .member(at.saturating_add(1))
                    .ok_or_else(|| missing(self))??;
                if end < low {
                    return Err(format!(
                        "invalid character class range: `{}`",
                        self.quoted(at.saturating_sub(1), after)
                    ));
                }
                high = end;
                at = after;
            }
            push(&mut class, low);
            if high != low {
                class.push('-');
                push(&mut class, high);
            }
        }
    }

    /// The POSIX class `[:name:]` at `at`, where it ends; `None` where no
    /// `:]` closes it, and its `[` is a member.
    fn named_class(&self, at: usize) -> Result<Option<usize>, String> {
        let rest = self
            .characters
            .get(at.saturating_add(2)..)
            .unwrap_or_default();
        let Some(length) = rest.windows(2).position(|pair| pair == [':', ']']) else {
            return Ok(None);
        };
        let end = at
            .saturating_add(2)
            .saturating_add(length)
            .saturating_add(2);
        let name: String = rest.get(..length).unwrap_or_default().iter().collect();
        let bare = name.strip_prefix('^').unwrap_or(&name);
        if NAMED.contains(&bare) {
            Ok(Some(end))
        } else {
            Err(format!(
                "invalid character class range: `{}`",
                self.quoted(at, end)
            ))
        }
    }

    /// The member of a class at `at`, a character or an escape, and where it
    /// ends; `None` where the class ends first.
    fn member(&self, at: usize) -> Option<Result<(char, usize), String>> {
        let character = self.get(at)?;
        Some(if character == '\\' {
            self.escaped(at)
        } else {
            Ok((character, at.saturating_add(1)))
        })
    }
}

/// Why a Unicode class is not read.
fn unicode(written: &str) -> String {
    format!("Unicode classes are not read: `{written}`")
}

/// The ASCII class of Go's Perl class `\group`, written to stand alone or,
/// `within` a class, to be one of its members; `None` where `group` is none.
fn perl(group: char, within: bool) -> Option<String> {
    let (members, negated) = match group {
        'd' => ("0-9", false),
        'D' => ("0-9", true),
        's' => ("\\x{9}\\x{A}\\x{C}\\x{D}\\x{20}", false),
        'S' => ("\\x{9}\\x{A}\\x{C}\\x{D}\\x{20}", true),
        'w' => ("0-9A-Za-z_", false),
        'W' => ("0-9A-Za-z_", true),
        _ => return None,
    };
    Some(match (negated, within) {
        (false, true) => members.to_owned(),
        (false, false) => format!("[{members}]"),
        (true, _) => format!("[^{members}]"),
    })
}

/// `character` written to stand for itself in a Rust expression.
fn literal(out: &mut String, character: char) {
    if character.is_ascii_alphanumeric() {
        out.push(character);
    } else {
        push(out, character);
    }
}

/// `character` written as a hexadecimal escape, which stands for itself
/// anywhere, in a class too.
fn push(out: &mut String, character: char) {
    let _ = write!(out, "\\x{{{:X}}}", u32::from(character));
}

#[cfg(test)]
mod tests;
