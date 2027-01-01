//! What serde says of a struct and its fields that a schema says too: the
//! name a member is read and written by, whether it may be left out, and
//! whether it is a member at all.
//!
//! The schema is what a contract, a validation and a client are made of,
//! and serde is what reads the body, so where the two could differ the
//! derive reads serde's word and does as it says. A word that shapes the
//! body in a way a schema of this derive does not say is refused, with the
//! advice to write the `impl` by hand.

use proc_macro2::Span;
use syn::ext::IdentExt;
use syn::meta::ParseNestedMeta;
use syn::spanned::Spanned;
use syn::{Attribute, Error, Ident, Lit, LitStr, Token};

/// A rule of serde's `rename_all`, by the name serde gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rule {
    Lower,
    Upper,
    Pascal,
    Camel,
    Snake,
    ScreamingSnake,
    Kebab,
    ScreamingKebab,
}

/// Each rule by the name serde reads it by.
const RULES: [(&str, Rule); 8] = [
    ("lowercase", Rule::Lower),
    ("UPPERCASE", Rule::Upper),
    ("PascalCase", Rule::Pascal),
    ("camelCase", Rule::Camel),
    ("snake_case", Rule::Snake),
    ("SCREAMING_SNAKE_CASE", Rule::ScreamingSnake),
    ("kebab-case", Rule::Kebab),
    ("SCREAMING-KEBAB-CASE", Rule::ScreamingKebab),
];

impl Rule {
    /// The rule `text` names.
    ///
    /// # Errors
    ///
    /// A name serde gives no rule.
    fn read(text: &LitStr) -> syn::Result<Self> {
        let given = text.value();
        let found = RULES.iter().find(|(name, _)| *name == given);
        found.map(|(_, rule)| *rule).ok_or_else(|| {
            let names: Vec<&str> = RULES.iter().map(|(name, _)| *name).collect();
            Error::new(
                text.span(),
                format!(
                    "`{given}` is no rule of serde's `rename_all`: write one of `{}`",
                    names.join("`, `")
                ),
            )
        })
    }

    /// The name of a field written `field` in Rust's snake case, as serde
    /// writes it under this rule.
    fn apply(self, field: &str) -> String {
        match self {
            Self::Lower | Self::Snake => field.to_owned(),
            Self::Upper | Self::ScreamingSnake => field.to_ascii_uppercase(),
            Self::Pascal => {
                let mut pascal = String::new();
                let mut capital = true;
                for ch in field.chars() {
                    if ch == '_' {
                        capital = true;
                    } else if capital {
                        pascal.push(ch.to_ascii_uppercase());
                        capital = false;
                    } else {
                        pascal.push(ch);
                    }
                }
                pascal
            }
            Self::Camel => {
                let pascal = Self::Pascal.apply(field);
                let mut chars = pascal.chars();
                chars.next().map_or_else(String::new, |first| {
                    first.to_ascii_lowercase().to_string() + chars.as_str()
                })
            }
            Self::Kebab => field.replace('_', "-"),
            Self::ScreamingKebab => field.to_ascii_uppercase().replace('_', "-"),
        }
    }
}

/// The words of serde's that change neither a member's name nor whether it
/// is one, on a struct: the derive passes them over.
const STRUCT_PASSED: [&str; 5] = [
    "rename",
    "deny_unknown_fields",
    "bound",
    "crate",
    "expecting",
];

/// The same, on a field.
const FIELD_PASSED: [&str; 3] = ["alias", "borrow", "bound"];

/// What serde's word `word` says of a body that a schema here does not.
fn unmirrored(meta: &ParseNestedMeta<'_>, word: &str) -> Error {
    meta.error(format!(
        "`#[serde({word})]` shapes the body in a way `Typed` does not say: write `impl Typed` by hand"
    ))
}

/// Reads past what `meta` is given, a literal or a list of words, of a
/// word that says nothing to a schema.
fn pass(meta: &ParseNestedMeta<'_>) -> syn::Result<()> {
    if meta.input.peek(Token![=]) {
        meta.value()?.parse::<Lit>()?;
    } else if meta.input.peek(syn::token::Paren) {
        meta.parse_nested_meta(|inner| pass(&inner))?;
    }
    Ok(())
}

/// The texts `meta` is given, as serde writes and as it reads: one text
/// for both, or `serialize = "…"` and `deserialize = "…"`, either of which
/// may be left out.
fn texts(meta: &ParseNestedMeta<'_>) -> syn::Result<[Option<LitStr>; 2]> {
    if meta.input.peek(Token![=]) {
        let text = meta.value()?;
        let written = text.fork().parse()?;
        return Ok([Some(written), Some(text.parse()?)]);
    }
    let (mut written, mut read) = (None, None);
    meta.parse_nested_meta(|side| {
        let text: LitStr = side.value()?.parse()?;
        if side.path.is_ident("serialize") {
            written = Some(text);
        } else if side.path.is_ident("deserialize") {
            read = Some(text);
        } else {
            return Err(Error::new_spanned(
                &side.path,
                "serde takes `serialize = \"…\"` and `deserialize = \"…\"` here",
            ));
        }
        Ok(())
    })?;
    Ok([written, read])
}

/// Reads past the path a word may be given, `default = "…"` or
/// `skip_serializing_if = "…"`, where it is given one.
fn path(meta: &ParseNestedMeta<'_>) -> syn::Result<()> {
    if meta.input.peek(Token![=]) {
        meta.value()?.parse::<LitStr>()?;
    }
    Ok(())
}

/// Each word of each `#[serde(…)]` among `attributes`, handed to `read`
/// with its name.
fn each(
    attributes: &[Attribute],
    mut read: impl FnMut(&ParseNestedMeta<'_>, &str) -> syn::Result<()>,
) -> syn::Result<()> {
    let own = attributes
        .iter()
        .filter(|written| written.path().is_ident("serde"));
    for written in own {
        written.parse_nested_meta(|meta| {
            let word = meta.path.get_ident().map(|ident| ident.unraw().to_string());
            read(&meta, word.as_deref().unwrap_or_default())
        })?;
    }
    Ok(())
}

/// What serde says of a struct as a whole that a schema says too.
#[derive(Default)]
pub(crate) struct Container {
    /// The rule a field's name is written by, and the one it is read by,
    /// where `rename_all` gives one.
    renamed: [Option<Rule>; 2],
    /// Whether a field a body leaves out takes its default.
    pub(crate) default: bool,
}

impl Container {
    /// What the `#[serde(…)]` among `attributes`, a struct's, say.
    ///
    /// # Errors
    ///
    /// A word that shapes the body in a way the derive does not say, such
    /// as `tag` or `transparent`, and a rule serde does not name.
    pub(crate) fn read(attributes: &[Attribute]) -> syn::Result<Self> {
        let mut container = Self::default();
        each(attributes, |meta, word| match word {
            "rename_all" => {
                let [written, read] = texts(meta)?;
                container.renamed = [
                    written.as_ref().map(Rule::read).transpose()?,
                    read.as_ref().map(Rule::read).transpose()?,
                ];
                Ok(())
            }
            "default" => {
                path(meta)?;
                container.default = true;
                Ok(())
            }
            passed if STRUCT_PASSED.contains(&passed) => pass(meta),
            other => Err(unmirrored(meta, other)),
        })?;
        Ok(container)
    }
}

/// What serde says of one field that a schema says too.
#[derive(Default)]
pub(crate) struct Field {
    /// The name it is written by, and the one it is read by, where
    /// `rename` gives one.
    renamed: [Option<String>; 2],
    /// Where `rename` is written.
    at: Option<Span>,
    /// Whether a body that leaves it out reads as its default.
    pub(crate) default: bool,
    /// Whether serde writes no value of it at times, as
    /// `skip_serializing_if` says.
    pub(crate) left_out: bool,
    /// Where `skip` is written: a field serde neither reads nor writes,
    /// which is no member.
    pub(crate) skipped: Option<Span>,
}

impl Field {
    /// What the `#[serde(…)]` among `attributes`, a field's, say.
    ///
    /// # Errors
    ///
    /// A word that shapes the body in a way the derive does not say, such
    /// as `flatten` or `with`.
    pub(crate) fn read(attributes: &[Attribute]) -> syn::Result<Self> {
        let mut field = Self::default();
        each(attributes, |meta, word| match word {
            "rename" => {
                let [written, read] = texts(meta)?;
                field.at = written.as_ref().or(read.as_ref()).map(LitStr::span);
                field.renamed = [
                    written.as_ref().map(LitStr::value),
                    read.as_ref().map(LitStr::value),
                ];
                Ok(())
            }
            "default" => {
                path(meta)?;
                field.default = true;
                Ok(())
            }
            "skip_serializing_if" => {
                path(meta)?;
                field.left_out = true;
                Ok(())
            }
            "skip" => {
                field.skipped = Some(meta.path.span());
                Ok(())
            }
            passed if FIELD_PASSED.contains(&passed) => pass(meta),
            other => Err(unmirrored(meta, other)),
        })?;
        Ok(field)
    }

    /// The name serde reads and writes the field `ident` by, inside
    /// `container`.
    ///
    /// # Errors
    ///
    /// A field serde writes by one name and reads by another, which a
    /// schema cannot say.
    pub(crate) fn name(&self, ident: &Ident, container: &Container) -> syn::Result<String> {
        let own = ident.unraw().to_string();
        let side = |renamed: Option<&String>, rule: Option<Rule>| {
            renamed
                .cloned()
                .unwrap_or_else(|| rule.map_or_else(|| own.clone(), |rule| rule.apply(&own)))
        };
        let ([written_as, read_as], [written_by, read_by]) = (&self.renamed, container.renamed);
        let (written, read) = (
            side(written_as.as_ref(), written_by),
            side(read_as.as_ref(), read_by),
        );
        if written != read {
            return Err(Error::new(
                self.at.unwrap_or_else(|| ident.span()),
                format!(
                    "serde writes `{own}` as \"{written}\" and reads it as \"{read}\", and a schema names a member once: write `impl Typed` by hand"
                ),
            ));
        }
        Ok(read)
    }
}

#[cfg(test)]
mod tests;
