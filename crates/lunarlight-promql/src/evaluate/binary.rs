//! Two expressions with an operator between them.

use std::collections::{BTreeMap, BTreeSet};

use super::{Evaluator, at, each};
use crate::ast::{Binary, Expr, Many, Matching, Operator, Set};
use crate::error::Kind;
use crate::labels::{Labels, OF_METRIC};
use crate::lex::Fault;
use crate::line::{Gathered, Held, Line};
use crate::sums::{arithmetic, compares};

/// 1 where `holds`, and 0 where not.
fn as_number(holds: bool) -> f64 {
    if holds { 1.0 } else { 0.0 }
}

impl Operator {
    /// What it answers for `one` and `other`. A comparison keeps `kept`
    /// where it holds, or is a number where it is `as_number`.
    pub(super) fn made(self, one: f64, other: f64, kept: f64, number: bool) -> Option<f64> {
        match self {
            Self::Arithmetic(by) => Some(arithmetic(by, one, other)),
            Self::Compare(by) => {
                let holds = compares(by, one, other);
                if number {
                    Some(as_number(holds))
                } else {
                    holds.then_some(kept)
                }
            }
            Self::Set(_) | Self::Trim(_) => None,
        }
    }
}

impl Binary {
    /// What it answers for `many`, the value of a series, and `one`, that of
    /// the one it matches, each on the side it is of.
    fn made(&self, many: f64, one: f64) -> Option<f64> {
        let (left, right) = if self.matching.many == Many::Right {
            (one, many)
        } else {
            (many, one)
        };
        self.operator.made(left, right, left, self.as_number)
    }
}

impl Matching {
    /// The labels of `labels` that two series have to share to be matched.
    fn shared(&self, labels: &Labels) -> Labels {
        labels.that(|name| {
            let named = self.labels.iter().any(|label| label == name);
            if self.on {
                named
            } else {
                !named && !OF_METRIC.contains(&name)
            }
        })
    }

    /// The labels of what is made of a series with the labels `many` and the
    /// one it matches, with `one`.
    fn made(&self, many: &Labels, one: &Labels, unnamed: bool) -> Labels {
        let labels = if unnamed {
            many.unnamed()
        } else {
            many.clone()
        };
        if self.many == Many::Neither {
            return labels.that(|name| self.labels.iter().any(|label| label == name) == self.on);
        }
        if self.taken.is_empty() {
            return labels;
        }
        let own = labels
            .iter()
            .filter(|(name, _)| !self.taken.iter().any(|label| label == name));
        let taken = self
            .taken
            .iter()
            .map(|label| (label.as_str(), one.get(label)));
        Labels::new(own.chain(taken))
    }
}

/// The two sides of an operator, each series with the number of the labels
/// it shares.
struct Sides {
    left: Vec<(usize, Line)>,
    right: Vec<(usize, Line)>,
    /// How many different labels are shared.
    count: usize,
}

impl Sides {
    fn new(matching: &Matching, left: Vec<Line>, right: Vec<Line>) -> Self {
        let mut numbers: BTreeMap<Labels, usize> = BTreeMap::new();
        let mut numbered = |lines: Vec<Line>| {
            lines
                .into_iter()
                .map(|line| {
                    let next = numbers.len();
                    let number = numbers.entry(matching.shared(&line.labels)).or_insert(next);
                    (*number, line)
                })
                .collect()
        };
        let (left, right) = (numbered(left), numbered(right));
        Self {
            left,
            right,
            count: numbers.len(),
        }
    }
}

/// The series that each of `count` numbers has a value of at `step` among
/// `side`, and its place there; none at all where a number has two.
fn alone(side: &[(usize, Line)], count: usize, step: usize) -> Option<Vec<Option<(usize, &Line)>>> {
    let mut alone = vec![None; count];
    for (place, (number, line)) in side.iter().enumerate() {
        if line.at(step).is_some()
            && let Some(held) = alone.get_mut(*number)
            && held.replace((place, line)).is_some()
        {
            return None;
        }
    }
    Some(alone)
}

impl Evaluator<'_> {
    /// What `binary` answers at each of `steps`.
    pub(super) fn binary(
        &mut self,
        binary: &Binary,
        expr: &Expr,
        steps: &[i64],
    ) -> Result<Held, Fault> {
        let left = self.value(&binary.left, steps)?;
        let right = self.value(&binary.right, steps)?;
        if let Operator::Trim(sign) = binary.operator {
            let empty = |held: &Held| match held {
                Held::Scalar(numbers) => numbers.is_empty(),
                Held::Vector(lines) => lines.is_empty(),
            };
            if !empty(&left) && !empty(&right) {
                self.notes.trimmed(sign, expr.at);
            }
            return Ok(Held::Vector(Vec::new()));
        }
        let operator = binary.operator;
        match (left, right) {
            (Held::Scalar(left), Held::Scalar(right)) => {
                let made = left
                    .into_iter()
                    .zip(right)
                    .map(|(one, other)| operator.made(one, other, one, true).unwrap_or(f64::NAN));
                Ok(Held::Scalar(made.collect()))
            }
            (Held::Vector(lines), Held::Scalar(numbers)) => {
                let made = each(lines, |step, value| {
                    let number = *numbers.get(step)?;
                    operator.made(value, number, value, binary.as_number)
                });
                self.kept(made, binary, expr)
            }
            (Held::Scalar(numbers), Held::Vector(lines)) => {
                let made = each(lines, |step, value| {
                    let number = *numbers.get(step)?;
                    operator.made(number, value, value, binary.as_number)
                });
                self.kept(made, binary, expr)
            }
            (Held::Vector(left), Held::Vector(right)) => {
                let sides = Sides::new(&binary.matching, left, right);
                if let Operator::Set(set) = operator {
                    self.set(set, &sides, expr, steps.len())
                } else {
                    self.matched(binary, &sides, expr, steps.len())
                }
                .map(Held::Vector)
            }
        }
    }

    /// Those of `lines` that `binary` left a value of, named as before where
    /// it only compared them.
    fn kept(&self, mut lines: Vec<Line>, binary: &Binary, expr: &Expr) -> Result<Held, Fault> {
        lines.retain(Line::has_any);
        let compares = matches!(binary.operator, Operator::Compare(_));
        if compares && !binary.as_number {
            return Ok(Held::Vector(lines));
        }
        self.unnamed(lines, expr).map(Held::Vector)
    }

    /// The series of the two sides that `set` keeps at each step.
    fn set(
        &mut self,
        set: Set,
        sides: &Sides,
        expr: &Expr,
        steps: usize,
    ) -> Result<Vec<Line>, Fault> {
        let mut answered = Gathered::default();
        let mut places = |lines: &[(usize, Line)]| -> Vec<usize> {
            lines
                .iter()
                .map(|(_, line)| answered.place(line.labels.clone(), line.unnamed))
                .collect()
        };
        let left = places(&sides.left);
        let right = if set == Set::Or {
            places(&sides.right)
        } else {
            Vec::new()
        };
        for step in 0..steps {
            self.meter.time().map_err(at(expr))?;
            let has = |lines: &[(usize, Line)]| {
                let mut has = vec![false; sides.count];
                for (number, line) in lines {
                    if let Some(has) = has.get_mut(*number)
                        && line.at(step).is_some()
                    {
                        *has = true;
                    }
                }
                has
            };
            let (on_left, on_right) = (has(&sides.left), has(&sides.right));
            let within = |has: &[bool], number: usize| has.get(number).copied().unwrap_or(false);
            for ((number, line), place) in sides.left.iter().zip(&left) {
                let stays = match set {
                    Set::And => within(&on_right, *number),
                    Set::Unless => !within(&on_right, *number),
                    Set::Or => true,
                };
                if let Some(value) = line.at(step).filter(|_| stays) {
                    answered
                        .put(*place, (step, steps), value, &mut self.meter)
                        .map_err(at(expr))?;
                }
            }
            for ((number, line), place) in sides.right.iter().zip(&right) {
                if let Some(value) = line.at(step).filter(|_| !within(&on_left, *number)) {
                    answered
                        .put(*place, (step, steps), value, &mut self.meter)
                        .map_err(at(expr))?;
                }
            }
        }
        Ok(answered.lines())
    }

    /// What `binary` answers for each series of one side and the one it
    /// matches on the other.
    fn matched(
        &mut self,
        binary: &Binary,
        sides: &Sides,
        expr: &Expr,
        steps: usize,
    ) -> Result<Vec<Line>, Fault> {
        let matching = &binary.matching;
        let compared = matches!(binary.operator, Operator::Compare(_));
        let unnamed = !compared || (binary.as_number && !self.delayed);
        let (many, one) = if matching.many == Many::Right {
            (&sides.right, &sides.left)
        } else {
            (&sides.left, &sides.right)
        };
        let mut answered = Gathered::default();
        // The one each series matched last, and where what they make goes:
        // the two seldom change from one step to the next.
        let mut last: Vec<Option<(usize, usize)>> = vec![None; many.len()];
        for step in 0..steps {
            self.meter.time().map_err(at(expr))?;
            let present =
                |side: &[(usize, Line)]| side.iter().any(|(_, line)| line.at(step).is_some());
            if !present(many) || !present(one) {
                continue;
            }
            let found = alone(one, sides.count, step).ok_or((Kind::ManyToMany, expr.at))?;
            let mut seen = BTreeSet::new();
            for ((number, line), last) in many.iter().zip(&mut last) {
                let matched = found.get(*number).copied().flatten();
                let (Some(value), Some((place, other))) = (line.at(step), matched) else {
                    continue;
                };
                let goes = match last {
                    Some((with, goes)) if *with == place => *goes,
                    _ => {
                        let labels = matching.made(&line.labels, &other.labels, unnamed);
                        // They are held even where a comparison leaves no
                        // value under them.
                        self.meter.text(labels.bytes()).map_err(at(expr))?;
                        answered.place(labels, binary.as_number)
                    }
                };
                *last = Some((place, goes));
                // Of two that match one, the labels have to tell which is
                // which, whether or not a comparison keeps them.
                let told = if matching.many == Many::Neither {
                    0
                } else {
                    goes
                };
                if !seen.insert((*number, told)) {
                    return Err((Kind::MultipleMatches, expr.at));
                }
                let with = other.at(step).unwrap_or(f64::NAN);
                if let Some(made) = binary.made(value, with) {
                    answered
                        .put(goes, (step, steps), made, &mut self.meter)
                        .map_err(at(expr))?;
                }
            }
        }
        Ok(answered.lines())
    }
}
