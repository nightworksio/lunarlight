//! The two forms an ECDSA signature is written in, and each made from the
//! other.
//!
//! A signature is two integers, `r` and `s`. JWS and HTTP Message Signatures
//! write each at the full length of the curve, one after the other, and that
//! is the form the ports sign and verify in. X.509, TLS and the `Signature`
//! header of older HTTP signatures write the DER of an `Ecdsa-Sig-Value`
//! (RFC 3279, section 2.2.3), a `SEQUENCE` of the two as `INTEGER`s. A reader
//! of such a format converts at its own edge, through here.

use crate::algorithm::Curve;
use crate::der::{self, Reader, SEQUENCE};

impl Curve {
    /// The bytes of a signature on the curve at its fixed length: `r` and
    /// `s`, each as long as the curve.
    #[must_use]
    pub const fn signature_length(self) -> usize {
        self.length().saturating_mul(2)
    }

    /// The signature the DER `Ecdsa-Sig-Value` `der` holds, as `r` and `s`
    /// at the full length of the curve.
    ///
    /// Nothing is answered where `der` is not one `SEQUENCE` of two positive
    /// `INTEGER`s in their shortest form with nothing after them, or where
    /// either is longer than the curve: no signature on the curve is written
    /// so. Whether the two numbers are a signature at all is the verifier's
    /// to say.
    ///
    /// One spelling does not make a signature the name of what it signs.
    /// Where `r` and `s` hold, `r` and the curve's order less `s` do too, and
    /// whoever sees the first works out the second. FIPS 186-5 takes both,
    /// and so does every verifier here. Whatever remembers what it has seen
    /// goes by what was signed.
    #[must_use]
    pub fn signature_from_der(self, der: &[u8]) -> Option<Vec<u8>> {
        let length = self.length();
        let mut numbers = Reader::new(der::whole(der, SEQUENCE)?);
        let r = numbers.unsigned()?;
        let s = numbers.unsigned()?;
        numbers.end()?;
        let mut fixed = vec![0; length.saturating_mul(2)];
        let (first, second) = fixed.split_at_mut_checked(length)?;
        padded(first, r)?;
        padded(second, s)?;
        Some(fixed)
    }

    /// The signature `fixed`, which is `r` and `s` at the full length of the
    /// curve, as the DER of an `Ecdsa-Sig-Value`.
    ///
    /// Nothing is answered where `fixed` is not exactly as long as the two
    /// are on the curve.
    #[must_use]
    pub fn signature_to_der(self, fixed: &[u8]) -> Option<Vec<u8>> {
        if fixed.len() != self.signature_length() {
            return None;
        }
        let (r, s) = fixed.split_at_checked(self.length())?;
        let (r, s) = (der::integer(r), der::integer(s));
        Some(der::write(SEQUENCE, &[&r, &s]))
    }
}

/// Writes the big-endian `number` at the end of `into`, which is zeros, so
/// it reads as the same number at `into`'s length. Nothing where it is
/// longer than `into`.
fn padded(into: &mut [u8], number: &[u8]) -> Option<()> {
    let start = into.len().checked_sub(number.len())?;
    into.get_mut(start..)?.copy_from_slice(number);
    Some(())
}

#[cfg(test)]
mod tests;
