//! The expressions of PHP.

use std::ops::ControlFlow;

use php_ast::visitor::{walk_block, walk_expr};
use php_ast::{
    Arg, ArgKind, ArrayElement, AssignExpr, AssignOp, Attribute, BinaryOp, Expr, ExprKind,
    MatchExpr, Span, UnaryPrefixOp,
};

use super::Reader;
use crate::expression::{self, First, Made, Reads, Rest};
use crate::place::{ANYWHERE, Place};
use crate::scope::Sees;
use crate::{
    Argument, Call, CallKind, DeclarationKind, Element, Exit, ExitKind, Kind, Position, Value,
};

/// What is left to read of a call.
pub(super) struct Called<'tree, 'arena, 'source> {
    /// What is called, where its name is worked out.
    name: Option<&'tree Expr<'arena, 'source>>,
    arguments: &'tree [Arg<'arena, 'source>],
    /// The call's place in the facts.
    call: usize,
}

impl<'tree, 'arena, 'source> Reads<'tree, Expr<'arena, 'source>> for Reader<'_>
where
    'arena: 'tree,
    'source: 'tree,
{
    type Call = Called<'tree, 'arena, 'source>;

    fn first(
        &mut self,
        expression: &'tree Expr<'arena, 'source>,
        place: Place,
    ) -> Option<First<'tree, Expr<'arena, 'source>, Self::Call>> {
        let called = |name, arguments: &'tree [Arg<'arena, 'source>], call| {
            Rest::Called(Called {
                name,
                arguments,
                call,
            })
        };
        let span = expression.span;
        Some(match &expression.kind {
            ExprKind::Parenthesized(inner)
            | ExprKind::Cast(_, inner)
            | ExprKind::ErrorSuppress(inner) => (inner, place, Rest::Nothing),
            ExprKind::Print(inner) => (inner, Place::of(Position::Output), Rest::Nothing),
            ExprKind::UnaryPrefix(unary) => (unary.operand, ANYWHERE, Rest::Nothing),
            ExprKind::Binary(binary) => {
                let place = operand(binary.op, place);
                (binary.left, place, Rest::Part(binary.right, place))
            }
            ExprKind::NullCoalesce(either) => {
                let place = place.part();
                (either.left, place, Rest::Part(either.right, place))
            }
            ExprKind::Ternary(choice) => {
                let place = place.part();
                // Without a second part, the first one is a value too.
                match choice.then_expr {
                    Some(then) => {
                        let values = [then, choice.else_expr];
                        (choice.condition, ANYWHERE, Rest::Parts(values, place))
                    }
                    None => (choice.condition, place, Rest::Part(choice.else_expr, place)),
                }
            }
            ExprKind::ArrayAccess(access) => {
                let index = Place::of(Position::Index);
                let rest = access.index.map(|key| Rest::Part(key, index));
                (access.array, ANYWHERE, rest.unwrap_or(Rest::Nothing))
            }
            ExprKind::PropertyAccess(access) | ExprKind::NullsafePropertyAccess(access) => {
                let rest = Rest::Part(access.property, ANYWHERE);
                (access.object, ANYWHERE, rest)
            }
            ExprKind::FunctionCall(call) => {
                let place = self.call(CallKind::Function, call.name, None, &call.args, span);
                (call.name, ANYWHERE, called(None, &call.args, place))
            }
            ExprKind::MethodCall(call) | ExprKind::NullsafeMethodCall(call) => {
                let on = Some(call.object);
                let place = self.call(CallKind::Method, call.method, on, &call.args, span);
                let rest = called(Some(call.method), &call.args, place);
                (call.object, ANYWHERE, rest)
            }
            ExprKind::StaticMethodCall(call) => {
                let on = Some(call.class);
                let place = self.call(CallKind::Static, call.method, on, &call.args, span);
                (call.class, ANYWHERE, called(None, &call.args, place))
            }
            ExprKind::StaticMethodCallDynamic(call) => {
                let on = Some(call.class);
                let place = self.call(CallKind::Static, call.method, on, &call.args, span);
                let rest = called(Some(call.method), &call.args, place);
                (call.class, ANYWHERE, rest)
            }
            _ => {
                self.whole(expression, place);
                return None;
            }
        })
    }

    fn rest(&mut self, called: Self::Call) {
        if let Some(name) = called.name {
            self.expression(name, ANYWHERE);
        }
        let call = called.call;
        self.arguments(called.arguments, |index| Position::Argument { call, index });
    }
}

impl Reader<'_> {
    /// Reads `expression`, which is there for `place`.
    pub(super) fn expression(&mut self, expression: &Expr<'_, '_>, place: Place) {
        expression::read(self, expression, place);
    }

    /// Reads an expression that starts with no other.
    fn whole(&mut self, expression: &Expr<'_, '_>, place: Place) {
        if let Some(text) = self.text(expression) {
            self.literal(text, place, expression.span);
        }
        // What is put into a string is read by the parser's own walk, in the
        // last arm.
        match &expression.kind {
            ExprKind::Array(elements) => self.elements(elements),
            ExprKind::Assign(assign) => self.assignment(assign),
            ExprKind::Match(choice) => self.choice(choice, place),
            ExprKind::New(new) => {
                // Before the class, because a class without a name has its
                // arguments before its body.
                let call = self.call(CallKind::New, new.class, None, &new.args, expression.span);
                self.arguments(&new.args, |index| Position::Argument { call, index });
                self.expression(new.class, ANYWHERE);
            }
            ExprKind::Throw(thrown) => self.exit(ExitKind::Throw, Some(thrown), expression.span),
            ExprKind::Include(_, argument) | ExprKind::Eval(argument) => {
                self.construct(expression.span, Some(argument));
            }
            ExprKind::Exit(argument) => self.construct(expression.span, *argument),
            ExprKind::Closure(closure) => {
                let place = self.declare(DeclarationKind::Function, None, expression.span);
                let used = closure
                    .use_vars
                    .iter()
                    .filter_map(|used| used.name.as_str());
                let sees = Sees::Only(used.map(str::to_owned).collect());
                self.takes(place, &closure.params, sees, |reader| {
                    reader.signature(&closure.attributes, &closure.params);
                    let ControlFlow::Continue(()) = walk_block(reader, closure.body);
                });
            }
            ExprKind::ArrowFunction(function) => {
                let place = self.declare(DeclarationKind::Function, None, expression.span);
                self.takes(place, &function.params, Sees::Everything, |reader| {
                    reader.signature(&function.attributes, &function.params);
                    reader.exit(ExitKind::Return, Some(function.body), function.body.span);
                });
            }
            ExprKind::AnonymousClass(class) => self.class(class, expression.span),
            _ => {
                let ControlFlow::Continue(()) = walk_expr(self, expression);
            }
        }
    }

    /// Reads the elements of an array.
    fn elements(&mut self, elements: &[ArrayElement<'_, '_>]) {
        for element in elements {
            if let Some(key) = &element.key {
                self.expression(key, Place::of(Position::Key));
            }
            self.expression(element.value(), Place::of(Position::Element));
        }
    }

    /// Reads an assignment.
    fn assignment(&mut self, assign: &AssignExpr<'_, '_>) {
        if assign.op == AssignOp::Assign {
            self.bind(assign.target, Some(assign.value));
        }
        self.expression(assign.target, ANYWHERE);
        self.expression(assign.value, Place::of(Position::Assigned));
    }

    /// Reads a `match`, any of whose values may be what is in `place`.
    fn choice(&mut self, choice: &MatchExpr<'_, '_>, place: Place) {
        self.expression(choice.subject, Place::of(Position::Compared));
        for arm in choice.arms.iter() {
            for condition in arm.conditions.iter().flat_map(|all| all.iter()) {
                self.expression(condition, Place::of(Position::Compared));
            }
            self.expression(&arm.body, place.part());
        }
    }

    /// Keeps what is returned or thrown, and reads it.
    pub(super) fn exit(&mut self, kind: ExitKind, value: Option<&Expr<'_, '_>>, span: Span) {
        let at = self.at(span);
        let exit = Exit {
            kind,
            value: value.map(|value| self.value(value)),
            at,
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

    /// Keeps and reads a part of the language that is written like a call.
    /// The source names it, because `exit` and `die` are one to the parser.
    fn construct(&mut self, span: Span, argument: Option<&Expr<'_, '_>>) {
        let written = self.written(span);
        let end = written.find(|character: char| !matches!(character, 'a'..='z' | 'A'..='Z' | '_'));
        let name = written.get(..end.unwrap_or(written.len()));
        let name = name.map(str::to_ascii_lowercase);
        let arguments = argument.map(|value| Argument {
            name: None,
            value: self.value(value),
            spread: false,
        });
        let call = self.facts.calls.len();
        let at = self.at(span);
        self.facts.calls.push(Call {
            kind: CallKind::Construct,
            name,
            on: None,
            arguments: arguments.into_iter().collect(),
            at,
            within: self.within,
        });
        if let Some(argument) = argument {
            self.expression(argument, Place::of(Position::Argument { call, index: 0 }));
        }
    }

    /// Keeps a call and answers its place.
    fn call(
        &mut self,
        kind: CallKind,
        called: &Expr<'_, '_>,
        on: Option<&Expr<'_, '_>>,
        arguments: &[Arg<'_, '_>],
        span: Span,
    ) -> usize {
        let name = match &called.kind {
            ExprKind::Name(name) => Some(self.named(name)),
            ExprKind::Identifier(name) => Some(name.as_str().to_owned()),
            _ => None,
        };
        let call = Call {
            kind,
            name,
            on: on.map(|on| self.at(on.span)),
            arguments: self.values(arguments),
            at: self.at(span),
            within: self.within,
        };
        self.facts.calls.push(call);
        self.facts.calls.len().saturating_sub(1)
    }

    /// Keeps and reads an attribute.
    pub(super) fn attribute(&mut self, attribute: &Attribute<'_, '_>) {
        let place = self.facts.attributes.len();
        let kept = crate::Attribute {
            name: self.named(&attribute.name),
            arguments: self.values(&attribute.args),
            at: self.at(attribute.span),
            within: self.within,
        };
        self.facts.attributes.push(kept);
        self.arguments(&attribute.args, |index| Position::Attribute {
            attribute: place,
            index,
        });
    }

    /// Reads arguments, each of which is at the position `position` answers.
    fn arguments(&mut self, arguments: &[Arg<'_, '_>], position: impl Fn(usize) -> Position) {
        for (index, argument) in arguments.iter().enumerate() {
            if let Some(value) = argument.value() {
                self.expression(value, Place::of(position(index)));
            }
        }
    }

    /// Reads what stands before the body of a function.
    pub(super) fn signature(
        &mut self,
        attributes: &[Attribute<'_, '_>],
        parameters: &[php_ast::Param<'_, '_>],
    ) {
        for attribute in attributes {
            self.attribute(attribute);
        }
        for parameter in parameters {
            self.parameter(parameter);
        }
    }

    /// What arguments are. A `?` that is left open stays in its place.
    fn values(&self, arguments: &[Arg<'_, '_>]) -> Vec<Argument> {
        let argument = |argument: &Arg<'_, '_>| Argument {
            name: argument.name.as_ref().map(|name| self.named(name)),
            value: argument.value().map_or_else(
                || Value {
                    at: self.at(argument.span),
                    kind: Kind::Other,
                },
                |value| self.value(value),
            ),
            spread: matches!(argument.kind, ArgKind::Spread(_)),
        };
        arguments.iter().map(argument).collect()
    }

    /// What `expression` is.
    pub(super) fn value(&self, expression: &Expr<'_, '_>) -> Value {
        self.value_in(expression, 0)
    }

    /// What `expression` is, inside `depth` joined values and choices. An
    /// array inside an array makes this call itself, and
    /// [`depth`](super::depth) bounds those.
    fn value_in(&self, expression: &Expr<'_, '_>, depth: usize) -> Value {
        let inner = expression.bare();
        let kind = match &inner.kind {
            ExprKind::Array(elements) => Kind::Array(
                elements
                    .iter()
                    .map(|element| self.element(element, depth))
                    .collect(),
            ),
            ExprKind::Variable(name) => self.scopes.parameter(name).unwrap_or(Kind::Name),
            _ => expression::made(inner, depth, |part, depth| self.value_in(part, depth))
                .or_else(|| self.text(inner).map(Kind::Text))
                .unwrap_or_else(|| kind(inner)),
        };
        Value {
            at: self.at(inner.span),
            kind,
        }
    }

    /// What one element of an array is.
    fn element(&self, element: &ArrayElement<'_, '_>, depth: usize) -> Element {
        Element {
            at: self.at(element.span),
            key: element.key.as_ref().map(|key| self.value_in(key, depth)),
            value: self.value_in(element.value(), depth),
            spread: element.is_spread(),
        }
    }
}

impl Made for Expr<'_, '_> {
    fn bare(&self) -> &Self {
        let mut inner = self;
        while let ExprKind::Parenthesized(next) = &inner.kind {
            inner = next;
        }
        inner
    }

    fn joins(&self) -> Option<Vec<&Self>> {
        match &self.kind {
            ExprKind::Binary(binary) if binary.op == BinaryOp::Concat => {
                Some(vec![binary.left, binary.right])
            }
            _ => None,
        }
    }

    /// Without a second part, the first part of `?:` is one of the values.
    fn chooses(&self) -> Option<Vec<&Self>> {
        match &self.kind {
            ExprKind::Ternary(choice) => Some(vec![
                choice.then_expr.unwrap_or(choice.condition),
                choice.else_expr,
            ]),
            ExprKind::NullCoalesce(either) => Some(vec![either.left, either.right]),
            ExprKind::Match(choice) => Some(choice.arms.iter().map(|arm| &arm.body).collect()),
            _ => None,
        }
    }
}

/// Where the operands of `operator` are, when its result is in `place`.
fn operand(operator: BinaryOp, place: Place) -> Place {
    match operator {
        BinaryOp::Concat => place.part(),
        BinaryOp::Equal
        | BinaryOp::NotEqual
        | BinaryOp::Identical
        | BinaryOp::NotIdentical
        | BinaryOp::Less
        | BinaryOp::LessOrEqual
        | BinaryOp::Greater
        | BinaryOp::GreaterOrEqual
        | BinaryOp::Spaceship => Place::of(Position::Compared),
        _ => ANYWHERE,
    }
}

/// What an expression is that is neither a text nor an array.
fn kind(expression: &Expr<'_, '_>) -> Kind {
    match &expression.kind {
        ExprKind::Int(_) | ExprKind::Float(_) => Kind::Number,
        ExprKind::UnaryPrefix(unary)
            if matches!(unary.op, UnaryPrefixOp::Negate | UnaryPrefixOp::Plus)
                && matches!(unary.operand.kind, ExprKind::Int(_) | ExprKind::Float(_)) =>
        {
            Kind::Number
        }
        ExprKind::Bool(value) => Kind::Boolean(*value),
        ExprKind::Null => Kind::Null,
        ExprKind::Variable(_)
        | ExprKind::VariableVariable(_)
        | ExprKind::Name(_)
        | ExprKind::MagicConst(_)
        | ExprKind::ArrayAccess(_)
        | ExprKind::PropertyAccess(_)
        | ExprKind::NullsafePropertyAccess(_)
        | ExprKind::StaticPropertyAccess(_)
        | ExprKind::StaticPropertyAccessDynamic { .. }
        | ExprKind::ClassConstAccess(_)
        | ExprKind::ClassConstAccessDynamic { .. } => Kind::Name,
        ExprKind::FunctionCall(_)
        | ExprKind::New(_)
        | ExprKind::MethodCall(_)
        | ExprKind::NullsafeMethodCall(_)
        | ExprKind::StaticMethodCall(_)
        | ExprKind::StaticMethodCallDynamic(_) => Kind::Call,
        ExprKind::Closure(_) | ExprKind::ArrowFunction(_) | ExprKind::CallableCreate(_) => {
            Kind::Function
        }
        _ => Kind::Other,
    }
}
