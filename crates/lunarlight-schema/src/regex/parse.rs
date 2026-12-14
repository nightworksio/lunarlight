//! A pattern read as ECMA-262 reads one with the `u` flag, in the part
//! this reader takes.
//!
//! The `u` flag is what JSON Schema asks for, and it is the stricter
//! grammar: a `{` that starts no count, an escape of a letter that means
//! nothing and a `]` on its own are mistakes rather than characters, so a
//! pattern means one thing or is refused. Lookaround, backreferences, named
//! backreferences and Unicode properties are refused too: each needs a
//! machine that is not linear in the text, or tables this reader does not
//! carry.

use super::{Assertion, Class};

/// The most groups open within each other. The pattern is read a call for
/// each, so this bounds the stack, and no pattern written for a value
/// nests deeper.
pub(super) const MOST_GROUPS: usize = 64;

/// A pattern, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Node {
    /// Nothing: an empty alternative.
    Empty,
    /// One character of a set.
    Class(Class),
    /// A place between characters.
    Assert(Assertion),
    /// One after the other.
    Concat(Vec<Node>),
    /// One of them.
    Alternate(Vec<Node>),
    /// At least `least` and at most `most` of it, any number where `most`
    /// is `None`.
    Repeat {
        node: Box<Node>,
        least: u32,
        most: Option<u32>,
    },
}

/// A pattern that is not taken: not a regular expression, or one that uses
/// a part that is not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Untaken;

/// The characters ECMA-262 calls syntax characters, which an escape writes
/// as themselves, with `/`.
const SYNTAX: &str = "^$\\.*+?()[]{}|/";

/// `pattern`, read.
pub(super) fn parse(pattern: &str) -> Result<Node, Untaken> {
    let mut reader = Reader {
        chars: pattern.chars().collect(),
        at: 0,
        groups: 0,
    };
    let node = reader.disjunction()?;
    if reader.at < reader.chars.len() {
        return Err(Untaken);
    }
    Ok(node)
}

/// Where the reading is.
struct Reader {
    chars: Vec<char>,
    at: usize,
    groups: usize,
}

/// A character of a class, or a set of them that `\d` and its kind name.
enum Atom {
    One(u32),
    Set(Class),
}

impl Reader {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn peek_second(&self) -> Option<char> {
        self.chars.get(self.at.saturating_add(1)).copied()
    }

    fn next(&mut self) -> Option<char> {
        let found = self.peek()?;
        self.at = self.at.saturating_add(1);
        Some(found)
    }

    fn eat(&mut self, wanted: char) -> bool {
        if self.peek() == Some(wanted) {
            self.at = self.at.saturating_add(1);
            return true;
        }
        false
    }

    /// Alternatives between `|`.
    fn disjunction(&mut self) -> Result<Node, Untaken> {
        let mut alternatives = vec![self.alternative()?];
        while self.eat('|') {
            alternatives.push(self.alternative()?);
        }
        Ok(if alternatives.len() == 1 {
            alternatives.pop().unwrap_or(Node::Empty)
        } else {
            Node::Alternate(alternatives)
        })
    }

    /// Terms one after the other, up to a `|`, a `)` or the end.
    fn alternative(&mut self) -> Result<Node, Untaken> {
        let mut terms = Vec::new();
        while let Some(next) = self.peek() {
            if next == '|' || next == ')' {
                break;
            }
            terms.push(self.term()?);
        }
        Ok(match terms.len() {
            0 => Node::Empty,
            1 => terms.pop().unwrap_or(Node::Empty),
            _ => Node::Concat(terms),
        })
    }

    /// An assertion, or an atom and the count it is repeated by.
    fn term(&mut self) -> Result<Node, Untaken> {
        let atom = match self.next().ok_or(Untaken)? {
            '^' => return self.unrepeated(Node::Assert(Assertion::Start)),
            '$' => return self.unrepeated(Node::Assert(Assertion::End)),
            '\\' => match self.peek() {
                Some('b') => {
                    self.at = self.at.saturating_add(1);
                    return self.unrepeated(Node::Assert(Assertion::Word));
                }
                Some('B') => {
                    self.at = self.at.saturating_add(1);
                    return self.unrepeated(Node::Assert(Assertion::NotWord));
                }
                _ => match self.atom_escape()? {
                    Atom::One(one) => Node::Class(Class::one(one)),
                    Atom::Set(set) => Node::Class(set),
                },
            },
            '(' => self.group()?,
            '.' => Node::Class(Class::dot()),
            '[' => Node::Class(self.class()?),
            '*' | '+' | '?' | '{' | '}' | ']' => return Err(Untaken),
            other => Node::Class(Class::one(u32::from(other))),
        };
        self.repeated(atom)
    }

    /// An assertion, which nothing may repeat.
    fn unrepeated(&self, node: Node) -> Result<Node, Untaken> {
        match self.peek() {
            Some('*' | '+' | '?' | '{') => Err(Untaken),
            _ => Ok(node),
        }
    }

    /// `atom` with the count after it, if one follows.
    fn repeated(&mut self, atom: Node) -> Result<Node, Untaken> {
        let (least, most) = match self.peek() {
            Some('*') => (0, None),
            Some('+') => (1, None),
            Some('?') => (0, Some(1)),
            Some('{') => {
                self.at = self.at.saturating_add(1);
                let least = self.count().ok_or(Untaken)?;
                let most = if self.eat(',') {
                    if self.peek() == Some('}') {
                        None
                    } else {
                        Some(self.count().ok_or(Untaken)?)
                    }
                } else {
                    Some(least)
                };
                if self.peek() != Some('}') || most.is_some_and(|most| most < least) {
                    return Err(Untaken);
                }
                (least, most)
            }
            _ => return Ok(atom),
        };
        self.at = self.at.saturating_add(1);
        // A lazy count matches the same texts as a greedy one, and only
        // whether the text matches is asked.
        self.eat('?');
        Ok(Node::Repeat {
            node: Box::new(atom),
            least,
            most,
        })
    }

    /// Decimal digits, held at `u32::MAX` where they pass it.
    fn count(&mut self) -> Option<u32> {
        let mut value: Option<u32> = None;
        while let Some(digit) = self.peek().and_then(|next| next.to_digit(10)) {
            self.at = self.at.saturating_add(1);
            value = Some(value.unwrap_or(0).saturating_mul(10).saturating_add(digit));
        }
        value
    }

    /// A group, after its `(`: one that captures, one that does not, or a
    /// named one, each read alike, since nothing is captured.
    fn group(&mut self) -> Result<Node, Untaken> {
        if self.eat('?') {
            match self.next() {
                Some(':') => {}
                Some('<') if !matches!(self.peek(), Some('=' | '!')) => self.group_name()?,
                _ => return Err(Untaken),
            }
        }
        if self.groups >= MOST_GROUPS {
            return Err(Untaken);
        }
        self.groups = self.groups.saturating_add(1);
        let inner = self.disjunction()?;
        self.groups = self.groups.saturating_sub(1);
        if !self.eat(')') {
            return Err(Untaken);
        }
        Ok(inner)
    }

    /// A group's name and the `>` after it: an ASCII letter, `_` or `$`,
    /// then those or digits.
    fn group_name(&mut self) -> Result<(), Untaken> {
        let starts = |one: char| one.is_ascii_alphabetic() || one == '_' || one == '$';
        if !self.peek().is_some_and(starts) {
            return Err(Untaken);
        }
        while self
            .peek()
            .is_some_and(|one| starts(one) || one.is_ascii_digit())
        {
            self.at = self.at.saturating_add(1);
        }
        if self.eat('>') { Ok(()) } else { Err(Untaken) }
    }

    /// An escape outside a class, after its `\`, but `\b` and `\B`.
    fn atom_escape(&mut self) -> Result<Atom, Untaken> {
        let escaped = self.next().ok_or(Untaken)?;
        if let Some(set) = Class::escaped(escaped) {
            return Ok(Atom::Set(set));
        }
        if matches!(escaped, '1'..='9' | 'k' | 'p' | 'P') {
            return Err(Untaken);
        }
        self.character_escape(escaped).map(Atom::One)
    }

    /// The character an escape names, after its `\`, which is not a class
    /// of them.
    fn character_escape(&mut self, escaped: char) -> Result<u32, Untaken> {
        match escaped {
            'f' => Ok(0x0c),
            'n' => Ok(0x0a),
            'r' => Ok(0x0d),
            't' => Ok(0x09),
            'v' => Ok(0x0b),
            'c' => match self.next() {
                Some(letter) if letter.is_ascii_alphabetic() => {
                    Ok(u32::from(letter).wrapping_rem(32))
                }
                _ => Err(Untaken),
            },
            '0' if !self.peek().is_some_and(|next| next.is_ascii_digit()) => Ok(0),
            'x' => self.hex(2),
            'u' => self.unicode(),
            other if SYNTAX.contains(other) => Ok(u32::from(other)),
            _ => Err(Untaken),
        }
    }

    /// Exactly `digits` hexadecimal digits.
    fn hex(&mut self, digits: usize) -> Result<u32, Untaken> {
        let mut value: u32 = 0;
        for _ in 0..digits {
            let digit = self
                .next()
                .and_then(|next| next.to_digit(16))
                .ok_or(Untaken)?;
            value = value.wrapping_mul(16).wrapping_add(digit);
        }
        Ok(value)
    }

    /// What follows `\u`: four hexadecimal digits, two such escapes that
    /// are a surrogate pair, read as the one character they write, or
    /// digits in braces up to U+10FFFF.
    fn unicode(&mut self) -> Result<u32, Untaken> {
        if self.eat('{') {
            let mut value: u32 = 0;
            let mut any = false;
            while let Some(digit) = self.peek().and_then(|next| next.to_digit(16)) {
                self.at = self.at.saturating_add(1);
                value = value.saturating_mul(16).saturating_add(digit);
                any = true;
            }
            if !any || value > 0x10_ffff || !self.eat('}') {
                return Err(Untaken);
            }
            return Ok(value);
        }
        let high = self.hex(4)?;
        if (0xd800..0xdc00).contains(&high)
            && self.peek() == Some('\\')
            && self.peek_second() == Some('u')
        {
            let back = self.at;
            self.at = self.at.saturating_add(2);
            match self.hex(4) {
                Ok(low) if (0xdc00..0xe000).contains(&low) => {
                    let high = high.wrapping_sub(0xd800);
                    let low = low.wrapping_sub(0xdc00);
                    return Ok(0x1_0000_u32
                        .wrapping_add(high.wrapping_mul(0x400))
                        .wrapping_add(low));
                }
                _ => self.at = back,
            }
        }
        Ok(high)
    }

    /// A class, after its `[`.
    fn class(&mut self) -> Result<Class, Untaken> {
        let negated = self.eat('^');
        let mut ranges = Vec::new();
        loop {
            let first = self.next().ok_or(Untaken)?;
            if first == ']' {
                break;
            }
            let atom = self.class_atom(first)?;
            let dash_follows =
                self.peek() == Some('-') && self.peek_second().is_some_and(|after| after != ']');
            if dash_follows {
                self.at = self.at.saturating_add(1);
                let last = self.next().ok_or(Untaken)?;
                let (Atom::One(low), Atom::One(high)) = (atom, self.class_atom(last)?) else {
                    return Err(Untaken);
                };
                if low > high {
                    return Err(Untaken);
                }
                ranges.push((low, high));
            } else {
                match atom {
                    Atom::One(one) => ranges.push((one, one)),
                    Atom::Set(set) => ranges.extend(set.ranges()),
                }
            }
        }
        let class = Class::of(ranges);
        Ok(if negated { class.complement() } else { class })
    }

    /// One character of a class, or a set an escape names.
    fn class_atom(&mut self, first: char) -> Result<Atom, Untaken> {
        if first != '\\' {
            return Ok(Atom::One(u32::from(first)));
        }
        let escaped = self.next().ok_or(Untaken)?;
        if let Some(set) = Class::escaped(escaped) {
            return Ok(Atom::Set(set));
        }
        match escaped {
            'b' => Ok(Atom::One(0x08)),
            '-' => Ok(Atom::One(u32::from('-'))),
            'B' | '1'..='9' | 'k' | 'p' | 'P' => Err(Untaken),
            other => self.character_escape(other).map(Atom::One),
        }
    }
}
