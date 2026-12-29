//! `Lunarlight\Config\Regions`, blocks of another program's file a caller
//! owns, and `Lunarlight\Config\Marker`, the first line of a file a caller
//! writes whole.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::{ConfigError, Limits};
use crate::thrown::made_by_factories;

/// The marks of a caller's regions: the start of the line that opens one and
/// of the line that closes it, each followed by the owner's name, such as
/// `# >>> app: ` and `# <<< app: `.
#[php_class]
#[php(name = "Lunarlight\\Config\\Regions")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Regions(lunarlight_config::Regions);

#[php_impl]
impl Regions {
    /// The regions whose opening line starts with `opens` and whose closing
    /// line starts with `closes`, with `note` after the owner's name on the
    /// opening line, and the files they are put into read within `limits`.
    ///
    /// # Errors
    ///
    /// A `ConfigError` of kind `marks` where either mark is empty or holds a
    /// line end, one starts the other, or the note holds a line end.
    pub fn __construct(
        opens: &str,
        closes: &str,
        note: Option<&str>,
        limits: Option<&Limits>,
    ) -> Result<Self, PhpException> {
        let regions = lunarlight_config::Regions::new(opens, closes)
            .and_then(|regions| regions.noting(note.unwrap_or_default()))
            .map_err(ConfigError::thrown)?;
        Ok(Self(regions.limits(Limits::or_own(limits))))
    }

    /// The line that opens `owner`'s region.
    pub fn opening(&self, owner: &str) -> String {
        self.0.opening(owner)
    }

    /// The line that closes `owner`'s region.
    pub fn closing(&self, owner: &str) -> String {
        self.0.closing(owner)
    }

    /// What `owner`'s region holds, where `text` has one intact.
    #[php(sensitive(text))]
    pub fn within(&self, text: &str, owner: &str) -> Option<String> {
        self.0.within(text, owner).map(str::to_owned)
    }

    /// The owner of every region `text` holds intact, in order.
    #[php(sensitive(text))]
    pub fn owners(&self, text: &str) -> Vec<String> {
        let owners = self.0.owners(text).into_iter();
        owners.map(str::to_owned).collect()
    }

    /// Whether `text` holds a line that opens a region, intact or not.
    #[php(sensitive(text))]
    pub fn holds(&self, text: &str) -> bool {
        self.0.holds(text)
    }

    /// `text` with `owner`'s region taken out, where it has one intact.
    #[php(sensitive(text))]
    pub fn without(&self, text: &str, owner: &str) -> Option<String> {
        self.0.without(text, owner)
    }

    /// `text` with `owner`'s region holding `body`, at the end of the file and
    /// in place of any it holds.
    ///
    /// # Errors
    ///
    /// A `ConfigError` for an owner that is empty or holds a line end, a body
    /// with a line that starts as a mark, and a file past the limits.
    #[php(sensitive(text, body))]
    pub fn put(&self, text: &str, owner: &str, body: &str) -> Result<String, PhpException> {
        let put = self.0.put(text, owner, body);
        put.map_err(ConfigError::thrown)
    }

    /// `desired` with every region `on_disk` holds intact carried into it.
    ///
    /// # Errors
    ///
    /// A `ConfigError` for a file past the limits, and a body with a line that
    /// starts as a mark.
    #[php(sensitive(on_disk, desired))]
    pub fn carried(&self, on_disk: &str, desired: &str) -> Result<String, PhpException> {
        let carried = self.0.carried(on_disk, desired);
        carried.map_err(ConfigError::thrown)
    }
}

/// Whose a file is, as its first line says.
#[php_enum]
#[php(name = "Lunarlight\\Config\\Standing")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Standing {
    /// The caller wrote it, and nobody has changed it since.
    #[php(value = "ours")]
    Ours,
    /// Somebody changed it since the caller wrote it.
    #[php(value = "changed")]
    Changed,
    /// It is somebody else's.
    #[default]
    #[php(value = "unmarked")]
    Unmarked,
}

/// Whose a file is, and what it holds under its marked line where it is the
/// caller's.
#[php_class]
#[php(name = "Lunarlight\\Config\\Checked")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Checked {
    standing: Standing,
    rest: Option<String>,
}

#[php_impl]
impl Checked {
    /// Whose it is.
    #[php(getter)]
    pub fn get_standing(&self) -> Standing {
        self.standing
    }

    /// The rest of the file, under the marked line, where it is the caller's
    /// and unchanged.
    pub fn rest(&self) -> Option<String> {
        self.rest.clone()
    }
}

/// The first line of a file a caller writes whole, which carries the SHA-256
/// of the rest, so that a file somebody changed is told from one nobody did.
#[php_class]
#[php(name = "Lunarlight\\Config\\Marker")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Marker(lunarlight_config::Marker);

#[php_impl]
impl Marker {
    /// The marker whose line starts with `prefix`, such as `# app wrote this;
    /// sha256 `.
    ///
    /// # Errors
    ///
    /// A `ConfigError` of kind `marks` where it says nothing or holds a line
    /// end.
    pub fn __construct(prefix: &str) -> Result<Self, PhpException> {
        let marker = lunarlight_config::Marker::new(prefix);
        marker.map(Self).map_err(ConfigError::thrown)
    }

    /// `rest` with the marked line before it.
    #[php(sensitive(rest))]
    pub fn mark(&self, rest: &str) -> String {
        self.0.mark(rest)
    }

    /// Whose `text` is.
    #[php(sensitive(text))]
    pub fn check(&self, text: &str) -> Checked {
        let (standing, rest) = match self.0.check(text) {
            lunarlight_config::Standing::Ours(rest) => (Standing::Ours, Some(rest.to_owned())),
            lunarlight_config::Standing::Changed => (Standing::Changed, None),
            lunarlight_config::Standing::Unmarked => (Standing::Unmarked, None),
        };
        Checked { standing, rest }
    }
}
