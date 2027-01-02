//! `Lunarlight\Json\Itemised`: a text whose lists are read item by item.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_json::{Options, Toward};

use super::{Document, JsonError, Limits};
use crate::failure;
use crate::number::{count, whole};
use crate::thrown::made_by_factories;

/// A list of many people's things, each item read by itself, as
/// `Json::itemised()` reads one: its outer part, in which each item is only
/// named, and each item, read when it is asked for.
///
/// It keeps the bytes of each item and no tree of them, so a long text of
/// items written to take much room takes no more than the one that is read.
#[php_class]
#[php(name = "Lunarlight\\Json\\Itemised")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Itemised {
    outer: Document,
    items: Vec<Box<[u8]>>,
    /// How deep an item may nest.
    depth: usize,
}

#[php_impl]
impl Itemised {
    /// The outer part, in which the item at the place `n` is written `[n]`.
    /// Its spans count in its own text.
    pub fn outer(&self) -> Document {
        self.outer.again()
    }

    /// How many items there are.
    pub fn count(&self) -> i64 {
        whole(self.items.len())
    }

    /// The item at `place`, the first being 0, read as `Json::parseObject()`
    /// reads a text of its own.
    ///
    /// # Errors
    ///
    /// A `JsonError` where that item cannot be read, each place counted in
    /// its own bytes, and a `ValueError` where `place` is below 0 or past the
    /// last.
    pub fn item(&self, place: i64) -> Result<Document, PhpException> {
        let at: usize = count(place, "the place of an item")?;
        let item = self
            .items
            .get(at)
            .ok_or_else(|| failure::value_error("no item is at that place"))?;
        let limits = lunarlight_json::Limits::new()
            .bytes(item.len())
            .depth(self.depth);
        let options = Options::new().limits(limits);
        let read = lunarlight_json::parse_object(item, &options);
        let document = read.map_err(JsonError::thrown)?;
        Ok(Document::of(&document, options))
    }
}

impl Itemised {
    /// `bytes` read item by item, as `Json::itemised()` says.
    pub(super) fn read(
        bytes: &[u8],
        way: &ZendHashTable,
        beside: &[String],
        limits: Option<&Limits>,
    ) -> Result<Self, PhpException> {
        let limits = Limits::or_own(limits);
        let way = way
            .values()
            .map(|step| {
                if step.is_null() {
                    return Ok(Toward::Each);
                }
                step.str()
                    .map(Toward::Named)
                    .ok_or_else(|| failure::type_error("a step of a way is a name or null"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let beside: Vec<&str> = beside.iter().map(String::as_str).collect();
        let read =
            lunarlight_json::Itemised::of(bytes, &Options::new().limits(limits), &way, &beside)
                .map_err(JsonError::thrown)?;
        let outer = read.outer().map_err(JsonError::thrown)?;
        // What is planned on the outer part is held to the bytes it has.
        let held = Options::new().limits(limits.bytes(outer.text().len()));
        Ok(Self {
            outer: Document::of(&outer, held),
            depth: read
                .items()
                .first()
                .map_or(0, lunarlight_json::Item::most_depth),
            items: read
                .items()
                .iter()
                .map(|item| item.bytes().into())
                .collect(),
        })
    }
}
