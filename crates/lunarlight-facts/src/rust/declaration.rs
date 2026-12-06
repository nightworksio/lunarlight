//! The declarations and the imports of Rust.

use proc_macro2::Ident;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{
    Attribute, Block, Expr, ExprForLoop, ExprWhile, Field, ForeignItem, ImplItem, Item, ItemImpl,
    Local, Meta, Pat, Path, ReturnType, Signature, Stmt, TraitItem, TypeParamBound, UseTree,
    Variant,
};

use super::Reader;
use crate::place::{ANYWHERE, Place};
use crate::{
    DeclarationKind as Kind, Exit, ExitKind, Import, ImportKind, Parent, ParentKind, Position,
    Value,
};

/// What `syn`'s own walk hands over as it comes past it.
impl<'ast> Visit<'ast> for Reader<'_> {
    fn visit_item(&mut self, item: &'ast Item) {
        let span = item.span();
        match item {
            Item::Const(item) => {
                self.held(
                    Kind::Constant,
                    &item.ident,
                    &item.attrs,
                    Some(&item.expr),
                    span,
                );
            }
            Item::Static(item) => {
                self.held(
                    Kind::Constant,
                    &item.ident,
                    &item.attrs,
                    Some(&item.expr),
                    span,
                );
            }
            Item::Enum(listed) => {
                self.declare(Kind::Enum, Some(listed.ident.to_string()), span, |reader| {
                    reader.attributes(&listed.attrs);
                    for variant in &listed.variants {
                        reader.visit_variant(variant);
                    }
                });
            }
            Item::Struct(item) => {
                self.declare(Kind::Struct, Some(item.ident.to_string()), span, |reader| {
                    reader.attributes(&item.attrs);
                    reader.visit_fields(&item.fields);
                });
            }
            Item::Union(item) => {
                self.declare(Kind::Struct, Some(item.ident.to_string()), span, |reader| {
                    reader.attributes(&item.attrs);
                    reader.visit_fields_named(&item.fields);
                });
            }
            Item::Fn(item) => {
                self.function(
                    Kind::Function,
                    &item.attrs,
                    &item.sig,
                    Some(&item.block),
                    span,
                );
            }
            Item::Impl(implemented) => self.implementation(implemented),
            Item::Macro(item) if item.ident.is_some() => {
                let named = item.ident.as_ref().map(Ident::to_string);
                self.declare(Kind::Macro, named, span, |reader| {
                    reader.attributes(&item.attrs);
                });
            }
            Item::Mod(module) => {
                self.declare(
                    Kind::Module,
                    Some(module.ident.to_string()),
                    span,
                    |reader| {
                        reader.attributes(&module.attrs);
                        for item in module.content.iter().flat_map(|(_, items)| items) {
                            reader.visit_item(item);
                        }
                    },
                );
            }
            Item::Trait(item) => {
                let place =
                    self.declare(Kind::Trait, Some(item.ident.to_string()), span, |reader| {
                        reader.attributes(&item.attrs);
                        for item in &item.items {
                            reader.visit_trait_item(item);
                        }
                    });
                for bound in &item.supertraits {
                    if let TypeParamBound::Trait(bound) = bound {
                        self.parent(place, ParentKind::Extends, &bound.path);
                    }
                }
            }
            Item::Type(item) => self.held(Kind::Type, &item.ident, &item.attrs, None, span),
            Item::ExternCrate(item) => {
                self.attributes(&item.attrs);
                let renamed = item.rename.as_ref().map(|(_, alias)| alias.to_string());
                let path = item.ident.to_string();
                self.import(path, renamed, ImportKind::Name, span);
            }
            Item::Use(item) => {
                self.attributes(&item.attrs);
                self.imports(&item.tree, &mut Vec::new());
            }
            item => visit::visit_item(self, item),
        }
    }

    fn visit_impl_item(&mut self, item: &'ast ImplItem) {
        let span = item.span();
        match item {
            ImplItem::Const(item) => {
                self.held(
                    Kind::Constant,
                    &item.ident,
                    &item.attrs,
                    Some(&item.expr),
                    span,
                );
            }
            ImplItem::Fn(item) => {
                self.function(
                    Kind::Method,
                    &item.attrs,
                    &item.sig,
                    Some(&item.block),
                    span,
                );
            }
            ImplItem::Type(item) => self.held(Kind::Type, &item.ident, &item.attrs, None, span),
            item => visit::visit_impl_item(self, item),
        }
    }

    fn visit_trait_item(&mut self, item: &'ast TraitItem) {
        let span = item.span();
        match item {
            TraitItem::Const(item) => {
                let value = item.default.as_ref().map(|(_, value)| value);
                self.held(Kind::Constant, &item.ident, &item.attrs, value, span);
            }
            TraitItem::Fn(item) => {
                self.function(
                    Kind::Method,
                    &item.attrs,
                    &item.sig,
                    item.default.as_ref(),
                    span,
                );
            }
            TraitItem::Type(item) => self.held(Kind::Type, &item.ident, &item.attrs, None, span),
            item => visit::visit_trait_item(self, item),
        }
    }

    fn visit_foreign_item(&mut self, item: &'ast ForeignItem) {
        let span = item.span();
        match item {
            ForeignItem::Fn(item) => {
                self.function(Kind::Function, &item.attrs, &item.sig, None, span);
            }
            ForeignItem::Static(item) => {
                self.held(Kind::Constant, &item.ident, &item.attrs, None, span);
            }
            ForeignItem::Type(item) => {
                self.held(Kind::Type, &item.ident, &item.attrs, None, span);
            }
            item => visit::visit_foreign_item(self, item),
        }
    }

    fn visit_variant(&mut self, variant: &'ast Variant) {
        self.declare(
            Kind::Case,
            Some(variant.ident.to_string()),
            variant.span(),
            |reader| {
                reader.attributes(&variant.attrs);
                reader.visit_fields(&variant.fields);
                if let Some((_, value)) = &variant.discriminant {
                    reader.expression(value, Place::of(Position::Assigned));
                }
            },
        );
    }

    fn visit_field(&mut self, field: &'ast Field) {
        // A field of a tuple has no name, and is no property of its own.
        match &field.ident {
            Some(ident) => self.held(Kind::Property, ident, &field.attrs, None, field.span()),
            None => self.attributes(&field.attrs),
        }
    }

    fn visit_attribute(&mut self, attribute: &'ast Attribute) {
        self.attribute(attribute);
    }

    fn visit_local(&mut self, local: &'ast Local) {
        self.attributes(&local.attrs);
        self.declared(&local.pat, local.init.as_ref().map(|init| &*init.expr));
        self.visit_pat(&local.pat);
        if let Some(value) = &local.init {
            self.expression(&value.expr, Place::of(Position::Assigned));
            if let Some((_, otherwise)) = &value.diverge {
                self.expression(otherwise, ANYWHERE);
            }
        }
        self.shadow(&local.pat);
    }

    fn visit_block(&mut self, block: &'ast Block) {
        self.scopes.block();
        visit::visit_block(self, block);
        self.scopes.leave();
    }

    fn visit_expr_while(&mut self, each: &'ast ExprWhile) {
        self.attributes(&each.attrs);
        self.scopes.block();
        self.expression(&each.cond, ANYWHERE);
        self.shadow_lets(&each.cond);
        self.visit_block(&each.body);
        self.scopes.leave();
    }

    fn visit_expr_for_loop(&mut self, each: &'ast ExprForLoop) {
        self.declared(&each.pat, None);
        self.attributes(&each.attrs);
        self.expression(&each.expr, ANYWHERE);
        self.scopes.block();
        self.shadow(&each.pat);
        self.visit_pat(&each.pat);
        self.visit_block(&each.body);
        self.scopes.leave();
    }

    fn visit_pat(&mut self, pattern: &'ast Pat) {
        match pattern {
            Pat::Lit(literal) => self.lit(&literal.lit, Place::of(Position::Compared)),
            pattern => visit::visit_pat(self, pattern),
        }
    }

    fn visit_expr(&mut self, expression: &'ast Expr) {
        self.expression(expression, ANYWHERE);
    }

    fn visit_macro(&mut self, called: &'ast syn::Macro) {
        self.called(called);
    }
}

impl Reader<'_> {
    /// Reads attributes.
    pub(super) fn attributes(&mut self, attributes: &[Attribute]) {
        for attribute in attributes {
            self.attribute(attribute);
        }
    }

    /// Keeps and reads an attribute. A comment that documents something is
    /// one to the parser, and is no fact.
    fn attribute(&mut self, attribute: &Attribute) {
        let span = attribute.meta.span();
        if self.written(attribute.pound_token.span()) != "#" {
            return;
        }
        let list = match &attribute.meta {
            Meta::List(list) => self.given(list.tokens.clone()),
            _ => None,
        };
        let given: Vec<&Expr> = match &attribute.meta {
            Meta::NameValue(named) => vec![&named.value],
            _ => list.iter().flatten().collect(),
        };
        let place = self.facts.attributes.len();
        let kept = crate::Attribute {
            name: self.written(attribute.path().span()).to_owned(),
            arguments: self.arguments(&given),
            at: self.at(span),
            within: self.within,
        };
        self.facts.attributes.push(kept);
        self.passed(&given, |index| Position::Attribute {
            attribute: place,
            index,
        });
    }

    /// Reads a declaration that may hold a value.
    fn held(
        &mut self,
        kind: Kind,
        ident: &Ident,
        attributes: &[Attribute],
        value: Option<&Expr>,
        span: proc_macro2::Span,
    ) {
        self.declare(kind, Some(ident.to_string()), span, |reader| {
            reader.attributes(attributes);
            if let Some(value) = value {
                reader.expression(value, Place::of(Position::Assigned));
            }
        });
    }

    /// Reads a function.
    fn function(
        &mut self,
        kind: Kind,
        attributes: &[Attribute],
        signature: &Signature,
        body: Option<&Block>,
        span: proc_macro2::Span,
    ) {
        self.declare(kind, Some(signature.ident.to_string()), span, |reader| {
            reader.attributes(attributes);
            reader.takes(signature, |reader| {
                reader.visit_signature(signature);
                match (body, &signature.output) {
                    (Some(body), ReturnType::Type(..)) => reader.body(body),
                    (Some(body), ReturnType::Default) => reader.visit_block(body),
                    (None, _) => {}
                }
            });
        });
    }

    /// Reads the body of a function that returns something, which is what
    /// its last expression is.
    fn body(&mut self, body: &Block) {
        let Some((last, before)) = body.stmts.split_last() else {
            return;
        };
        for statement in before {
            self.visit_stmt(statement);
        }
        match last {
            Stmt::Expr(value, None) if !matches!(value, Expr::Return(_)) => self.returned(value),
            Stmt::Macro(called) if called.semi_token.is_none() => {
                let at = self.at(called.mac.span());
                let kind = crate::Kind::Call;
                self.facts.exits.push(Exit {
                    kind: ExitKind::Return,
                    value: Some(Value { at, kind }),
                    at,
                    within: self.within,
                });
                self.attributes(&called.attrs);
                self.called(&called.mac);
            }
            last => self.visit_stmt(last),
        }
    }

    /// Reads an `impl`, whose name is the type it is for.
    fn implementation(&mut self, implemented: &ItemImpl) {
        let of = Some(self.written(implemented.self_ty.span()).to_owned());
        let span = implemented.span();
        let place = self.declare(Kind::Implementation, of, span, |reader| {
            reader.attributes(&implemented.attrs);
            for item in &implemented.items {
                reader.visit_impl_item(item);
            }
        });
        // `impl !Send for Cart` says what a cart is not.
        if let (Some((path, _)), None) = (&implemented.trait_, &implemented.modifiers.polarity) {
            self.parent(place, ParentKind::Implements, path);
        }
    }

    /// Keeps what the declaration at `place` builds on.
    fn parent(&mut self, place: usize, kind: ParentKind, path: &Path) {
        let parent = Parent {
            kind,
            name: self.written(path.span()).to_owned(),
            at: self.at(path.span()),
        };
        if let Some(declaration) = self.facts.declarations.get_mut(place) {
            declaration.parents.push(parent);
        }
    }

    fn import(
        &mut self,
        path: String,
        alias: Option<String>,
        kind: ImportKind,
        span: proc_macro2::Span,
    ) {
        let at = self.at(span);
        self.facts.imports.push(Import {
            path,
            from: None,
            alias,
            kind,
            at,
        });
    }

    /// Keeps what a `use` imports, below the names in `path`.
    fn imports(&mut self, tree: &UseTree, path: &mut Vec<String>) {
        let span = tree.span();
        let whole = |path: &[String], last: &Ident| {
            let last = (last != "self").then(|| last.to_string());
            path.iter()
                .cloned()
                .chain(last)
                .collect::<Vec<_>>()
                .join("::")
        };
        match tree {
            UseTree::Path(below) => {
                path.push(below.ident.to_string());
                self.imports(&below.tree, path);
                path.pop();
            }
            UseTree::Name(last) => {
                self.import(whole(path, &last.ident), None, ImportKind::Name, span);
            }
            UseTree::Rename(last) => {
                let alias = Some(last.rename.to_string());
                self.import(whole(path, &last.ident), alias, ImportKind::Name, span);
            }
            UseTree::Glob(_) => {
                self.import(path.join("::"), None, ImportKind::Everything, span);
            }
            UseTree::Group(group) => {
                for tree in &group.items {
                    self.imports(tree, path);
                }
            }
        }
    }
}
