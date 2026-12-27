//! The lengths of time in a query, which may be worked out from others.

use lunarlight_exposition::number::double;

use super::{POWER, Parser, arithmetic};
use crate::ast::Length;
use crate::error::Kind;
use crate::lex::{Fault, Token};
use crate::word::within_longest;

/// How strongly the operator that holds its operands least does here.
const SUM: u8 = 4;

/// `milliseconds` in seconds.
pub(super) fn seconds(milliseconds: i64) -> f64 {
    double(milliseconds) / 1000.0
}

/// A length as it is read: itself, and how deep it nests.
type Read = (Length, usize);

impl Parser<'_> {
    /// A length of time in brackets, which is more than none.
    pub(super) fn positive(&mut self) -> Result<Length, Fault> {
        let at = self.at();
        match self.length(SUM)?.0 {
            Length::Seconds(seconds) if seconds <= 0.0 => Err((Kind::Duration, at)),
            length => Ok(length),
        }
    }

    /// The length of time after `offset`. One worked out from others stands
    /// between parentheses, or starts with one that does.
    pub(super) fn offset(&mut self) -> Result<Length, Fault> {
        if self.sees("(") {
            return Ok(self.length(SUM)?.0);
        }
        let from = self.next;
        let negative = self.takes("-");
        if negative || self.takes("+") {
            if self.sees("-") || self.sees("+") {
                self.next = from;
                return Ok(self.length(SUM)?.0);
            }
            let (length, _) = self.one_length()?;
            return Ok(if negative { negated(length) } else { length });
        }
        Ok(self.one_length()?.0)
    }

    /// A length, up to an operator that holds its operands less than
    /// `weakest` does.
    fn length(&mut self, weakest: u8) -> Result<Read, Fault> {
        let level = self.level;
        self.enter()?;
        let negative = self.takes("-");
        let (mut left, mut depth) = if negative || self.takes("+") {
            let (length, within) = self.length(POWER)?;
            let depth = self.deeper(within)?;
            (if negative { negated(length) } else { length }, depth)
        } else {
            self.one_length()?
        };
        while let Token::Sign(sign) = self.token() {
            let Some((by, strength)) = arithmetic(sign).filter(|(_, it)| *it >= weakest) else {
                break;
            };
            let at = self.at();
            self.go();
            let (right, within) = self.length(if strength == POWER {
                strength
            } else {
                strength.saturating_add(1)
            })?;
            if by.divides() && matches!(right, Length::Seconds(seconds) if seconds == 0.0) {
                return Err((Kind::Duration, at));
            }
            // Each operator puts what is before it one level deeper.
            depth = self.deeper(depth.max(within))?;
            left = Length::Both(by, Box::new(left), Box::new(right));
        }
        self.level = level;
        Ok((left, depth))
    }

    /// A length with no operator of its own.
    fn one_length(&mut self) -> Result<Read, Fault> {
        let at = self.at();
        let written = match self.token() {
            Token::Number(value) => *value,
            Token::Length(milliseconds) => seconds(*milliseconds),
            Token::Sign("(") => {
                self.go();
                let (length, within) = self.length(SUM)?;
                self.wants(")")?;
                return Ok((Length::Paren(Box::new(length)), self.deeper(within)?));
            }
            Token::Word(_) => return self.worked_out(),
            _ => return self.unwritten(),
        };
        if !within_longest(written) {
            return Err((Kind::Duration, at));
        }
        self.go();
        Ok((Length::Seconds(written), 1))
    }

    /// A length one of the functions for them answers.
    fn worked_out(&mut self) -> Result<Read, Fault> {
        let Some(word) = self.word(&["step", "range", "min_of", "max_of"]) else {
            return self.unwritten();
        };
        self.wants("(")?;
        let read = match word {
            "step" => (Length::Step, 1),
            "range" => (Length::Range, 1),
            _ => {
                let (one, before) = self.length(SUM)?;
                self.wants(",")?;
                let (other, after) = self.length(SUM)?;
                let depth = self.deeper(before.max(after))?;
                let picked = Length::Pick(word == "max_of", Box::new(one), Box::new(other));
                (picked, depth)
            }
        };
        self.wants(")")?;
        Ok(read)
    }
}

/// `length` the other way round.
fn negated(length: Length) -> Length {
    match length {
        Length::Seconds(seconds) => Length::Seconds(-seconds),
        length => Length::Negative(Box::new(length)),
    }
}
