//! The names PHP gives values: `$a = …`, `[$a, 'b' => $b] = …` and
//! `list($a) = …`, and the variables of a `foreach`.

use php_ast::{Expr, ExprKind};

use super::Reader;
use crate::bind::Bound;
use crate::{Step, Value};

impl Reader<'_> {
    /// Keeps the names `target` is given from `value`.
    pub(super) fn bind(&mut self, target: &Expr<'_, '_>, value: Option<&Expr<'_, '_>>) {
        let value = value.map(|value| self.value(value));
        self.bound(target, &mut Vec::new(), value.as_ref());
    }

    /// Keeps the names `target` takes from what is at `path` in `value`. A
    /// list inside a list makes this call itself, and
    /// [`tokens`](super::tokens) bounds those.
    fn bound(&mut self, target: &Expr<'_, '_>, path: &mut Vec<Step>, value: Option<&Value>) {
        match &target.kind {
            ExprKind::Variable(name) => {
                let bound = Bound {
                    name: name.as_str().to_owned(),
                    at: self.at(target.span),
                    default: None,
                    within: self.within,
                };
                self.facts.bind(bound, path, value);
            }
            ExprKind::Array(elements) => {
                for (index, element) in elements.iter().enumerate() {
                    let step = match &element.key {
                        Some(key) => self.step(key),
                        None => Step::Index(index),
                    };
                    path.push(step);
                    self.bound(element.value(), path, value);
                    path.pop();
                }
            }
            _ => {}
        }
    }

    /// The step a key of a list takes.
    fn step(&self, key: &Expr<'_, '_>) -> Step {
        if let ExprKind::Int(index) = &key.kind {
            return usize::try_from(*index).map_or(Step::Computed, Step::Index);
        }
        let text = self.text(key);
        let name = text.as_ref().and_then(|text| text.value());
        name.map_or(Step::Computed, |name| Step::Property(name.to_owned()))
    }
}
