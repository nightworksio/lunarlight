//! The statements and the declarations of PHP.

use std::ops::ControlFlow;

use php_ast::visitor::{walk_block, walk_stmt};
use php_ast::{
    Attribute, ClassConstDecl, ClassDecl, ClassMember, ClassMemberKind, EnumMember, EnumMemberKind,
    Expr, Ident, MethodDecl, Name, NamespaceBody, NamespaceDecl, Param, PropertyDecl, PropertyHook,
    PropertyHookBody, PropertyHookKind, Span, Stmt, StmtKind, SwitchStmt, TraitUseDecl, UseDecl,
    UseItem, UseKind,
};

use super::Reader;
use super::markup::Html;
use crate::place::Place;
use crate::scope::Sees;
use crate::{DeclarationKind, ExitKind, Import, ImportKind, Parent, ParentKind, Position};

impl Reader<'_> {
    /// Reads a statement.
    pub(super) fn statement(&mut self, statement: &Stmt<'_, '_>) {
        let span = statement.span;
        match &statement.kind {
            StmtKind::Echo(outputs) => {
                for output in outputs.iter() {
                    self.expression(output, Place::of(Position::Output));
                }
                // What one value echoed is, for an attribute of HTML that
                // it is written in.
                if let [output] = &**outputs {
                    let value = self.value(output);
                    let bytes = span.start as usize..span.end as usize;
                    self.echoes.push((bytes, value));
                }
            }
            StmtKind::InlineHtml(_) => self.inline(span),
            StmtKind::Return(value) => self.exit(ExitKind::Return, *value, span),
            StmtKind::Throw(value) => self.exit(ExitKind::Throw, Some(value), span),
            StmtKind::Switch(switch) => self.switch(switch),
            StmtKind::Use(uses) => self.imports(uses),
            StmtKind::Namespace(namespace) => self.namespace(namespace, span),
            StmtKind::Function(function) => {
                let kind = DeclarationKind::Function;
                let place = self.declare(kind, name(&function.name), span);
                self.takes(place, &function.params, Sees::Nothing, |reader| {
                    reader.signature(&function.attributes, &function.params);
                    let ControlFlow::Continue(()) = walk_block(reader, function.body);
                });
            }
            StmtKind::Class(class) => {
                let start = self.tokens.class(span.start);
                self.class(class, Span::new(start, span.end));
            }
            StmtKind::Interface(interface) => {
                let kind = DeclarationKind::Interface;
                let place = self.declare(kind, name(&interface.name), span);
                self.parents(place, ParentKind::Extends, &interface.extends);
                self.inside(place, |reader| {
                    reader.signature(&interface.attributes, &[]);
                    interface
                        .body
                        .members
                        .iter()
                        .for_each(|each| reader.member(each));
                });
            }
            StmtKind::Trait(shared) => {
                let place = self.declare(DeclarationKind::Trait, name(&shared.name), span);
                self.inside(place, |reader| {
                    reader.signature(&shared.attributes, &[]);
                    shared
                        .body
                        .members
                        .iter()
                        .for_each(|each| reader.member(each));
                });
            }
            StmtKind::Enum(listed) => {
                let place = self.declare(DeclarationKind::Enum, name(&listed.name), span);
                self.parents(place, ParentKind::Implements, &listed.implements);
                self.inside(place, |reader| {
                    reader.signature(&listed.attributes, &[]);
                    listed
                        .body
                        .members
                        .iter()
                        .for_each(|each| reader.enum_member(each));
                });
            }
            StmtKind::Const(constants) => {
                for item in constants.iter() {
                    let kind = DeclarationKind::Constant;
                    let value = Some(&item.value);
                    self.held(kind, &item.name, &item.attributes, value, &[], item.span);
                }
            }
            StmtKind::StaticVar(variables) => {
                for value in variables.iter().filter_map(|each| each.default.as_ref()) {
                    self.expression(value, Place::of(Position::Assigned));
                }
            }
            StmtKind::Foreach(each) => {
                for target in each.key.iter().chain([&each.value]) {
                    self.bind(target, None);
                }
                let ControlFlow::Continue(()) = walk_stmt(self, statement);
            }
            _ => {
                let ControlFlow::Continue(()) = walk_stmt(self, statement);
            }
        }
    }

    /// Keeps where HTML is, outside the PHP, and the declaration it is in:
    /// it is read once the PHP is, as a tag may have PHP in it.
    fn inline(&mut self, span: Span) {
        self.html.push(Html {
            bytes: span.start as usize..span.end as usize,
            within: self.within,
        });
    }

    /// Reads a `switch`, whose values are compared with its subject.
    fn switch(&mut self, switch: &SwitchStmt<'_, '_>) {
        self.expression(&switch.expr, Place::of(Position::Compared));
        for case in switch.body.cases.iter() {
            if let Some(value) = &case.value {
                self.expression(value, Place::of(Position::Compared));
            }
            case.body.iter().for_each(|each| self.statement(each));
        }
    }

    /// Keeps what a `use` outside a class imports.
    fn imports(&mut self, uses: &UseDecl<'_, '_>) {
        for item in uses.uses.iter() {
            let at = self.at(item.span);
            self.facts.imports.push(Import {
                path: path(item),
                from: None,
                alias: item.alias.as_ref().and_then(name),
                kind: match item.kind.unwrap_or(uses.kind) {
                    UseKind::Function => ImportKind::Function,
                    UseKind::Const => ImportKind::Constant,
                    _ => ImportKind::Name,
                },
                at,
            });
        }
    }

    /// Reads a namespace. One without braces holds everything up to the next
    /// one, so the reading stays inside it.
    fn namespace(&mut self, namespace: &NamespaceDecl<'_, '_>, span: Span) {
        self.within = None;
        let name = namespace.name.as_ref().map(|name| self.named(name));
        let place = self.declare(DeclarationKind::Module, name, span);
        if let NamespaceBody::Braced(block) = &namespace.body {
            self.inside(place, |reader| {
                let ControlFlow::Continue(()) = walk_block(reader, block);
            });
        } else {
            self.within = Some(place);
        }
    }

    /// Reads a class, which has no name where an expression makes it.
    pub(super) fn class(&mut self, class: &ClassDecl<'_, '_>, span: Span) {
        let name = class.name.as_ref().and_then(name);
        let place = self.declare(DeclarationKind::Class, name, span);
        self.parents(place, ParentKind::Extends, class.extends.as_slice());
        self.parents(place, ParentKind::Implements, &class.implements);
        self.inside(place, |reader| {
            reader.signature(&class.attributes, &[]);
            class
                .body
                .members
                .iter()
                .for_each(|each| reader.member(each));
        });
    }

    /// Keeps what the declaration at `place` builds on.
    fn parents(&mut self, place: usize, kind: ParentKind, names: &[Name<'_, '_>]) {
        let parent = |name: &Name<'_, '_>| Parent {
            kind,
            name: self.named(name),
            at: self.at(name.span()),
        };
        let parents: Vec<Parent> = names.iter().map(parent).collect();
        if let Some(declaration) = self.facts.declarations.get_mut(place) {
            declaration.parents.extend(parents);
        }
    }

    /// Reads a member of a class, an interface or a trait.
    pub(super) fn member(&mut self, member: &ClassMember<'_, '_>) {
        match &member.kind {
            ClassMemberKind::Property(property) => self.property(property, member.span),
            ClassMemberKind::Method(method) => self.method(method, member.span),
            ClassMemberKind::ClassConst(constant) => self.constant(constant, member.span),
            member => {
                if let ClassMemberKind::TraitUse(uses) = member {
                    self.uses(uses);
                }
            }
        }
    }

    /// Reads a member of an enum.
    pub(super) fn enum_member(&mut self, member: &EnumMember<'_, '_>) {
        let span = member.span;
        match &member.kind {
            EnumMemberKind::Case(case) => {
                let kind = DeclarationKind::Case;
                let value = case.value.as_ref();
                self.held(kind, &case.name, &case.attributes, value, &[], span);
            }
            EnumMemberKind::Method(method) => self.method(method, span),
            EnumMemberKind::ClassConst(constant) => self.constant(constant, span),
            EnumMemberKind::Property(property) => self.property(property, span),
            member => {
                if let EnumMemberKind::TraitUse(uses) = member {
                    self.uses(uses);
                }
            }
        }
    }

    fn property(&mut self, property: &PropertyDecl<'_, '_>, span: Span) {
        let kind = DeclarationKind::Property;
        let value = property.default.as_ref();
        let (attributes, hooks) = (&property.attributes, &property.hooks);
        self.held(kind, &property.name, attributes, value, hooks, span);
    }

    fn constant(&mut self, constant: &ClassConstDecl<'_, '_>, span: Span) {
        let kind = DeclarationKind::Constant;
        let value = Some(&constant.value);
        self.held(kind, &constant.name, &constant.attributes, value, &[], span);
    }

    fn method(&mut self, method: &MethodDecl<'_, '_>, span: Span) {
        let place = self.declare(DeclarationKind::Method, name(&method.name), span);
        self.takes(place, &method.params, Sees::Nothing, |reader| {
            reader.signature(&method.attributes, &method.params);
            if let Some(body) = method.body {
                let ControlFlow::Continue(()) = walk_block(reader, body);
            }
        });
    }

    /// Keeps the traits a class takes in as what it builds on.
    fn uses(&mut self, uses: &TraitUseDecl<'_, '_>) {
        if let Some(class) = self.within {
            self.parents(class, ParentKind::Uses, &uses.traits);
        }
    }

    /// Reads a declaration that holds a value.
    fn held(
        &mut self,
        kind: DeclarationKind,
        named: &Ident<'_>,
        attributes: &[Attribute<'_, '_>],
        value: Option<&Expr<'_, '_>>,
        hooks: &[PropertyHook<'_, '_>],
        span: Span,
    ) {
        let place = self.declare(kind, name(named), span);
        self.inside(place, |reader| {
            reader.signature(attributes, &[]);
            if let Some(value) = value {
                reader.expression(value, Place::of(Position::Assigned));
            }
            for hook in hooks {
                reader.hook(hook);
            }
        });
    }

    /// Reads what runs when a property is read or written. `get => $value`
    /// returns the value; `set => $value` stores it.
    fn hook(&mut self, hook: &PropertyHook<'_, '_>) {
        self.signature(&hook.attributes, &hook.params);
        match &hook.body {
            PropertyHookBody::Expression(value) if hook.kind == PropertyHookKind::Get => {
                self.exit(ExitKind::Return, Some(value), value.span);
            }
            PropertyHookBody::Expression(value) => {
                self.expression(value, Place::of(Position::Assigned));
            }
            body => {
                if let PropertyHookBody::Block(block) = body {
                    let ControlFlow::Continue(()) = walk_block(self, block);
                }
            }
        }
    }

    /// Reads a parameter. One with a modifier declares a property of the
    /// class, and not of the constructor it is written in.
    pub(super) fn parameter(&mut self, parameter: &Param<'_, '_>) {
        let (attributes, value) = (&parameter.attributes, parameter.default.as_ref());
        if parameter.modifiers.is_empty() && parameter.hooks.is_empty() {
            self.signature(attributes, &[]);
            if let Some(value) = value {
                self.expression(value, Place::of(Position::Assigned));
            }
            return;
        }
        let constructor = self.within;
        let of = |place| self.facts.declarations.get(place);
        self.within = constructor.and_then(of).and_then(|method| method.within);
        let kind = DeclarationKind::Property;
        let (named, span) = (&parameter.name, parameter.span);
        self.held(kind, named, attributes, value, &parameter.hooks, span);
        self.within = constructor;
    }
}

/// The name an identifier is. Where the source has an error instead of a
/// name, there is none.
fn name(identifier: &Ident<'_>) -> Option<String> {
    identifier.as_str().map(str::to_owned)
}

/// The whole name an item of a `use` imports. The parser puts what a group
/// has in common before each of its names.
fn path(item: &UseItem<'_, '_>) -> String {
    item.name.join_parts().into_owned()
}
