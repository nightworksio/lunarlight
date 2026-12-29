//! The struct a derive is written on, as both derives read it: a struct
//! with named fields and no parameter, or a fault that says to write the
//! `impl` by hand.

use proc_macro2::{Ident, TokenStream};
use syn::parse::{Parse, ParseStream};
use syn::{
    Attribute, Error, Field, Fields, GenericArgument, ItemStruct, LitStr, Path, PathArguments,
    Token, Type,
};

use crate::words::Derive;

/// A struct a derive writes an `impl` for: its name, and each field by
/// its own.
pub(crate) struct Shape {
    pub(crate) ident: Ident,
    pub(crate) fields: Vec<(Ident, Field)>,
    /// The crate the trait is reached by, where the struct says it.
    pub(crate) home: Option<Path>,
    /// The attributes written on the struct itself, which another
    /// derive's words are read from.
    pub(crate) attrs: Vec<Attribute>,
}

/// `crate = "…"`, the one word a struct itself carries.
struct Home(LitStr);

impl Parse for Home {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        input.parse::<Token![crate]>()?;
        input.parse::<Token![=]>()?;
        let home = input.parse()?;
        input.parse::<Option<Token![,]>>()?;
        Ok(Self(home))
    }
}

impl Home {
    /// The home `written` says, where it says one and `derive` takes it.
    fn read(written: &Attribute, derive: &Derive) -> Option<Self> {
        let home = written.parse_args::<Self>();
        home.ok().filter(|_| derive.housed)
    }

    /// The path it is written as.
    ///
    /// # Errors
    ///
    /// A text that is no path.
    fn path(&self) -> syn::Result<Path> {
        let path = self.0.parse_with(Path::parse_mod_style);
        path.map_err(|_| {
            Error::new(
                self.0.span(),
                "`crate` takes the path of the crate that holds the trait: write `crate = \"lunarlight_typed\"`",
            )
        })
    }
}

impl Shape {
    /// The struct `input` declares, for `derive`.
    ///
    /// # Errors
    ///
    /// An item that is no struct, an attribute of the derive's written on
    /// the struct and not on a field, unless it says the trait's crate once,
    /// a struct that takes a parameter, and one with no named field.
    pub(crate) fn read(input: TokenStream, derive: &Derive) -> syn::Result<Self> {
        let Derive {
            name, attribute, ..
        } = derive;
        let item = syn::parse2::<ItemStruct>(input).map_err(|fault| {
            Error::new(
                fault.span(),
                format!(
                    "`{name}` is derived for a struct with named fields, and this is no struct: write `impl {name}` by hand"
                ),
            )
        })?;
        let ident = item.ident;
        let attrs = item.attrs;
        let mut home = None;
        let own = attrs.iter();
        for written in own.filter(|written| written.path().is_ident(attribute)) {
            let Some(said) = Home::read(written, derive) else {
                return Err(Error::new_spanned(
                    written,
                    format!(
                        "`#[{attribute}(…)]` is written on a field, and this one is on `{ident}`: move it to the field it is about"
                    ),
                ));
            };
            if home.replace(said.path()?).is_some() {
                return Err(Error::new_spanned(
                    written,
                    format!("`crate` is written twice on `{ident}`: write it once"),
                ));
            }
        }
        if !item.generics.params.is_empty() {
            return Err(Error::new_spanned(
                &item.generics,
                format!(
                    "`{name}` is derived for a struct that takes no parameter: write `impl {name} for {ident}<…>` by hand"
                ),
            ));
        }
        let fields: Vec<(Ident, Field)> = match item.fields {
            Fields::Named(named) => named
                .named
                .into_iter()
                .filter_map(|field| Some((field.ident.clone()?, field)))
                .collect(),
            // A tuple struct's fields have no names, and a unit struct none.
            _ => Vec::new(),
        };
        if fields.is_empty() {
            return Err(Error::new(
                ident.span(),
                format!(
                    "`{name}` is derived for a struct with named fields, and `{ident}` has none: write `impl {name} for {ident}` by hand"
                ),
            ));
        }
        Ok(Self {
            ident,
            fields,
            home,
            attrs,
        })
    }
}

/// What a derive hands the compiler: the `impl` it wrote, or each fault as
/// an error at the place it is written.
pub(crate) fn handed(written: syn::Result<TokenStream>) -> TokenStream {
    written.unwrap_or_else(Error::into_compile_error)
}

/// The faults of a struct's fields, kept so that one build names them all
/// and not the first alone.
#[derive(Default)]
pub(crate) struct Faults(Option<Error>);

impl Faults {
    /// Keeps `fault` beside those kept before it.
    pub(crate) fn keep(&mut self, fault: Error) {
        match &mut self.0 {
            Some(kept) => kept.combine(fault),
            None => self.0 = Some(fault),
        }
    }

    /// Nothing, where no fault was kept.
    ///
    /// # Errors
    ///
    /// Every fault kept, as one.
    pub(crate) fn done(self) -> syn::Result<()> {
        self.0.map_or(Ok(()), Err)
    }
}

/// `ty` without the invisible group a `macro_rules!` puts a type it was
/// handed in, and without the parentheses around it.
pub(crate) fn bare(ty: &Type) -> &Type {
    match ty {
        Type::Group(group) => bare(&group.elem),
        Type::Paren(paren) => bare(&paren.elem),
        other => other,
    }
}

/// The type `ty` wraps, where it is written `wrapper<…>` of one type:
/// the `i32` of `Option<i32>`, by whatever path `Option` is named.
///
/// A derive reads a type as it is written, so an alias of `Option` is
/// none to it.
pub(crate) fn inner<'t>(ty: &'t Type, wrapper: &str) -> Option<&'t Type> {
    let Type::Path(path) = bare(ty) else {
        return None;
    };
    let last = path.path.segments.last()?;
    let PathArguments::AngleBracketed(given) = &last.arguments else {
        return None;
    };
    let mut given = given.args.iter();
    match (given.next(), given.next()) {
        (Some(GenericArgument::Type(held)), None) if last.ident == wrapper => Some(held),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
