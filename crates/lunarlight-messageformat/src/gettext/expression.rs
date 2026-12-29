//! The C expression of a `Plural-Forms` header: read, written and evaluated as
//! GNU gettext does.
//!
//! The grammar is that of gettext's `plural.y`. Every operator is C's, with
//! C's precedence, from the loosest: `?:`, which groups from the right, then
//! `||`, `&&`, `==` `!=`, `<` `>` `<=` `>=`, `+` `-` and `*` `/` `%`, which
//! group from the left, and `!`, which binds tightest. There is no unary minus
//! and no bitwise operator. Space and tab may stand between any two tokens. A
//! number is decimal even with a zero before it, because gettext reads its
//! digits itself rather than as C would, as octal.

use std::fmt;

use super::{EvaluationError, PluralFormsError, PluralFormsErrorKind, blank, leading, plus};
use crate::{PluralFormsExpected, Span};

/// An expression of the count `n`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Node {
    /// The count.
    N,
    /// A number as it is written.
    Number(u64),
    /// `!a`: 1 where `a` is 0, and 0 otherwise.
    Not(Box<Node>),
    /// `a op b`.
    Binary(Box<Node>, Operator, Box<Node>),
    /// `a ? b : c`.
    Choice(Box<Node>, Box<Node>, Box<Node>),
}

/// An operator between two operands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Operator {
    Or,
    And,
    Equal,
    NotEqual,
    Less,
    Greater,
    LessOrEqual,
    GreaterOrEqual,
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
}

/// The operators as they are written. One that begins another, such as `<`
/// of `<=`, comes after it, so that the longer one is found first.
const OPERATORS: [(&str, Operator); 13] = [
    ("||", Operator::Or),
    ("&&", Operator::And),
    ("==", Operator::Equal),
    ("!=", Operator::NotEqual),
    ("<=", Operator::LessOrEqual),
    (">=", Operator::GreaterOrEqual),
    ("<", Operator::Less),
    (">", Operator::Greater),
    ("+", Operator::Add),
    ("-", Operator::Subtract),
    ("*", Operator::Multiply),
    ("/", Operator::Divide),
    ("%", Operator::Remainder),
];

/// How tightly a choice binds: the loosest of all.
const CHOICE: u8 = 0;
/// How tightly `!` binds, tighter than every operator between two operands.
const NOT: u8 = 7;
/// How tightly `n` and a number bind: nothing comes apart from them.
const LEAF: u8 = 8;

impl Operator {
    /// How tightly it binds, from 1 for `||` to 6 for `*`.
    fn level(self) -> u8 {
        match self {
            Self::Or => 1,
            Self::And => 2,
            Self::Equal | Self::NotEqual => 3,
            Self::Less | Self::Greater | Self::LessOrEqual | Self::GreaterOrEqual => 4,
            Self::Add | Self::Subtract => 5,
            Self::Multiply | Self::Divide | Self::Remainder => 6,
        }
    }

    /// Whether it holds one value to another: `==`, `!=`, `<`, `>`, `<=`
    /// and `>=`.
    fn compares(self) -> bool {
        matches!(self.level(), 3 | 4)
    }

    fn written(self) -> &'static str {
        OPERATORS
            .iter()
            .find_map(|(written, operator)| (*operator == self).then_some(*written))
            .unwrap_or_default()
    }

    /// Its value for two values. Every operation is on 64-bit unsigned
    /// numbers, wrapping around as C's `unsigned long` does, so `0 - 1` is
    /// the largest one. A truth is 1 and a falsehood 0.
    fn apply(self, left: u64, right: u64) -> Result<u64, EvaluationError> {
        Ok(match self {
            Self::Or => u64::from(left != 0 || right != 0),
            Self::And => u64::from(left != 0 && right != 0),
            Self::Equal => u64::from(left == right),
            Self::NotEqual => u64::from(left != right),
            Self::Less => u64::from(left < right),
            Self::Greater => u64::from(left > right),
            Self::LessOrEqual => u64::from(left <= right),
            Self::GreaterOrEqual => u64::from(left >= right),
            Self::Add => left.wrapping_add(right),
            Self::Subtract => left.wrapping_sub(right),
            Self::Multiply => left.wrapping_mul(right),
            Self::Divide => left
                .checked_div(right)
                .ok_or(EvaluationError::DivisionByZero)?,
            Self::Remainder => left
                .checked_rem(right)
                .ok_or(EvaluationError::DivisionByZero)?,
        })
    }
}

impl Node {
    /// The most bytes a node is written in: the digits of the largest
    /// number. An operator is written in fewer, with the space on each side
    /// of it and the parentheses around it: `!` in 1, an operator between
    /// two operands in 6 at most, and the `?` and `:` of a choice in 8.
    pub(crate) const WIDEST: usize = 20;

    /// How tightly it binds, which says where it needs parentheses.
    fn level(&self) -> u8 {
        match self {
            Self::N | Self::Number(_) => LEAF,
            Self::Not(_) => NOT,
            Self::Binary(_, operator, _) => operator.level(),
            Self::Choice(..) => CHOICE,
        }
    }

    /// Its value for the count `n`, `depth` nodes deep at most.
    ///
    /// The order is gettext's: the left operand first, the right one only
    /// where `||` and `&&` need it, and only the branch of a choice that is
    /// taken. So `n == 0 || 1 / n` divides by nothing, and a node deeper than
    /// `depth` fails only where it is reached.
    pub(crate) fn value(&self, n: u64, depth: usize) -> Result<u64, EvaluationError> {
        let depth = depth.checked_sub(1).ok_or(EvaluationError::TooDeep)?;
        match self {
            Self::N => Ok(n),
            Self::Number(number) => Ok(*number),
            Self::Not(inner) => Ok(u64::from(inner.value(n, depth)? == 0)),
            Self::Choice(condition, then, otherwise) => {
                if condition.value(n, depth)? == 0 {
                    otherwise.value(n, depth)
                } else {
                    then.value(n, depth)
                }
            }
            Self::Binary(left, operator, right) => {
                let left = left.value(n, depth)?;
                match (operator, left) {
                    (Operator::Or, 1..) => return Ok(1),
                    (Operator::And, 0) => return Ok(0),
                    _ => {}
                }
                operator.apply(left, right.value(n, depth)?)
            }
        }
    }

    /// How its value goes on for ever: a period, and the count from which
    /// the value of a count is that of the count a period on. None where
    /// nothing in its shape says so.
    ///
    /// A remainder of the count is the same a modulus on, and the count
    /// held to a number is the same for every count past the number. What
    /// is made of such values alone goes on by the period of them all, from
    /// the furthest of their numbers. The count taken as a value, as in
    /// `n + 1`, does not go on at all.
    pub(crate) fn turns(&self) -> Option<(u64, u64)> {
        match self {
            Self::N => None,
            Self::Number(_) => Some((1, 0)),
            Self::Not(inner) => inner.turns(),
            Self::Choice(condition, then, otherwise) => {
                both(both(condition.turns(), then.turns()), otherwise.turns())
            }
            Self::Binary(left, operator, right) => {
                match (left.as_ref(), operator, right.as_ref()) {
                    (Self::N, Operator::Remainder, Self::Number(modulus @ 1..)) => {
                        Some((*modulus, 0))
                    }
                    (Self::N, held, Self::Number(number))
                    | (Self::Number(number), held, Self::N)
                        if held.compares() =>
                    {
                        Some((1, number.saturating_add(1)))
                    }
                    _ => both(left.turns(), right.turns()),
                }
            }
        }
    }

    /// Writes it, with a parenthesis only where C needs one.
    fn write(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::N => f.write_str("n"),
            Self::Number(number) => write!(f, "{number}"),
            Self::Not(inner) => {
                f.write_str("!")?;
                inner.write_within(f, inner.level() < NOT)
            }
            Self::Binary(left, operator, right) => {
                let level = operator.level();
                left.write_within(f, left.level() < level)?;
                write!(f, " {} ", operator.written())?;
                right.write_within(f, right.level() <= level)
            }
            Self::Choice(condition, then, otherwise) => {
                condition.write_within(f, condition.level() == CHOICE)?;
                f.write_str(" ? ")?;
                then.write(f)?;
                f.write_str(" : ")?;
                otherwise.write(f)
            }
        }
    }

    fn write_within(&self, f: &mut fmt::Formatter<'_>, parenthesised: bool) -> fmt::Result {
        if parenthesised {
            f.write_str("(")?;
            self.write(f)?;
            f.write_str(")")
        } else {
            self.write(f)
        }
    }
}

/// A period of what has both periods: the one the other divides, or their
/// product, which is past no number for the moduli rules are written with.
pub(crate) fn common(one: u64, other: u64) -> u64 {
    if one.checked_rem(other) == Some(0) {
        one
    } else if other.checked_rem(one) == Some(0) {
        other
    } else {
        one.saturating_mul(other)
    }
}

/// How what is made of two values goes on: by the period of both, from the
/// further of their counts.
fn both(one: Option<(u64, u64)>, other: Option<(u64, u64)>) -> Option<(u64, u64)> {
    let ((period, from), (second, after)) = (one?, other?);
    Some((common(period, second), from.max(after)))
}

impl fmt::Display for Node {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write(f)
    }
}

/// Reads an expression, from its first byte to its last.
pub(crate) struct Parser<'t> {
    text: &'t str,
    /// Where the next byte is, in `text`.
    at: usize,
    /// Where `text` is in what the caller gave, so that a place is in that.
    base: usize,
    /// How many nodes were read.
    nodes: usize,
    /// How many parentheses, `!` and `?` are open.
    open: usize,
}

/// The most nodes an expression may have: `n`, numbers and operators.
const MOST_NODES: usize = super::PluralForms::MOST_NODES;
/// The most parentheses, `!` and `?` that may be open at once.
const MOST_DEPTH: usize = super::PluralForms::MOST_DEPTH;

impl<'t> Parser<'t> {
    /// Reads all of `text`, which begins at `base` in what the caller gave.
    pub(crate) fn read(text: &'t str, base: usize) -> Result<Node, PluralFormsError> {
        let mut parser = Self {
            text,
            at: 0,
            base,
            nodes: 0,
            open: 0,
        };
        let node = parser.choice()?;
        parser.blank();
        if parser.at < text.len() {
            return Err(parser.expected(PluralFormsExpected::Operator));
        }
        Ok(node)
    }

    fn rest(&self) -> &'t str {
        self.text.get(self.at..).unwrap_or_default()
    }

    /// Passes over the next `bytes`.
    fn pass(&mut self, bytes: usize) {
        self.at = plus(self.at, bytes);
    }

    /// Passes over space and tab, the blanks gettext passes over.
    fn blank(&mut self) {
        self.pass(leading(self.rest(), blank));
    }

    /// Passes over `wanted` when it is next.
    fn eat(&mut self, wanted: char) -> bool {
        let next = self.rest().starts_with(wanted);
        self.pass(usize::from(next));
        next
    }

    fn error(&self, kind: PluralFormsErrorKind, span: Span) -> PluralFormsError {
        PluralFormsError {
            reason: kind,
            span: plus(self.base, span.start)..plus(self.base, span.end),
        }
    }

    /// The error that something else should be next: at its next character,
    /// or at the end.
    fn expected(&self, expected: PluralFormsExpected) -> PluralFormsError {
        let width = self.rest().chars().next().map_or(0, char::len_utf8);
        let kind = PluralFormsErrorKind::Syntax { expected };
        self.error(kind, self.at..plus(self.at, width))
    }

    /// Counts the node from `at` to where reading is. There is at most one
    /// to a byte, so the count never reaches its bound.
    fn count(&mut self, at: usize) -> Result<(), PluralFormsError> {
        self.nodes = self.nodes.saturating_add(1);
        if self.nodes > MOST_NODES {
            return Err(self.error(PluralFormsErrorKind::TooMany, at..self.at));
        }
        Ok(())
    }

    /// Opens the `(`, `!` or `?` at `at`. There is at most one open to a
    /// byte, so the count never reaches its bound.
    fn enter(&mut self, at: usize) -> Result<(), PluralFormsError> {
        self.open = self.open.saturating_add(1);
        if self.open > MOST_DEPTH {
            return Err(self.error(PluralFormsErrorKind::TooDeep, at..plus(at, 1)));
        }
        Ok(())
    }

    /// Closes what [`enter`](Self::enter) opened, so the count is above 0.
    fn leave(&mut self) {
        self.open = self.open.saturating_sub(1);
    }

    /// `a ? b : c`, or what binds more tightly. A `?` is open until its last
    /// branch is read.
    fn choice(&mut self) -> Result<Node, PluralFormsError> {
        let condition = self.binary(1)?;
        self.blank();
        let at = self.at;
        if !self.eat('?') {
            return Ok(condition);
        }
        self.count(at)?;
        self.enter(at)?;
        let then = self.choice()?;
        self.blank();
        if !self.eat(':') {
            return Err(self.expected(PluralFormsExpected::Colon));
        }
        let otherwise = self.choice()?;
        self.leave();
        Ok(Node::Choice(
            Box::new(condition),
            Box::new(then),
            Box::new(otherwise),
        ))
    }

    /// The operators of `level` and those that bind more tightly, grouped from
    /// the left.
    fn binary(&mut self, level: u8) -> Result<Node, PluralFormsError> {
        let mut left = self.unary()?;
        loop {
            self.blank();
            let rest = self.rest();
            let Some((written, operator)) = OPERATORS
                .iter()
                .find(|(written, operator)| rest.starts_with(written) && operator.level() >= level)
            else {
                return Ok(left);
            };
            let at = self.at;
            self.pass(written.len());
            self.count(at)?;
            // A level is at most 6.
            let right = self.binary(operator.level().saturating_add(1))?;
            left = Node::Binary(Box::new(left), *operator, Box::new(right));
        }
    }

    /// `!a`, `(a)`, `n` or a number. A `!` is open until its operand is read,
    /// and a `(` until its `)`.
    fn unary(&mut self) -> Result<Node, PluralFormsError> {
        self.blank();
        let at = self.at;
        let rest = self.rest();
        if rest.starts_with('!') && !rest.starts_with("!=") {
            self.pass(1);
            self.count(at)?;
            self.enter(at)?;
            let inner = self.unary()?;
            self.leave();
            return Ok(Node::Not(Box::new(inner)));
        }
        if self.eat('(') {
            self.enter(at)?;
            let inner = self.choice()?;
            self.blank();
            if !self.eat(')') {
                return Err(self.expected(PluralFormsExpected::Close));
            }
            self.leave();
            return Ok(inner);
        }
        if self.eat('n') {
            self.count(at)?;
            return Ok(Node::N);
        }
        let digits = leading(rest, |c| c.is_ascii_digit());
        if digits == 0 {
            return Err(self.expected(PluralFormsExpected::Operand));
        }
        self.pass(digits);
        self.count(at)?;
        let number = rest.get(..digits).and_then(|digits| digits.parse().ok());
        let number =
            number.ok_or_else(|| self.error(PluralFormsErrorKind::TooLarge, at..self.at))?;
        Ok(Node::Number(number))
    }
}

#[cfg(test)]
mod tests;
