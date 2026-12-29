//! `Lunarlight\Ical\Limits`: how much of a calendar file is read.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::number::{limit, whole};

/// How much of a calendar file is read. A file past a limit is refused with
/// the limit named, before the rest is read. Each setting answers new
/// limits.
#[php_class]
#[php(name = "Lunarlight\\Ical\\Limits")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Limits(lunarlight_ical::Limits);

#[php_impl]
impl Limits {
    /// The most bytes of a file, that are read unless the limits say
    /// otherwise: 16 MiB.
    const MOST_BYTES: i64 = 16 << 20;

    /// The most bytes of one line once its folds are joined, that are read
    /// unless the limits say otherwise: 256 KiB.
    const MOST_LINE_BYTES: i64 = 256 << 10;

    /// The most components, each calendar among them, that are read unless
    /// the limits say otherwise.
    const MOST_COMPONENTS: i64 = 50_000;

    /// The most properties, `BEGIN` and `END` not counted, that are read
    /// unless the limits say otherwise.
    const MOST_PROPERTIES: i64 = 200_000;

    /// The most parameter values, all the properties' together, that are read
    /// unless the limits say otherwise.
    const MOST_PARAMS: i64 = 1_000_000;

    /// The most levels of components, a calendar being one, that are read
    /// unless the limits say otherwise.
    const MOST_DEPTH: i64 = 8;

    /// The reader's own limits, each its `MOST_` constant.
    pub fn __construct() -> Self {
        Self(lunarlight_ical::Limits::new())
    }

    /// The same limits, reading at most `bytes` bytes of a file.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below 0.
    pub fn bytes(&self, bytes: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.bytes(limit(bytes)?)))
    }

    /// The same limits, reading at most `line_bytes` bytes of one line once
    /// its folds are joined.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `line_bytes` is below 0.
    pub fn line_bytes(&self, line_bytes: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.line_bytes(limit(line_bytes)?)))
    }

    /// The same limits, reading at most `components` components, each
    /// calendar among them.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `components` is below 0.
    pub fn components(&self, components: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.components(limit(components)?)))
    }

    /// The same limits, reading at most `properties` properties, `BEGIN` and
    /// `END` not counted.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `properties` is below 0.
    pub fn properties(&self, properties: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.properties(limit(properties)?)))
    }

    /// The same limits, reading at most `params` parameter values, all the
    /// properties' together.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `params` is below 0.
    pub fn params(&self, params: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.params(limit(params)?)))
    }

    /// The same limits, reading at most `depth` levels of components, a
    /// calendar being one.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `depth` is below 0.
    pub fn depth(&self, depth: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.depth(limit(depth)?)))
    }

    /// The most bytes of a file, that are read.
    pub fn most_bytes(&self) -> i64 {
        whole(self.0.most_bytes())
    }

    /// The most bytes of one line once its folds are joined, that are read.
    pub fn most_line_bytes(&self) -> i64 {
        whole(self.0.most_line_bytes())
    }

    /// The most components, each calendar among them, that are read.
    pub fn most_components(&self) -> i64 {
        whole(self.0.most_components())
    }

    /// The most properties, `BEGIN` and `END` not counted, that are read.
    pub fn most_properties(&self) -> i64 {
        whole(self.0.most_properties())
    }

    /// The most parameter values, all the properties' together, that are
    /// read.
    pub fn most_params(&self) -> i64 {
        whole(self.0.most_params())
    }

    /// The most levels of components, a calendar being one, that are read.
    pub fn most_depth(&self) -> i64 {
        whole(self.0.most_depth())
    }
}

impl Limits {
    /// The limits PHP handed over, or the reader's own where it handed none.
    pub(super) fn or_own(limits: Option<&Self>) -> lunarlight_ical::Limits {
        limits.map_or_else(lunarlight_ical::Limits::new, |limits| limits.0)
    }
}
