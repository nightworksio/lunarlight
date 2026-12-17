//! `Lunarlight\Units\Size`, `Places` and `Written`: sizes in bytes, and
//! the `System`, `Unit` and `Bare` they are read and written by.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_units as units;

use super::{UnitsError, whole};
use crate::enumeration;
use crate::number::count;
use crate::thrown::made_by_factories;

/// A system of units, by the name it has in every language: steps of 1000
/// or of 1024, each by its own symbols.
#[php_enum]
#[php(name = "Lunarlight\\Units\\System")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    /// `kB`, `MB`, `GB`, `TB`, `PB` and `EB`: steps of 1000.
    #[php(value = "decimal")]
    Decimal,
    /// `KiB`, `MiB`, `GiB`, `TiB`, `PiB` and `EiB`: steps of 1024.
    #[php(value = "binary")]
    Binary,
}

impl System {
    /// The crate's system this case is.
    pub(crate) const fn read(self) -> units::System {
        match self {
            Self::Decimal => units::System::Decimal,
            Self::Binary => units::System::Binary,
        }
    }
}

/// A unit of bytes, with one size and one symbol, its value.
#[php_enum]
#[php(name = "Lunarlight\\Units\\Unit")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    /// One byte.
    #[php(value = "B")]
    Byte,
    /// 1000 bytes. Its `k` is small, as SI writes it.
    #[php(value = "kB")]
    Kilobyte,
    /// 1000² bytes.
    #[php(value = "MB")]
    Megabyte,
    /// 1000³ bytes.
    #[php(value = "GB")]
    Gigabyte,
    /// 1000⁴ bytes.
    #[php(value = "TB")]
    Terabyte,
    /// 1000⁵ bytes.
    #[php(value = "PB")]
    Petabyte,
    /// 1000⁶ bytes.
    #[php(value = "EB")]
    Exabyte,
    /// 1024 bytes. Its `K` is a capital, as IEC writes it.
    #[php(value = "KiB")]
    Kibibyte,
    /// 1024² bytes.
    #[php(value = "MiB")]
    Mebibyte,
    /// 1024³ bytes.
    #[php(value = "GiB")]
    Gibibyte,
    /// 1024⁴ bytes.
    #[php(value = "TiB")]
    Tebibyte,
    /// 1024⁵ bytes.
    #[php(value = "PiB")]
    Pebibyte,
    /// 1024⁶ bytes.
    #[php(value = "EiB")]
    Exbibyte,
}

impl Unit {
    /// Every case, in the order they are declared.
    const ALL: [Self; 13] = [
        Self::Byte,
        Self::Kilobyte,
        Self::Megabyte,
        Self::Gigabyte,
        Self::Terabyte,
        Self::Petabyte,
        Self::Exabyte,
        Self::Kibibyte,
        Self::Mebibyte,
        Self::Gibibyte,
        Self::Tebibyte,
        Self::Pebibyte,
        Self::Exbibyte,
    ];

    /// The crate's unit this case is.
    pub(crate) const fn read(self) -> units::Unit {
        match self {
            Self::Byte => units::Unit::Byte,
            Self::Kilobyte => units::Unit::Kilobyte,
            Self::Megabyte => units::Unit::Megabyte,
            Self::Gigabyte => units::Unit::Gigabyte,
            Self::Terabyte => units::Unit::Terabyte,
            Self::Petabyte => units::Unit::Petabyte,
            Self::Exabyte => units::Unit::Exabyte,
            Self::Kibibyte => units::Unit::Kibibyte,
            Self::Mebibyte => units::Unit::Mebibyte,
            Self::Gibibyte => units::Unit::Gibibyte,
            Self::Tebibyte => units::Unit::Tebibyte,
            Self::Pebibyte => units::Unit::Pebibyte,
            Self::Exbibyte => units::Unit::Exbibyte,
        }
    }

    /// The case the crate's unit is.
    pub(crate) const fn of(unit: units::Unit) -> Self {
        match unit {
            units::Unit::Byte => Self::Byte,
            units::Unit::Kilobyte => Self::Kilobyte,
            units::Unit::Megabyte => Self::Megabyte,
            units::Unit::Gigabyte => Self::Gigabyte,
            units::Unit::Terabyte => Self::Terabyte,
            units::Unit::Petabyte => Self::Petabyte,
            units::Unit::Exabyte => Self::Exabyte,
            units::Unit::Kibibyte => Self::Kibibyte,
            units::Unit::Mebibyte => Self::Mebibyte,
            units::Unit::Gibibyte => Self::Gibibyte,
            units::Unit::Tebibyte => Self::Tebibyte,
            units::Unit::Pebibyte => Self::Pebibyte,
            units::Unit::Exbibyte => Self::Exbibyte,
        }
    }

    /// The case whose symbol is `symbol`, as the crate names the one a
    /// slip of a unit meant.
    pub(crate) fn named(symbol: &str) -> Option<Self> {
        enumeration::case_of(&Self::ALL, Self::symbol, &symbol)
    }

    /// Its symbol, the crate's name for it.
    const fn symbol(self) -> &'static str {
        self.read().name()
    }
}

/// What a bare letter, `K`, `M`, `G`, `T`, `P` or `E` in either case,
/// means where a size is written with one, by the name it has in every
/// language. A download client writes `10G` for 1024³ bytes and a disk
/// tool for 1000³, and nothing in the letter says which.
#[php_enum]
#[php(name = "Lunarlight\\Units\\Bare")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bare {
    /// A bare letter is refused as ambiguous.
    #[php(value = "refused")]
    Refused,
    /// A bare letter is the decimal unit: `G` is `GB`.
    #[php(value = "decimal")]
    Decimal,
    /// A bare letter is the binary unit: `G` is `GiB`.
    #[php(value = "binary")]
    Binary,
}

impl Bare {
    /// The crate's meaning this case is.
    const fn read(self) -> units::Bare {
        match self {
            Self::Refused => units::Bare::Refused,
            Self::Decimal => units::Bare::Decimal,
            Self::Binary => units::Bare::Binary,
        }
    }
}

/// Sizes in bytes, read and written as the crate reads and writes them:
/// each unit has one size and one symbol, so a figure means one count
/// whoever reads it. Every step is in whole numbers, so a size is rounded
/// the same in every language.
#[php_class]
#[php(name = "Lunarlight\\Units\\Size")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Size;

#[php_impl]
impl Size {
    /// The most bytes a size is written in, held to before it is read.
    const MOST_TEXT_BYTES: i64 = 64;
    /// The most digits after the point, once the zeros at their end are
    /// left off: an exbibyte is 1024⁶ bytes, so 18 places tell every byte
    /// of it apart.
    const MOST_FRACTION_DIGITS: i64 = 18;
    /// The most bytes a size is: the most a signed count of 64 bits holds,
    /// which is PHP's integer.
    const MOST_BYTES: i64 = i64::MAX;

    /// `bytes` in the largest unit of `system` it fills, to `places` places
    /// (one where none is given), rounded to the nearest, a half up:
    /// `1.5 GB`, `1.4 GiB`, `512 B`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below zero.
    pub fn write(
        bytes: i64,
        system: System,
        places: Option<&Places>,
    ) -> Result<String, PhpException> {
        let places = places.map_or(units::Places::ONE, |places| places.0);
        Ok(units::write(count(bytes, BYTES)?, system.read(), places))
    }

    /// The count of bytes `text` writes, to the nearest byte: a number and
    /// a unit's symbol, `1.5 GB`, `512 KiB` or `4096`. A spelling that
    /// could mean another size is refused, `KB`, `kb`, `Mb`, `kib`, and a
    /// bare `G` unless `bare` (`Bare::Refused` where none is given) says
    /// what the program it was read from means by one.
    ///
    /// # Errors
    ///
    /// A `UnitsError` that says why the text is no size.
    #[php(sensitive(text))]
    pub fn read(text: BinarySlice<u8>, bare: Option<Bare>) -> Result<i64, PhpException> {
        let bare = bare.map_or(units::Bare::Refused, Bare::read);
        let bytes = units::read(&String::from_utf8_lossy(text.into()), bare);
        whole(bytes.map_err(UnitsError::thrown)?)
    }
}

/// What a size PHP hands over counts, as a refusal of one below zero names
/// it.
const BYTES: &str = "a size in bytes";

/// How many places after the point a size is written with, from 0 to
/// `MOST`. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Units\\Places")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Places(units::Places);

/// One place: what `one()` answers, and what the object holds that PHP
/// makes before it refuses `new`.
impl Default for Places {
    fn default() -> Self {
        Self::one()
    }
}

#[php_impl]
impl Places {
    /// The most places: each decimal unit is a thousand of the one below
    /// it, so a fourth place says what the next unit down says better.
    const MOST: i64 = 3;

    /// One place: enough to tell 1.4 GB from 1.5 GB.
    pub fn one() -> Self {
        Self(units::Places::ONE)
    }

    /// `places` places, or `null` where it is not from 0 to `MOST`.
    pub fn of(places: i64) -> Option<Self> {
        u8::try_from(places)
            .ok()
            .and_then(units::Places::new)
            .map(Self)
    }

    /// How many places.
    #[php(getter)]
    pub fn get_count(&self) -> i64 {
        i64::from(self.0.get())
    }
}

/// A count of bytes rounded into the unit it is written in: the number and
/// the unit. Written as a text it is `1.5 GB`; a caller that writes a
/// number the way a language does takes its whole number, its fraction
/// and its unit and writes them itself. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Units\\Written")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Written {
    rounded: units::Written,
    whole: i64,
    fraction: i64,
}

/// No bytes: what an object PHP makes with no constructor holds, which PHP
/// never makes of a final class of an extension.
impl Default for Written {
    fn default() -> Self {
        Self {
            rounded: units::Written::of(0, units::System::Decimal, units::Places::ONE),
            whole: 0,
            fraction: 0,
        }
    }
}

#[php_impl]
impl Written {
    /// `bytes` in the largest unit of `system` it fills at least one of,
    /// rounded to `places` places (one where none is given), a half up.
    /// Bytes are written whole, and a number that rounds up to a whole next
    /// unit is written in that unit: 999,999 bytes are `1.0 MB`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below zero.
    pub fn of(bytes: i64, system: System, places: Option<&Places>) -> Result<Self, PhpException> {
        let places = places.map_or(units::Places::ONE, |places| places.0);
        let rounded = units::Written::of(count(bytes, BYTES)?, system.read(), places);
        Ok(Self {
            rounded,
            whole: whole(rounded.whole())?,
            fraction: whole(rounded.fraction())?,
        })
    }

    /// The unit it is written in.
    #[php(getter)]
    pub fn get_unit(&self) -> Unit {
        Unit::of(self.rounded.unit())
    }

    /// How many places it is written with: none for bytes, and as many as
    /// asked for otherwise.
    #[php(getter)]
    pub fn get_places(&self) -> i64 {
        i64::from(self.rounded.places())
    }

    /// The number before the point.
    #[php(getter)]
    pub fn get_whole(&self) -> i64 {
        self.whole
    }

    /// The places after the point, as one number: 5 for `1.5 GB`, and 50
    /// for `1.050 GB`.
    #[php(getter)]
    pub fn get_fraction(&self) -> i64 {
        self.fraction
    }

    /// The number with a point and its places, a space and the unit's
    /// symbol: `1.5 GB`.
    pub fn __to_string(&self) -> String {
        self.rounded.to_string()
    }
}
