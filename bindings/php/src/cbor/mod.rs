//! `Lunarlight\Cbor\…`: CBOR (RFC 8949) read within bounds, in the one
//! canonical form CTAP2 writes it, over the crate.
//!
//! A passkey's public key, an authenticator's attestation and the
//! extensions it answers with are CBOR, read from bytes an attacker chose:
//! the crate reads one spelling of each value, and holds every length to
//! what is left before anything is taken. `Document` reads the bytes once,
//! and what it read is kept as a tree of the items, each with where it is
//! written, so an `Item` PHP holds reads nothing again: the crate's items
//! borrow the bytes they were read from, which PHP's objects cannot.

mod error;
mod item;

use std::sync::Arc;

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::builders::{FunctionBuilder, ModuleBuilder};
use ext_php_rs::flags::{ClassFlags, DataType};
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ExecuteData;

pub use error::{CborError, Reason, Shape};
pub use item::{Entries, Integer, Item};

use crate::{cases, failure};

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .class::<CborError>()
        .class::<Limits>()
        .class::<Document>()
        .class::<Item>()
        .class::<Entries>()
        .class::<Integer>()
}

/// `Reason`, whose cases say what they mean, which `#[php_impl]` cannot
/// give a case, and `Shape`, both made by `cases::enumeration!`.
///
/// # Errors
///
/// Where PHP refuses the enum, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    let says = FunctionBuilder::new("says", says).returns(DataType::String, false, false);
    cases::register::<Reason>(vec![says]).and_then(|()| cases::register::<Shape>(Vec::new()))
}

/// `Reason::says()`: what the reason means, as a sentence without its end.
extern "C" fn says(call: &mut ExecuteData, answered: &mut Zval) {
    if call.parser().parse().is_err() {
        return;
    }
    let said = cases::this::<Reason>(call).map(|reason| reason.read().says());
    cases::answer(answered, said);
}

/// How much CBOR is read: its bytes, how deep its maps and arrays nest,
/// and how many items it holds. Each grows with the bytes in its own way,
/// so each has a bound of its own.
#[php_class]
#[php(name = "Lunarlight\\Cbor\\Limits")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone, Copy)]
pub struct Limits(lunarlight_cbor::Limits);

#[php_impl]
impl Limits {
    /// 64 KiB of bytes.
    const MOST_BYTES: i64 = 64 * 1024;
    /// 16 levels of maps and arrays, four times the four CTAP2 lets an
    /// authenticator write.
    const MOST_DEPTH: i64 = 16;
    /// 4096 items, each key and each value of a map one.
    const MOST_ITEMS: i64 = 4096;

    /// The limits `bytes`, `depth` and `items`, each the reader's own where
    /// it is left out.
    ///
    /// # Errors
    ///
    /// A `ValueError` where one is below zero.
    pub fn __construct(
        bytes: Option<i64>,
        depth: Option<i64>,
        items: Option<i64>,
    ) -> PhpResult<Self> {
        let limits = lunarlight_cbor::Limits::new();
        let limits = match bytes {
            Some(bytes) => limits.bytes(count(bytes)?),
            None => limits,
        };
        let limits = match depth {
            Some(depth) => limits.depth(count(depth)?),
            None => limits,
        };
        let limits = match items {
            Some(items) => limits.items(count(items)?),
            None => limits,
        };
        Ok(Self(limits))
    }

    /// The same limits, reading at most `bytes` bytes.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below zero.
    pub fn bytes(&self, bytes: i64) -> PhpResult<Self> {
        Ok(Self(self.0.bytes(count(bytes)?)))
    }

    /// The same limits, reading maps and arrays at most `depth` levels
    /// deep: the outermost is the first level, and an item that is neither
    /// nests nothing.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below zero.
    pub fn depth(&self, depth: i64) -> PhpResult<Self> {
        Ok(Self(self.0.depth(count(depth)?)))
    }

    /// The same limits, reading at most `items` items, the outermost among
    /// them, and each key and each value of a map one.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below zero.
    pub fn items(&self, items: i64) -> PhpResult<Self> {
        Ok(Self(self.0.items(count(items)?)))
    }

    /// The most bytes read.
    pub fn most_bytes(&self) -> i64 {
        whole(self.0.most_bytes())
    }

    /// The deepest maps and arrays are read.
    pub fn most_depth(&self) -> i64 {
        whole(self.0.most_depth())
    }

    /// The most items read.
    pub fn most_items(&self) -> i64 {
        whole(self.0.most_items())
    }
}

/// `bound` as a count.
///
/// # Errors
///
/// A `ValueError` where it is below zero.
fn count(bound: i64) -> PhpResult<usize> {
    usize::try_from(bound).map_err(|_| failure::value_error("a bound is a count"))
}

/// `count` as PHP's integer, which holds every bound PHP can set: a bound
/// comes from one, and the reader's own are small.
fn whole(count: usize) -> i64 {
    i64::try_from(count).unwrap_or(i64::MAX)
}

/// One CBOR item, read in CTAP2's canonical form within `Limits`.
#[php_class]
#[php(name = "Lunarlight\\Cbor\\Document")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Document {
    tree: Arc<item::Tree>,
    length: usize,
}

#[php_impl]
impl Document {
    /// The one item `bytes` hold, with nothing after it.
    ///
    /// # Errors
    ///
    /// A `CborError` that says why the bytes are not one item in canonical
    /// form within `limits`, `Reason::Trailing` where something follows it.
    #[php(sensitive(bytes))]
    pub fn read(bytes: BinarySlice<u8>, limits: Option<&Limits>) -> PhpResult<Self> {
        let bytes: &[u8] = bytes.into();
        let limits = limits.map_or_else(lunarlight_cbor::Limits::new, |limits| limits.0);
        Self::of(bytes, lunarlight_cbor::Document::read(bytes, limits))
    }

    /// The item `bytes` begin with, whatever follows it, which `length()`
    /// says where it begins. `limits` bounds all of `bytes`.
    ///
    /// # Errors
    ///
    /// A `CborError` that says why the bytes do not begin with an item in
    /// canonical form within `limits`.
    #[php(sensitive(bytes))]
    pub fn read_prefix(bytes: BinarySlice<u8>, limits: Option<&Limits>) -> PhpResult<Self> {
        let bytes: &[u8] = bytes.into();
        let limits = limits.map_or_else(lunarlight_cbor::Limits::new, |limits| limits.0);
        Self::of(bytes, lunarlight_cbor::Document::read_prefix(bytes, limits))
    }

    /// The outermost item.
    pub fn root(&self) -> Item {
        Item::at(&self.tree, 0)
    }

    /// How many bytes the item is written in, from the first.
    pub fn length(&self) -> i64 {
        whole(self.length)
    }
}

impl Document {
    /// What the crate read of `bytes`, as PHP holds it, or why it read
    /// nothing.
    fn of(
        bytes: &[u8],
        read: Result<lunarlight_cbor::Document<'_>, lunarlight_cbor::Error>,
    ) -> PhpResult<Self> {
        let document = read.map_err(CborError::thrown)?;
        Ok(Self {
            tree: Arc::new(item::Tree::of(bytes, &document)),
            length: document.length(),
        })
    }
}
