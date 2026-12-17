//! `Lunarlight\Http\Structured`: field values of RFC 9651, the grammar
//! newer fields are written in, read; and their `Item`s, `InnerList`s and
//! `Bare` items.
//!
//! A structured field carries a signature or a digest as often as
//! anything else, so a bare item is dumped by its kind alone, and its
//! value leaves only through `value()`.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_http::structured::{self, Member};

use super::StructuredError;
use super::refusal::Refusal as _;
use crate::thrown::made_by_factories;
use crate::{failure, php};

/// The readers of a structured field. A text that is not wholly what is
/// asked for is refused whole, with the byte where reading stopped.
#[php_class]
#[php(name = "Lunarlight\\Http\\Structured")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Structured;

#[php_impl]
impl Structured {
    /// The most an integer is, either side of zero.
    const MOST_INTEGER: i64 = structured::MOST_INTEGER;

    /// `field` read as a dictionary: each member an `Item` or an
    /// `InnerList` by its key, in the order its key was first written.
    ///
    /// # Errors
    ///
    /// A `StructuredError` with the byte where reading stopped.
    #[php(sensitive(field))]
    pub fn dictionary(field: &str) -> Result<ZBox<ZendHashTable>, PhpException> {
        let read = structured::parse_dictionary(field).map_err(StructuredError::thrown)?;
        let mut members = ZendHashTable::new();
        for (key, member) in read {
            members.insert(key.as_str(), member_of(member)?)?;
        }
        Ok(members)
    }

    /// `field` read as a list: each member an `Item` or an `InnerList`, in
    /// order.
    ///
    /// # Errors
    ///
    /// As `dictionary()`.
    #[php(sensitive(field))]
    pub fn list(field: &str) -> Result<Vec<Zval>, PhpException> {
        let read = structured::parse_list(field).map_err(StructuredError::thrown)?;
        read.into_iter().map(member_of).collect()
    }

    /// `field` read as one item.
    ///
    /// # Errors
    ///
    /// As `dictionary()`.
    #[php(sensitive(field))]
    pub fn item(field: &str) -> Result<Item, PhpException> {
        structured::parse_item(field)
            .map(|item| Item(Some(item)))
            .map_err(StructuredError::thrown)
    }
}

/// `member` as PHP holds it: an `Item` or an `InnerList`.
fn member_of(member: Member) -> Result<Zval, PhpException> {
    use ext_php_rs::convert::IntoZval;
    Ok(match member {
        Member::Item(item) => Item(Some(item)).into_zval(false)?,
        Member::InnerList(inner) => InnerList(Some(inner)).into_zval(false)?,
    })
}

/// `parameters` as PHP holds them: each bare item by its key, in order.
fn parameters_of(parameters: &structured::Parameters) -> Result<ZBox<ZendHashTable>, PhpException> {
    let mut held = ZendHashTable::new();
    for (key, bare) in parameters {
        held.insert(key.as_str(), Bare(Some(bare.clone())))?;
    }
    Ok(held)
}

/// An item: a bare item and its parameters. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\Item")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Item(Option<structured::Item>);

#[php_impl]
impl Item {
    /// The bare item.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_bare(&self) -> Result<Bare, PhpException> {
        Ok(Bare(Some(super::held(self.0.as_ref())?.bare.clone())))
    }

    /// Its parameters, each bare item by its key, in order.
    ///
    /// # Errors
    ///
    /// As `bare`, and memory for the array.
    #[php(getter)]
    pub fn get_parameters(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        parameters_of(&super::held(self.0.as_ref())?.parameters)
    }
}

/// An inner list: its items and its own parameters. Only the extension
/// makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\InnerList")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct InnerList(Option<structured::InnerList>);

#[php_impl]
impl InnerList {
    /// Its items, in order.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_items(&self) -> Result<Vec<Item>, PhpException> {
        Ok(super::held(self.0.as_ref())?
            .items
            .iter()
            .map(|item| Item(Some(item.clone())))
            .collect())
    }

    /// Its parameters, each bare item by its key, in order.
    ///
    /// # Errors
    ///
    /// As `items`, and memory for the array.
    #[php(getter)]
    pub fn get_parameters(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        parameters_of(&super::held(self.0.as_ref())?.parameters)
    }
}

/// A bare item: a value without its parameters, of one of RFC 9651's
/// kinds. A dump shows its kind alone, as a byte sequence may be a
/// signature. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\Bare")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Bare(Option<structured::Bare>);

#[php_impl]
impl Bare {
    /// Its kind, as RFC 9651 names it: `integer`, `decimal`, `string`,
    /// `token`, `bytes`, `boolean`, `date` or `display`.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_kind(&self) -> Result<&'static str, PhpException> {
        Ok(match super::held(self.0.as_ref())? {
            structured::Bare::Integer(_) => "integer",
            structured::Bare::Decimal(_) => "decimal",
            structured::Bare::String(_) => "string",
            structured::Bare::Token(_) => "token",
            structured::Bare::Bytes(_) => "bytes",
            structured::Bare::Boolean(_) => "boolean",
            structured::Bare::Date(_) => "date",
            structured::Bare::DisplayString(_) => "display",
        })
    }

    /// Its value: an integer as an `int`, a decimal as a `float`, a string,
    /// a token and a display string as text, a byte sequence as its bytes,
    /// a boolean as a `bool`, and a date as its seconds since 1970.
    ///
    /// # Errors
    ///
    /// As `kind`.
    pub fn value(&self) -> Result<Zval, PhpException> {
        use ext_php_rs::convert::IntoZval;
        Ok(match super::held(self.0.as_ref())? {
            structured::Bare::Integer(value) | structured::Bare::Date(value) => {
                value.into_zval(false)?
            }
            structured::Bare::Decimal(value) => {
                // Read from what it writes, at most 15 digits, which a
                // float holds closely enough to be read back as the same
                // decimal.
                // Every decimal it writes is read, so the refusal is made
                // before it is known to be needed, as a closure for it
                // would be code nothing runs.
                let written = value.to_string();
                let unread = failure::failed("the decimal cannot be read", &written);
                let read: f64 = written.parse().or(Err(unread))?;
                read.into_zval(false)?
            }
            structured::Bare::String(text)
            | structured::Bare::Token(text)
            | structured::Bare::DisplayString(text) => text.as_str().into_zval(false)?,
            structured::Bare::Bytes(bytes) => php::string(bytes.clone())?,
            structured::Bare::Boolean(value) => value.into_zval(false)?,
        })
    }

    /// A decimal's value in thousandths, exactly, or `null` for any other
    /// kind.
    ///
    /// # Errors
    ///
    /// As `kind`.
    pub fn thousandths(&self) -> Result<Option<i64>, PhpException> {
        Ok(match super::held(self.0.as_ref())? {
            structured::Bare::Decimal(value) => Some(value.thousandths()),
            _ => None,
        })
    }

    /// What a dump shows of it: its kind.
    ///
    /// # Errors
    ///
    /// As `kind`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("kind", self.get_kind()?)?;
        Ok(shown)
    }
}
