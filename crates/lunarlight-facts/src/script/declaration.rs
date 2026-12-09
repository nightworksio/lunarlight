//! The declarations and the imports of TypeScript and JavaScript.

use oxc_ast::ast::{
    AssignmentPattern, AssignmentTargetPropertyIdentifier, AssignmentTargetWithDefault,
    BindingPattern, BlockStatement, CatchClause, Class, ClassElement, ComputedMemberExpression,
    Declaration, Decorator, ExportAllDeclaration, ExportDefaultDeclaration,
    ExportDefaultDeclarationKind, ExportFromDeclaration, ExportNamedDeclaration, Expression,
    ForInStatement, ForOfStatement, ForStatement, ForStatementInit, FormalParameter, Function,
    FunctionBody, ImportDeclaration, ImportDeclarationSpecifier, PropertyKey, ReturnStatement,
    StringLiteral, SwitchStatement, TSClassImplements, TSExportAssignment,
    TSExternalModuleDeclaration, TSImportEqualsDeclaration, TSInterfaceDeclaration,
    TSInterfaceHeritage, TSModuleReference, TSNamespaceDeclaration, TSNamespaceDeclarationBody,
    TSSignature, TSType, TSTypeAnnotation, ThrowStatement, VariableDeclaration,
    VariableDeclarationKind, VariableDeclarator,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::{GetSpan, Span};

use super::Reader;
use super::text::string;
use crate::place::{ANYWHERE, Place};
use crate::{
    Attribute, DeclarationKind as Kind, ExitKind, Import, ImportKind, Parent, ParentKind, Position,
};

/// What the tree's own walk hands over as it comes past it.
impl<'arena> Visit<'arena> for Reader<'_, '_> {
    fn visit_expression(&mut self, expression: &Expression<'arena>) {
        self.expression(expression, ANYWHERE);
    }

    fn visit_string_literal(&mut self, text: &StringLiteral<'arena>) {
        self.literal(self.text(text), ANYWHERE, self.at(text.span));
    }

    fn visit_declaration(&mut self, declaration: &Declaration<'arena>) {
        let span = declaration.span();
        match declaration {
            Declaration::VariableDeclaration(variables) => self.variables(variables),
            Declaration::FunctionDeclaration(function) => {
                self.function(Kind::Function, None, function, span);
            }
            Declaration::ClassDeclaration(class) => self.class(class),
            Declaration::TSTypeAliasDeclaration(alias) => {
                self.declare(Kind::Type, Some(alias.id.name.to_string()), span, |_| ());
            }
            Declaration::TSInterfaceDeclaration(interface) => self.interface(interface),
            Declaration::TSEnumDeclaration(listed) => {
                let name = Some(listed.id.name.to_string());
                self.declare(Kind::Enum, name, span, |reader| {
                    for member in &listed.body.members {
                        let name = Some(string(member.id.static_name()));
                        reader.declare(Kind::Case, name, member.span, |reader| {
                            if let Some(value) = &member.initializer {
                                reader.expression(value, Place::of(Position::Assigned));
                            }
                        });
                    }
                });
            }
            Declaration::TSExternalModuleDeclaration(module) => self.external(module),
            Declaration::TSNamespaceDeclaration(module) => self.namespace(module),
            Declaration::TSGlobalDeclaration(global) => {
                self.declare(Kind::Module, Some("global".to_owned()), span, |reader| {
                    reader.visit_ts_module_block(&global.body);
                });
            }
            Declaration::TSImportEqualsDeclaration(import) => self.import_equals(import),
        }
    }

    fn visit_export_default_declaration(&mut self, export: &ExportDefaultDeclaration<'arena>) {
        match &export.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
                self.function(Kind::Function, None, function, function.span);
            }
            ExportDefaultDeclarationKind::ClassDeclaration(class) => self.class(class),
            ExportDefaultDeclarationKind::TSInterfaceDeclaration(interface) => {
                self.interface(interface);
            }
            declared => {
                if let Some(value) = declared.as_expression() {
                    self.returned(value, export.span);
                }
            }
        }
    }

    fn visit_ts_export_assignment(&mut self, export: &TSExportAssignment<'arena>) {
        self.returned(&export.expression, export.span);
    }

    fn visit_return_statement(&mut self, left: &ReturnStatement<'arena>) {
        self.exit(ExitKind::Return, left.argument.as_ref(), left.span);
    }

    fn visit_throw_statement(&mut self, left: &ThrowStatement<'arena>) {
        self.exit(ExitKind::Throw, Some(&left.argument), left.span);
    }

    fn visit_switch_statement(&mut self, choice: &SwitchStatement<'arena>) {
        let compared = Place::of(Position::Compared);
        self.expression(&choice.discriminant, compared);
        self.scopes.block();
        for case in &choice.cases {
            self.lexical(&case.consequent);
        }
        for case in &choice.cases {
            if let Some(value) = &case.test {
                self.expression(value, compared);
            }
            self.visit_statements(&case.consequent);
        }
        self.scopes.leave();
    }

    fn visit_function_body(&mut self, body: &FunctionBody<'arena>) {
        self.lexical(&body.statements);
        walk::walk_function_body(self, body);
    }

    fn visit_block_statement(&mut self, block: &BlockStatement<'arena>) {
        self.scopes.block();
        self.lexical(&block.body);
        walk::walk_block_statement(self, block);
        self.scopes.leave();
    }

    fn visit_for_statement(&mut self, each: &ForStatement<'arena>) {
        self.scopes.block();
        if let Some(ForStatementInit::VariableDeclaration(variables)) = &each.init {
            self.variable_names(variables);
        }
        walk::walk_for_statement(self, each);
        self.scopes.leave();
    }

    fn visit_for_in_statement(&mut self, each: &ForInStatement<'arena>) {
        self.scopes.block();
        self.head(&each.left);
        walk::walk_for_in_statement(self, each);
        self.scopes.leave();
    }

    fn visit_for_of_statement(&mut self, each: &ForOfStatement<'arena>) {
        self.scopes.block();
        self.head(&each.left);
        walk::walk_for_of_statement(self, each);
        self.scopes.leave();
    }

    fn visit_catch_clause(&mut self, clause: &CatchClause<'arena>) {
        self.scopes.block();
        if let Some(caught) = &clause.param {
            self.names(&caught.pattern);
        }
        walk::walk_catch_clause(self, clause);
        self.scopes.leave();
    }

    fn visit_variable_declarator(&mut self, variable: &VariableDeclarator<'arena>) {
        self.declared(&variable.id, variable.init.as_ref());
        self.visit_binding_pattern(&variable.id);
        if let Some(value) = &variable.init {
            self.expression(value, Place::of(Position::Assigned));
        }
    }

    fn visit_formal_parameter(&mut self, parameter: &FormalParameter<'arena>) {
        self.visit_decorators(&parameter.decorators);
        let read = |reader: &mut Self| {
            reader.visit_binding_pattern(&parameter.pattern);
            if let Some(value) = &parameter.initializer {
                reader.expression(value, Place::of(Position::Assigned));
            }
        };
        // `constructor(private cart: Cart)` declares a property of the class.
        if parameter.accessibility.is_some() || parameter.readonly || parameter.r#override {
            let name = name(&parameter.pattern);
            let constructor = self.within;
            let of = |place| self.facts.declarations.get(place);
            self.within = constructor.and_then(of).and_then(|method| method.within);
            self.declare(Kind::Property, name, parameter.span, read);
            self.within = constructor;
        } else {
            read(self);
        }
    }

    fn visit_computed_member_expression(&mut self, access: &ComputedMemberExpression<'arena>) {
        self.expression(&access.object, ANYWHERE);
        self.expression(&access.expression, Place::of(Position::Index));
    }

    fn visit_assignment_pattern(&mut self, pattern: &AssignmentPattern<'arena>) {
        self.visit_binding_pattern(&pattern.left);
        self.expression(&pattern.right, Place::of(Position::Assigned));
    }

    fn visit_assignment_target_with_default(
        &mut self,
        target: &AssignmentTargetWithDefault<'arena>,
    ) {
        self.visit_assignment_target(&target.binding);
        self.expression(&target.init, Place::of(Position::Assigned));
    }

    fn visit_assignment_target_property_identifier(
        &mut self,
        target: &AssignmentTargetPropertyIdentifier<'arena>,
    ) {
        if let Some(value) = &target.init {
            self.expression(value, Place::of(Position::Assigned));
        }
    }

    fn visit_decorator(&mut self, decorator: &Decorator<'arena>) {
        self.decorator(decorator);
    }

    fn visit_import_declaration(&mut self, import: &ImportDeclaration<'arena>) {
        let from = &import.source;
        match &import.specifiers {
            None => self.import(None, None, ImportKind::Effects, from, from.span),
            Some(specifiers) => {
                for specifier in specifiers {
                    let (name, kind) = match specifier {
                        ImportDeclarationSpecifier::ImportSpecifier(one) => {
                            (Some(one.imported.name().to_string()), ImportKind::Name)
                        }
                        ImportDeclarationSpecifier::ImportDefaultSpecifier(_) => {
                            (Some("default".to_owned()), ImportKind::Name)
                        }
                        ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => {
                            (None, ImportKind::Everything)
                        }
                    };
                    let local = specifier.name().to_string();
                    let alias = (name.as_deref() != Some(&local)).then_some(local);
                    self.import(name, alias, kind, from, specifier.span());
                }
            }
        }
        self.source(from);
    }

    // What a module exports of its own names holds no facts: the names are
    // declared where they are.
    fn visit_export_named_declaration(&mut self, _: &ExportNamedDeclaration<'arena>) {}

    fn visit_export_from_declaration(&mut self, export: &ExportFromDeclaration<'arena>) {
        let from = &export.source;
        for one in &export.specifiers {
            let name = one.local.name().to_string();
            let alias = one.exported.name().to_string();
            let alias = (name != alias).then_some(alias);
            self.import(Some(name), alias, ImportKind::Name, from, one.span);
        }
        self.source(from);
    }

    fn visit_export_all_declaration(&mut self, export: &ExportAllDeclaration<'arena>) {
        let alias = export.exported.as_ref().map(|name| name.name().to_string());
        self.import(
            None,
            alias,
            ImportKind::Everything,
            &export.source,
            export.span,
        );
        self.source(&export.source);
    }

    // Types hold no facts, and there is no end to how long one may be.
    fn visit_ts_type(&mut self, _: &TSType<'arena>) {}
    fn visit_ts_type_annotation(&mut self, _: &TSTypeAnnotation<'arena>) {}
}

impl<'arena> Reader<'_, '_> {
    /// Reads variables. Those of a module are what it declares, and those of a
    /// function are its own.
    fn variables(&mut self, variables: &VariableDeclaration<'arena>) {
        let outer = self
            .within
            .and_then(|place| self.facts.declarations.get(place));
        let own = outer.is_some_and(|outer| outer.kind != Kind::Module);
        let kind = match variables.kind {
            VariableDeclarationKind::Const => Kind::Constant,
            _ => Kind::Variable,
        };
        for variable in &variables.declarations {
            if own {
                self.visit_variable_declarator(variable);
            } else {
                self.declare(kind, name(&variable.id), variable.span, |reader| {
                    reader.visit_variable_declarator(variable);
                });
            }
        }
    }

    /// Reads a function. It has the name of the property it is in, where it is
    /// in one.
    pub(super) fn function(
        &mut self,
        kind: Kind,
        name: Option<String>,
        function: &Function<'arena>,
        span: Span,
    ) {
        let own = function.id.as_ref().map(|name| name.name.to_string());
        self.declare(kind, name.or(own), span, |reader| {
            reader.takes(&function.params, |reader| {
                if let Some(body) = &function.body {
                    reader.visit_function_body(body);
                }
            });
        });
    }

    /// Reads a class.
    pub(super) fn class(&mut self, class: &Class<'arena>) {
        let name = class.id.as_ref().map(|name| name.name.to_string());
        let place = self.declare(Kind::Class, name, class.span, |reader| {
            reader.visit_decorators(&class.decorators);
            if let Some(parent) = &class.heritage {
                reader.expression(&parent.expression, ANYWHERE);
            }
            for member in &class.body.body {
                reader.member(member);
            }
        });
        if let Some(parent) = &class.heritage {
            self.parent(place, ParentKind::Extends, parent.expression.span());
        }
        for TSClassImplements { expression, .. } in &class.implements {
            self.parent(place, ParentKind::Implements, expression.span());
        }
    }

    /// Reads a member of a class.
    fn member(&mut self, member: &ClassElement<'arena>) {
        match member {
            ClassElement::MethodDefinition(method) => {
                self.read_key(&method.key, Place::of(Position::Key));
                let name = self.key_name(&method.key);
                self.visit_decorators_of(
                    Kind::Method,
                    name,
                    &method.decorators,
                    method.span,
                    |reader| {
                        reader.takes(&method.value.params, |reader| {
                            if let Some(body) = &method.value.body {
                                reader.visit_function_body(body);
                            }
                        });
                    },
                );
            }
            ClassElement::PropertyDefinition(property) => {
                self.held(
                    &property.key,
                    &property.decorators,
                    property.value.as_ref(),
                    property.span,
                );
            }
            ClassElement::AccessorProperty(property) => {
                self.held(
                    &property.key,
                    &property.decorators,
                    property.value.as_ref(),
                    property.span,
                );
            }
            member => walk::walk_class_element(self, member),
        }
    }

    /// Reads a property of a class.
    fn held(
        &mut self,
        key: &PropertyKey<'arena>,
        decorators: &[Decorator<'arena>],
        value: Option<&Expression<'arena>>,
        span: Span,
    ) {
        self.read_key(key, Place::of(Position::Key));
        let name = self.key_name(key);
        self.visit_decorators_of(Kind::Property, name, decorators, span, |reader| {
            if let Some(value) = value {
                reader.expression(value, Place::of(Position::Assigned));
            }
        });
    }

    /// Reads a member of a class and the decorators on it.
    fn visit_decorators_of(
        &mut self,
        kind: Kind,
        name: Option<String>,
        decorators: &[Decorator<'arena>],
        span: Span,
        inside: impl FnOnce(&mut Self),
    ) {
        self.declare(kind, name, span, |reader| {
            for decorator in decorators {
                reader.decorator(decorator);
            }
            inside(reader);
        });
    }

    /// Reads the key of a property for `place`: a text in quotes is one,
    /// in brackets or not, and an expression in brackets is read as one.
    pub(super) fn read_key(&mut self, key: &PropertyKey<'arena>, place: Place) {
        match key {
            PropertyKey::StaticStringLiteral(text) => {
                self.literal(self.text(text), place, self.at(text.span));
            }
            key => {
                if let Some(key) = key.as_expression() {
                    self.expression(key, place);
                }
            }
        }
    }

    /// Reads a member of an interface.
    fn signature(&mut self, member: &TSSignature<'arena>) {
        let (kind, key) = match member {
            TSSignature::TSPropertySignature(property) => (Kind::Property, &property.key),
            TSSignature::TSMethodSignature(method) => (Kind::Method, &method.key),
            _ => return,
        };
        self.declare(kind, self.key_name(key), member.span(), |_| ());
    }

    /// Reads an interface.
    fn interface(&mut self, interface: &TSInterfaceDeclaration<'arena>) {
        let name = Some(interface.id.name.to_string());
        let place = self.declare(Kind::Interface, name, interface.span, |reader| {
            for member in &interface.body.body {
                reader.signature(member);
            }
        });
        for TSInterfaceHeritage { type_name, .. } in &interface.extends {
            self.parent(place, ParentKind::Extends, type_name.span());
        }
    }

    /// Reads a module named by a string, which may declare no body.
    fn external(&mut self, module: &TSExternalModuleDeclaration<'arena>) {
        let name = Some(string(module.id.value));
        self.declare(Kind::Module, name, module.span, |reader| {
            if let Some(block) = &module.body {
                reader.visit_ts_module_block(block);
            }
        });
    }

    /// Reads a namespace, or a module named by a name. `a.b` is one in
    /// another.
    fn namespace(&mut self, module: &TSNamespaceDeclaration<'arena>) {
        let name = Some(module.id.name.to_string());
        self.declare(Kind::Module, name, module.span, |reader| {
            match &module.body {
                TSNamespaceDeclarationBody::TSNamespaceDeclaration(inner) => {
                    reader.namespace(inner);
                }
                TSNamespaceDeclarationBody::TSModuleBlock(block) => {
                    reader.visit_ts_module_block(block);
                }
            }
        });
    }

    /// Keeps and reads a decorator.
    fn decorator(&mut self, decorator: &Decorator<'arena>) {
        let (named, given) = match &decorator.expression {
            Expression::CallExpression(call) => (&call.callee, call.arguments.as_slice()),
            named => (named, [].as_slice()),
        };
        let place = self.facts.attributes.len();
        let kept = Attribute {
            name: self.written(named.span()).to_owned(),
            arguments: self.values(given),
            at: self.at(decorator.expression.span()),
            within: self.within,
        };
        self.facts.attributes.push(kept);
        self.expression(named, ANYWHERE);
        self.arguments(given, |index| Position::Attribute {
            attribute: place,
            index,
        });
    }

    /// Keeps what the declaration at `place` builds on.
    fn parent(&mut self, place: usize, kind: ParentKind, span: Span) {
        let parent = Parent {
            kind,
            name: self.written(span).to_owned(),
            at: self.at(span),
        };
        if let Some(declaration) = self.facts.declarations.get_mut(place) {
            declaration.parents.push(parent);
        }
    }

    /// Reads `import a = b.c` and `import a = require('b')`.
    fn import_equals(&mut self, import: &TSImportEqualsDeclaration<'arena>) {
        let alias = Some(import.id.name.to_string());
        if let TSModuleReference::ExternalModuleReference(module) = &import.module_reference {
            let from = &module.expression;
            self.import(None, alias, ImportKind::Everything, from, import.span);
            self.source(from);
        } else {
            let path = self.written(import.module_reference.span()).to_owned();
            let at = self.at(import.span);
            self.facts.imports.push(Import {
                path,
                from: None,
                alias,
                kind: ImportKind::Name,
                at,
            });
        }
    }

    /// Keeps an import of `name` from a module, or of the module.
    fn import(
        &mut self,
        name: Option<String>,
        alias: Option<String>,
        kind: ImportKind,
        from: &StringLiteral<'arena>,
        span: Span,
    ) {
        let module = string(from.value);
        let (path, from) = match name {
            Some(name) => (name, Some(module)),
            None => (module, None),
        };
        let at = self.at(span);
        self.facts.imports.push(Import {
            path,
            from,
            alias,
            kind,
            at,
        });
    }

    /// Keeps the name of a module.
    fn source(&mut self, module: &StringLiteral<'arena>) {
        self.literal(
            self.text(module),
            Place::of(Position::Module),
            self.at(module.span),
        );
    }
}

/// The name a pattern declares, where it is one.
fn name(pattern: &BindingPattern<'_>) -> Option<String> {
    pattern.get_identifier_name().map(|name| name.to_string())
}
