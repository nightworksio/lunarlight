//! The names TypeScript and JavaScript give values: declarations, `=`, and
//! the patterns of both, `const { t, te: exists } = useI18n()`.

use oxc_ast::ast::{
    AssignmentTarget, AssignmentTargetMaybeDefault, AssignmentTargetProperty, BindingPattern,
    Expression, PropertyKey,
};
use oxc_span::Span;

use super::Reader;
use crate::bind::Bound;
use crate::{Step, Value};

impl<'arena> Reader<'_, '_> {
    /// Keeps the names `pattern` declares, each given its part of `value`.
    pub(super) fn declared(
        &mut self,
        pattern: &BindingPattern<'arena>,
        value: Option<&Expression<'arena>>,
    ) {
        let value = value.map(|value| self.value(value));
        self.pattern(pattern, &mut Vec::new(), value.as_ref(), None);
    }

    /// Keeps the names `pattern` declares, each given its part of `value`,
    /// which is worked out already.
    pub(super) fn taken(&mut self, pattern: &BindingPattern<'arena>, value: &Value) {
        self.pattern(pattern, &mut Vec::new(), Some(value), None);
    }

    /// Keeps the names `target` is given from `value`.
    pub(super) fn assigned(
        &mut self,
        target: &AssignmentTarget<'arena>,
        value: &Expression<'arena>,
    ) {
        let value = self.value(value);
        self.target(target, &mut Vec::new(), Some(&value), None);
    }

    /// Keeps the names `pattern` takes from what is at `path` in `value`,
    /// with `default` where it is one name. A pattern inside a pattern makes
    /// this call itself, and [`nesting`](super::nesting) bounds those.
    fn pattern(
        &mut self,
        pattern: &BindingPattern<'arena>,
        path: &mut Vec<Step>,
        value: Option<&Value>,
        default: Option<&Expression<'arena>>,
    ) {
        match pattern {
            BindingPattern::BindingIdentifier(name) => {
                self.one(name.name.to_string(), name.span, path, value, default);
            }
            BindingPattern::ObjectPattern(object) => {
                for property in &object.properties {
                    path.push(self.step(&property.key));
                    self.pattern(&property.value, path, value, None);
                    path.pop();
                }
                if let Some(rest) = &object.rest {
                    path.push(Step::Rest);
                    self.pattern(&rest.argument, path, value, None);
                    path.pop();
                }
            }
            BindingPattern::ArrayPattern(list) => {
                for (index, element) in list.elements.iter().enumerate() {
                    if let Some(element) = element.as_binding_pattern() {
                        path.push(Step::Index(index));
                        self.pattern(element, path, value, None);
                        path.pop();
                    }
                }
                if let Some(rest) = &list.rest {
                    path.push(Step::Rest);
                    self.pattern(&rest.argument, path, value, None);
                    path.pop();
                }
            }
            // The default of a pattern that is not one name is no name's.
            BindingPattern::AssignmentPattern(given) => {
                let default = matches!(given.left, BindingPattern::BindingIdentifier(_));
                let default = default.then_some(&given.right);
                self.pattern(&given.left, path, value, default);
            }
        }
    }

    /// Keeps the names `target` takes from what is at `path` in `value`,
    /// with `default` where it is one name. A pattern inside a pattern makes
    /// this call itself, and [`nesting`](super::nesting) bounds those.
    fn target(
        &mut self,
        target: &AssignmentTarget<'arena>,
        path: &mut Vec<Step>,
        value: Option<&Value>,
        default: Option<&Expression<'arena>>,
    ) {
        match target {
            AssignmentTarget::AssignmentTargetIdentifier(name) => {
                self.one(name.name.to_string(), name.span, path, value, default);
            }
            AssignmentTarget::ObjectAssignmentTarget(object) => {
                for property in &object.properties {
                    match property {
                        AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(one) => {
                            path.push(Step::Property(one.binding.name.to_string()));
                            let name = one.binding.name.to_string();
                            let default = one.init.as_ref();
                            self.one(name, one.binding.span, path, value, default);
                            path.pop();
                        }
                        AssignmentTargetProperty::AssignmentTargetPropertyProperty(one) => {
                            path.push(self.step(&one.name));
                            self.defaulted(&one.binding, path, value);
                            path.pop();
                        }
                    }
                }
                if let Some(rest) = &object.rest {
                    path.push(Step::Rest);
                    self.target(&rest.target, path, value, None);
                    path.pop();
                }
            }
            AssignmentTarget::ArrayAssignmentTarget(list) => {
                for (index, element) in list.elements.iter().enumerate() {
                    if let Some(element) = element.as_assignment_target_maybe_default() {
                        path.push(Step::Index(index));
                        self.defaulted(element, path, value);
                        path.pop();
                    }
                }
                if let Some(rest) = &list.rest {
                    path.push(Step::Rest);
                    self.target(&rest.target, path, value, None);
                    path.pop();
                }
            }
            _ => {}
        }
    }

    /// Keeps the names of a part of a pattern that may have a default.
    fn defaulted(
        &mut self,
        target: &AssignmentTargetMaybeDefault<'arena>,
        path: &mut Vec<Step>,
        value: Option<&Value>,
    ) {
        if let AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(given) = target {
            let one = matches!(
                given.binding,
                AssignmentTarget::AssignmentTargetIdentifier(_)
            );
            let default = one.then_some(&given.init);
            self.target(&given.binding, path, value, default);
        } else if let Some(target) = target.as_assignment_target() {
            self.target(target, path, value, None);
        }
    }

    /// The step the key of a property takes. One in brackets is computed,
    /// whatever is in them.
    fn step(&self, key: &PropertyKey<'arena>) -> Step {
        let name = (!key.is_computed()).then(|| self.key_name(key)).flatten();
        name.map_or(Step::Computed, Step::Property)
    }

    /// Keeps one name.
    fn one(
        &mut self,
        name: String,
        span: Span,
        path: &[Step],
        value: Option<&Value>,
        default: Option<&Expression<'arena>>,
    ) {
        let bound = Bound {
            name,
            at: self.at(span),
            default: default.map(|default| self.value(default)),
            within: self.within,
        };
        self.facts.bind(bound, path, value);
    }
}

#[cfg(test)]
mod tests;
