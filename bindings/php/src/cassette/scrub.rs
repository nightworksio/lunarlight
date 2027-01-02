//! `Lunarlight\Cassette\Scrub`: what a cassette is scrubbed of.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_cassette::Ids;

use crate::failure;
use crate::number::{count, whole};
use crate::redact::{Keys, Shape};
use crate::secret::Secret;

/// What a cassette is scrubbed of, each part it is not told being what
/// ships. Each change answers a new scrub. A dump shows how many secrets it
/// is told of, and none of them.
#[php_class]
#[php(name = "Lunarlight\\Cassette\\Scrub")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Default, Clone)]
pub struct Scrub {
    /// The keys the redactor takes values out under, where they are not
    /// those that ship.
    keys: Option<lunarlight_redact::Keys>,
    /// The shapes the redactor finds, where they are not those that ship.
    shapes: Option<Vec<lunarlight_redact::Shape>>,
    knowing: Vec<lunarlight_secret::Secret<Vec<u8>>>,
    replacing: Vec<(lunarlight_secret::Secret<Vec<u8>>, String)>,
    /// The fewest and the most digits of an id, and the first it is
    /// renumbered to.
    renumbering: Option<(usize, usize, u64)>,
    keeping: Vec<String>,
    showing: Vec<String>,
    at_most: Option<usize>,
}

#[php_impl]
impl Scrub {
    /// The scrub by the redactor's rules, `keys` and `shapes`, a list of
    /// `Redact\Shape`, each what ships where it is left out.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a shape is no `Shape`.
    pub fn __construct(
        keys: Option<&Keys>,
        shapes: Option<&ZendHashTable>,
    ) -> Result<Self, PhpException> {
        let shapes = shapes.map(|shapes| {
            let shapes = shapes.values().map(|shape| {
                let shape = shape.extract::<ClassRef<Shape>>();
                let shape = shape.map(|shape| shape.engine().clone());
                shape.ok_or_else(|| failure::type_error("a Shape was expected"))
            });
            shapes.collect::<Result<Vec<_>, _>>()
        });
        Ok(Self {
            keys: keys.map(|keys| keys.engine().clone()),
            shapes: shapes.transpose()?,
            ..Self::default()
        })
    }

    /// The same scrub, told of `secret` beside those a request carried.
    pub fn knowing(&self, secret: &Secret) -> Self {
        let mut scrub = self.clone();
        scrub.knowing.push(secret.0.clone());
        scrub
    }

    /// The same scrub, writing `text` wherever `secret` is: an account or a
    /// name that is not to be written.
    pub fn replacing(&self, secret: &Secret, text: String) -> Self {
        let mut scrub = self.clone();
        scrub.replacing.push((secret.0.clone(), text));
        scrub
    }

    /// The same scrub, renumbering each id of `fewest` to `most` digits from
    /// `first` on.
    ///
    /// # Errors
    ///
    /// A `ValueError` where one of them is below 0.
    pub fn renumbering(&self, fewest: i64, most: i64, first: i64) -> Result<Self, PhpException> {
        let fewest: usize = count(fewest, "the digits of an id")?;
        let most: usize = count(most, "the digits of an id")?;
        let first: u64 = count(first, "the first id")?;
        Ok(Self {
            renumbering: Some((fewest, most, first)),
            ..self.clone()
        })
    }

    /// The same scrub, keeping the response header `name` beside those it
    /// keeps.
    pub fn keeping(&self, name: String) -> Self {
        let mut scrub = self.clone();
        scrub.keeping.push(name);
        scrub
    }

    /// The same scrub, keeping the value of the header `name` as it is,
    /// though its name says it carries a credential: a webhook's signature
    /// a replay checks.
    pub fn showing(&self, name: String) -> Self {
        let mut scrub = self.clone();
        scrub.showing.push(name);
        scrub
    }

    /// The same scrub, leaving out a body longer than `bytes`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below 0.
    pub fn at_most(&self, bytes: i64) -> Result<Self, PhpException> {
        Ok(Self {
            at_most: Some(count(bytes, "the bytes of a body")?),
            ..self.clone()
        })
    }

    /// What a dump shows of it: how many secrets it knows and replaces, the
    /// headers it keeps and shows, and the longest body it keeps, where it
    /// was told.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("knowing", whole(self.knowing.len()))?;
        shown.insert("replacing", whole(self.replacing.len()))?;
        shown.insert("keeping", self.keeping.clone())?;
        shown.insert("showing", self.showing.clone())?;
        shown.insert("at_most", self.at_most.map(whole))?;
        Ok(shown)
    }
}

impl Scrub {
    /// `scrub`, or what ships where it is left out, as the crate scrubs.
    ///
    /// # Errors
    ///
    /// A `ValueError` where a secret it is told of is not UTF-8, which says
    /// nothing of it.
    pub(super) fn made(scrub: Option<&Self>) -> Result<lunarlight_cassette::Scrub, PhpException> {
        let shipped = Self::default();
        let scrub = scrub.unwrap_or(&shipped);
        let mut rules = lunarlight_redact::Redactor::builder();
        if let Some(keys) = &scrub.keys {
            rules = rules.keys(keys.clone());
        }
        if let Some(shapes) = &scrub.shapes {
            rules = rules.shapes(shapes.clone());
        }
        let known = scrub.knowing.iter().map(text);
        let known = known.collect::<Result<Vec<_>, _>>()?;
        let mut made = lunarlight_cassette::Scrub::default()
            .redacting(rules)
            .knowing(known);
        for (secret, to) in &scrub.replacing {
            made = made.replacing(text(secret)?.expose(), to);
        }
        if let Some((fewest, most, first)) = scrub.renumbering {
            made = made.renumbering(Ids::new(fewest..=most, first));
        }
        for name in &scrub.keeping {
            made = made.keeping(name);
        }
        for name in &scrub.showing {
            made = made.showing(name);
        }
        if let Some(bytes) = scrub.at_most {
            made = made.at_most(bytes);
        }
        Ok(made)
    }
}

/// `secret` as a text the scrub looks for.
///
/// # Errors
///
/// A `ValueError` where it is not UTF-8, which says nothing of it.
fn text(
    secret: &lunarlight_secret::Secret<Vec<u8>>,
) -> Result<lunarlight_secret::Secret<String>, PhpException> {
    let text = Secret(secret.clone()).text();
    text.map_err(|_| failure::value_error("a secret held in a text is not UTF-8"))
}
