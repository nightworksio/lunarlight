//! `Lunarlight\Cassette\Scrub`: what a cassette is scrubbed of.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_bridge::secret::Secret as Held;
use serde_json::{Map, Value, json};

use crate::failure;
use crate::lent::Lent;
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
    /// The redactor's rules, as the bridge reads them.
    rules: Map<String, Value>,
    knowing: Vec<Held>,
    replacing: Vec<(Held, String)>,
    renumbering: Option<Value>,
    keeping: Vec<String>,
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
        let mut rules = Map::new();
        if let Some(keys) = keys {
            rules.insert("keys".to_owned(), json!(keys.written));
        }
        if let Some(shapes) = shapes {
            let shapes = shapes.values().map(|shape| {
                let shape = shape.extract::<ClassRef<Shape>>();
                let shape = shape.map(|shape| shape.written.clone());
                shape.ok_or_else(|| failure::type_error("a Shape was expected"))
            });
            rules.insert("shapes".to_owned(), shapes.collect::<Result<_, _>>()?);
        }
        Ok(Self {
            rules,
            ..Self::default()
        })
    }

    /// The same scrub, told of `secret` beside those a request carried.
    pub fn knowing(&self, secret: &Secret) -> Self {
        let mut scrub = self.clone();
        scrub.knowing.push(secret.0.clone().into());
        scrub
    }

    /// The same scrub, writing `text` wherever `secret` is: an account or a
    /// name that is not to be written.
    pub fn replacing(&self, secret: &Secret, text: String) -> Self {
        let mut scrub = self.clone();
        scrub.replacing.push((secret.0.clone().into(), text));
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
            renumbering: Some(json!({ "digits": [fewest, most], "first": first })),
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
    /// headers it keeps and the longest body it keeps, where it was told.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("knowing", whole(self.knowing.len()))?;
        shown.insert("replacing", whole(self.replacing.len()))?;
        shown.insert("keeping", self.keeping.clone())?;
        shown.insert("at_most", self.at_most.map(whole))?;
        Ok(shown)
    }
}

impl Scrub {
    /// `scrub`, or what ships where it is left out, as the bridge reads one,
    /// each secret it names added to `lent`.
    pub(super) fn given(scrub: Option<&Self>, lent: &mut Lent<'_>) -> Value {
        let shipped = Self::default();
        let scrub = scrub.unwrap_or(&shipped);
        let knowing = scrub.knowing.iter().map(|known| lent.hand(known.clone()));
        let knowing: Vec<usize> = knowing.collect();
        let replacing = scrub.replacing.iter();
        let replacing: Vec<Value> = replacing
            .map(|(secret, text)| json!([lent.hand(secret.clone()), text]))
            .collect();
        let mut given = json!({
            "rules": scrub.rules,
            "knowing": knowing,
            "replacing": replacing,
            "keeping": scrub.keeping,
        });
        // The bridge refuses a part that is null, so what was not told is
        // left out.
        if let (Some(ids), Value::Object(parts)) = (&scrub.renumbering, &mut given) {
            parts.insert("renumbering".to_owned(), ids.clone());
        }
        if let (Some(bytes), Value::Object(parts)) = (scrub.at_most, &mut given) {
            parts.insert("at_most".to_owned(), json!(bytes));
        }
        given
    }
}
