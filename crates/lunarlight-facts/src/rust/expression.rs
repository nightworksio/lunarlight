//! The expressions of Rust.

use proc_macro2::{Span, TokenStream, TokenTree};
use syn::parse::Parser;
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Arm, BinOp, Block, Expr, ExprCall, Lit, Macro, Stmt, Token, UnOp};

use super::{Reader, depth};
use crate::place::{ANYWHERE, Place};
use crate::{
    Argument, Call, CallKind, DeclarationKind, Element, Exit, ExitKind, Kind, MOST_DEPTH, Piece,
    Position, Quote, Text, Value,
};

impl Reader<'_> {
    /// Reads `expression`, which is there for `place`. [`depth`] bounds how
    /// often this calls itself.
    pub(super) fn expression(&mut self, expression: &Expr, place: Place) {
        match expression {
            Expr::Lit(literal) => {
                self.attributes(&literal.attrs);
                self.lit(&literal.lit, place);
            }
            Expr::Paren(inner) => {
                self.attributes(&inner.attrs);
                self.expression(&inner.expr, place);
            }
            Expr::Reference(inner) => {
                self.attributes(&inner.attrs);
                self.expression(&inner.expr, place);
            }
            Expr::Array(list) => {
                self.attributes(&list.attrs);
                self.elements(&list.elems);
            }
            Expr::Tuple(list) => {
                self.attributes(&list.attrs);
                self.elements(&list.elems);
            }
            Expr::Struct(made) => {
                self.attributes(&made.attrs);
                for field in &made.fields {
                    self.attributes(&field.attrs);
                    self.expression(&field.expr, Place::of(Position::Assigned));
                }
                if let Some(rest) = &made.rest {
                    self.expression(rest, ANYWHERE);
                }
            }
            Expr::Binary(binary) => {
                self.attributes(&binary.attrs);
                let place = operand(&binary.op, place);
                self.expression(&binary.left, place);
                self.expression(&binary.right, place);
            }
            Expr::Assign(assign) => {
                self.attributes(&assign.attrs);
                self.assigned(&assign.left, &assign.right);
                self.expression(&assign.left, ANYWHERE);
                self.expression(&assign.right, Place::of(Position::Assigned));
            }
            Expr::Index(access) => {
                self.attributes(&access.attrs);
                self.expression(&access.expr, ANYWHERE);
                self.expression(&access.index, Place::of(Position::Index));
            }
            Expr::Call(call) => {
                self.attributes(&call.attrs);
                self.call(call);
            }
            Expr::MethodCall(call) => {
                self.attributes(&call.attrs);
                let arguments: Vec<&Expr> = call.args.iter().collect();
                let on = Some(call.receiver.span());
                let name = Some(call.method.to_string());
                let place = self.keep(CallKind::Method, name, on, &arguments, call.span());
                self.expression(&call.receiver, ANYWHERE);
                self.passed(&arguments, |index| Position::Argument {
                    call: place,
                    index,
                });
            }
            Expr::Closure(closure) => {
                self.attributes(&closure.attrs);
                let kind = DeclarationKind::Function;
                self.declare(kind, None, closure.span(), |reader| {
                    reader.closure_takes(&closure.inputs, |reader| reader.returned(&closure.body));
                });
            }
            Expr::Return(left) => {
                self.attributes(&left.attrs);
                let value = left.expr.as_deref();
                self.exit(value, left.span());
            }
            Expr::Block(inner) => {
                self.attributes(&inner.attrs);
                self.block(&inner.block, place);
            }
            Expr::If(choice) => {
                self.attributes(&choice.attrs);
                self.scopes.block();
                self.expression(&choice.cond, ANYWHERE);
                self.shadow_lets(&choice.cond);
                self.block(&choice.then_branch, place.part());
                self.scopes.leave();
                if let Some((_, otherwise)) = &choice.else_branch {
                    self.expression(otherwise, place.part());
                }
            }
            Expr::Match(choice) => {
                self.attributes(&choice.attrs);
                self.expression(&choice.expr, Place::of(Position::Compared));
                for arm in &choice.arms {
                    self.arm(arm, place);
                }
            }
            expression => visit::visit_expr(self, expression),
        }
    }

    /// Reads a block, whose last expression is what is in `place`.
    fn block(&mut self, block: &Block, place: Place) {
        self.scopes.block();
        for statement in &block.stmts {
            match statement {
                Stmt::Expr(value, None) => self.expression(value, place),
                statement => self.visit_stmt(statement),
            }
        }
        self.scopes.leave();
    }

    /// Reads an arm of a `match`, whose value is what is in `place`.
    fn arm(&mut self, arm: &Arm, place: Place) {
        self.attributes(&arm.attrs);
        self.scopes.block();
        self.shadow(&arm.pat);
        self.visit_pat(&arm.pat);
        self.expression(&arm.body, place.part());
        self.scopes.leave();
    }

    /// Reads the elements of an array or a tuple.
    fn elements(&mut self, elements: &Punctuated<Expr, Token![,]>) {
        for element in elements {
            self.expression(element, Place::of(Position::Element));
        }
    }

    /// Keeps and reads what a function is without a `return` before it.
    pub(super) fn returned(&mut self, value: &Expr) {
        self.exit(Some(value), value.span());
    }

    fn exit(&mut self, value: Option<&Expr>, span: Span) {
        let exit = Exit {
            kind: ExitKind::Return,
            value: value.map(|value| self.value(value)),
            at: self.at(span),
            within: self.within,
        };
        self.facts.exits.push(exit);
        if let Some(value) = value {
            self.expression(value, Place::of(Position::Returned));
        }
    }

    /// Keeps and reads a call of something that has a path. By the names
    /// Rust gives things, `Some(a)` makes a value, `Cart::new()` is a function
    /// of a type, and `cart::total()` is a function of a module.
    fn call(&mut self, call: &ExprCall) {
        let arguments: Vec<&Expr> = call.args.iter().collect();
        let (kind, name, on) = match &*call.func {
            Expr::Path(path) => {
                let mut names = path.path.segments.iter().rev();
                let last = names.next().map(|last| last.ident.to_string());
                let of = names.next();
                let whole = Some(self.written(path.span()).to_owned());
                if last.as_deref().is_some_and(capital) {
                    (CallKind::New, whole, None)
                } else if let Some(of) = of.filter(|of| capital(&of.ident.to_string())) {
                    (CallKind::Static, last, Some(of.span()))
                } else {
                    (CallKind::Function, whole, None)
                }
            }
            _ => (CallKind::Function, None, None),
        };
        let place = self.keep(kind, name, on, &arguments, call.span());
        self.expression(&call.func, ANYWHERE);
        self.passed(&arguments, |index| Position::Argument {
            call: place,
            index,
        });
    }

    /// Keeps and reads the call of a macro.
    pub(super) fn called(&mut self, called: &Macro) {
        let given = self.given(called.tokens.clone());
        let name = Some(self.written(called.path.span()).to_owned());
        let Some(given) = given else {
            self.keep(CallKind::Macro, name, None, &[], called.span());
            self.literals(called.tokens.clone());
            return;
        };
        let arguments: Vec<&Expr> = given.iter().collect();
        let place = self.keep(CallKind::Macro, name, None, &arguments, called.span());
        self.given = self.given.saturating_add(1);
        self.passed(&arguments, |index| Position::Argument {
            call: place,
            index,
        });
        self.given = self.given.saturating_sub(1);
    }

    /// The expressions a macro or an attribute is given, if that is what it
    /// is given. What is inside it may hold another macro, so each one may
    /// be half as deep as the one around it.
    pub(super) fn given(&self, tokens: TokenStream) -> Option<Punctuated<Expr, Token![,]>> {
        let most = (depth::MOST / 4) >> self.given;
        if depth::too_deep(tokens.clone(), most).is_some() {
            return None;
        }
        Punctuated::parse_terminated.parse2(tokens).ok()
    }

    /// Keeps the string literals among tokens that are no expressions.
    fn literals(&mut self, tokens: TokenStream) {
        let mut waiting = vec![tokens.into_iter()];
        while let Some(tokens) = waiting.last_mut() {
            match tokens.next() {
                Some(TokenTree::Literal(literal)) => self.lit(&Lit::new(literal), ANYWHERE),
                Some(TokenTree::Group(group)) => waiting.push(group.stream().into_iter()),
                Some(_) => {}
                None => {
                    waiting.pop();
                }
            }
        }
    }

    /// Keeps a call and answers its place.
    fn keep(
        &mut self,
        kind: CallKind,
        name: Option<String>,
        on: Option<Span>,
        arguments: &[&Expr],
        span: Span,
    ) -> usize {
        let call = Call {
            kind,
            name,
            on: on.map(|on| self.at(on)),
            arguments: self.arguments(arguments),
            at: self.at(span),
            within: self.within,
        };
        self.facts.calls.push(call);
        self.facts.calls.len().saturating_sub(1)
    }

    /// Reads arguments, each of which is at the position `position` answers.
    pub(super) fn passed(&mut self, arguments: &[&Expr], position: impl Fn(usize) -> Position) {
        for (index, argument) in arguments.iter().enumerate() {
            self.expression(named(argument).1, Place::of(position(index)));
        }
    }

    /// What arguments are.
    pub(super) fn arguments(&self, arguments: &[&Expr]) -> Vec<Argument> {
        let argument = |argument: &&Expr| {
            let (name, value) = named(argument);
            Argument {
                name: name.map(|name| self.written(name).to_owned()),
                value: self.value(value),
                spread: false,
            }
        };
        arguments.iter().map(argument).collect()
    }

    /// What `expression` is.
    pub(super) fn value(&self, expression: &Expr) -> Value {
        self.value_in(expression, 0)
    }

    /// What `expression` is, inside `depth` joined values and choices. A
    /// list inside a list makes this call itself, and [`depth`] bounds
    /// those. A joined value or a choice does too, and [`MOST_DEPTH`] bounds
    /// those.
    pub(super) fn value_in(&self, expression: &Expr, depth: usize) -> Value {
        let expression = bare(expression);
        let deeper = depth < MOST_DEPTH;
        let kind = match expression {
            Expr::Array(list) => self.list(&list.elems, depth),
            Expr::Tuple(list) => self.list(&list.elems, depth),
            Expr::Lit(literal) => match &literal.lit {
                Lit::Int(_) | Lit::Float(_) => Kind::Number,
                Lit::Bool(value) => Kind::Boolean(value.value),
                literal => self.text(literal).map_or(Kind::Other, Kind::Text),
            },
            Expr::Unary(unary) if matches!(unary.op, UnOp::Neg(_)) => {
                match self.value_in(&unary.expr, depth).kind {
                    Kind::Number => Kind::Number,
                    _ => Kind::Other,
                }
            }
            Expr::Path(path) => self.path(path),
            Expr::Field(_) | Expr::Index(_) => Kind::Name,
            // Deeper than that, they are something else.
            expression if deeper && !joins(expression).is_empty() => {
                let mut found = Vec::new();
                for operand in operands(expression, joins) {
                    self.join(&mut found, operand, depth.saturating_add(1));
                }
                Kind::Joined(found)
            }
            expression if deeper && !chooses(expression).is_empty() => {
                let values = operands(expression, chooses).into_iter();
                Kind::Choice(
                    values
                        .map(|value| self.value_in(value, depth.saturating_add(1)))
                        .collect(),
                )
            }
            // A macro inside a macro is as deep as its tokens may nest.
            Expr::Macro(called) => {
                let joined = self.joined_by(&called.mac, depth.saturating_add(1));
                joined.map_or(Kind::Call, Kind::Joined)
            }
            Expr::Call(_) | Expr::MethodCall(_) | Expr::Struct(_) => Kind::Call,
            Expr::Closure(_) => Kind::Function,
            _ => Kind::Other,
        };
        Value {
            at: self.at(expression.span()),
            kind,
        }
    }

    /// Keeps what `expression` is among values that are joined, or what it
    /// joins where a macro joins it.
    pub(super) fn join(&self, found: &mut Vec<Value>, expression: &Expr, depth: usize) {
        let value = self.value_in(expression, depth);
        match value.kind {
            Kind::Joined(values) => found.extend(values),
            kind => found.push(Value { kind, ..value }),
        }
    }

    fn list(&self, elements: &Punctuated<Expr, Token![,]>, depth: usize) -> Kind {
        let element = |element: &Expr| Element {
            at: self.at(element.span()),
            key: None,
            value: self.value_in(element, depth),
            spread: false,
        };
        Kind::Array(elements.iter().map(element).collect())
    }

    /// Keeps a literal, where it is a string.
    pub(super) fn lit(&mut self, literal: &Lit, place: Place) {
        if let Some(text) = self.text(literal) {
            self.literal(text, place, literal.span());
        }
    }

    /// The text a literal is, where it is a string.
    fn text(&self, literal: &Lit) -> Option<Text> {
        let bytes = match literal {
            Lit::Str(text) => text.value().into_bytes(),
            Lit::ByteStr(bytes) => bytes.value(),
            Lit::CStr(text) => text.value().into_bytes(),
            _ => return None,
        };
        let written = self.written(literal.span());
        let raw = written.trim_start_matches(['b', 'c']).starts_with('r');
        Some(Text {
            quote: if raw { Quote::Raw } else { Quote::Double },
            pieces: Piece::some(&bytes),
        })
    }
}

/// The name an argument of a macro or an attribute is given by, and its
/// value: `name = value` is an assignment to the parser.
fn named(argument: &Expr) -> (Option<Span>, &Expr) {
    match argument {
        Expr::Assign(assign) => (Some(assign.left.span()), &assign.right),
        argument => (None, argument),
    }
}

/// Whether `name` is written as the name of a type.
fn capital(name: &str) -> bool {
    name.starts_with(char::is_uppercase)
}

/// Where the operands of `operator` are, when its result is in `place`.
fn operand(operator: &BinOp, place: Place) -> Place {
    match operator {
        BinOp::Add(_) => place.part(),
        BinOp::Eq(_) | BinOp::Ne(_) | BinOp::Lt(_) | BinOp::Le(_) | BinOp::Gt(_) | BinOp::Ge(_) => {
            Place::of(Position::Compared)
        }
        _ => ANYWHERE,
    }
}

/// What `expression` is made of where `parts` answers any, and what those
/// are made of, in their order. They are taken apart in a loop, so a long
/// row of them takes no stack.
fn operands<'tree>(
    expression: &'tree Expr,
    parts: fn(&'tree Expr) -> Vec<&'tree Expr>,
) -> Vec<&'tree Expr> {
    let mut found = Vec::new();
    let mut waiting = vec![expression];
    while let Some(next) = waiting.pop() {
        let next = bare(next);
        let inner = parts(next);
        if inner.is_empty() {
            found.push(next);
        } else {
            waiting.extend(inner.into_iter().rev());
        }
    }
    found
}

/// `expression` without the parentheses and the `&` before it.
fn bare(expression: &Expr) -> &Expr {
    let mut inner = expression;
    loop {
        inner = match inner {
            Expr::Paren(next) => &next.expr,
            Expr::Reference(next) => &next.expr,
            inner => return inner,
        };
    }
}

/// What `expression` joins with `+`, or nothing.
fn joins(expression: &Expr) -> Vec<&Expr> {
    match expression {
        Expr::Binary(binary) if matches!(binary.op, BinOp::Add(_)) => {
            vec![&binary.left, &binary.right]
        }
        _ => Vec::new(),
    }
}

/// The values `expression` chooses among, or nothing: the arms of a `match`
/// and the branches of an `if` that has an `else`. A branch that ends with a
/// statement gives no value, and is not among them.
fn chooses(expression: &Expr) -> Vec<&Expr> {
    match expression {
        Expr::Match(choice) => (choice.arms.iter())
            .filter_map(|arm| tail(&arm.body))
            .collect(),
        Expr::If(choice) => match &choice.else_branch {
            Some((_, otherwise)) => {
                let then = last(&choice.then_branch);
                then.into_iter().chain(tail(otherwise)).collect()
            }
            None => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// The value `expression` gives: itself, or the last expression of a block.
fn tail(expression: &Expr) -> Option<&Expr> {
    match expression {
        Expr::Block(block) => last(&block.block),
        expression => Some(expression),
    }
}

/// The expression a block ends with, if it ends with one.
fn last(block: &Block) -> Option<&Expr> {
    match block.stmts.last()? {
        Stmt::Expr(value, None) => tail(value),
        _ => None,
    }
}
