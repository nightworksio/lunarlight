//! The words of a field's attribute, `#[column(name = "…", optional)]`:
//! read once, each held to the words its derive knows, and every fault
//! said as what to write in its place.

use proc_macro2::{Ident, Span};
use syn::ext::IdentExt;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{Attribute, Error, Lit, LitStr, Meta, Token};

/// A derive, as its messages name it.
pub(crate) struct Derive {
    /// The trait it writes the `impl` of, and its own name: `Named`.
    pub(crate) name: &'static str,
    /// The attribute its fields carry their words in: `column`.
    pub(crate) attribute: &'static str,
    /// Every word the attribute takes.
    pub(crate) words: &'static [&'static str],
    /// The attribute written well, for a message to show.
    pub(crate) example: &'static str,
    /// Whether the struct itself may say, by `crate = "…"`, the crate the
    /// trait is reached by.
    pub(crate) housed: bool,
}

/// One word of an attribute: a key alone, or a key and the literal it is
/// given.
struct Word {
    key: Ident,
    value: Option<Lit>,
}

impl Parse for Word {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let key = input.parse::<Ident>()?;
        let value = input
            .parse::<Option<Token![=]>>()?
            .map(|_| input.parse::<Lit>())
            .transpose()?;
        Ok(Self { key, value })
    }
}

impl Word {
    /// Where the word is at fault: at what it is given, or at its key
    /// where it is given nothing.
    fn at(&self) -> Span {
        self.value
            .as_ref()
            .map_or_else(|| self.key.span(), Lit::span)
    }

    /// The fault of a word that is not given `what`, with how it is
    /// written.
    fn wants(&self, what: &str, example: &str) -> Error {
        let key = &self.key;
        Error::new(
            self.at(),
            format!("`{key}` takes {what}: write `{key} = {example}`"),
        )
    }
}

/// The words of one field, over every attribute of its derive it carries.
pub(crate) struct Words(Vec<Word>);

impl Words {
    /// The words of the attributes among `attributes` that are `derive`'s.
    /// An attribute of anything else, a doc comment or another derive's,
    /// is passed over.
    ///
    /// # Errors
    ///
    /// An attribute that holds no word, one that is not written as words
    /// parted by commas, a word the derive does not know, and a word
    /// written twice on the field.
    pub(crate) fn read(attributes: &[Attribute], derive: &Derive) -> syn::Result<Self> {
        let Derive {
            attribute, example, ..
        } = derive;
        let mut words: Vec<Word> = Vec::new();
        let own = attributes
            .iter()
            .filter(|written| written.path().is_ident(attribute));
        for written in own {
            let empty = || {
                Error::new_spanned(
                    written,
                    format!(
                        "`#[{attribute}]` says nothing here: write `#[{attribute}({example})]`, or leave it out"
                    ),
                )
            };
            let Meta::List(list) = &written.meta else {
                return Err(empty());
            };
            if list.tokens.is_empty() {
                return Err(empty());
            }
            let read = list
                .parse_args_with(Punctuated::<Word, Token![,]>::parse_terminated)
                .map_err(|fault| {
                    Error::new(
                        fault.span(),
                        format!(
                            "`#[{attribute}(…)]` holds words parted by commas, each alone or given a literal, and this is none ({fault}): write `#[{attribute}({example})]`"
                        ),
                    )
                })?;
            for word in read {
                let key = &word.key;
                if !derive.words.iter().any(|known| key == known) {
                    return Err(Error::new(
                        key.span(),
                        format!(
                            "`{key}` is no word of `#[{attribute}(…)]`: write one of `{}`",
                            derive.words.join("`, `")
                        ),
                    ));
                }
                if words.iter().any(|before| before.key == *key) {
                    return Err(Error::new(
                        key.span(),
                        format!("`{key}` is written twice on one field: write it once"),
                    ));
                }
                words.push(word);
            }
        }
        Ok(Self(words))
    }

    /// The word `key`, where the field writes it.
    fn word(&self, key: &str) -> Option<&Word> {
        self.0.iter().find(|word| word.key == key)
    }

    /// The key of each word the field writes, in their order.
    pub(crate) fn keys(&self) -> impl Iterator<Item = &Ident> {
        self.0.iter().map(|word| &word.key)
    }

    /// The text `key` is given, where the field writes the word.
    ///
    /// # Errors
    ///
    /// A word given nothing, or anything but a string.
    pub(crate) fn text(&self, key: &str) -> syn::Result<Option<&LitStr>> {
        match self.word(key) {
            None => Ok(None),
            Some(Word {
                value: Some(Lit::Str(text)),
                ..
            }) => Ok(Some(text)),
            Some(word) => Err(word.wants("a text", "\"…\"")),
        }
    }

    /// The whole number `key` is given, and where, where the field writes
    /// the word.
    ///
    /// # Errors
    ///
    /// A word given nothing, anything but an integer, or one no `i128`
    /// holds.
    pub(crate) fn whole(&self, key: &str) -> syn::Result<Option<(i128, Span)>> {
        let Some(word) = self.word(key) else {
            return Ok(None);
        };
        let wants = || word.wants("a whole number", "1");
        let Some(Lit::Int(whole)) = &word.value else {
            return Err(wants());
        };
        let value = whole.base10_parse::<i128>().map_err(|_| wants())?;
        Ok(Some((value, whole.span())))
    }

    /// Where the field writes `key`, a word that stands alone.
    ///
    /// # Errors
    ///
    /// A word given a value.
    pub(crate) fn flag(&self, key: &str) -> syn::Result<Option<Span>> {
        match self.word(key) {
            None => Ok(None),
            Some(Word { key, value: None }) => Ok(Some(key.span())),
            Some(word) => Err(Error::new(
                word.at(),
                format!("`{key}` takes no value: write `{key}` alone"),
            )),
        }
    }

    /// The name `field` is known by outside the program, a column's or a
    /// member's as `what` says, and where it is written: the one `name`
    /// gives, or the field's own, without the `r#` of a raw one.
    ///
    /// # Errors
    ///
    /// As [`Words::text`] says of `name`, and a name of no character.
    pub(crate) fn name(&self, field: &Ident, what: &str) -> syn::Result<(String, Span)> {
        let own = field.unraw();
        match self.text("name")?.map(|text| (text.value(), text.span())) {
            None => Ok((own.to_string(), field.span())),
            Some((name, at)) if name.is_empty() => Err(Error::new(
                at,
                format!(
                    "a {what} has a name: write it, or leave `name` out to take the field's, `{own}`"
                ),
            )),
            Some(named) => Ok(named),
        }
    }
}

#[cfg(test)]
mod tests;
