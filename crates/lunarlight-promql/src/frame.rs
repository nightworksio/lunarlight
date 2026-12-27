//! When a query is asked, and which moments each part of it looks at.

use lunarlight_exposition::number::{double, whole};

use crate::ast::{Expr, Extended, Length, Moment, Node, Pin, Select, Subquery};
use crate::error::Kind;
use crate::lex::Fault;
use crate::matcher::Matcher;
use crate::sums::arithmetic;
use crate::word::within_longest;

/// When a query is asked, and what the engine fills in.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Frame {
    /// The first moment.
    pub(crate) start: i64,
    /// The last moment.
    pub(crate) end: i64,
    /// The time between two moments; none for a query about one moment.
    pub(crate) step: i64,
    /// How long a sample stands for its series after it was measured.
    pub(crate) lookback: i64,
    /// The time between two moments of a subquery that does not say.
    pub(crate) every: i64,
}

/// Which moment a part of a query looks at, for each step.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Reference {
    /// The one moment, whatever the step.
    pinned: Option<i64>,
    /// How much earlier.
    offset: i64,
}

impl Reference {
    /// The moment looked at for the step at `at`.
    pub(crate) fn of(self, at: i64) -> i64 {
        self.pinned.unwrap_or(at).saturating_sub(self.offset)
    }
}

/// The moments a subquery asks its expression at.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Grid {
    /// The first.
    pub(crate) first: i64,
    /// The last moment there may be.
    pub(crate) last: i64,
    /// The time between two of them, one millisecond at least.
    pub(crate) step: i64,
}

impl Grid {
    /// How many moments there are.
    pub(crate) fn count(self) -> usize {
        let length = self.last.saturating_sub(self.first);
        if length < 0 {
            return 0;
        }
        let steps = length.checked_div(self.step).unwrap_or(0);
        usize::try_from(steps)
            .unwrap_or(usize::MAX)
            .saturating_add(1)
    }

    /// Every moment, from the first on.
    pub(crate) fn moments(self) -> Vec<i64> {
        std::iter::successors(Some(self.first), |at| at.checked_add(self.step))
            .take(self.count())
            .collect()
    }
}

/// The samples one selector needs, over every step.
#[derive(Debug, Clone)]
pub(crate) struct Ask {
    /// Which selector.
    pub(crate) id: usize,
    /// The byte of the query it is at.
    pub(crate) at: usize,
    /// What it matches.
    pub(crate) matchers: Vec<Matcher>,
    /// The first moment.
    pub(crate) from: i64,
    /// The last.
    pub(crate) to: i64,
    /// Whether it asks where a series ends: a range passes over the marker
    /// of it as if there were no sample.
    pub(crate) ends: bool,
}

impl Frame {
    /// How long `length` is, in milliseconds; `signed` where it may be none
    /// or go back. It is at byte `at`.
    pub(crate) fn length(&self, length: &Length, signed: bool, at: usize) -> Result<i64, Fault> {
        let refused = (Kind::Duration, at);
        if let Length::Seconds(seconds) = length {
            // A length that is written is rounded to a nanosecond first.
            let nanoseconds = whole((seconds * 1e9).round()).ok_or(refused)?;
            return Ok(nanoseconds / 1_000_000);
        }
        let seconds = self.seconds(length).ok_or(refused)?;
        if !within_longest(seconds) || (seconds <= 0.0 && !signed) {
            return Err(refused);
        }
        whole(seconds * 1000.0).ok_or(refused)
    }

    /// How many seconds `length` is; none where it divides by none.
    fn seconds(&self, length: &Length) -> Option<f64> {
        Some(match length {
            Length::Seconds(seconds) => *seconds,
            Length::Step => double(self.step) / 1000.0,
            Length::Range => double(self.end.saturating_sub(self.start)) / 1000.0,
            Length::Negative(length) => -self.seconds(length)?,
            Length::Paren(length) => self.seconds(length)?,
            Length::Pick(largest, one, other) => {
                let (one, other) = (self.seconds(one)?, self.seconds(other)?);
                // Where one of them is no number, it is the other.
                if *largest {
                    one.max(other)
                } else {
                    one.min(other)
                }
            }
            Length::Both(by, one, other) => {
                let (one, other) = (self.seconds(one)?, self.seconds(other)?);
                if by.divides() && other == 0.0 {
                    return None;
                }
                arithmetic(*by, one, other)
            }
        })
    }

    /// Which moments `moment`, written at byte `at`, looks at.
    pub(crate) fn reference(&self, moment: &Moment, at: usize) -> Result<Reference, Fault> {
        let offset = match &moment.offset {
            Some(offset) => self.length(offset, true, at)?,
            None => 0,
        };
        let pinned = moment.pin.map(|pin| match pin {
            Pin::At(at) => at,
            Pin::Start => self.start,
            Pin::End => self.end,
        });
        Ok(Reference { pinned, offset })
    }

    /// The moments `subquery`, at byte `at`, asks its expression at for
    /// steps from `first` to `last`, and how long its range is.
    ///
    /// They are whole multiples of its step since 1970 rather than counted
    /// from the start of the query, so that two queries a second apart ask
    /// for the same moments.
    pub(crate) fn grid(
        &self,
        subquery: &Subquery,
        at: usize,
        first: i64,
        last: i64,
    ) -> Result<(Grid, i64), Fault> {
        let range = self.length(&subquery.range, false, at)?;
        let step = match &subquery.step {
            Some(step) => self.length(step, false, at)?,
            None => self.every,
        };
        if step <= 0 {
            return Err((Kind::Duration, at));
        }
        let reference = self.reference(&subquery.moment, at)?;
        let from = reference.of(first).saturating_sub(range);
        let mut first = from.checked_div(step).unwrap_or(0).saturating_mul(step);
        if first <= from {
            first = first.saturating_add(step);
        }
        let last = reference.of(last);
        Ok((Grid { first, last, step }, range))
    }

    /// Adds to `asks` what each selector of `expr` needs for the steps from
    /// `first` to `last`.
    pub(crate) fn plan(
        &self,
        expr: &Expr,
        first: i64,
        last: i64,
        asks: &mut Vec<Ask>,
    ) -> Result<(), Fault> {
        match &expr.node {
            Node::Number(_) | Node::Text(_) => {}
            Node::Paren(within) | Node::Signed(_, within) => {
                self.plan(within, first, last, asks)?;
            }
            Node::Select(select) => {
                let ends = select.extended.is_none();
                asks.push(self.ask(select, expr.at, self.lookback, (first, last), ends)?);
            }
            Node::Range(select, range) => {
                let mut before = self.length(range, false, expr.at)?;
                if select.extended.is_some() {
                    before = before.saturating_add(self.lookback);
                }
                asks.push(self.ask(select, expr.at, before, (first, last), false)?);
            }
            Node::Subquery(subquery) => {
                let (grid, _) = self.grid(subquery, expr.at, first, last)?;
                if grid.count() > 0 {
                    self.plan(&subquery.of, grid.first, grid.last, asks)?;
                }
            }
            Node::Binary(binary) => {
                self.plan(&binary.left, first, last, asks)?;
                self.plan(&binary.right, first, last, asks)?;
            }
            Node::Aggregate(aggregate) => {
                if let Some(parameter) = &aggregate.parameter {
                    self.plan(parameter, first, last, asks)?;
                }
                self.plan(&aggregate.of, first, last, asks)?;
            }
            Node::Call(call) => {
                for argument in &call.arguments {
                    self.plan(argument, first, last, asks)?;
                }
            }
        }
        Ok(())
    }

    /// What `select`, at byte `at`, needs for the first and the last of
    /// `steps`, looking `before` each of them.
    fn ask(
        &self,
        select: &Select,
        at: usize,
        before: i64,
        steps: (i64, i64),
        ends: bool,
    ) -> Result<Ask, Fault> {
        let reference = self.reference(&select.moment, at)?;
        let after = if select.extended == Some(Extended::Smoothed) {
            self.lookback
        } else {
            0
        };
        Ok(Ask {
            id: select.id,
            at,
            matchers: select.matchers.clone(),
            // A sample just as old as is looked back is not looked at.
            from: reference
                .of(steps.0)
                .saturating_sub(before)
                .saturating_add(1),
            to: reference.of(steps.1).saturating_add(after),
            ends,
        })
    }
}

#[cfg(test)]
mod tests;
