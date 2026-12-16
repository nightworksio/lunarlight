//! `Lunarlight\Http\Link` and `WrittenLink`: the links a `Link` field
//! points onward with, as RFC 8288 writes them.
//!
//! A service often signs the link to its next page, so a target is a
//! `SecretText`, and so is every parameter but those that only describe
//! the link: a dump shows a link's relations and the names of its
//! parameters alone.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;

use super::refusal::Refusal as _;
use super::{LinkError, held, listed, secret_text};
use crate::secret::SecretText;
use crate::thrown::made_by_factories;

/// A link read strictly: its target as written, checked as a URI
/// reference, its relations as its first `rel` names them, and its
/// parameters, each name in lower case. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\Link")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Link(Option<lunarlight_http::Link>);

#[php_impl]
impl Link {
    /// The most bytes of the fields that are read together.
    const MOST_BYTES: i64 = 16 << 10;
    /// The most links that are read.
    const MOST_LINKS: i64 = 64;
    /// The most parameters of one link.
    const MOST_PARAMETERS: i64 = 16;

    /// Each link of `field`, a `Link` field, or of several joined by
    /// commas, in order; a field not written as RFC 8288 says is refused
    /// whole.
    ///
    /// # Errors
    ///
    /// A `LinkError` of `too_long`, `too_many` or `malformed`.
    #[php(sensitive(field))]
    pub fn parse(field: &str) -> PhpResult<Vec<Self>> {
        lunarlight_http::Link::parse(field)
            .map(Self::all)
            .map_err(LinkError::thrown)
    }

    /// As `parse()`, but each link that cannot be read is passed over.
    ///
    /// # Errors
    ///
    /// A `LinkError` of `too_long` or `too_many`.
    #[php(sensitive(field))]
    pub fn parse_lenient(field: &str) -> PhpResult<Vec<Self>> {
        lunarlight_http::Link::parse_lenient(field)
            .map(Self::all)
            .map_err(LinkError::thrown)
    }

    /// Each link of `field` read as it is written, its target unchecked,
    /// for a caller that judges the target itself.
    ///
    /// # Errors
    ///
    /// As `parse()`.
    #[php(sensitive(field))]
    pub fn parse_as_written(field: &str) -> PhpResult<Vec<WrittenLink>> {
        lunarlight_http::Link::parse_as_written(field)
            .map(|links| {
                links
                    .into_iter()
                    .map(|link| WrittenLink(Some(link)))
                    .collect()
            })
            .map_err(LinkError::thrown)
    }

    /// Its relations, as its first `rel` names them, in order.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_relations(&self) -> PhpResult<Vec<String>> {
        Ok(held(self.0.as_ref())?
            .relations()
            .map(str::to_owned)
            .collect())
    }

    /// Its target, as written and unresolved.
    ///
    /// # Errors
    ///
    /// As `relations`.
    pub fn target(&self) -> PhpResult<SecretText> {
        Ok(secret_text(held(self.0.as_ref())?.target().clone()))
    }

    /// Whether `relation` is one of its relations, in any case.
    ///
    /// # Errors
    ///
    /// As `relations`.
    pub fn is(&self, relation: &str) -> PhpResult<bool> {
        Ok(held(self.0.as_ref())?.is(relation))
    }

    /// The value of its parameter `name`, in any case, or `null`.
    ///
    /// # Errors
    ///
    /// As `relations`.
    pub fn parameter(&self, name: &str) -> PhpResult<Option<SecretText>> {
        Ok(held(self.0.as_ref())?
            .parameter(name)
            .cloned()
            .map(secret_text))
    }

    /// Each parameter, its name in lower case and its value, empty where
    /// it has none, in order.
    ///
    /// # Errors
    ///
    /// As `relations`, and memory for the list.
    pub fn parameters(&self) -> PhpResult<ZBox<ZendHashTable>> {
        listed(
            held(self.0.as_ref())?
                .parameters()
                .map(|(name, value)| (name.clone(), secret_text(value.clone()))),
        )
    }

    /// What a dump shows of it: its relations and the names of its
    /// parameters.
    ///
    /// # Errors
    ///
    /// As `relations`, and memory for the array.
    pub fn __debug_info(&self) -> PhpResult<ZBox<ZendHashTable>> {
        let link = held(self.0.as_ref())?;
        shown(link.relations(), link.parameters())
    }
}

impl Link {
    /// `links` as PHP holds them.
    pub(crate) fn all(links: Vec<lunarlight_http::Link>) -> Vec<Self> {
        links.into_iter().map(|link| Self(Some(link))).collect()
    }
}

/// A link read as it is written, its target unchecked: what a caller that
/// judges a target itself reads. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\WrittenLink")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct WrittenLink(pub(crate) Option<lunarlight_http::WrittenLink>);

#[php_impl]
impl WrittenLink {
    /// Its relations, as its first `rel` names them, in order.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_relations(&self) -> PhpResult<Vec<String>> {
        Ok(held(self.0.as_ref())?
            .relations()
            .map(str::to_owned)
            .collect())
    }

    /// Its target as written, unchecked: the caller judges it.
    ///
    /// # Errors
    ///
    /// As `relations`.
    pub fn target_unchecked(&self) -> PhpResult<SecretText> {
        Ok(secret_text(
            held(self.0.as_ref())?.target_unchecked().clone(),
        ))
    }

    /// Whether `relation` is one of its relations, in any case.
    ///
    /// # Errors
    ///
    /// As `relations`.
    pub fn is(&self, relation: &str) -> PhpResult<bool> {
        Ok(held(self.0.as_ref())?.is(relation))
    }

    /// The value of its parameter `name`, in any case, or `null`.
    ///
    /// # Errors
    ///
    /// As `relations`.
    pub fn parameter(&self, name: &str) -> PhpResult<Option<SecretText>> {
        Ok(held(self.0.as_ref())?
            .parameter(name)
            .cloned()
            .map(secret_text))
    }

    /// Each parameter, its name in lower case and its value, in order.
    ///
    /// # Errors
    ///
    /// As `relations`, and memory for the list.
    pub fn parameters(&self) -> PhpResult<ZBox<ZendHashTable>> {
        listed(
            held(self.0.as_ref())?
                .parameters()
                .map(|(name, value)| (name.clone(), secret_text(value.clone()))),
        )
    }

    /// What a dump shows of it: its relations and the names of its
    /// parameters.
    ///
    /// # Errors
    ///
    /// As `relations`, and memory for the array.
    pub fn __debug_info(&self) -> PhpResult<ZBox<ZendHashTable>> {
        let link = held(self.0.as_ref())?;
        shown(link.relations(), link.parameters())
    }
}

/// What a dump shows of a link of `relations` and `parameters`.
fn shown<'l>(
    relations: impl Iterator<Item = &'l str>,
    parameters: impl Iterator<Item = &'l (String, lunarlight_secret::SecretText)>,
) -> PhpResult<ZBox<ZendHashTable>> {
    let mut shown = ZendHashTable::new();
    shown.insert(
        "relations",
        relations.map(str::to_owned).collect::<Vec<_>>(),
    )?;
    shown.insert(
        "parameters",
        parameters.map(|(name, _)| name.clone()).collect::<Vec<_>>(),
    )?;
    Ok(shown)
}
