//! `Lunarlight\MessageFormat\Samples` and `Sample`: CLDR's samples of the
//! numbers a plural category is for, as `PluralRules::samples()` answers
//! them.
//!
//! A sample is a number, or a range of them, as CLDR writes it: `2~4` is 2,
//! 3 and 4, and `0.0~1.5` every number with one digit after the point
//! between. Each number is kept as CLDR writes it, so `1.0` is not `1`.

use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendClassObject, Zval};
use serde::Deserialize;
use serde_json::Value as Json;

use crate::bridged;

/// The samples of a category, as the bridge writes them.
#[derive(Deserialize)]
struct Written {
    integers: Vec<String>,
    more_integers: bool,
    decimals: Vec<String>,
    more_decimals: bool,
}

/// CLDR's samples of the numbers a plural category is for: whole numbers
/// and numbers with a fraction, at most eight of each, and whether CLDR has
/// more of either. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\MessageFormat\\Samples")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Samples {
    integers: Vec<Sample>,
    more_integers: bool,
    decimals: Vec<Sample>,
    more_decimals: bool,
}

impl Samples {
    /// The samples the bridge wrote as `samples`, as PHP holds them.
    ///
    /// # Errors
    ///
    /// An `Error` where they are not of the shape the bridge writes, which
    /// it never answers.
    pub(super) fn read(samples: &Json) -> Result<Zval, PhpException> {
        let written: Written = bridged::typed(samples.to_string())?;
        let read =
            |entries: &[String]| entries.iter().map(|entry| Sample::written(entry)).collect();
        let samples = Self {
            integers: read(&written.integers),
            more_integers: written.more_integers,
            decimals: read(&written.decimals),
            more_decimals: written.more_decimals,
        };
        ZendClassObject::new(samples)
            .into_zval(false)
            .map_err(PhpException::from)
    }
}

#[php_impl]
impl Samples {
    /// Whole numbers.
    #[php(getter)]
    pub fn get_integers(&self) -> Vec<Sample> {
        self.integers.clone()
    }

    /// Whether CLDR has more whole numbers than these.
    #[php(getter)]
    pub fn get_more_integers(&self) -> bool {
        self.more_integers
    }

    /// Numbers with a fraction: a category that is for whole numbers alone
    /// has none, and every ordinal one is.
    #[php(getter)]
    pub fn get_decimals(&self) -> Vec<Sample> {
        self.decimals.clone()
    }

    /// Whether CLDR has more numbers with a fraction than these.
    #[php(getter)]
    pub fn get_more_decimals(&self) -> bool {
        self.more_decimals
    }
}

/// A number, or a range of them, as CLDR writes a sample. Only the
/// extension makes one.
#[php_class]
#[php(name = "Lunarlight\\MessageFormat\\Sample")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct Sample {
    first: String,
    last: String,
}

impl Sample {
    /// The sample CLDR writes as `entry`: a number, or a range
    /// `first~last`.
    fn written(entry: &str) -> Self {
        let (first, last) = entry.split_once('~').unwrap_or((entry, entry));
        Self {
            first: first.to_owned(),
            last: last.to_owned(),
        }
    }
}

#[php_impl]
impl Sample {
    /// The first number, as CLDR writes it: `1.0` is not `1`.
    #[php(getter)]
    pub fn get_first(&self) -> String {
        self.first.clone()
    }

    /// The last number, which is the first for a sample that is no range.
    #[php(getter)]
    pub fn get_last(&self) -> String {
        self.last.clone()
    }

    /// The sample as CLDR writes it: the number, or a range `first~last`.
    pub fn __to_string(&self) -> String {
        if self.first == self.last {
            self.first.clone()
        } else {
            format!("{}~{}", self.first, self.last)
        }
    }
}
