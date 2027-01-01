//! The units a size is written in, each by its own symbol.

/// Which units a size is written in: thousands, as SI counts them, or
/// 1024s, as IEC 80000-13 counts them.
///
/// The two are kept apart by name. A writer that divides by 1024 and still
/// writes `GB` shows 1.5 GB as 1.4 GB, and a reader that takes `GB` as
/// 1024³ reads a disk's label 7% larger than the disk; each unit here has
/// one size and one symbol, so a figure means one count whoever reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum System {
    /// `kB`, `MB`, `GB`, … in steps of 1000: what a disk, a network and a
    /// price list quote.
    Decimal,
    /// `KiB`, `MiB`, `GiB`, … in steps of 1024: what memory and a file
    /// system's blocks are counted in.
    Binary,
}

impl System {
    /// Both, decimal first.
    pub const ALL: [Self; 2] = [Self::Decimal, Self::Binary];

    /// Its name, as a vector writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Decimal => "decimal",
            Self::Binary => "binary",
        }
    }

    /// How many of one unit make the next: 1000 or 1024.
    #[must_use]
    pub const fn step(self) -> u64 {
        match self {
            Self::Decimal => 1000,
            Self::Binary => 1024,
        }
    }

    /// Its units, smallest first, starting with the byte, which both share.
    #[must_use]
    pub const fn units(self) -> [Unit; 7] {
        match self {
            Self::Decimal => [
                Unit::Byte,
                Unit::Kilobyte,
                Unit::Megabyte,
                Unit::Gigabyte,
                Unit::Terabyte,
                Unit::Petabyte,
                Unit::Exabyte,
            ],
            Self::Binary => [
                Unit::Byte,
                Unit::Kibibyte,
                Unit::Mebibyte,
                Unit::Gibibyte,
                Unit::Tebibyte,
                Unit::Pebibyte,
                Unit::Exbibyte,
            ],
        }
    }
}

lunarlight_named::named!(System);

/// A unit of bytes, with one size and one symbol.
///
/// The exa units are the largest a count of 64 bits reaches; a zetta or a
/// yotta of anything is more than any size here holds, so neither is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Unit {
    /// `B`, one byte.
    Byte,
    /// `kB`, 1000 bytes. Its `k` is small, as SI writes it.
    Kilobyte,
    /// `MB`, 1000² bytes.
    Megabyte,
    /// `GB`, 1000³ bytes.
    Gigabyte,
    /// `TB`, 1000⁴ bytes.
    Terabyte,
    /// `PB`, 1000⁵ bytes.
    Petabyte,
    /// `EB`, 1000⁶ bytes.
    Exabyte,
    /// `KiB`, 1024 bytes. Its `K` is a capital, as IEC writes it.
    Kibibyte,
    /// `MiB`, 1024² bytes.
    Mebibyte,
    /// `GiB`, 1024³ bytes.
    Gibibyte,
    /// `TiB`, 1024⁴ bytes.
    Tebibyte,
    /// `PiB`, 1024⁵ bytes.
    Pebibyte,
    /// `EiB`, 1024⁶ bytes.
    Exbibyte,
}

impl Unit {
    /// Every unit: the byte, then the decimal ones and the binary ones,
    /// each smallest first.
    pub const ALL: [Self; 13] = [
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

    /// Its symbol, the one spelling it is written and read in.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Byte => "B",
            Self::Kilobyte => "kB",
            Self::Megabyte => "MB",
            Self::Gigabyte => "GB",
            Self::Terabyte => "TB",
            Self::Petabyte => "PB",
            Self::Exabyte => "EB",
            Self::Kibibyte => "KiB",
            Self::Mebibyte => "MiB",
            Self::Gibibyte => "GiB",
            Self::Tebibyte => "TiB",
            Self::Pebibyte => "PiB",
            Self::Exbibyte => "EiB",
        }
    }

    /// How many bytes one of it is.
    #[must_use]
    pub const fn bytes(self) -> u64 {
        match self {
            Self::Byte => 1,
            Self::Kilobyte => 1_000,
            Self::Megabyte => 1_000_000,
            Self::Gigabyte => 1_000_000_000,
            Self::Terabyte => 1_000_000_000_000,
            Self::Petabyte => 1_000_000_000_000_000,
            Self::Exabyte => 1_000_000_000_000_000_000,
            Self::Kibibyte => 1 << 10,
            Self::Mebibyte => 1 << 20,
            Self::Gibibyte => 1 << 30,
            Self::Tebibyte => 1 << 40,
            Self::Pebibyte => 1 << 50,
            Self::Exbibyte => 1 << 60,
        }
    }
}

lunarlight_named::named!(Unit);

#[cfg(test)]
mod tests;
