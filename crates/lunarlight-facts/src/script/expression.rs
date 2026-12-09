//! The expressions of TypeScript and JavaScript.

use oxc_ast::ast::{
    Argument as Passed, ArrayExpression, ArrayExpressionElement, AssignmentExpression,
    AssignmentOperator, BinaryExpression, BinaryOperator, CallExpression, ChainElement, Expression,
    LogicalOperator, MemberExpression, ObjectExpression, ObjectPropertyKind, TemplateLiteral,
    UnaryOperator,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::{GetSpan, Span};

use super::Reader;
use super::text::{Literal, literal, string};
use crate::place::{ANYWHERE, Place};
use crate::{
    Argument, Call, CallKind, DeclarationKind, Element, Exit, ExitKind, Kind, MOST_DEPTH, Position,
    Value,
};

/// What is left to read of an expression once its first part is read.
enum Rest<'tree, 'arena> {
    Nothing,
    /// One more part.
    Part(&'tree Expression<'arena>, Place),
    /// Two more parts, in the same place.
    Parts([&'tree Expression<'arena>; 2], Place),
    /// The arguments of the call at a place in the facts.
    Called(&'tree [Passed<'arena>], usize),
    /// The template that the call at a place in the facts is given.
    Tagged(&'tree TemplateLiteral<'arena>, usize),
}

type First<'tree, 'arena> = (&'tree Expression<'arena>, Place, Rest<'tree, 'arena>);

impl<'arena> Reader<'_, '_> {
    /// Reads `expression`, which is there for `place`.
    ///
    /// An expression starts with another one, and that with another: `a`
    /// starts `a.b()`, which starts `a.b().c()`. There is no end to how far
    /// that goes, so it is followed in a loop, where a function that calls
    /// itself would run out of stack.
    pub(super) fn expression(&mut self, expression: &Expression<'arena>, place: Place) {
        let mut rests = Vec::new();
        let mut next = Some((expression, place));
        while let Some((expression, place)) = next {
            next = self.first(expression, place).map(|(first, place, rest)| {
                rests.push(rest);
                (first, place)
            });
        }
        for rest in rests.into_iter().rev() {
            match rest {
                Rest::Nothing => {}
                Rest::Part(part, place) => self.expression(part, place),
                Rest::Parts(parts, place) => {
                    for part in parts {
                        self.expression(part, place);
                    }
                }
                Rest::Called(arguments, call) => {
                    self.arguments(arguments, |index| Position::Argument { call, index });
                }
                Rest::Tagged(text, call) => {
                    self.inserted(text, Place::of(Position::Argument { call, index: 0 }));
                }
            }
        }
    }

    /// The expression that `expression` starts with, and what comes after it.
    /// One that starts with no other is read here and answers `None`.
    fn first<'tree>(
        &mut self,
        expression: &'tree Expression<'arena>,
        place: Place,
    ) -> Option<First<'tree, 'arena>> {
        if let Some(inner) = inner(expression) {
            return Some((inner, place, Rest::Nothing));
        }
        Some(match expression {
            Expression::AwaitExpression(wait) => (&wait.argument, place, Rest::Nothing),
            Expression::UnaryExpression(unary) => (&unary.argument, ANYWHERE, Rest::Nothing),
            Expression::BinaryExpression(binary) => {
                let place = operand(binary, place);
                (&binary.left, place, Rest::Part(&binary.right, place))
            }
            Expression::LogicalExpression(either) => {
                // The left of `a && b` is only there to choose.
                let left = match either.operator {
                    LogicalOperator::And => ANYWHERE,
                    _ => place.part(),
                };
                (&either.left, left, Rest::Part(&either.right, place.part()))
            }
            Expression::ConditionalExpression(choice) => {
                let values = [&choice.consequent, &choice.alternate];
                (&choice.test, ANYWHERE, Rest::Parts(values, place.part()))
            }
            Expression::CallExpression(call) => self.called(call),
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::CallExpression(call) => self.called(call),
                ChainElement::ComputedMemberExpression(access) => {
                    let index = Place::of(Position::Index);
                    (
                        &access.object,
                        ANYWHERE,
                        Rest::Part(&access.expression, index),
                    )
                }
                access => {
                    let object = access.as_member_expression()?.object();
                    (object, ANYWHERE, Rest::Nothing)
                }
            },
            Expression::ComputedMemberExpression(access) => {
                let index = Place::of(Position::Index);
                (
                    &access.object,
                    ANYWHERE,
                    Rest::Part(&access.expression, index),
                )
            }
            Expression::StaticMemberExpression(access) => (&access.object, ANYWHERE, Rest::Nothing),
            Expression::PrivateFieldExpression(access) => (&access.object, ANYWHERE, Rest::Nothing),
            Expression::TaggedTemplateExpression(tagged) => {
                let given = Argument {
                    name: None,
                    value: Value {
                        at: self.at(tagged.quasi.span),
                        kind: Kind::Text(self.template(&tagged.quasi)),
                    },
                    spread: false,
                };
                let kind = CallKind::Function;
                let call = self.call(kind, &tagged.tag, vec![given], tagged.span);
                (&tagged.tag, ANYWHERE, Rest::Tagged(&tagged.quasi, call))
            }
            _ => {
                self.whole(expression, place);
                return None;
            }
        })
    }

    /// Keeps a call, and answers what it starts with.
    fn called<'tree>(&mut self, call: &'tree CallExpression<'arena>) -> First<'tree, 'arena> {
        let arguments = self.values(&call.arguments);
        let place = self.call(CallKind::Function, &call.callee, arguments, call.span);
        (&call.callee, ANYWHERE, Rest::Called(&call.arguments, place))
    }

    /// Reads an expression that starts with no other.
    fn whole(&mut self, expression: &Expression<'arena>, place: Place) {
        match expression {
            Expression::StringLiteral(text) => {
                self.literal(self.text(text), place, self.at(text.span));
            }
            Expression::TemplateLiteral(text) => self.inserted(text, place),
            Expression::ArrayExpression(list) => self.elements(list),
            Expression::ObjectExpression(object) => self.properties(object),
            Expression::AssignmentExpression(assign) => self.assignment(assign),
            Expression::NewExpression(new) => {
                let arguments = self.values(&new.arguments);
                let call = self.call(CallKind::New, &new.callee, arguments, new.span);
                self.expression(&new.callee, ANYWHERE);
                self.arguments(&new.arguments, |index| Position::Argument { call, index });
            }
            Expression::ImportExpression(import) => {
                let given = [Some(&import.source), import.options.as_ref()];
                let given: Vec<_> = given.into_iter().flatten().collect();
                let arguments = given.iter().map(|value| Argument {
                    name: None,
                    value: self.value(value),
                    spread: false,
                });
                let arguments = arguments.collect();
                let name = Some("import".to_owned());
                let at = self.at(import.span);
                let call = self.keep(CallKind::Construct, name, None, arguments, at);
                for (index, value) in given.into_iter().enumerate() {
                    self.expression(value, Place::of(Position::Argument { call, index }));
                }
            }
            Expression::ArrowFunctionExpression(function) => {
                self.declare(DeclarationKind::Function, None, function.span, |reader| {
                    reader.takes(&function.params, |reader| {
                        if let Some(value) = function.get_expression() {
                            reader.returned(value, value.span());
                        } else if let Some(body) = function.get_function_body() {
                            reader.visit_function_body(body);
                        }
                    });
                });
            }
            Expression::FunctionExpression(function) => {
                self.function(DeclarationKind::Function, None, function, function.span);
            }
            Expression::ClassExpression(class) => self.class(class),
            Expression::JSXElement(element) => self.element(element),
            Expression::JSXFragment(fragment) => self.children(&fragment.children),
            expression => walk::walk_expression(self, expression),
        }
    }

    /// Keeps a template literal, and reads what is put in it.
    fn inserted(&mut self, text: &TemplateLiteral<'arena>, place: Place) {
        self.literal(self.template(text), place, self.at(text.span));
        for inserted in &text.expressions {
            self.expression(inserted, ANYWHERE);
        }
    }

    /// Reads the elements of an array.
    fn elements(&mut self, list: &ArrayExpression<'arena>) {
        for element in &list.elements {
            match element {
                ArrayExpressionElement::SpreadElement(more) => {
                    self.expression(&more.argument, Place::of(Position::Element));
                }
                element => {
                    if let Some(value) = element.as_expression() {
                        self.expression(value, Place::of(Position::Element));
                    }
                }
            }
        }
    }

    /// Reads the properties of an object.
    fn properties(&mut self, object: &ObjectExpression<'arena>) {
        for property in &object.properties {
            match property {
                ObjectPropertyKind::SpreadProperty(more) => {
                    self.expression(&more.argument, Place::of(Position::Element));
                }
                ObjectPropertyKind::ObjectProperty(property) => {
                    self.read_key(&property.key, Place::of(Position::Key));
                    self.expression(&property.value, Place::of(Position::Element));
                }
                ObjectPropertyKind::MethodProperty(method) => {
                    self.read_key(&method.key, Place::of(Position::Key));
                    let name = self.key_name(&method.key);
                    let kind = DeclarationKind::Method;
                    self.function(kind, name, &method.value, method.span);
                }
            }
        }
    }

    /// Reads an assignment. What is stored in `module.exports` is what the
    /// file returns.
    fn assignment(&mut self, assign: &AssignmentExpression<'arena>) {
        if self.written(assign.left.span()) == "module.exports" {
            self.returned(&assign.right, assign.span);
        } else {
            if assign.operator == AssignmentOperator::Assign {
                self.assigned(&assign.left, &assign.right);
            }
            self.visit_assignment_target(&assign.left);
            self.expression(&assign.right, Place::of(Position::Assigned));
        }
    }

    /// Keeps what is returned, and reads it.
    pub(super) fn returned(&mut self, value: &Expression<'arena>, span: Span) {
        self.exit(ExitKind::Return, Some(value), span);
    }

    /// Keeps what is returned or thrown, and reads it.
    pub(super) fn exit(&mut self, kind: ExitKind, value: Option<&Expression<'arena>>, span: Span) {
        let exit = Exit {
            kind,
            value: value.map(|value| self.value(value)),
            at: self.at(span),
            within: self.within,
        };
        self.facts.exits.push(exit);
        let place = match kind {
            ExitKind::Return => Place::of(Position::Returned),
            ExitKind::Throw => ANYWHERE,
        };
        if let Some(value) = value {
            self.expression(value, place);
        }
    }

    /// Keeps a call of `callee` and answers its place. What has an object
    /// before it is a method.
    fn call(
        &mut self,
        kind: CallKind,
        callee: &Expression<'arena>,
        arguments: Vec<Argument>,
        span: Span,
    ) -> usize {
        let mut target = callee;
        while let Some(next) = inner(target) {
            target = next;
        }
        let (name, on) = match target {
            Expression::Identifier(name) => (Some(name.name.to_string()), None),
            Expression::Super(_) => (Some("super".to_owned()), None),
            Expression::PrivateFieldExpression(access) => {
                let name = self.written(access.field.span).to_owned();
                (Some(name), Some(self.at(access.object.span())))
            }
            target => {
                let access = target.as_member_expression();
                let name = access.and_then(MemberExpression::static_property_name);
                let on = access.map(|access| self.at(access.object().span()));
                (name.map(string), on)
            }
        };
        let kind = match kind {
            CallKind::Function if on.is_some() => CallKind::Method,
            kind => kind,
        };
        self.keep(kind, name, on, arguments, self.at(span))
    }

    /// Keeps a call and answers its place.
    pub(super) fn keep(
        &mut self,
        kind: CallKind,
        name: Option<String>,
        on: Option<crate::Location>,
        arguments: Vec<Argument>,
        at: crate::Location,
    ) -> usize {
        self.facts.calls.push(Call {
            kind,
            name,
            on,
            arguments,
            at,
            within: self.within,
        });
        self.facts.calls.len().saturating_sub(1)
    }

    /// Reads arguments, each of which is at the position `position` answers.
    pub(super) fn arguments(
        &mut self,
        arguments: &[Passed<'arena>],
        position: impl Fn(usize) -> Position,
    ) {
        for (index, argument) in arguments.iter().enumerate() {
            self.expression(passed(argument), Place::of(position(index)));
        }
    }

    /// What arguments are.
    pub(super) fn values(&self, arguments: &[Passed<'arena>]) -> Vec<Argument> {
        let argument = |argument: &Passed<'arena>| Argument {
            name: None,
            value: self.value(passed(argument)),
            spread: argument.is_spread(),
        };
        arguments.iter().map(argument).collect()
    }

    /// What `expression` is.
    pub(super) fn value(&self, expression: &Expression<'arena>) -> Value {
        self.value_in(expression, 0)
    }

    /// What `expression` is, inside `depth` joined values and choices. An
    /// array or an object inside another makes this call itself, and
    /// [`nesting`](super::nesting) bounds those. A joined value or a choice
    /// does too, and [`MOST_DEPTH`] bounds those.
    fn value_in(&self, expression: &Expression<'arena>, depth: usize) -> Value {
        let value = bare(expression);
        let deeper = depth < MOST_DEPTH;
        let kind = match value {
            Expression::ArrayExpression(list) => {
                let elements = list.elements.iter();
                Kind::Array(elements.map(|element| self.item(element, depth)).collect())
            }
            Expression::ObjectExpression(object) => {
                let properties = object.properties.iter();
                let property = |property| self.property(property, depth);
                Kind::Array(properties.map(property).collect())
            }
            // Deeper than that, `kind` says that they are something else.
            value if deeper && !joins(value).is_empty() => {
                Kind::Joined(self.operands(value, depth.saturating_add(1), joins))
            }
            value if deeper && !chooses(value).is_empty() => {
                Kind::Choice(self.operands(value, depth.saturating_add(1), chooses))
            }
            Expression::Identifier(name) => self.scopes.parameter(&name.name).unwrap_or(Kind::Name),
            value => match literal(value) {
                Some(Literal::String(text)) => Kind::Text(self.text(text)),
                Some(Literal::Template(text)) => Kind::Text(self.template(text)),
                None => kind(value),
            },
        };
        Value {
            at: self.at(value.span()),
            kind,
        }
    }

    /// The values that `expression` is made of, where `parts` answers any,
    /// in their order, each one at `depth`. They are taken apart in a loop,
    /// so a long row of them takes no stack.
    fn operands<'tree>(
        &self,
        expression: &'tree Expression<'arena>,
        depth: usize,
        parts: fn(&'tree Expression<'arena>) -> Vec<&'tree Expression<'arena>>,
    ) -> Vec<Value> {
        let mut found = Vec::new();
        let mut waiting = vec![expression];
        while let Some(next) = waiting.pop() {
            let next = bare(next);
            let inner = parts(next);
            if inner.is_empty() {
                found.push(self.value_in(next, depth));
            } else {
                waiting.extend(inner.into_iter().rev());
            }
        }
        found
    }

    /// What one element of an array is. One that is left out stays in its
    /// place.
    fn item(&self, element: &ArrayExpressionElement<'arena>, depth: usize) -> Element {
        let at = self.at(element.span());
        let value = match element {
            ArrayExpressionElement::SpreadElement(more) => Some(&more.argument),
            element => element.as_expression(),
        };
        let nothing = Value {
            at,
            kind: Kind::Other,
        };
        Element {
            at,
            key: None,
            value: value.map_or(nothing, |value| self.value_in(value, depth)),
            spread: element.is_spread(),
        }
    }

    /// What one property of an object is.
    fn property(&self, property: &ObjectPropertyKind<'arena>, depth: usize) -> Element {
        let at = self.at(property.span());
        match property {
            ObjectPropertyKind::ObjectProperty(property) => Element {
                at,
                key: Some(self.key(&property.key)),
                value: self.value_in(&property.value, depth),
                spread: false,
            },
            ObjectPropertyKind::MethodProperty(method) => Element {
                at,
                key: Some(self.key(&method.key)),
                value: Value {
                    at: self.at(method.value.span),
                    kind: Kind::Function,
                },
                spread: false,
            },
            ObjectPropertyKind::SpreadProperty(more) => Element {
                at,
                key: None,
                value: self.value_in(&more.argument, depth),
                spread: true,
            },
        }
    }
}

/// `expression` without the parentheses around it, and without what only
/// says its type.
fn bare<'tree, 'arena>(expression: &'tree Expression<'arena>) -> &'tree Expression<'arena> {
    let mut value = expression;
    while let Some(next) = inner(value) {
        value = next;
    }
    value
}

/// What `expression` joins with `+`, or nothing.
fn joins<'tree, 'arena>(expression: &'tree Expression<'arena>) -> Vec<&'tree Expression<'arena>> {
    match expression {
        Expression::BinaryExpression(binary) if binary.operator == BinaryOperator::Addition => {
            vec![&binary.left, &binary.right]
        }
        _ => Vec::new(),
    }
}

/// The values `expression` chooses among, or nothing. The left of `a && b`
/// is only there to choose, and is not among them.
fn chooses<'tree, 'arena>(expression: &'tree Expression<'arena>) -> Vec<&'tree Expression<'arena>> {
    match expression {
        Expression::ConditionalExpression(choice) => vec![&choice.consequent, &choice.alternate],
        Expression::LogicalExpression(either) if either.operator != LogicalOperator::And => {
            vec![&either.left, &either.right]
        }
        _ => Vec::new(),
    }
}

/// What an argument passes.
fn passed<'tree, 'arena>(argument: &'tree Passed<'arena>) -> &'tree Expression<'arena> {
    match argument {
        Passed::SpreadElement(more) => &more.argument,
        argument => argument.to_expression(),
    }
}

/// The value inside parentheses, or before what only says its type.
fn inner<'tree, 'arena>(
    expression: &'tree Expression<'arena>,
) -> Option<&'tree Expression<'arena>> {
    Some(match expression {
        Expression::ParenthesizedExpression(inner) => &inner.expression,
        Expression::TSAsExpression(typed) => &typed.expression,
        Expression::TSSatisfiesExpression(typed) => &typed.expression,
        Expression::TSTypeAssertion(typed) => &typed.expression,
        Expression::TSNonNullExpression(typed) => &typed.expression,
        Expression::TSInstantiationExpression(typed) => &typed.expression,
        Expression::ChainExpression(chain) => match &chain.expression {
            ChainElement::TSNonNullExpression(typed) => &typed.expression,
            _ => return None,
        },
        _ => return None,
    })
}

/// Where the operands of `binary` are, when its result is in `place`.
fn operand(binary: &BinaryExpression<'_>, place: Place) -> Place {
    let operator = binary.operator;
    if operator == BinaryOperator::Addition {
        place.part()
    } else if operator.is_equality() || operator.is_compare() {
        Place::of(Position::Compared)
    } else {
        ANYWHERE
    }
}

/// What an expression is that is neither a text nor an array.
fn kind(expression: &Expression<'_>) -> Kind {
    match expression {
        Expression::NumericLiteral(_) | Expression::BigIntLiteral(_) => Kind::Number,
        Expression::UnaryExpression(unary)
            if matches!(
                unary.operator,
                UnaryOperator::UnaryNegation | UnaryOperator::UnaryPlus
            ) && unary.argument.is_number_literal() =>
        {
            Kind::Number
        }
        Expression::BooleanLiteral(value) => Kind::Boolean(value.value),
        Expression::NullLiteral(_) => Kind::Null,
        Expression::Identifier(_)
        | Expression::ThisExpression(_)
        | Expression::ComputedMemberExpression(_)
        | Expression::StaticMemberExpression(_)
        | Expression::PrivateFieldExpression(_) => Kind::Name,
        Expression::ChainExpression(chain) => match &chain.expression {
            ChainElement::CallExpression(_) => Kind::Call,
            _ => Kind::Name,
        },
        Expression::CallExpression(_)
        | Expression::NewExpression(_)
        | Expression::ImportExpression(_)
        | Expression::TaggedTemplateExpression(_)
        | Expression::JSXElement(_) => Kind::Call,
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => {
            Kind::Function
        }
        _ => Kind::Other,
    }
}
