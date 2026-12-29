//! The steps of a path PHP hands over, `['server', 'port']`.

use ext_php_rs::convert::FromZval;
use ext_php_rs::flags::DataType;
use ext_php_rs::types::{ZendHashTable, Zval};

/// The steps of a path, a list of texts. An index of an array is written in
/// decimal, as the crate reads it.
#[derive(Clone, Copy)]
pub struct Steps<'a>(&'a ZendHashTable);

impl<'a> Steps<'a> {
    /// The steps, as the crate takes them: each is a text, as `from_zval`
    /// takes no other list.
    pub(super) fn all(self) -> Vec<&'a str> {
        self.0.values().filter_map(Zval::str).collect()
    }
}

impl<'a> FromZval<'a> for Steps<'a> {
    const TYPE: DataType = DataType::Array;

    fn from_zval(value: &'a Zval) -> Option<Self> {
        let steps = value.array()?;
        let texts = steps.values().all(|step| step.str().is_some());
        texts.then_some(Self(steps))
    }
}
