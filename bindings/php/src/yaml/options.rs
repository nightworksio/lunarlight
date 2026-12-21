//! `Lunarlight\Yaml\Limits`, `Options`, `MergeKeys` and `Quoting`: what a
//! text is read within, and what an edit writes one for.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::number::{limit, whole};

/// The bytes a text holds at most, and how deep it nests, each alias
/// counted as the value it names. Past one, the text is refused.
///
/// By default 1 MiB, nested 64 deep: more than a file kept by hand needs,
/// and little enough that a hostile one costs little.
#[php_class]
#[php(name = "Lunarlight\\Yaml\\Limits")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone, Copy)]
pub struct Limits(pub(super) lunarlight_yaml::Limits);

#[php_impl]
impl Limits {
    /// The most bytes of a text that are read, unless the limits say
    /// otherwise: 1 MiB.
    const MOST_BYTES: i64 = 1_048_576;

    /// The deepest sequences and mappings nest, unless the limits say
    /// otherwise.
    const MOST_DEPTH: i64 = 64;

    /// The reader's own limits, `MOST_BYTES` and `MOST_DEPTH`.
    pub fn __construct() -> Self {
        Self(lunarlight_yaml::Limits::default())
    }

    /// The same limits, reading a text of at most `bytes` bytes.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below 0.
    pub fn bytes(&self, bytes: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.bytes(limit(bytes)?)))
    }

    /// The same limits, reading sequences and mappings at most `depth`
    /// within each other, each alias counted as the value it names.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `depth` is below 0.
    pub fn depth(&self, depth: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.depth(limit(depth)?)))
    }

    /// The most bytes of a text that are read.
    pub fn most_bytes(&self) -> i64 {
        whole(self.0.most_bytes())
    }

    /// The deepest sequences and mappings nest.
    pub fn most_depth(&self) -> i64 {
        whole(self.0.most_depth())
    }
}

/// What a plain `<<` key is read as: a merge key of YAML 1.1, which the
/// core schema does not have. Written in quotes, `"<<"` is the key `<<`
/// whichever is set, and nothing is ever merged.
#[php_enum]
#[php(name = "Lunarlight\\Yaml\\MergeKeys")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MergeKeys {
    /// Refused as a merge key: the default, as one reader merges it and
    /// the next does not.
    #[default]
    #[php(value = "refused")]
    Refused,
    /// Read as the key it is written as, as GitHub reads a workflow; a key
    /// twice is refused still.
    #[php(value = "plain")]
    Plain,
}

impl MergeKeys {
    /// The crate's way this case is.
    const fn read(self) -> lunarlight_yaml::MergeKeys {
        match self {
            Self::Refused => lunarlight_yaml::MergeKeys::Refused,
            Self::Plain => lunarlight_yaml::MergeKeys::Plain,
        }
    }
}

/// Which readers a text that `Edit` writes is quoted for. How a text is
/// read does not change.
#[php_enum]
#[php(name = "Lunarlight\\Yaml\\Quoting")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Quoting {
    /// Quoted where the core schema of YAML 1.2 reads anything but text:
    /// the default.
    #[default]
    #[php(value = "core")]
    Core,
    /// Quoted where YAML 1.1 reads anything but text as well: a boolean
    /// such as `no` and `on`, a number such as `1_000` and `1:30`, a date
    /// such as `2001-12-14`, `<<` and `=`, and what its readers differ on.
    #[php(value = "yaml_1_1")]
    Yaml11,
}

impl Quoting {
    /// The crate's choice this case is.
    const fn read(self) -> lunarlight_yaml::Quoting {
        match self {
            Self::Core => lunarlight_yaml::Quoting::Core,
            Self::Yaml11 => lunarlight_yaml::Quoting::Yaml11,
        }
    }
}

/// What a text is read within: its `Limits`, how many values, each alias
/// counted as the value it names, whether a tagged scalar is read, and
/// what a plain `<<` key is; and which readers `Edit` quotes a text for.
/// Each method answers new options.
#[php_class]
#[php(name = "Lunarlight\\Yaml\\Options")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone, Copy)]
pub struct Options {
    limits: Limits,
    values: usize,
    tags: bool,
    merge_keys: MergeKeys,
    quoting: Quoting,
}

#[php_impl]
impl Options {
    /// The most values a text holds by default, each alias counted as the
    /// value it names: no file kept by hand comes near it, and a text that
    /// passes it is nearly always one whose aliases multiply.
    const VALUES: i64 = 100_000;

    /// The reader's own options: its limits, `VALUES` values, no tag taken,
    /// a plain `<<` refused and a text quoted for the core schema. They are made here alone, with no
    /// `Default` beside them, so that no other value can stand for them.
    pub fn __construct() -> Self {
        Self {
            limits: Limits(lunarlight_yaml::Limits::default()),
            values: lunarlight_yaml::Options::VALUES,
            tags: false,
            merge_keys: MergeKeys::Refused,
            quoting: Quoting::Core,
        }
    }

    /// The same options, with `limits` in place of these.
    pub fn limits(&self, limits: &Limits) -> Self {
        Self {
            limits: *limits,
            ..*self
        }
    }

    /// The same options, with at most `values` values, each alias counted
    /// as the value it names: the bound that refuses a text whose aliases
    /// multiply.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `values` is below 0.
    pub fn values(&self, values: i64) -> Result<Self, PhpException> {
        Ok(Self {
            values: limit(values)?,
            ..*self
        })
    }

    /// The same options, reading a tagged scalar as the text it says, with
    /// its tag as written, where `take` is true. A tag is not followed, so
    /// `!!int 5` is the text `5`, and a tag on a sequence or a mapping is
    /// refused still.
    pub fn tags(&self, take: bool) -> Self {
        Self {
            tags: take,
            ..*self
        }
    }

    /// The same options, reading a plain `<<` key as `keys` says.
    pub fn merge_keys(&self, keys: MergeKeys) -> Self {
        Self {
            merge_keys: keys,
            ..*self
        }
    }

    /// The same options, `Edit` quoting a text for the readers `quoting`
    /// says.
    pub fn quoting(&self, quoting: Quoting) -> Self {
        Self { quoting, ..*self }
    }

    /// The limits.
    #[php(getter)]
    pub fn get_limits(&self) -> Limits {
        self.limits
    }

    /// The most values, each alias counted as the value it names.
    #[php(getter)]
    pub fn get_values(&self) -> i64 {
        whole(self.values)
    }

    /// Whether a tagged scalar is read.
    #[php(getter)]
    pub fn get_tags(&self) -> bool {
        self.tags
    }

    /// What a plain `<<` key is read as.
    #[php(getter)]
    pub fn get_merge_keys(&self) -> MergeKeys {
        self.merge_keys
    }

    /// Which readers `Edit` quotes a text for.
    #[php(getter)]
    pub fn get_quoting(&self) -> Quoting {
        self.quoting
    }
}

/// The reader's own options, as the crate's are.
impl Options {
    /// The crate's options these are, or the reader's own where none are
    /// given.
    pub(super) fn read(options: Option<&Self>) -> lunarlight_yaml::Options {
        let options = options.copied().unwrap_or_else(Self::__construct);
        lunarlight_yaml::Options::new()
            .limits(options.limits.0)
            .values(options.values)
            .tags(options.tags)
            .merge_keys(options.merge_keys.read())
            .quoting(options.quoting.read())
    }
}
