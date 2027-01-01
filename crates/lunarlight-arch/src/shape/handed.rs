//! What a crate hands on of the components: a type has one name.
//!
//! A `pub use` of another component gives its item a second name, and a
//! caller that meets both cannot tell that they are one. So a crate of the
//! framework hands on no component: its caller names the engine's own
//! crate (ADR-0012, decision 8). A host is the one exception, and only for
//! what it is built on: what carries out a port, a crate whose row is
//! [`Role::Adapter`] or [`Role::Backend`], and a host crate of the framework
//! that the hosts of one runtime share. An application on that host then
//! names one crate for its host.
//!
//! Any other crate but tooling and a carrier, which carries components by
//! design (ADR-0011), hands on an item of a component only where its own
//! public API names it, so that a caller who reads that API needs no
//! dependency of its own for it:
//!
//! - each item it hands on is named in a signature of its public API: a
//!   public function's, type alias's or enum's, a public struct's or
//!   union's header and public fields, a public trait's header and items,
//!   a public constant's or static's type, or an `impl` of a public type of
//!   the crate, all of a trait's and the public items of its own;
//! - it hands on no whole crate and no `*`, which would name more than its
//!   signatures do;
//! - it hands on no `Boxed` of the port crate, the one the table names
//!   `<prefix>port`: `port!` names it in full, so a crate's signature never
//!   needs it handed on, and a caller names it from the port crate;
//! - each item it hands on is at the top level of its `lib.rs`, all of
//!   them one run of items with a `//` comment directly above the first,
//!   which says once why they are handed on.
//!
//! A component is a crate the table places, named by its first segment in
//! a `use` path, its `_` read as `-`. Every public `use` item of every
//! shipped file is read, as the other rules of [`crate::shape`] read an
//! item, so one under `#[cfg(test)]`, or narrower than `pub`, is passed
//! over.
//!
//! A signature is read by names, not by paths, as the tokens hold them: an
//! item counts as named where a signature holds its name, or the last
//! segment of its path, anywhere but where it declares a name or a field.
//! So another type of the same name, a variant or a generic parameter
//! counts too, and a public item in a private module is read as public.
//!
//! Not seen: an item a macro of the crate's own hands on, a signature a
//! macro writes, `port!`'s among them, a component renamed in the
//! manifest, whose path names it by another name, and a macro's call
//! between the items of the run, which is no item.

use std::collections::BTreeSet;

use proc_macro2::{Delimiter, TokenStream, TokenTree};

use super::{Item, crate_items, fields, implemented, items};
use crate::layout::{Fact, Facts, Role, Table};
use crate::source::{
    Attribute, Finding, Rule, group, is_ident, is_punct, item_end, line, read, shipped, trees,
};
use crate::umbrella::Carriers;
use crate::workspace::{ReadError, Workspace};

/// Every place a crate of the workspace hands on what it may not.
///
/// A crate the table does not place is passed over: the placement rule of
/// [`crate::graph`] names it. So is each of `carriers`.
///
/// # Errors
///
/// When a source file or a directory cannot be read.
pub fn findings<L: Ord>(
    table: &Table<L>,
    workspace: &Workspace,
    carriers: &Carriers<L>,
) -> Result<Vec<Finding>, ReadError> {
    let carriers: Vec<&str> = carriers.crates.iter().map(|carrier| carrier.name).collect();
    findings_by(&table.ranked(), workspace, &carriers)
}

/// [`findings`], over the table's facts and the carriers' names.
fn findings_by(
    table: &Facts,
    workspace: &Workspace,
    carriers: &[&str],
) -> Result<Vec<Finding>, ReadError> {
    let mut found = Vec::new();
    for package in &workspace.packages {
        let Some(row) = table.row(&package.name) else {
            continue;
        };
        if row.framework {
            let items = crate_items(workspace, &shipped(package)?);
            found.extend(framework(table, row, &items));
        } else if row.role != Role::Tooling && !carriers.contains(&row.name) {
            let items = crate_items(workspace, &shipped(package)?);
            let root = match &package.library {
                Some(library) => Some((workspace.label(library), read(library)?)),
                None => None,
            };
            let root = root
                .as_ref()
                .map(|(file, text)| (file.as_str(), text.as_str()));
            found.extend(kit(table, &items, root));
        }
    }
    Ok(found)
}

/// One name a public `use` hands on.
#[derive(Debug)]
struct Handed {
    /// The path it names, a segment each: `["lunarlight_http", "Flow"]`.
    /// A `self` adds none, so `a::{self}` names `["a"]`.
    path: Vec<String>,
    /// The name it is handed on as: what `as` names, or its last segment.
    name: String,
    /// Whether it is a `*`, which hands on all that its path holds.
    glob: bool,
}

/// Every name `item` hands on, when it is a public `use`.
fn handed(item: &Item) -> Vec<Handed> {
    let mut found = Vec::new();
    if item.keyword == "use" && item.public {
        // The `;` that ends it is no part of a name, and is passed over.
        let tree = item.tokens.get(1..).unwrap_or_default();
        leaves(tree, &[], &mut found);
    }
    found
}

/// Reads the use tree in `tokens`, below the path `prefix`, into `found`:
/// a name for each leaf, and none for a part that only opens a `{…}`.
fn leaves(tokens: &[TokenTree], prefix: &[String], found: &mut Vec<Handed>) {
    // A `,` after the last part leaves an empty one, which names nothing.
    let parts = tokens.split(|tree| is_punct(Some(tree), ','));
    for part in parts.filter(|part| !part.is_empty()) {
        let mut path = prefix.to_vec();
        let mut name = None;
        let mut glob = false;
        let mut opened = false;
        let mut renamed = false;
        for tree in part {
            match tree {
                TokenTree::Ident(ident) if renamed => name = Some(ident.to_string()),
                TokenTree::Ident(ident) if ident == "as" => renamed = true,
                TokenTree::Ident(ident) if ident == "self" => {}
                TokenTree::Ident(ident) => path.push(ident.to_string()),
                TokenTree::Punct(punct) if punct.as_char() == '*' => glob = true,
                TokenTree::Group(group) if group.delimiter() == Delimiter::Brace => {
                    leaves(&trees(group.stream()), &path, found);
                    opened = true;
                }
                _ => {}
            }
        }
        if !opened {
            let name = name.or_else(|| path.last().cloned()).unwrap_or_default();
            found.push(Handed { path, name, glob });
        }
    }
}

/// The component a handed name's path starts in, when the table places
/// one by that name.
fn component<'a>(table: &'a Facts, handed: &Handed) -> Option<&'a Fact> {
    let first = handed.path.first()?;
    table.row(&first.replace('_', "-"))
}

/// What a crate of the framework, `row`, hands on of another crate, but for
/// what a host is built on, which the host hands on.
fn framework(table: &Facts, row: &Fact, items: &[Item]) -> Vec<Finding> {
    let mut found = Vec::new();
    for item in items {
        for handed in handed(item) {
            let Some(from) = component(table, &handed) else {
                continue;
            };
            let built_on = from.role.of().is_some() || (from.framework && from.role == Role::Host);
            if row.role == Role::Host && built_on {
                continue;
            }
            let path = handed.path.join("::");
            let component = from.name;
            found.push(item.finding(Rule::Framework, format!(
                "hands on `{path}` of `{component}`, a component; a crate of the framework hands on none, so that its caller names `{component}` itself and a type has one name, and only a host hands on what it is built on, an adapter, a backend or a host crate of the framework"
            )));
        }
    }
    found
}

/// What a crate of the kit hands on of the components that it may not, and
/// where: `root` is its library's file and text, when it has one.
fn kit(table: &Facts, items: &[Item], root: Option<(&str, &str)>) -> Vec<Finding> {
    let named = signatures(items);
    let top_level = root.map_or_else(Vec::new, |(file, text)| tops(table, file, text));
    let port = format!("{}port", table.prefix);
    let mut found = Vec::new();
    for item in items {
        for handed in handed(item) {
            let Some(from) = component(table, &handed) else {
                continue;
            };
            let path = handed.path.join("::");
            let component = from.name;
            let last = handed.path.last().map_or("", String::as_str);
            if component == port && last == "Boxed" {
                found.push(item.finding(Rule::Handed, format!(
                    "hands on `{path}`, which `port!` names in full; a caller names it from `{component}`, so that it has one name"
                )));
            } else if handed.glob || handed.path.len() == 1 {
                found.push(item.finding(Rule::Handed, format!(
                    "hands on all of `{path}`; hand on only what the crate's own signatures name of `{component}`, each by its name"
                )));
            } else if !named.contains(&handed.name) && !named.contains(last) {
                found.push(item.finding(Rule::Handed, format!(
                    "hands on `{path}`, which no signature of the crate's public API names; a caller names it from `{component}`, so that a type has one name"
                )));
            }
            let at_root = root.is_some_and(|(file, _)| file == item.file)
                && top_level.iter().any(|top| top.line == item.line);
            if !at_root {
                found.push(item.finding(Rule::Handed, format!(
                    "hands on `{path}` of `{component}` away from the top level of lib.rs; list it there, with the rest the crate hands on of the components"
                )));
            }
        }
    }
    if let Some((file, text)) = root {
        found.extend(grouped(file, text, &top_level));
    }
    found
}

/// An item at the top level of a crate's root.
struct Top {
    /// The line it starts on: its first attribute's, a doc comment's among
    /// them, or its own.
    from: usize,
    /// The line its keyword is on, as an item's `line` holds it.
    line: usize,
    /// Whether it hands on an item of a component.
    hands: bool,
}

/// The items at the top level of a crate's root, in order, but its inner
/// attributes, its crate doc among them. A macro's call is no item.
fn tops(table: &Facts, file: &str, text: &str) -> Vec<Top> {
    // A root that is no Rust has no item, as the crate's own have none.
    let tokens = text.parse::<TokenStream>().map(trees).unwrap_or_default();
    let mut found = Vec::new();
    let mut at = 0;
    while tokens.get(at).is_some() {
        let mut next = at;
        while let Some(attribute) = Attribute::at(&tokens, next) {
            if attribute.inner && next == at {
                at = attribute.next;
            }
            next = attribute.next;
        }
        let Some(end) = item_end(&tokens, next) else {
            at = next.max(at + 1);
            continue;
        };
        let from = tokens.get(at).map_or(0, line);
        // An inline module's items come before the module itself, which
        // is the last.
        let item = items(file, tokens.get(at..end).unwrap_or_default()).pop();
        found.push(Top {
            from,
            line: item.as_ref().map_or(from, |item| item.line),
            hands: item.is_some_and(|item| {
                handed(&item)
                    .iter()
                    .any(|handed| component(table, handed).is_some())
            }),
        });
        at = end;
    }
    found
}

/// What is wrong with how a crate's root, `file`, lists what it hands on
/// of the components: they are one run of items, and a `//` comment that
/// is no doc comment stands on the line directly above the first.
fn grouped(file: &str, text: &str, tops: &[Top]) -> Vec<Finding> {
    let mut found = Vec::new();
    let Some(top) = tops.iter().find(|top| top.hands) else {
        return found;
    };
    let first = tops.iter().position(|top| top.hands);
    let last = tops.iter().rposition(|top| top.hands);
    let run = first
        .zip(last)
        .and_then(|(first, last)| tops.get(first..=last));
    let run = run.unwrap_or_default();
    if let Some(stray) = run.iter().find(|top| !top.hands) {
        found.push(Finding {
            file: file.to_owned(),
            line: stray.line,
            rule: Rule::Handed,
            what: "stands among what the crate hands on of the components; list those as one run in lib.rs, under the one comment that says why".to_owned(),
        });
    }
    let commented = top
        .from
        .checked_sub(2)
        .and_then(|above| text.lines().nth(above))
        .is_some_and(|above| {
            let above = above.trim_start();
            above.starts_with("//") && !above.starts_with("//!")
        });
    if !commented {
        found.push(Finding {
            file: file.to_owned(),
            line: top.line,
            rule: Rule::Handed,
            what: "is the first of what the crate hands on of the components, with no `//` comment directly above it; say there once why they are handed on".to_owned(),
        });
    }
    found
}

/// The keywords of a type a crate declares, whose `impl` is its API.
const TYPES: &[&str] = &["struct", "enum", "union", "type", "trait"];

/// The names the signatures of a crate's public API hold, as the module
/// says, read from all of its shipped items.
fn signatures(all: &[Item]) -> BTreeSet<String> {
    let public: BTreeSet<&str> = all
        .iter()
        .filter(|item| item.public && TYPES.contains(&item.keyword.as_str()))
        .map(|item| item.name.as_str())
        .collect();
    let mut tokens = Vec::new();
    for item in all {
        if item.keyword == "impl" {
            let implemented = implemented(item);
            if public.contains(implemented.self_name.as_str()) {
                flatten(head(&item.tokens), &mut tokens);
                for inner in &implemented.body {
                    if implemented.trait_name.is_some() || inner.public {
                        signature(inner, &mut tokens);
                    }
                }
            }
        } else if item.public {
            match item.keyword.as_str() {
                "trait" => {
                    flatten(head(&item.tokens), &mut tokens);
                    let body = group(item.tokens.last(), Delimiter::Brace).unwrap_or_default();
                    for inner in &items(&item.file, &body) {
                        signature(inner, &mut tokens);
                    }
                }
                "struct" | "union" => {
                    let header: Vec<TokenTree> = item
                        .tokens
                        .iter()
                        .filter(|tree| {
                            group(Some(tree), Delimiter::Brace).is_none()
                                && group(Some(tree), Delimiter::Parenthesis).is_none()
                        })
                        .cloned()
                        .collect();
                    flatten(&header, &mut tokens);
                    public_fields(&fields(item), &mut tokens);
                }
                _ => signature(item, &mut tokens),
            }
        }
    }
    named(&tokens)
}

/// Adds to `tokens` what of `item` a caller writes against: all of a
/// function but its body, a constant or a static but its value, all of an enum
/// or a type alias. Any other item adds nothing.
fn signature(item: &Item, tokens: &mut Vec<TokenTree>) {
    match item.keyword.as_str() {
        "fn" => flatten(head(&item.tokens), tokens),
        "enum" | "type" => flatten(&item.tokens, tokens),
        "const" | "static" => {
            let typed: Vec<TokenTree> = item
                .tokens
                .iter()
                .take_while(|tree| !is_punct(Some(tree), '='))
                .cloned()
                .collect();
            flatten(&typed, tokens);
        }
        _ => {}
    }
}

/// An item's tokens but its body, when its last token is one.
fn head(tokens: &[TokenTree]) -> &[TokenTree] {
    match tokens.split_last() {
        Some((last, rest)) if group(Some(last), Delimiter::Brace).is_some() => rest,
        _ => tokens,
    }
}

/// Adds to `tokens` the public fields of a struct's `fields`, each its
/// type and its attributes. A comma between `<` and `>` belongs to a
/// field's type.
fn public_fields(fields: &[TokenTree], tokens: &mut Vec<TokenTree>) {
    let mut depth = 0_usize;
    let mut field = Vec::new();
    for (at, tree) in fields.iter().enumerate() {
        let arrow = at
            .checked_sub(1)
            .is_some_and(|before| is_punct(fields.get(before), '-'));
        if is_punct(Some(tree), '<') {
            depth += 1;
        } else if is_punct(Some(tree), '>') && !arrow {
            depth = depth.saturating_sub(1);
        }
        if is_punct(Some(tree), ',') && depth == 0 {
            public_field(&field, tokens);
            field.clear();
        } else {
            field.push(tree.clone());
        }
    }
    public_field(&field, tokens);
}

/// Adds one field to `tokens`, when it is written `pub` and nothing
/// narrower.
fn public_field(field: &[TokenTree], tokens: &mut Vec<TokenTree>) {
    let mut at = 0;
    while let Some(attribute) = Attribute::at(field, at) {
        at = attribute.next;
    }
    if is_ident(field.get(at), "pub") && group(field.get(at + 1), Delimiter::Parenthesis).is_none()
    {
        flatten(field.get(at + 1..).unwrap_or_default(), tokens);
    }
}

/// Adds `trees` to `out`, each group's tokens in its place.
fn flatten(trees_of: &[TokenTree], out: &mut Vec<TokenTree>) {
    for tree in trees_of {
        match tree {
            TokenTree::Group(inner) => flatten(&trees(inner.stream()), out),
            other => out.push(other.clone()),
        }
    }
}

/// The keywords after which an identifier is a name being declared.
const DECLARING: &[&str] = &["fn", "struct", "enum", "union", "trait", "type"];

/// The identifiers of `tokens` that name something: each but a name being
/// declared and a field's or a parameter's name before its `:`.
fn named(tokens: &[TokenTree]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for (at, tree) in tokens.iter().enumerate() {
        let TokenTree::Ident(ident) = tree else {
            continue;
        };
        let before = at.checked_sub(1).and_then(|before| tokens.get(before));
        let declared = DECLARING.iter().any(|word| is_ident(before, word));
        let field = is_punct(tokens.get(at + 1), ':')
            && !is_punct(tokens.get(at + 2), ':')
            && !is_punct(before, ':');
        if !declared && !field {
            names.insert(ident.to_string());
        }
    }
    names
}

#[cfg(test)]
mod tests;
