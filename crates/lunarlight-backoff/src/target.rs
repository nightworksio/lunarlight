//! What a failure was about, kept as a number.

/// What a failure was about, such as the site a request asked a service
/// about, kept as the 32-bit FNV-1a hash of its UTF-8.
///
/// One site that makes a service fail says something about that site, not
/// about the service, so a [`Breaker`](crate::Breaker) counts a failure
/// about the target it counted last once. A breaker is kept in a store,
/// often one that other processes read too, so it holds the hash and not
/// the text: it is the same size for every target, and it never holds a
/// host, an address or anything else the caller named. Two targets that
/// hash alike are taken as one, and one failure in about four billion
/// pairs goes uncounted.
///
/// The hash is the same in every language:
///
/// ```text
/// hash = 2,166,136,261
/// for each byte of the UTF-8: hash = (hash XOR byte) × 16,777,619, kept to 32 bits
/// ```
///
/// ```
/// use lunarlight_backoff::Target;
///
/// assert_eq!(Target::of("").get(), 2_166_136_261);
/// assert_eq!(Target::of("a").get(), 0xe40c_292c);
/// assert_eq!(Target::of("example.com"), Target::of("example.com"));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Target(u32);

/// Where FNV-1a starts, its offset basis for 32 bits.
const OFFSET: u32 = 0x811c_9dc5;

/// What FNV-1a multiplies by, its prime for 32 bits.
const PRIME: u32 = 0x0100_0193;

impl Target {
    /// The target `name` stands for.
    #[must_use]
    pub fn of(name: &str) -> Self {
        Self(name.bytes().fold(OFFSET, |hash, byte| {
            (hash ^ u32::from(byte)).wrapping_mul(PRIME)
        }))
    }

    /// The target whose hash is `hash`, as a breaker kept elsewhere holds
    /// it.
    #[must_use]
    pub const fn hashed(hash: u32) -> Self {
        Self(hash)
    }

    /// Its hash.
    #[must_use]
    pub const fn get(self) -> u32 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_target_is_its_fnv_1a_hash() {
        // The published values of FNV-1a over 32 bits, and a character of two bytes.
        assert_eq!(Target::of("").get(), 0x811c_9dc5);
        assert_eq!(Target::of("a").get(), 0xe40c_292c);
        assert_eq!(Target::of("foobar").get(), 0xbf9c_f968);
        assert_eq!(Target::of("é").get(), 0x1e9d_e8c1);
        assert_ne!(Target::of("example.com"), Target::of("example.org"));
        assert_eq!(Target::hashed(7), Target(7));
    }
}
