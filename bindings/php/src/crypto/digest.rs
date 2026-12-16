//! `Lunarlight\Crypto\Hash`, `Framing`, `Parts`, `Digest` and `Bucket`: a
//! hash by its name, and one SHA-256 of a named tag and its framed parts,
//! read as a bucket with no modulo bias.

use std::num::NonZeroU32;

use ext_php_rs::args::Arg;
use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::builders::FunctionBuilder;
use ext_php_rs::flags::{ClassFlags, DataType};
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendClassObject, Zval};
use ext_php_rs::zend::ExecuteData;
use lunarlight_crypto::DIGEST_LENGTH;

use crate::number::whole;
use crate::thrown::made_by_factories;
use crate::{cases, failure};

/// A hash of FIPS 180-4, by the name FIPS 180-4 and Web Crypto give it,
/// which `Hash::tryFrom()` finds in that case alone. SHA-1 is among them
/// for the formats that name it where nobody chooses what is hashed; a
/// digest of what an attacker may choose is taken with SHA-256 or longer.
/// Each case answers its `length()` and the `digest()` of bytes by it.
#[php_enum]
#[php(name = "Lunarlight\\Crypto\\Hash")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hash {
    /// SHA-1, of 20 bytes.
    #[php(value = "SHA-1")]
    Sha1,
    /// SHA-256, of 32 bytes.
    #[php(value = "SHA-256")]
    Sha256,
    /// SHA-384, of 48 bytes.
    #[php(value = "SHA-384")]
    Sha384,
    /// SHA-512, of 64 bytes.
    #[php(value = "SHA-512")]
    Sha512,
}

impl Hash {
    /// The crate's hash this case is.
    pub(crate) const fn read(self) -> lunarlight_crypto::Hash {
        match self {
            Self::Sha1 => lunarlight_crypto::Hash::Sha1,
            Self::Sha256 => lunarlight_crypto::Hash::Sha256,
            Self::Sha384 => lunarlight_crypto::Hash::Sha384,
            Self::Sha512 => lunarlight_crypto::Hash::Sha512,
        }
    }
}

/// The parameter `bytes` of `Hash::digest()`: what is hashed, which may be
/// a key or a password, so no trace shows it.
fn hashed() -> Arg<'static> {
    Arg::new("bytes", DataType::String).sensitive()
}

/// Registers `Hash`, whose cases answer their length and their digest.
///
/// # Errors
///
/// Where PHP refuses it, which it does only for a name in use.
pub(super) fn startup() -> ext_php_rs::error::Result<()> {
    cases::register::<Hash>(vec![
        FunctionBuilder::new("length", length).returns(DataType::Long, false, false),
        FunctionBuilder::new("digest", digest)
            .arg(hashed())
            .returns(DataType::String, false, false),
    ])
}

/// `Hash::length()`: how many bytes the case's digest is.
extern "C" fn length(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        if call.parser().parse().is_err() {
            return;
        }
        let length = cases::this::<Hash>(call).map(|hash| whole(hash.read().length()));
        cases::answer(answered, length);
    });
}

/// `Hash::digest()`: the digest of `bytes` by the case, as many bytes as
/// its `length()`.
extern "C" fn digest(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        let hash = cases::this::<Hash>(call);
        let mut bytes = hashed();
        if call.parser().arg(&mut bytes).parse().is_err() {
            return;
        }
        let digest = hash.and_then(|hash| {
            let given = cases::given::<BinarySlice<u8>>(&mut bytes, "bytes")?;
            Ok(Binary::from(hash.read().digest(given.into())))
        });
        cases::answer(answered, digest);
    });
}

/// How each part of a digest is framed, so that no two lists of parts are
/// the same bytes: as a netstring, or after its length in eight bytes in
/// either order. A digest that is kept cannot change, so the framing is
/// the caller's to name.
#[php_enum]
#[php(name = "Lunarlight\\Crypto\\Framing")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Framing {
    /// The length in decimal with no leading zero, `:`, the bytes and `,`.
    #[php(value = "netstring")]
    Netstring,
    /// The length as an unsigned 64-bit integer, least significant byte
    /// first, then the bytes.
    #[php(value = "little_endian")]
    LittleEndian,
    /// The length as an unsigned 64-bit integer, most significant byte
    /// first, then the bytes.
    #[php(value = "big_endian")]
    BigEndian,
}

impl Framing {
    /// The crate's framing this case is.
    const fn read(self) -> lunarlight_crypto::Framing {
        match self {
            Self::Netstring => lunarlight_crypto::Framing::Netstring,
            Self::LittleEndian => lunarlight_crypto::Framing::LittleEndian,
            Self::BigEndian => lunarlight_crypto::Framing::BigEndian,
        }
    }
}

/// One SHA-256 of a domain tag and a list of parts, each framed as its
/// `Framing` says, written to as each part is added. A part may be
/// someone's address or another's identifier, so it is a
/// `SensitiveParameter`, and nothing of the parts is shown: only the
/// framing is.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Parts")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Parts {
    framing: Framing,
    parts: lunarlight_crypto::Parts,
}

#[php_impl]
impl Parts {
    /// A digest under `tag`, which names what is digested and the version
    /// of how, such as `app/fingerprint/1`, and is framed as the first
    /// part.
    pub fn __construct(framing: Framing, tag: &str) -> Self {
        Self {
            framing,
            parts: lunarlight_crypto::Parts::new(framing.read(), tag),
        }
    }

    /// A digest of the parts alone, under no tag: only for a program that
    /// keeps digests it took before it named a tag. Nothing tells such a
    /// digest from another kind's of the same parts, so a new use names a
    /// tag.
    pub fn untagged(framing: Framing) -> Self {
        Self {
            framing,
            parts: lunarlight_crypto::Parts::untagged(framing.read()),
        }
    }

    /// How each part is framed.
    #[php(getter)]
    pub fn get_framing(&self) -> Framing {
        self.framing
    }

    /// Adds `part`, its bytes as they are, after those before it, and
    /// answers the same parts, so calls chain.
    ///
    /// # Errors
    ///
    /// An `Error` where the parts are in use by a call of their own, which
    /// none makes.
    #[php(sensitive(part))]
    pub fn part<'a>(
        self_: &'a ZendClassObject<Parts>,
        part: BinarySlice<u8>,
    ) -> PhpResult<&'a ZendClassObject<Parts>> {
        self_.try_borrow_mut()?.parts.push(<&[u8]>::from(part));
        Ok(self_)
    }

    /// The SHA-256 of the tag and the parts added so far, as they were
    /// framed. More parts may be added after it.
    pub fn digest(&self) -> Digest {
        Digest(self.parts.clone().digest())
    }
}

/// A SHA-256, of a tag and its parts as `Parts` framed them or of bytes as
/// they are, written as hex whole or half, and read as a bucket with no
/// modulo bias. Only `Digest::of()`, `Digest::fromBytes()` and
/// `Parts::digest()` make one.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Digest")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Digest(lunarlight_crypto::Digest);

/// The digest of 32 zero bytes, which PHP never makes of a final class of
/// an extension with no constructor.
impl Default for Digest {
    fn default() -> Self {
        Self(lunarlight_crypto::Digest::from_bytes([0; DIGEST_LENGTH]))
    }
}

#[php_impl]
impl Digest {
    /// How many bytes a digest is.
    const LENGTH: usize = DIGEST_LENGTH;

    /// The SHA-256 of `bytes` as they are, with no tag and no framing: the
    /// digest of one whole text or file, such as a body a header carries
    /// the digest of.
    #[php(sensitive(bytes))]
    pub fn of(bytes: BinarySlice<u8>) -> Self {
        Self(lunarlight_crypto::Digest::of(<&[u8]>::from(bytes)))
    }

    /// The digest whose 32 bytes are `bytes`, such as one kept as bytes.
    ///
    /// # Errors
    ///
    /// A `ValueError` where they are not 32 bytes.
    pub fn from_bytes(bytes: BinarySlice<u8>) -> PhpResult<Self> {
        let bytes = <&[u8]>::from(bytes);
        let length = bytes.len();
        let held = <[u8; DIGEST_LENGTH]>::try_from(bytes).map_err(|_| {
            failure::value_error(format!("a digest is {DIGEST_LENGTH} bytes, not {length}"))
        })?;
        Ok(Self(lunarlight_crypto::Digest::from_bytes(held)))
    }

    /// The digest's 32 bytes.
    pub fn bytes(&self) -> Binary<u8> {
        Binary::from(self.0.as_bytes().to_vec())
    }

    /// The digest as 64 lower-case hexadecimal digits.
    pub fn hex(&self) -> String {
        self.0.hex()
    }

    /// Its first 16 bytes as 32 lower-case hexadecimal digits, the first
    /// half of `hex()`.
    pub fn half_hex(&self) -> String {
        self.0.half_hex()
    }

    /// The digest read as a number from 0 to `count` - 1 with no bias: its
    /// eight 32-bit words, most significant byte first, and the first below
    /// the largest multiple of `count` within 2^32, by its remainder; where
    /// none is, the words of the SHA-256 of its bytes, and so on.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `count` is not from 1 to 4,294,967,295.
    pub fn bucket(&self, count: i64) -> PhpResult<i64> {
        Ok(i64::from(self.0.bucket(buckets(count)?)))
    }

    /// The digest as 64 lower-case hexadecimal digits, as `hex()`.
    pub fn __to_string(&self) -> String {
        self.0.hex()
    }
}

/// A subject's stable bucket in an experiment, and whether a percentage
/// rollout reaches it: the same for the same names every time, in every
/// language, each read from a digest of `Parts` framed big-endian under a
/// tag of its own, so a rollout and an experiment that share a name are
/// independent.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Bucket")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Bucket;

#[php_impl]
impl Bucket {
    /// The bucket of `subject` in `experiment`, from 0 to `count` - 1, each
    /// as likely as every other. Variants of different weights are buckets
    /// of their total weight, each variant the run of buckets its weight
    /// is. The subject is someone's, so no trace shows it.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `count` is not from 1 to 4,294,967,295.
    #[php(sensitive(subject))]
    pub fn of(experiment: &str, subject: &str, count: i64) -> PhpResult<i64> {
        Ok(i64::from(lunarlight_crypto::bucket(
            experiment,
            subject,
            buckets(count)?,
        )))
    }

    /// Whether `subject` is among the `percent` of subjects the rollout
    /// `name` reaches: none at 0, every one at 100 and above. A subject that
    /// is in at one share is in at every share above it.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `percent` is below zero.
    #[php(sensitive(subject))]
    pub fn rollout(name: &str, subject: &str, percent: i64) -> PhpResult<bool> {
        if percent < 0 {
            return Err(failure::value_error(format!(
                "a share is a whole percent from 0, not {percent}"
            )));
        }
        // Every share from 100 up reaches every subject, so one past what
        // the crate counts in is the most it counts.
        let percent = u8::try_from(percent).unwrap_or(u8::MAX);
        Ok(lunarlight_crypto::rollout(name, subject, percent))
    }
}

/// `count`, a number of buckets PHP gave, as the crate counts them.
///
/// # Errors
///
/// A `ValueError` where it is not from 1 to 4,294,967,295.
fn buckets(count: i64) -> PhpResult<NonZeroU32> {
    u32::try_from(count)
        .ok()
        .and_then(NonZeroU32::new)
        .ok_or_else(|| {
            failure::value_error(format!(
                "a count of buckets is from 1 to 4294967295, not {count}"
            ))
        })
}
