//! `Lunarlight\Config\Limits`: how much of a file is read.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::number::{limit, whole};
use crate::yaml::Options;

/// How much of a file is read. One past a limit is refused whole, and so is an
/// edit that would make one. Each setting answers new limits.
#[php_class]
#[php(name = "Lunarlight\\Config\\Limits")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Limits(lunarlight_config::Limits);

#[php_impl]
impl Limits {
    /// The most bytes of a file that are read unless the limits say
    /// otherwise: 1 MiB.
    const MOST_BYTES: i64 = 1 << 20;

    /// The most lines of a file that are read unless the limits say
    /// otherwise.
    const MOST_LINES: i64 = 100_000;

    /// The reader's own limits, each its `MOST_` constant, and a YAML file
    /// within `Lunarlight\Yaml\Options`' own.
    pub fn __construct() -> Self {
        Self(lunarlight_config::Limits::new())
    }

    /// The same limits, reading at most `bytes` bytes of a file.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below 0.
    pub fn bytes(&self, bytes: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.bytes(limit(bytes)?)))
    }

    /// The same limits, reading at most `lines` lines of a file.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `lines` is below 0.
    pub fn lines(&self, lines: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.lines(limit(lines)?)))
    }

    /// The same limits, reading a YAML file within `yaml`, whose bounds count
    /// what its aliases expand to.
    pub fn yaml(&self, yaml: &Options) -> Self {
        Self(self.0.yaml(Options::read(Some(yaml))))
    }

    /// The most bytes of a file that are read.
    pub fn most_bytes(&self) -> i64 {
        whole(self.0.most_bytes())
    }

    /// The most lines of a file that are read.
    pub fn most_lines(&self) -> i64 {
        whole(self.0.most_lines())
    }
}

impl Limits {
    /// The limits PHP handed over, or the reader's own where it handed none.
    pub(super) fn or_own(limits: Option<&Self>) -> lunarlight_config::Limits {
        limits.map_or_else(lunarlight_config::Limits::new, |limits| limits.0)
    }
}
