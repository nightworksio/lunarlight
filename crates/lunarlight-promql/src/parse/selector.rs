//! The selectors of a query, and what is written after an expression to
//! move it in time.

use lunarlight_exposition::number;

use super::{Parser, length};
use crate::ast::{Expr, Extended, Length, Moment, Node, Pin, Select, Subquery};
use crate::error::Kind;
use crate::function::Type;
use crate::labels::NAME;
use crate::lex::{Fault, Token};
use crate::matcher::{Comparison, Matcher};

impl Parser<'_> {
    /// The selector at `at` of the metric `name`, which was read, or of
    /// whatever the braces that are next say.
    pub(super) fn selector(&mut self, name: Option<String>, at: usize) -> Result<Expr, Fault> {
        let mut matchers = Vec::new();
        if self.takes("{") {
            while !self.takes("}") {
                matchers.push(self.matcher()?);
                if !self.sees("}") {
                    self.wants(",")?;
                }
            }
        }
        let wrong = match name {
            // A name before the braces and one within them are two.
            Some(name) => {
                let twice = matchers.iter().any(|matcher| matcher.name() == NAME);
                matchers.push(Matcher::metric(name));
                twice
            }
            // A selector that every series matches would read them all.
            None => matchers.iter().all(|matcher| matcher.takes("")),
        };
        if wrong {
            return Err((Kind::Selector, at));
        }
        let id = self.selectors;
        self.selectors = id.saturating_add(1);
        let select = Select {
            id,
            matchers,
            moment: Moment::default(),
            extended: None,
        };
        self.made(at, Type::Vector, 0, Node::Select(select))
    }

    /// One matcher between braces: a label, a comparison and a text, or a
    /// metric's name between quotes.
    fn matcher(&mut self) -> Result<Matcher, Fault> {
        let label = if let Token::Name(_) = self.token() {
            self.spelled()
        } else {
            let text = self.text()?;
            if self.sees(",") || self.sees("}") {
                return Ok(Matcher::metric(text));
            }
            text
        };
        let comparison = match self.token() {
            Token::Sign("=") => Comparison::Equal,
            Token::Sign("!=") => Comparison::NotEqual,
            Token::Sign("=~") => Comparison::Matches,
            Token::Sign("!~") => Comparison::MatchesNot,
            _ => return self.unwritten(),
        };
        self.go();
        let at = self.at();
        let value = self.text()?;
        let made = match comparison {
            Comparison::Equal | Comparison::NotEqual => Matcher::new(label, comparison, value, 0),
            Comparison::Matches | Comparison::MatchesNot => {
                self.compiled(|most| Matcher::new(label, comparison, value, most))
            }
        };
        made.map_err(|kind| (kind, at))
    }

    /// `of` with every range, `offset`, `@`, `anchored` and `smoothed` that
    /// follows it.
    pub(super) fn modified(&mut self, mut of: Expr) -> Result<Expr, Fault> {
        loop {
            let at = self.at();
            let misplaced = (Kind::Modifier, at);
            if self.takes("[") {
                of = self.ranged(of, at)?;
            } else if self.word(&["offset"]).is_some() {
                let offset = self.offset()?;
                let moment = moment(&mut of).ok_or(misplaced)?;
                // Prometheus reads an offset of none as one not given.
                if !matches!(moment.offset, None | Some(Length::Seconds(0.0))) {
                    return Err(misplaced);
                }
                moment.offset = Some(offset);
            } else if self.takes("@") {
                let pin = self.pin(misplaced)?;
                let moment = moment(&mut of).ok_or(misplaced)?;
                if moment.pin.replace(pin).is_some() {
                    return Err(misplaced);
                }
            } else if let Some(word) = self.word(&["anchored", "smoothed"]) {
                let extended = if word == "anchored" {
                    Extended::Anchored
                } else {
                    Extended::Smoothed
                };
                let (Node::Select(select) | Node::Range(select, _)) = &mut of.node else {
                    return Err(misplaced);
                };
                if *select.extended.get_or_insert(extended) != extended {
                    return Err(misplaced);
                }
            } else {
                return Ok(of);
            }
        }
    }

    /// `of` over the range whose `[`, at `at`, was read.
    fn ranged(&mut self, of: Expr, at: usize) -> Result<Expr, Fault> {
        let range = self.positive()?;
        if self.takes(":") {
            let step = if self.sees("]") {
                None
            } else {
                Some(self.positive()?)
            };
            self.wants("]")?;
            super::typed(&of, Type::Vector)?;
            let (from, within) = (of.at, of.depth);
            let subquery = Subquery {
                of,
                range,
                step,
                moment: Moment::default(),
            };
            return self.made(
                from,
                Type::Matrix,
                within,
                Node::Subquery(Box::new(subquery)),
            );
        }
        self.wants("]")?;
        match of.node {
            Node::Select(select)
                if select.moment.offset.is_none() && select.moment.pin.is_none() =>
            {
                self.made(of.at, Type::Matrix, 0, Node::Range(select, range))
            }
            _ => Err((Kind::Modifier, at)),
        }
    }

    /// The moment after an `@`, one that is none being `misplaced`.
    fn pin(&mut self, misplaced: Fault) -> Result<Pin, Fault> {
        if let Some(word) = self.word(&["start", "end"]) {
            self.wants("(")?;
            self.wants(")")?;
            return Ok(if word == "start" {
                Pin::Start
            } else {
                Pin::End
            });
        }
        let negative = self.takes("-");
        if !negative {
            self.takes("+");
        }
        let seconds = match self.token() {
            Token::Number(value) => *value,
            Token::Length(milliseconds) => length::seconds(*milliseconds),
            _ => return self.unwritten(),
        };
        self.go();
        let signed = if negative { -seconds } else { seconds };
        number::whole((signed * 1000.0).round())
            .map(Pin::At)
            .ok_or(misplaced)
    }
}

/// The moment `of` looks at, where it is a selector or a subquery.
fn moment(of: &mut Expr) -> Option<&mut Moment> {
    match &mut of.node {
        Node::Select(select) | Node::Range(select, _) => Some(&mut select.moment),
        Node::Subquery(subquery) => Some(&mut subquery.moment),
        _ => None,
    }
}
