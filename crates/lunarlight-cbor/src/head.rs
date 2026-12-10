//! The head every CBOR item begins with: its major type and its number.

use crate::error::{Error, Reason};

/// The head of one item: its major type, the additional information it
/// was written with, the number that follows, and where the head ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Head {
    /// The major type, 0 to 7.
    pub(crate) major: u8,
    /// The additional information, 0 to 27.
    pub(crate) info: u8,
    /// The number the head carries: a value, a length or a count.
    pub(crate) argument: u64,
    /// The byte after the head.
    pub(crate) end: usize,
}

impl Head {
    /// The head that begins at the byte `at` of `bytes`.
    ///
    /// # Errors
    ///
    /// [`Reason::Truncated`] where the bytes end before the head does,
    /// [`Reason::Reserved`] for an additional information of 28 to 30, and
    /// [`Reason::Indefinite`] for 31, each at `at`.
    pub(crate) fn read(bytes: &[u8], at: usize) -> Result<Self, Error> {
        let truncated = Error::at(Reason::Truncated, at);
        let (&first, rest) = bytes
            .get(at..)
            .and_then(<[u8]>::split_first)
            .ok_or(truncated)?;
        let info = first & 0x1f;
        let (argument, size) = match info {
            0..=23 => Some((u64::from(info), 0)),
            24 => rest.first_chunk::<1>().map(|&[byte]| (u64::from(byte), 1)),
            25 => rest
                .first_chunk::<2>()
                .map(|&number| (u64::from(u16::from_be_bytes(number)), 2)),
            26 => rest
                .first_chunk::<4>()
                .map(|&number| (u64::from(u32::from_be_bytes(number)), 4)),
            27 => rest
                .first_chunk::<8>()
                .map(|&number| (u64::from_be_bytes(number), 8)),
            28..=30 => return Err(Error::at(Reason::Reserved, at)),
            _ => return Err(Error::at(Reason::Indefinite, at)),
        }
        .ok_or(truncated)?;
        Ok(Self {
            major: first >> 5,
            info,
            argument,
            // The head lies within the bytes, which no slice holds more
            // of than a usize counts, so this never saturates.
            end: at.saturating_add(1).saturating_add(size),
        })
    }

    /// Whether the head is one this reader reads, the item it begins at
    /// the byte `at`.
    ///
    /// # Errors
    ///
    /// For major type 7, [`Reason::Float`] for a floating-point number and
    /// [`Reason::Simple`] for any simple value but `false`, `true` and
    /// `null`; for the others, [`Reason::NotMinimal`] where the number
    /// takes more bytes than it needs, and then [`Reason::Tag`] for a tag.
    pub(crate) const fn check(self, at: usize) -> Result<(), Error> {
        if self.major == 7 {
            return match self.info {
                20..=22 => Ok(()),
                25..=27 => Err(Error::at(Reason::Float, at)),
                _ => Err(Error::at(Reason::Simple, at)),
            };
        }
        // Each width of number holds the ones the narrower cannot.
        let minimal = match self.info {
            0..=23 => true,
            24 => self.argument >= 24,
            25 => self.argument > 0xff,
            26 => self.argument > 0xffff,
            _ => self.argument > 0xffff_ffff,
        };
        if !minimal {
            return Err(Error::at(Reason::NotMinimal, at));
        }
        if self.major == 6 {
            return Err(Error::at(Reason::Tag, at));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
