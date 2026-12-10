//! A stable bucket for a subject in an experiment, and a percentage
//! rollout, the same in every language and with no modulo bias.
//!
//! An experiment shows each subject, such as a user or an account, one of
//! its variants, and the same one every time it is asked, on the server
//! and at the edge alike, without keeping a record of who saw what. So the
//! bucket is worked out from what is asked: the digest of the experiment's
//! name and the subject, framed as [`Parts`] frames them, read as a number
//! in `0..count`.
//!
//! The remainder of the digest's first word by `count` would favour the
//! low buckets wherever `count` does not divide 2^32, by up to one part in
//! 2^32 / `count`, which is a whole bucket's worth for a count near 2^31.
//! So the digest is read as eight 32-bit words, each most significant byte
//! first, and the first word below the largest multiple of `count` that
//! is at most 2^32 is taken: below that multiple, every bucket has as many
//! words as every other. The bucket is that word's remainder by `count`.
//! Where all eight are past it, the next eight are the words of the
//! SHA-256 of the digest's 32 bytes, and so on: each word is taken with a
//! chance above one half, so eight in a row are passed over less than once
//! in 256 digests, and the loop ends.
//!
//! A count of `1` is the one bucket `0`, and a power of two passes over no
//! word. Variants of different weights are buckets of their total weight,
//! each variant the run of buckets its weight is; raising a weight then
//! moves only the subjects at the edge of the runs it shifts.
//!
//! [`bucket`] takes its digest under the tag `lunarlight-crypto/bucket/1`
//! and [`rollout`] under `lunarlight-crypto/rollout/1`, both framed
//! [`BigEndian`](Framing::BigEndian), so that a rollout and an experiment
//! that share a name are independent of each other.

use std::num::NonZeroU32;

use sha2::{Digest as _, Sha256};

use crate::parts::{DIGEST_LENGTH, Digest, Framing, Parts};

/// What [`bucket`]'s digest is taken under.
const BUCKET_TAG: &str = "lunarlight-crypto/bucket/1";

/// What [`rollout`]'s digest is taken under.
const ROLLOUT_TAG: &str = "lunarlight-crypto/rollout/1";

/// The buckets a rollout's subjects are spread over: one for each percent.
const PERCENTS: NonZeroU32 = NonZeroU32::MIN.saturating_add(99);

/// The bucket of `subject` in `experiment`, from `0` to `count - 1`: the
/// same for the same three every time, in every language, and each bucket
/// as likely as every other.
#[must_use]
pub fn bucket(experiment: &str, subject: &str, count: NonZeroU32) -> u32 {
    Parts::new(Framing::BigEndian, BUCKET_TAG)
        .part(experiment)
        .part(subject)
        .digest()
        .bucket(count)
}

/// Whether `subject` is among the `percent` of subjects a rollout named
/// `name` reaches: none at `0`, every one at `100` and above.
///
/// A subject's place in a rollout does not move as its share does, so a
/// subject that is in at one share is in at every share above it, and
/// raising the share only adds subjects.
#[must_use]
pub fn rollout(name: &str, subject: &str, percent: u8) -> bool {
    let place = Parts::new(Framing::BigEndian, ROLLOUT_TAG)
        .part(name)
        .part(subject)
        .digest()
        .bucket(PERCENTS);
    place < u32::from(percent)
}

impl Digest {
    /// The digest read as a number from `0` to `count - 1` with no bias, as
    /// the `bucket` module says: the first of its 32-bit words below the
    /// largest multiple of `count` within 2^32, by its remainder, and the
    /// words of its own SHA-256 where all eight are past it.
    #[must_use]
    pub fn bucket(&self, count: NonZeroU32) -> u32 {
        let count = u64::from(count.get());
        let span = 1_u64 << 32;
        // Below `limit`, each remainder by `count` is had by as many words
        // as each other one. `count` is not zero, so neither sum can fail.
        let limit = span.saturating_sub(span.checked_rem(count).unwrap_or(0));
        let mut digest = *self.as_bytes();
        loop {
            let (words, _) = digest.as_chunks::<4>();
            let taken = words
                .iter()
                .map(|&word| u64::from(u32::from_be_bytes(word)))
                .find(|&word| word < limit);
            if let Some(word) = taken {
                let bucket = word.checked_rem(count).unwrap_or(0);
                // A remainder by a `u32` fits in one.
                return u32::try_from(bucket).unwrap_or(0);
            }
            let next: [u8; DIGEST_LENGTH] = Sha256::digest(digest).into();
            digest = next;
        }
    }
}

#[cfg(test)]
mod tests;
