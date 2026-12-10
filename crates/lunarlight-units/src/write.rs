//! A count of bytes written in the largest unit it fills.

use std::fmt;

use crate::{System, Unit};

/// The most places after the point a size is written with. Each decimal
/// unit is a thousand of the one below it, so a fourth place says what the
/// next unit down says better; a binary one is near enough the same.
pub const MOST_PLACES: u8 = 3;

/// How many places after the point a size is written with, from 0 to
/// [`MOST_PLACES`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Places(u8);

impl Places {
    /// One place: enough to tell 1.4 GB from 1.5 GB, and a size whose point
    /// is how much room there is reads no better to the byte.
    pub const ONE: Self = Self(1);

    /// `places` places, where that is at most [`MOST_PLACES`].
    #[must_use]
    pub const fn new(places: u8) -> Option<Self> {
        if places <= MOST_PLACES {
            Some(Self(places))
        } else {
            None
        }
    }

    /// How many places.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl Default for Places {
    fn default() -> Self {
        Self::ONE
    }
}

/// A count of bytes rounded into the unit it is written in: the number, in
/// hundredths or whatever its places make it, and the unit.
///
/// [`Display`](fmt::Display) writes it as `1.5 GB`: the number with a point,
/// never a comma, and as many places as asked for, a zero kept, then a
/// space and the unit's symbol. A caller that writes a number the way a
/// language does takes [`whole`](Self::whole), [`fraction`](Self::fraction)
/// and [`unit`](Self::unit) and writes them itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Written {
    scaled: u64,
    places: u8,
    unit: Unit,
}

impl Written {
    /// `bytes` in the largest unit of `system` it fills at least one of,
    /// rounded to `places` places, the nearest of two equally near being
    /// the larger.
    ///
    /// Bytes are written whole, with no places: `512 B`. Where the number
    /// rounds up to a whole next unit, it is written in that unit, so
    /// 999,999 bytes are `1.0 MB` and never `1000.0 kB`; the exa units have
    /// none above them, and the most bytes of 64 bits are `16.0 EiB`.
    ///
    /// Every step is in whole numbers, so no language's floating point can
    /// round a size another way: a size exactly between two that can be
    /// written, such as 1,050,000 bytes to one place, is the larger,
    /// `1.1 MB`, as `Intl.NumberFormat` and PHP's `round` round a half by
    /// default and a person rounds one.
    #[must_use]
    pub fn of(bytes: u64, system: System, places: Places) -> Self {
        let units = system.units();
        let mut at = units
            .iter()
            .rposition(|unit| unit.bytes() <= bytes)
            .unwrap_or_default();
        loop {
            let unit = units.get(at).copied().unwrap_or(Unit::Byte);
            let places = if unit == Unit::Byte { 0 } else { places.get() };
            let scale = 10_u64.pow(u32::from(places));
            let scaled = rounded(bytes, scale, unit.bytes());
            let next = at.saturating_add(1);
            // A number below `step` of a unit rounds at most to `step` of
            // it, which is one of the next unit, and is written as that.
            if next < units.len() && scaled >= system.step().saturating_mul(scale) {
                at = next;
                continue;
            }
            return Self {
                scaled,
                places,
                unit,
            };
        }
    }

    /// The unit it is written in.
    #[must_use]
    pub const fn unit(&self) -> Unit {
        self.unit
    }

    /// How many places it is written with: none for bytes, and as many as
    /// asked for in any other unit.
    #[must_use]
    pub const fn places(&self) -> u8 {
        self.places
    }

    /// The number before the point.
    #[must_use]
    pub fn whole(&self) -> u64 {
        self.scaled.checked_div(self.scale()).unwrap_or(self.scaled)
    }

    /// The places after the point, as one number: `5` for `1.5 GB`, and
    /// `50` for `1.050 GB`, whose places are three.
    #[must_use]
    pub fn fraction(&self) -> u64 {
        self.scaled.checked_rem(self.scale()).unwrap_or_default()
    }

    fn scale(&self) -> u64 {
        10_u64.pow(u32::from(self.places))
    }
}

impl fmt::Display for Written {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.whole())?;
        if self.places > 0 {
            write!(
                f,
                ".{:0width$}",
                self.fraction(),
                width = usize::from(self.places)
            )?;
        }
        write!(f, " {}", self.unit.name())
    }
}

/// `bytes` written in the largest unit of `system` it fills, to `places`
/// places, as [`Written::of`] rounds it: `1.5 GB`, `1.4 GiB`, `512 B`.
#[must_use]
pub fn write(bytes: u64, system: System, places: Places) -> String {
    Written::of(bytes, system, places).to_string()
}

/// `bytes × scale ÷ unit`, rounded to the nearest whole number, a half up.
///
/// Worked in 128 bits, where no product of a count of 64 bits and a scale
/// of at most a thousand overflows; and the quotient is at most `bytes ×
/// scale` over a unit no smaller than the largest that `bytes` fills, which
/// is less than a thousand and twenty-four of it, so it fits 64 bits again.
fn rounded(bytes: u64, scale: u64, unit: u64) -> u64 {
    let twice = u128::from(bytes)
        .saturating_mul(u128::from(scale))
        .saturating_mul(2)
        .saturating_add(u128::from(unit));
    let quotient = twice
        .checked_div(u128::from(unit).saturating_mul(2))
        .unwrap_or_default();
    u64::try_from(quotient).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests;
