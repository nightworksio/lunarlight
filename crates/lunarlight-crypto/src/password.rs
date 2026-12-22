//! A password's hash as other programs write and read it: Argon2id in the
//! PHC string format, bcrypt in its modular crypt form, and PBKDF2-SHA512
//! in the form a Qt program's settings keep.
//!
//! A program that writes another program's configuration, or checks the
//! password a user set there, makes and checks the hash in that program's
//! form, to the byte: each form is read as its writers write it and written
//! as its readers read it. Each hash is salted with random bytes, so two
//! hashes of one password differ, and costs what its parameters say, so a
//! guess costs an attacker as much as a check costs the program.
//!
//! - Argon2id (RFC 9106), written
//!   `$argon2id$v=19$m=<KiB>,t=<passes>,p=<lanes>$<salt>$<hash>`, the salt
//!   and the hash in base64 without padding, as libsodium, PHP and the
//!   reference implementation write it. Memory is the point: a hash that
//!   costs only arithmetic is guessed on a graphics card by the billion, and
//!   one that costs megabytes a guess is bounded by memory, which does not
//!   get cheaper by the rack. [`Hashing::ARGON2ID`] is OWASP's 19 MiB, two
//!   passes and one lane. Only the `id` variant of version 19 is read; the
//!   `i` and `d` variants, version 16 and a key id or associated data are
//!   [`PasswordError::Unsupported`].
//! - bcrypt, written `$2b$<cost>$<salt><hash>` in bcrypt's own base64, as
//!   OpenBSD writes it; `$2a$` and `$2y$`, which name the same function, are
//!   read too, and `$2x$`, which names a broken one, is not. bcrypt reads at
//!   most [`MOST_BCRYPT_BYTES`] of a password and stops at a NUL, so a hash
//!   is not made of a password longer than that or holding a NUL, rather
//!   than of a part of it the caller did not choose; a password is checked
//!   as every implementation checks it, on its first 72 bytes.
//! - PBKDF2-HMAC-SHA512 in Qt's form, `@ByteArray(<salt>:<hash>)` in
//!   standard base64, as a Qt program's settings keep a password. The form
//!   names no count of iterations, so it is read with the count the caller
//!   gives [`PasswordHash::read_within`], [`QT_ITERATIONS`] where it gives
//!   none, which is the count such a program checks with.
//!
//! A hash that is made is held to a floor of cost, below which a guess is
//! cheap enough to try every common password: Argon2id of
//! [`FLOOR_ARGON2_WORK`] KiB-passes, OWASP's lowest setting of 7 MiB and
//! five passes, bcrypt at [`FLOOR_BCRYPT_COST`], and Qt's form at
//! [`FLOOR_QT_ITERATIONS`]. A hash below it is made only where the caller
//! says so by name, with `Hashing::below_floor`, for a test or to match a
//! system whose hashes are cheaper. A hash that is read is not held to the
//! floor: a password set long ago still checks, and
//! [`Hashing::meets_floor`] tells the caller to make it again.
//!
//! A hash is no password, but whoever holds it can guess against it with
//! no one watching, so it is kept as a secret: [`PasswordHash`] shows its
//! form and its cost and never its bytes, and its written form leaves it
//! only as a [`Secret`] ([`PasswordHash::written`]). A hash that is read is
//! held to the bounds of [`Limits`] before anything is computed, so a
//! stranger's text cannot make a check cost more than the caller allows.
//!
//! Reading and writing the forms needs nothing more than this crate;
//! making a hash and checking a password are behind the `password`
//! feature, which brings the functions in.

use std::fmt;

use base64::Engine as _;
use base64::alphabet;
use base64::engine::general_purpose::{GeneralPurpose, NO_PAD, STANDARD};
use lunarlight_secret::Secret;

#[cfg(feature = "password")]
mod derive;

/// The bytes of salt a hash is made with: what the PHC string format calls
/// the recommended length, and the length bcrypt takes and no other.
pub const SALT_LENGTH: usize = 16;

/// The most bytes of a password bcrypt reads.
pub const MOST_BCRYPT_BYTES: usize = 72;

/// The fewest characters of a password a person chooses, for a program
/// that sets no other: the eight NIST's SP 800-63B asks of one. No hash
/// is held to it; it is the bound whoever takes a new password holds it
/// to before one is made.
pub const FEWEST_PASSWORD_CHARS: usize = 8;

/// The most bytes of a password that is chosen or checked, for a program
/// that sets no other: far past any passphrase, and short enough that
/// hashing one is no work a stranger can make large. As
/// [`FEWEST_PASSWORD_CHARS`], it is held to by whoever takes a password.
pub const MOST_PASSWORD_BYTES: usize = 1024;

/// The iterations a Qt hash is made and read at where the caller names no
/// other count: the count a Qt program checks with.
pub const QT_ITERATIONS: u32 = 100_000;

/// The most bytes of a written hash that are read. Every form within the
/// bounds of [`Limits`] is far shorter.
pub const MOST_WRITTEN_BYTES: usize = 256;

/// The fewest and the most bytes of salt an Argon2id or a Qt hash is read
/// or made with. Argon2 takes no fewer than eight.
pub const FEWEST_SALT_BYTES: usize = 8;
/// See [`FEWEST_SALT_BYTES`].
pub const MOST_SALT_BYTES: usize = 64;

/// The fewest and the most bytes of an Argon2id hash that are read: fewer
/// than 16 is a hash that is guessed by its collisions.
pub const FEWEST_HASH_BYTES: usize = 16;
/// See [`FEWEST_HASH_BYTES`].
pub const MOST_HASH_BYTES: usize = 64;

/// The bytes of an Argon2id hash that is made: the length every writer of
/// the form writes.
#[cfg(feature = "password")]
const ARGON2_HASH_BYTES: usize = 32;

/// The bytes of a bcrypt hash: the first 23 of the 24 it encrypts, as
/// every implementation writes it.
#[cfg(feature = "password")]
const BCRYPT_HASH_BYTES: usize = 23;

/// The bytes of a Qt hash: one block of SHA-512.
const QT_HASH_BYTES: usize = 64;

/// The version of Argon2 that is read and written, 0x13.
const ARGON2_VERSION: u32 = 19;

/// What a Qt hash is written in.
const QT_OPEN: &str = "@ByteArray(";

/// The base64 of the PHC string format: the standard alphabet without
/// padding, read in the one spelling an encoder writes.
const PHC: GeneralPurpose = GeneralPurpose::new(&alphabet::STANDARD, NO_PAD);

/// bcrypt's own base64: another alphabet, without padding.
const BCRYPT: GeneralPurpose = GeneralPurpose::new(&alphabet::BCRYPT, NO_PAD);

/// How a password is hashed, and what each hash costs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Hashing {
    /// Argon2id, version 19.
    Argon2id {
        /// The memory each hash takes, in KiB, at least eight for each
        /// lane.
        memory: u32,
        /// The passes over that memory, at least one.
        passes: u32,
        /// The lanes the memory is split into, at least one.
        lanes: u32,
    },
    /// bcrypt.
    Bcrypt {
        /// The cost, 4 to 31: the function runs 2^cost rounds.
        cost: u32,
    },
    /// PBKDF2-HMAC-SHA512 in Qt's form.
    QtPbkdf2Sha512 {
        /// The iterations, at least one.
        iterations: u32,
    },
}

impl Hashing {
    /// Argon2id at OWASP's parameters, which its reference implementation
    /// defaults to: 19 MiB of memory, two passes and one lane.
    pub const ARGON2ID: Self = Self::Argon2id {
        memory: 19_456,
        passes: 2,
        lanes: 1,
    };

    /// bcrypt at cost 10, the cost PHP and most programs that write bcrypt
    /// make it at.
    pub const BCRYPT: Self = Self::Bcrypt { cost: 10 };

    /// Qt's PBKDF2-SHA512 at the 100,000 iterations a Qt program checks it
    /// with.
    pub const QT_PBKDF2_SHA512: Self = Self::QtPbkdf2Sha512 {
        iterations: QT_ITERATIONS,
    };

    /// Its name, the same in every language: `argon2id`, `bcrypt` or
    /// `qt-pbkdf2-sha512`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Argon2id { .. } => "argon2id",
            Self::Bcrypt { .. } => "bcrypt",
            Self::QtPbkdf2Sha512 { .. } => "qt-pbkdf2-sha512",
        }
    }

    /// Whether a hash made this way costs at least the floor:
    /// [`FLOOR_ARGON2_WORK`] KiB-passes of Argon2id, bcrypt at
    /// [`FLOOR_BCRYPT_COST`], or Qt's form at [`FLOOR_QT_ITERATIONS`].
    ///
    /// A hash that is read is not held to the floor, so that a password set
    /// long ago still checks; a caller that asks this of
    /// [`PasswordHash::hashing`] after the password checks knows to make
    /// the hash again at today's cost.
    #[must_use]
    pub fn meets_floor(self) -> bool {
        match self {
            Self::Argon2id { memory, passes, .. } => {
                u64::from(memory).saturating_mul(u64::from(passes)) >= FLOOR_ARGON2_WORK
            }
            Self::Bcrypt { cost } => cost >= FLOOR_BCRYPT_COST,
            Self::QtPbkdf2Sha512 { iterations } => iterations >= FLOOR_QT_ITERATIONS,
        }
    }

    /// The same way of hashing, made even where it costs less than the
    /// floor ([`FLOOR_ARGON2_WORK`], [`FLOOR_BCRYPT_COST`] and
    /// [`FLOOR_QT_ITERATIONS`]).
    ///
    /// It is for a test, which makes hashes by the hundred, and for a
    /// program that writes hashes another system checks at a lower cost it
    /// cannot change. A hash made so is as cheap to guess against as its
    /// cost says.
    #[cfg(feature = "password")]
    #[must_use]
    pub const fn below_floor(self) -> Making {
        Making {
            hashing: self,
            floored: false,
        }
    }

    /// Whether a hash is made with its parameters at all.
    fn valid(self) -> bool {
        match self {
            Self::Argon2id {
                memory,
                passes,
                lanes,
            } => {
                passes >= 1
                    && (1..=MOST_LANES).contains(&lanes)
                    && u64::from(lanes).saturating_mul(8) <= u64::from(memory)
            }
            Self::Bcrypt { cost } => (FEWEST_COST..=MOST_COST).contains(&cost),
            Self::QtPbkdf2Sha512 { iterations } => iterations >= 1,
        }
    }

    /// Whether a hash costs no more than `limits` allow.
    const fn within(self, limits: &Limits) -> bool {
        match self {
            Self::Argon2id {
                memory,
                passes,
                lanes,
            } => memory <= limits.memory && passes <= limits.passes && lanes <= limits.lanes,
            Self::Bcrypt { cost } => cost <= limits.cost,
            Self::QtPbkdf2Sha512 { .. } => true,
        }
    }
}

/// The most lanes Argon2 splits its memory into.
const MOST_LANES: u32 = 0x00FF_FFFF;

/// The fewest and the most a bcrypt cost is.
const FEWEST_COST: u32 = 4;
/// See [`FEWEST_COST`].
const MOST_COST: u32 = 31;

/// The least work of an Argon2id hash that is made, its memory in KiB times
/// its passes: OWASP's lowest setting, 7 MiB (7,168 KiB) and five passes,
/// and each of the others it lists, more memory for fewer passes.
pub const FLOOR_ARGON2_WORK: u64 = 35_840;

/// The least cost of a bcrypt hash that is made, the one OWASP gives and
/// most programs make it at.
pub const FLOOR_BCRYPT_COST: u32 = 10;

/// The fewest iterations of a Qt hash that is made, a tenth of the
/// [`QT_ITERATIONS`] such a program checks with by default.
pub const FLOOR_QT_ITERATIONS: u32 = 10_000;

/// How a hash is made: a [`Hashing`], held to the floor of cost unless
/// [`Hashing::below_floor`] says otherwise.
///
/// A [`Hashing`] is a `Making` held to the floor, so a caller hands either
/// to [`PasswordHash::make`] and [`PasswordHash::salted`].
#[cfg(feature = "password")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Making {
    /// How the hash is made.
    hashing: Hashing,
    /// Whether it is refused below the floor.
    floored: bool,
}

#[cfg(feature = "password")]
impl Making {
    /// How the hash is made.
    #[must_use]
    pub const fn hashing(self) -> Hashing {
        self.hashing
    }

    /// Whether it is refused where it costs less than the floor.
    #[must_use]
    pub const fn floored(self) -> bool {
        self.floored
    }
}

/// `hashing`, held to the floor.
#[cfg(feature = "password")]
impl From<Hashing> for Making {
    fn from(hashing: Hashing) -> Self {
        Self {
            hashing,
            floored: true,
        }
    }
}

/// The bounds a hash is read within.
///
/// A hash that is read was written by someone else, and checking a
/// password against it costs what it says: these bounds keep that cost the
/// caller's. Each is a default a caller may raise or lower.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    /// The most memory of an Argon2id hash, in KiB.
    memory: u32,
    /// The most passes of an Argon2id hash.
    passes: u32,
    /// The most lanes of an Argon2id hash.
    lanes: u32,
    /// The highest cost of a bcrypt hash.
    cost: u32,
}

impl Limits {
    /// The bounds by default: Argon2id of at most 256 MiB, 32 passes and 16
    /// lanes, and bcrypt of at most cost 16.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            memory: 262_144,
            passes: 32,
            lanes: 16,
            cost: 16,
        }
    }

    /// The same limits, with Argon2id's memory at most `memory` KiB.
    #[must_use]
    pub const fn memory(mut self, memory: u32) -> Self {
        self.memory = memory;
        self
    }

    /// The same limits, with Argon2id's passes at most `passes`.
    #[must_use]
    pub const fn passes(mut self, passes: u32) -> Self {
        self.passes = passes;
        self
    }

    /// The same limits, with Argon2id's lanes at most `lanes`.
    #[must_use]
    pub const fn lanes(mut self, lanes: u32) -> Self {
        self.lanes = lanes;
        self
    }

    /// The same limits, with bcrypt's cost at most `cost`.
    #[must_use]
    pub const fn cost(mut self, cost: u32) -> Self {
        self.cost = cost;
        self
    }

    /// The most memory of an Argon2id hash that is read, in KiB.
    #[must_use]
    pub const fn most_memory(self) -> u32 {
        self.memory
    }

    /// The most passes of an Argon2id hash that is read.
    #[must_use]
    pub const fn most_passes(self) -> u32 {
        self.passes
    }

    /// The most lanes of an Argon2id hash that is read.
    #[must_use]
    pub const fn most_lanes(self) -> u32 {
        self.lanes
    }

    /// The highest cost of a bcrypt hash that is read.
    #[must_use]
    pub const fn most_cost(self) -> u32 {
        self.cost
    }
}

/// 256 MiB, 32 passes and 16 lanes of Argon2id, and bcrypt at cost 16.
impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

/// Why a hash cannot be read or made.
///
/// It names what is wrong and never the password or the hash.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PasswordError {
    /// The text is none of the forms, or is written in a spelling none of
    /// them writes.
    Malformed,
    /// The text is a form of another variant or version: Argon2i or
    /// Argon2d, Argon2 version 16, a key id or associated data, or `$2x$`.
    Unsupported,
    /// The hash costs more than the [`Limits`] it was read within allow.
    TooCostly,
    /// No hash is made with the parameters or the salt: Argon2id with less
    /// than eight KiB a lane, no pass or no lane, a bcrypt cost outside 4 to
    /// 31, no iterations, or a salt or a hash of a length the form does not
    /// take.
    Invalid,
    /// The hash would cost less than the floor ([`FLOOR_ARGON2_WORK`],
    /// [`FLOOR_BCRYPT_COST`] or [`FLOOR_QT_ITERATIONS`]), and the caller did
    /// not make it with `Hashing::below_floor`.
    BelowFloor,
    /// The password is longer than the [`MOST_BCRYPT_BYTES`] bcrypt reads.
    TooLong,
    /// The password holds a NUL, where bcrypt stops reading it.
    NulByte,
    /// The source of random bytes had none for the salt.
    Unsalted,
}

impl PasswordError {
    /// The refusal's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Malformed => "malformed",
            Self::Unsupported => "unsupported",
            Self::TooCostly => "too_costly",
            Self::Invalid => "invalid",
            Self::BelowFloor => "below_floor",
            Self::TooLong => "too_long",
            Self::NulByte => "nul_byte",
            Self::Unsalted => "unsalted",
        }
    }
}

impl fmt::Display for PasswordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Malformed => "the text is not a password hash in a form that is read here",
            Self::Unsupported => {
                "the hash is of a variant or a version not read here: Argon2id is read at version 19"
            }
            Self::TooCostly => "the hash costs more to check than is allowed here",
            Self::Invalid => "no hash is made with these parameters or this salt",
            Self::BelowFloor => {
                "the hash would cost less than the floor: Argon2id of 35840 KiB times its passes, such as 7 MiB and five passes, bcrypt at cost 10, or Qt's form at 10000 iterations"
            }
            Self::TooLong => "the password is longer than the 72 bytes bcrypt reads",
            Self::NulByte => "the password holds a NUL, where bcrypt stops reading",
            Self::Unsalted => "no random bytes could be drawn for the salt",
        })
    }
}

impl std::error::Error for PasswordError {}

/// A password's hash, with the salt and the parameters it was made with.
///
/// It shows its form and its cost, and never its salt or its hash: those
/// leave it only through [`PasswordHash::written`]. Two are equal by every
/// byte, compared in time that says nothing of where they differ.
#[derive(Clone, PartialEq, Eq)]
pub struct PasswordHash {
    /// How it was made.
    hashing: Hashing,
    /// The letter of a bcrypt hash's prefix, `a`, `b` or `y`, kept so that
    /// a hash is written back as it was read; `b` for every other form.
    letter: char,
    /// The salt.
    salt: Vec<u8>,
    /// The hash.
    hash: Secret<Vec<u8>>,
}

impl PasswordHash {
    /// The hash `text` writes, held to the bounds of [`Limits::new`], with a
    /// Qt hash read at [`QT_ITERATIONS`].
    ///
    /// # Errors
    ///
    /// As [`PasswordHash::read_within`].
    pub fn read(text: &str) -> Result<Self, PasswordError> {
        Self::read_within(text, &Limits::new(), QT_ITERATIONS)
    }

    /// The hash `text` writes, in any of the three forms, held to `limits`,
    /// with a Qt hash read at `qt_iterations`, for a program that checks it
    /// with another count than [`QT_ITERATIONS`]: the form names none.
    ///
    /// # Errors
    ///
    /// [`PasswordError::Malformed`] where the text is none of the forms or is
    /// longer than [`MOST_WRITTEN_BYTES`], [`PasswordError::Unsupported`]
    /// where it is a form of another variant or version,
    /// [`PasswordError::Invalid`] where no hash is made with its parameters,
    /// salt or hash, and [`PasswordError::TooCostly`] where it costs more
    /// than `limits` allow. They are asked in that order.
    pub fn read_within(
        text: &str,
        limits: &Limits,
        qt_iterations: u32,
    ) -> Result<Self, PasswordError> {
        if text.len() > MOST_WRITTEN_BYTES {
            return Err(PasswordError::Malformed);
        }
        let read = if let Some(rest) = text.strip_prefix("$argon2") {
            argon2_read(rest)?
        } else if let Some(rest) = text.strip_prefix("$2") {
            bcrypt_read(rest)?
        } else if let Some(rest) = text.strip_prefix(QT_OPEN) {
            qt_read(rest, qt_iterations)?
        } else {
            return Err(PasswordError::Malformed);
        };
        if !read.hashing.valid() || !read.lengths_fit() {
            return Err(PasswordError::Invalid);
        }
        if !read.hashing.within(limits) {
            return Err(PasswordError::TooCostly);
        }
        Ok(read)
    }

    /// How it was made.
    #[must_use]
    pub const fn hashing(&self) -> Hashing {
        self.hashing
    }

    /// The hash in its form, as the program that reads it reads it. It is a
    /// secret: whoever holds it can guess against it.
    #[must_use]
    pub fn written(&self) -> Secret<String> {
        let (salt, hash) = (&self.salt, self.hash.expose());
        Secret::new(match self.hashing {
            Hashing::Argon2id {
                memory,
                passes,
                lanes,
            } => format!(
                "$argon2id$v={ARGON2_VERSION}$m={memory},t={passes},p={lanes}${}${}",
                PHC.encode(salt),
                PHC.encode(hash)
            ),
            Hashing::Bcrypt { cost } => format!(
                "$2{}${cost:02}${}{}",
                self.letter,
                BCRYPT.encode(salt),
                BCRYPT.encode(hash)
            ),
            Hashing::QtPbkdf2Sha512 { .. } => {
                format!(
                    "{QT_OPEN}{}:{})",
                    STANDARD.encode(salt),
                    STANDARD.encode(hash)
                )
            }
        })
    }

    /// Whether its salt and its hash are of lengths its form takes.
    fn lengths_fit(&self) -> bool {
        let (salt, hash) = (self.salt.len(), self.hash.expose().len());
        match self.hashing {
            Hashing::Argon2id { .. } => {
                (FEWEST_SALT_BYTES..=MOST_SALT_BYTES).contains(&salt)
                    && (FEWEST_HASH_BYTES..=MOST_HASH_BYTES).contains(&hash)
            }
            // The form's widths, 22 characters of salt and 31 of hash, read
            // as 16 bytes and 23 whatever they hold, or not at all.
            Hashing::Bcrypt { .. } => true,
            Hashing::QtPbkdf2Sha512 { .. } => {
                (FEWEST_SALT_BYTES..=MOST_SALT_BYTES).contains(&salt) && hash == QT_HASH_BYTES
            }
        }
    }
}

/// Shows how it was made, and nothing of its salt or its hash.
impl fmt::Debug for PasswordHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PasswordHash")
            .field("hashing", &self.hashing)
            .finish_non_exhaustive()
    }
}

/// The hash a PHC string writes, after its `$argon2`: the variant, the
/// version, the parameters in their order, the salt and the hash.
fn argon2_read(rest: &str) -> Result<PasswordHash, PasswordError> {
    let fields: Vec<&str> = rest.split('$').collect();
    let (version, parameters, salt, hash) = match fields.as_slice() {
        ["id", version, parameters, salt, hash] => (*version, *parameters, *salt, *hash),
        // A string without a version is of version 16.
        ["id", parameters, _, _] if parameters.starts_with("m=") => {
            return Err(PasswordError::Unsupported);
        }
        ["i" | "d", ..] => return Err(PasswordError::Unsupported),
        _ => return Err(PasswordError::Malformed),
    };
    match version.strip_prefix("v=").map(decimal) {
        Some(Ok(ARGON2_VERSION)) => {}
        Some(Ok(_)) => return Err(PasswordError::Unsupported),
        _ => return Err(PasswordError::Malformed),
    }
    let named: Vec<&str> = parameters.split(',').collect();
    let (memory, passes, lanes) = match named.as_slice() {
        [memory, passes, lanes] => (
            named_decimal(memory, "m=")?,
            named_decimal(passes, "t=")?,
            named_decimal(lanes, "p=")?,
        ),
        [_, _, _, more @ ..]
            if more
                .iter()
                .all(|one| one.starts_with("keyid=") || one.starts_with("data=")) =>
        {
            return Err(PasswordError::Unsupported);
        }
        _ => return Err(PasswordError::Malformed),
    };
    Ok(PasswordHash {
        hashing: Hashing::Argon2id {
            memory,
            passes,
            lanes,
        },
        letter: 'b',
        salt: PHC.decode(salt).map_err(|_| PasswordError::Malformed)?,
        hash: Secret::new(PHC.decode(hash).map_err(|_| PasswordError::Malformed)?),
    })
}

/// The hash a bcrypt string writes, after its `$2`: the letter of its
/// version, its cost in two digits, and 22 characters of salt and 31 of
/// hash.
fn bcrypt_read(rest: &str) -> Result<PasswordHash, PasswordError> {
    let mut letters = rest.chars();
    let letter = match letters.next() {
        Some(letter @ ('a' | 'b' | 'y')) => letter,
        Some('x') => return Err(PasswordError::Unsupported),
        _ => return Err(PasswordError::Malformed),
    };
    let rest = letters.as_str();
    let (Some(cost), Some(salt), Some(hash), true) = (
        rest.get(..4),
        rest.get(4..26),
        rest.get(26..),
        rest.len() == 57,
    ) else {
        return Err(PasswordError::Malformed);
    };
    let cost = match cost.as_bytes() {
        [b'$', tens @ b'0'..=b'9', ones @ b'0'..=b'9', b'$'] => {
            u32::from(tens.saturating_sub(b'0'))
                .saturating_mul(10)
                .saturating_add(u32::from(ones.saturating_sub(b'0')))
        }
        _ => return Err(PasswordError::Malformed),
    };
    Ok(PasswordHash {
        hashing: Hashing::Bcrypt { cost },
        letter,
        salt: BCRYPT.decode(salt).map_err(|_| PasswordError::Malformed)?,
        hash: Secret::new(BCRYPT.decode(hash).map_err(|_| PasswordError::Malformed)?),
    })
}

/// The hash Qt's form writes, after its `@ByteArray(`: the salt and the
/// hash in standard base64, a colon between them, and the closing
/// parenthesis, read at `iterations`.
fn qt_read(rest: &str, iterations: u32) -> Result<PasswordHash, PasswordError> {
    let Some((salt, hash)) = rest
        .strip_suffix(')')
        .and_then(|inner| inner.split_once(':'))
    else {
        return Err(PasswordError::Malformed);
    };
    Ok(PasswordHash {
        hashing: Hashing::QtPbkdf2Sha512 { iterations },
        letter: 'b',
        salt: STANDARD
            .decode(salt)
            .map_err(|_| PasswordError::Malformed)?,
        hash: Secret::new(
            STANDARD
                .decode(hash)
                .map_err(|_| PasswordError::Malformed)?,
        ),
    })
}

/// The number `text` writes after the `name` it starts with.
fn named_decimal(text: &str, name: &str) -> Result<u32, PasswordError> {
    text.strip_prefix(name)
        .ok_or(PasswordError::Malformed)
        .and_then(decimal)
}

/// The number `text` writes in decimal, as the PHC string format writes
/// one: digits alone, with no sign and no leading zero, within 32 bits.
fn decimal(text: &str) -> Result<u32, PasswordError> {
    let digits = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    if !digits || (text.len() > 1 && text.starts_with('0')) {
        return Err(PasswordError::Malformed);
    }
    text.parse().map_err(|_| PasswordError::Malformed)
}

#[cfg(test)]
mod tests;
