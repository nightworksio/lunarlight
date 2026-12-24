//! `Named`, written from a struct: each field read from the column of its
//! name.

use proc_macro2::{Ident, Span, TokenStream};
use quote::quote;
use syn::{Error, Field, Type};

use crate::input::{Faults, Shape, inner};
use crate::words::{Derive, Words};

/// The derive of `lunarlight-moth-sql`'s `Named`.
pub(crate) const NAMED: Derive = Derive {
    name: "Named",
    attribute: "column",
    words: &["name", "optional"],
    example: "name = \"…\", optional",
};

/// One field, and the column it is read from.
struct Column<'f> {
    field: &'f Ident,
    ty: &'f Type,
    /// The column's name, as the statement gives it.
    name: String,
    /// Where the name is written: at `name`'s text, or at the field.
    at: Span,
    /// Whether a row without the column is read, the field as `None`.
    optional: bool,
}

impl<'f> Column<'f> {
    /// The column `field` reads, `ident` its name.
    fn read(ident: &'f Ident, field: &'f Field) -> syn::Result<Self> {
        let words = Words::read(&field.attrs, &NAMED)?;
        let optional = words.flag("optional")?.is_some();
        if optional && inner(&field.ty, "Option").is_none() {
            return Err(Error::new_spanned(
                &field.ty,
                format!(
                    "`optional` reads a column the statement leaves out as `None`, and `{ident}` is no `Option`: write its type as `Option<…>`, or leave `optional` out"
                ),
            ));
        }
        let (name, at) = words.name(ident, "column")?;
        Ok(Self {
            field: ident,
            ty: &field.ty,
            name,
            at,
            optional,
        })
    }

    /// The line of the `impl` that reads the field.
    fn line(&self) -> TokenStream {
        let Self {
            field, ty, name, ..
        } = self;
        if self.optional {
            quote! {
                #field: match columns.get::<#ty>(#name) {
                    ::core::result::Result::Err(::lunarlight_moth_sql::SqlError::Missing { .. }) => {
                        ::core::option::Option::None
                    }
                    read => read?,
                }
            }
        } else {
            quote! { #field: columns.get::<#ty>(#name)? }
        }
    }
}

/// The `impl` of `Named` for the struct `input` declares.
///
/// # Errors
///
/// As [`Shape::read`] and [`Words::read`] say, a field marked `optional`
/// that is no `Option`, and two fields that read one column, whatever
/// the case of its ASCII letters, as a row's columns are compared: the
/// second would find it taken in every row.
pub(crate) fn derive(input: TokenStream) -> syn::Result<TokenStream> {
    let shape = Shape::read(input, &NAMED)?;
    let mut faults = Faults::default();
    let mut columns: Vec<Column<'_>> = Vec::new();
    for (ident, field) in &shape.fields {
        let read = Column::read(ident, field).and_then(|column| {
            let before = columns
                .iter()
                .find(|before| before.name.eq_ignore_ascii_case(&column.name));
            match before {
                Some(before) => Err(Error::new(
                    column.at,
                    format!(
                        "the column `{}` is read by the field `{}` already, and a row hands a value to one field: read it once, or give this field another `name`",
                        column.name, before.field
                    ),
                )),
                None => Ok(column),
            }
        });
        match read {
            Ok(column) => columns.push(column),
            Err(fault) => faults.keep(fault),
        }
    }
    faults.done()?;
    let ident = &shape.ident;
    let lines = columns.iter().map(Column::line);
    Ok(quote! {
        #[automatically_derived]
        impl ::lunarlight_moth_sql::Named for #ident {
            fn named(
                columns: &mut ::lunarlight_moth_sql::Columns<'_>,
            ) -> ::core::result::Result<Self, ::lunarlight_moth_sql::SqlError> {
                ::core::result::Result::Ok(Self { #(#lines,)* })
            }
        }
    })
}

#[cfg(test)]
mod tests;
