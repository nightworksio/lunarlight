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
    pub fn parse(field: &str) -> Result<Vec<Self>, PhpException> {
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
    pub fn parse_lenient(field: &str) -> Result<Vec<Self>, PhpException> {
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
    pub fn parse_as_written(field: &str) -> Result<Vec<WrittenLink>, PhpException> {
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
    pub fn get_relations(&self) -> Result<Vec<String>, PhpException> {
        relations(self.0.as_ref())
    }

    /// Its target, as written and unresolved.
    ///
    /// # Errors
    ///
    /// As `relations`.
    pub fn target(&self) -> Result<SecretText, PhpException> {
        Ok(secret_text(held(self.0.as_ref())?.target().clone()))
    }

    /// Whether `relation` is one of its relations, in any case.
    ///
    /// # Errors
    ///
    /// As `relations`.
    pub fn is(&self, relation: &str) -> Result<bool, PhpException> {
        is(self.0.as_ref(), relation)
    }

    /// The value of its parameter `name`, in any case, or `null`.
    ///
    /// # Errors
    ///
    /// As `relations`.
    pub fn parameter(&self, name: &str) -> Result<Option<SecretText>, PhpException> {
        parameter(self.0.as_ref(), name)
    }

    /// Each parameter, its name in lower case and its value, empty where
    /// it has none, in order.
    ///
    /// # Errors
    ///
    /// As `relations`, and memory for the list.
    pub fn parameters(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        parameters(self.0.as_ref())
    }

    /// What a dump shows of it: its relations and the names of its
    /// parameters.
    ///
    /// # Errors
    ///
    /// As `relations`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        shown(self.0.as_ref())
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
    pub fn get_relations(&self) -> Result<Vec<String>, PhpException> {
        relations(self.0.as_ref())
    }

    /// Its target as written, unchecked: the caller judges it.
    ///
    /// # Errors
    ///
    /// As `relations`.
    pub fn target_unchecked(&self) -> Result<SecretText, PhpException> {
        Ok(secret_text(
            held(self.0.as_ref())?.target_unchecked().clone(),
        ))
    }

    /// Whether `relation` is one of its relations, in any case.
    ///
    /// # Errors
    ///
    /// As `relations`.
    pub fn is(&self, relation: &str) -> Result<bool, PhpException> {
        is(self.0.as_ref(), relation)
    }

    /// The value of its parameter `name`, in any case, or `null`.
    ///
    /// # Errors
    ///
    /// As `relations`.
    pub fn parameter(&self, name: &str) -> Result<Option<SecretText>, PhpException> {
        parameter(self.0.as_ref(), name)
    }

    /// Each parameter, its name in lower case and its value, in order.
    ///
    /// # Errors
    ///
    /// As `relations`, and memory for the list.
    pub fn parameters(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        parameters(self.0.as_ref())
    }

    /// What a dump shows of it: its relations and the names of its
    /// parameters.
    ///
    /// # Errors
    ///
    /// As `relations`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        shown(self.0.as_ref())
    }
}

/// What a `Link` and a `WrittenLink` both are: the crate's two links,
/// whose relations and parameters PHP reads the same way.
trait Linked {
    /// Its relations, in order.
    fn relations(&self) -> impl Iterator<Item = &str>;

    /// Whether `relation` is one of its relations, in any case.
    fn is(&self, relation: &str) -> bool;

    /// The value of its parameter `name`, in any case.
    fn parameter(&self, name: &str) -> Option<&lunarlight_secret::SecretText>;

    /// Each parameter, its name in lower case and its value, in order.
    fn parameters(&self) -> std::slice::Iter<'_, (String, lunarlight_secret::SecretText)>;
}

impl Linked for lunarlight_http::Link {
    fn relations(&self) -> impl Iterator<Item = &str> {
        Self::relations(self)
    }

    fn is(&self, relation: &str) -> bool {
        Self::is(self, relation)
    }

    fn parameter(&self, name: &str) -> Option<&lunarlight_secret::SecretText> {
        Self::parameter(self, name)
    }

    fn parameters(&self) -> std::slice::Iter<'_, (String, lunarlight_secret::SecretText)> {
        Self::parameters(self)
    }
}

impl Linked for lunarlight_http::WrittenLink {
    fn relations(&self) -> impl Iterator<Item = &str> {
        Self::relations(self)
    }

    fn is(&self, relation: &str) -> bool {
        Self::is(self, relation)
    }

    fn parameter(&self, name: &str) -> Option<&lunarlight_secret::SecretText> {
        Self::parameter(self, name)
    }

    fn parameters(&self) -> std::slice::Iter<'_, (String, lunarlight_secret::SecretText)> {
        Self::parameters(self)
    }
}

/// The relations of the link `link` holds.
///
/// # Errors
///
/// As `held()`.
fn relations(link: Option<&impl Linked>) -> Result<Vec<String>, PhpException> {
    Ok(held(link)?.relations().map(str::to_owned).collect())
}

/// Whether `relation` is one of the relations of the link `link` holds.
///
/// # Errors
///
/// As `held()`.
fn is(link: Option<&impl Linked>, relation: &str) -> Result<bool, PhpException> {
    Ok(held(link)?.is(relation))
}

/// The value of the parameter `name` of the link `link` holds.
///
/// # Errors
///
/// As `held()`.
fn parameter(link: Option<&impl Linked>, name: &str) -> Result<Option<SecretText>, PhpException> {
    Ok(held(link)?.parameter(name).cloned().map(secret_text))
}

/// Each parameter of the link `link` holds, as PHP lists them.
///
/// # Errors
///
/// As `held()`, and memory for the list.
fn parameters(link: Option<&impl Linked>) -> Result<ZBox<ZendHashTable>, PhpException> {
    listed(
        held(link)?
            .parameters()
            .map(|(name, value)| (name.clone(), secret_text(value.clone()))),
    )
}

/// What a dump shows of the link `link` holds: its relations and the names
/// of its parameters.
///
/// # Errors
///
/// As `held()`, and memory for the array.
fn shown(link: Option<&impl Linked>) -> Result<ZBox<ZendHashTable>, PhpException> {
    let link = held(link)?;
    let mut shown = ZendHashTable::new();
    shown.insert(
        "relations",
        link.relations().map(str::to_owned).collect::<Vec<_>>(),
    )?;
    let parameters = link.parameters().map(|(name, _)| name.clone());
    shown.insert("parameters", parameters.collect::<Vec<_>>())?;
    Ok(shown)
}
