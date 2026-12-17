//! `Lunarlight\Http\Form`: the fields of a form's body or of a query, read
//! as the URL standard reads `application/x-www-form-urlencoded`, within
//! `FormLimits`.
//!
//! A field may be a password or a token, so each value is a `Secret`, and
//! a dump of a form shows its names alone.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_http::form;

use super::refusal::Refusal as _;
use super::{FormError, held, listed, maybe_text_from, secret};
use crate::number;
use crate::thrown::made_by_factories;

/// How much of a form is read: its bytes as written, and its fields. Each
/// is checked before the work it bounds.
#[php_class]
#[php(name = "Lunarlight\\Http\\FormLimits")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Default)]
pub struct FormLimits(form::Limits);

#[php_impl]
impl FormLimits {
    /// At most `most_bytes` bytes and `most_fields` fields, each the
    /// reader's own where it is left out: a mebibyte and a thousand.
    ///
    /// # Errors
    ///
    /// A `ValueError` where either is below zero.
    pub fn __construct(
        most_bytes: Option<i64>,
        most_fields: Option<i64>,
    ) -> Result<Self, PhpException> {
        let mut limits = form::Limits::new();
        if let Some(bytes) = most_bytes {
            limits = limits.bytes(number::limit(bytes)?);
        }
        if let Some(fields) = most_fields {
            limits = limits.fields(number::limit(fields)?);
        }
        Ok(Self(limits))
    }

    /// The most bytes of a form that are read, as it is written.
    #[php(getter)]
    pub fn get_most_bytes(&self) -> i64 {
        number::whole(self.0.most_bytes())
    }

    /// The most fields of a form that are read.
    #[php(getter)]
    pub fn get_most_fields(&self) -> i64 {
        number::whole(self.0.most_fields())
    }
}

/// The fields of a form, each a name and a value held as a `Secret`, in
/// the order they were written. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\Form")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Form(Option<form::Form>);

#[php_impl]
impl Form {
    /// The fields `written` holds, a form's body or a query, within
    /// `limits`, the reader's own where they are left out. A byte sequence
    /// that is no UTF-8 is read as U+FFFD.
    ///
    /// # Errors
    ///
    /// A `FormError` of `too_long` or `too_many`.
    #[php(sensitive(written))]
    pub fn read(
        written: BinarySlice<u8>,
        limits: Option<&FormLimits>,
    ) -> Result<Self, PhpException> {
        let limits = limits.map_or_else(form::Limits::new, |limits| limits.0);
        form::Form::read(written.into(), limits)
            .map(|read| Self(Some(read)))
            .map_err(FormError::thrown)
    }

    /// The first name, in the order written, that more than one field is
    /// named, or `null`: for a caller that refuses a form any field of which
    /// is given twice.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_repeated(&self) -> Result<Option<String>, PhpException> {
        maybe_text_from(self.0.as_ref(), form::Form::repeated)
    }

    /// Each field, its name and its value, in the order written.
    ///
    /// # Errors
    ///
    /// As `repeated`, and memory for the list.
    pub fn fields(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        listed(
            held(self.0.as_ref())?
                .fields()
                .map(|(name, value)| (name.to_owned(), secret(value))),
        )
    }

    /// Every value of a field named `name`, in order.
    ///
    /// # Errors
    ///
    /// As `repeated`.
    pub fn all(&self, name: &str) -> Result<Vec<Zval>, PhpException> {
        Ok(held(self.0.as_ref())?.all(name).map(secret).collect())
    }

    /// The value of the field named `name`, or `null` where none is.
    ///
    /// # Errors
    ///
    /// A `FormError` of `repeated` where more than one field is named
    /// `name`: which is meant cannot be told.
    pub fn get(&self, name: &str) -> Result<Option<Zval>, PhpException> {
        held(self.0.as_ref())?
            .get(name)
            .map(|value| value.map(secret))
            .map_err(FormError::thrown)
    }

    /// What a dump shows of it: the names of its fields, in order.
    ///
    /// # Errors
    ///
    /// As `repeated`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let names: Vec<String> = held(self.0.as_ref())?
            .fields()
            .map(|(name, _)| name.to_owned())
            .collect();
        let mut shown = ZendHashTable::new();
        shown.insert("names", names)?;
        Ok(shown)
    }
}
