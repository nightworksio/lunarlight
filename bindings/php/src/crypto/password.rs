//! `Lunarlight\Crypto\PasswordHash`, a password's hash as other programs
//! write and read it, Argon2id, bcrypt and Qt's PBKDF2-SHA512, made and
//! checked as the crate makes and checks it; `Hashing`, how one is made,
//! held to a floor of cost unless it says otherwise by name; and
//! `PasswordLimits`, the bounds a stranger's hash is read within; with
//! `PasswordError` and its `PasswordReason`.
//!
//! A hash is no password, but whoever holds it can guess against it with
//! no one watching, so a `PasswordHash` is held as a secret: a dump shows
//! how it was made and nothing of its salt or its hash, it has no string,
//! it cannot be serialised, and its written form leaves it only as a
//! `Secret`. A password, a salt and a hash's text are each a
//! `SensitiveParameter`, which no trace shows.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::exception::PhpException;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_crypto::password::{self, Making};
use lunarlight_said::Says as _;

use super::drawn::drawing_or;
use crate::entries::invalid_argument_exception;
use crate::failure;
use crate::number::count;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::secret::Secret;
use crate::thrown::{Made, made_by_factories, thrown_by_factories};

/// How a password is hashed and what each hash costs, held to the floor of
/// cost unless `belowFloor()` says otherwise. It is made by its factories
/// alone, each answering a way of hashing anew.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\Hashing")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
pub struct Hashing(Making);

/// Argon2id at OWASP's parameters, which PHP never makes of a final class
/// of an extension with no constructor.
impl Default for Hashing {
    fn default() -> Self {
        Self(password::Hashing::ARGON2ID.into())
    }
}

#[php_impl]
impl Hashing {
    /// The least work of an Argon2id hash that is made: its memory in KiB
    /// times its passes.
    #[php(name = "FLOOR_ARGON2_WORK")]
    const FLOOR_ARGON2_WORK: u64 = password::FLOOR_ARGON2_WORK;

    /// The least cost of a bcrypt hash that is made.
    const FLOOR_BCRYPT_COST: u32 = password::FLOOR_BCRYPT_COST;

    /// The fewest iterations of a Qt hash that is made.
    const FLOOR_QT_ITERATIONS: u32 = password::FLOOR_QT_ITERATIONS;

    /// Argon2id of `memory` KiB, `passes` passes and `lanes` lanes, each at
    /// OWASP's where it is left out: 19 MiB, two passes and one lane.
    ///
    /// # Errors
    ///
    /// A `ValueError` where one is below zero or past 32 bits.
    #[php(name = "argon2id")]
    pub fn argon2id(
        memory: Option<i64>,
        passes: Option<i64>,
        lanes: Option<i64>,
    ) -> Result<Self, PhpException> {
        let own = password::Hashing::ARGON2ID;
        Ok(Self::of(password::Hashing::Argon2id {
            memory: given(memory, memory_of(own), "memory")?,
            passes: given(passes, passes_of(own), "passes")?,
            lanes: given(lanes, lanes_of(own), "lanes")?,
        }))
    }

    /// bcrypt at `cost`, 10 where it is left out, as PHP makes it.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below zero or past 32 bits.
    pub fn bcrypt(cost: Option<i64>) -> Result<Self, PhpException> {
        let own = password::Hashing::BCRYPT;
        Ok(Self::of(password::Hashing::Bcrypt {
            cost: given(cost, cost_of(own), "cost")?,
        }))
    }

    /// Qt's PBKDF2-SHA512 at `iterations`, the 100,000 a Qt program checks
    /// with where it is left out.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below zero or past 32 bits.
    #[php(name = "qtPbkdf2Sha512")]
    pub fn qt_pbkdf2_sha512(iterations: Option<i64>) -> Result<Self, PhpException> {
        let own = password::Hashing::QT_PBKDF2_SHA512;
        Ok(Self::of(password::Hashing::QtPbkdf2Sha512 {
            iterations: given(iterations, iterations_of(own), "iterations")?,
        }))
    }

    /// Its name, the same in every language: `argon2id`, `bcrypt` or
    /// `qt-pbkdf2-sha512`.
    pub fn name(&self) -> &'static str {
        self.0.hashing().name()
    }

    /// The memory of an Argon2id hash, in KiB, or `null`.
    pub fn memory(&self) -> Option<u32> {
        memory_of(self.0.hashing())
    }

    /// The passes of an Argon2id hash, or `null`.
    pub fn passes(&self) -> Option<u32> {
        passes_of(self.0.hashing())
    }

    /// The lanes of an Argon2id hash, or `null`.
    pub fn lanes(&self) -> Option<u32> {
        lanes_of(self.0.hashing())
    }

    /// The cost of a bcrypt hash, or `null`.
    pub fn cost(&self) -> Option<u32> {
        cost_of(self.0.hashing())
    }

    /// The iterations of a Qt hash, or `null`.
    pub fn iterations(&self) -> Option<u32> {
        iterations_of(self.0.hashing())
    }

    /// Whether a hash made this way costs at least the floor. A hash that
    /// is read is not held to it, so that a password set long ago still
    /// checks; asked of `PasswordHash::hashing()` once the password
    /// checks, it says whether to make the hash again at today's cost.
    pub fn meets_floor(&self) -> bool {
        self.0.hashing().meets_floor()
    }

    /// The same way of hashing, made even where it costs less than the
    /// floor: for a test, and for a program that writes hashes another
    /// system checks at a lower cost it cannot change. A hash made so is as
    /// cheap to guess against as its cost says.
    pub fn below_floor(&self) -> Self {
        Self(self.0.hashing().below_floor())
    }

    /// Whether a hash made this way is refused below the floor.
    pub fn floored(&self) -> bool {
        self.0.floored()
    }

    /// What a dump shows of it: its name, its parameters and whether it is
    /// held to the floor.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = described(self.0.hashing())?;
        shown.insert("floored", self.0.floored())?;
        Ok(shown)
    }
}

impl Hashing {
    /// The way `hashing` hashes, held to the floor.
    fn of(hashing: password::Hashing) -> Self {
        Self(hashing.into())
    }
}

/// `what`, a parameter of a way of hashing or of reading a hash: `given`
/// where it is given, and otherwise `own`, the crate's, so that a
/// parameter left out is the crate's. Each caller hands the crate's own
/// value, which is always there.
///
/// # Errors
///
/// A `ValueError` where it is below zero or past 32 bits.
fn given(given: Option<i64>, own: Option<u32>, what: &str) -> Result<u32, PhpException> {
    given.map_or(Ok(own.unwrap_or_default()), |given| count(given, what))
}

/// The memory of `hashing`, in KiB, where it is Argon2id.
const fn memory_of(hashing: password::Hashing) -> Option<u32> {
    match hashing {
        password::Hashing::Argon2id { memory, .. } => Some(memory),
        _ => None,
    }
}

/// The passes of `hashing`, where it is Argon2id.
const fn passes_of(hashing: password::Hashing) -> Option<u32> {
    match hashing {
        password::Hashing::Argon2id { passes, .. } => Some(passes),
        _ => None,
    }
}

/// The lanes of `hashing`, where it is Argon2id.
const fn lanes_of(hashing: password::Hashing) -> Option<u32> {
    match hashing {
        password::Hashing::Argon2id { lanes, .. } => Some(lanes),
        _ => None,
    }
}

/// The cost of `hashing`, where it is bcrypt.
const fn cost_of(hashing: password::Hashing) -> Option<u32> {
    match hashing {
        password::Hashing::Bcrypt { cost } => Some(cost),
        _ => None,
    }
}

/// The iterations of `hashing`, where it is Qt's.
const fn iterations_of(hashing: password::Hashing) -> Option<u32> {
    match hashing {
        password::Hashing::QtPbkdf2Sha512 { iterations } => Some(iterations),
        _ => None,
    }
}

/// `hashing`'s name and parameters, as a dump shows them.
///
/// # Errors
///
/// Memory for the array.
fn described(hashing: password::Hashing) -> Result<ZBox<ZendHashTable>, PhpException> {
    let mut shown = ZendHashTable::new();
    shown.insert("name", hashing.name())?;
    let parameters = [
        ("memory", memory_of(hashing)),
        ("passes", passes_of(hashing)),
        ("lanes", lanes_of(hashing)),
        ("cost", cost_of(hashing)),
        ("iterations", iterations_of(hashing)),
    ];
    for (name, value) in parameters {
        if let Some(value) = value {
            shown.insert(name, value)?;
        }
    }
    Ok(shown)
}

/// The bounds a stranger's hash is read within, so that checking a
/// password against it costs no more than the caller allows. Each method
/// answers bounds anew.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\PasswordLimits")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct PasswordLimits(password::Limits);

#[php_impl]
impl PasswordLimits {
    /// The bounds by default: Argon2id of at most 256 MiB, 32 passes and 16
    /// lanes, and bcrypt of at most cost 16.
    pub fn __construct() -> Self {
        Self(password::Limits::new())
    }

    /// The same bounds, with Argon2id's memory at most `memory` KiB.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below zero or past 32 bits.
    pub fn memory(&self, memory: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.memory(count(memory, "memory")?)))
    }

    /// The same bounds, with Argon2id's passes at most `passes`.
    ///
    /// # Errors
    ///
    /// As `memory()`.
    pub fn passes(&self, passes: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.passes(count(passes, "passes")?)))
    }

    /// The same bounds, with Argon2id's lanes at most `lanes`.
    ///
    /// # Errors
    ///
    /// As `memory()`.
    pub fn lanes(&self, lanes: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.lanes(count(lanes, "lanes")?)))
    }

    /// The same bounds, with bcrypt's cost at most `cost`.
    ///
    /// # Errors
    ///
    /// As `memory()`.
    pub fn cost(&self, cost: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.cost(count(cost, "cost")?)))
    }

    /// The most memory of an Argon2id hash that is read, in KiB.
    pub fn most_memory(&self) -> u32 {
        self.0.most_memory()
    }

    /// The most passes of an Argon2id hash that is read.
    pub fn most_passes(&self) -> u32 {
        self.0.most_passes()
    }

    /// The most lanes of an Argon2id hash that is read.
    pub fn most_lanes(&self) -> u32 {
        self.0.most_lanes()
    }

    /// The highest cost of a bcrypt hash that is read.
    pub fn most_cost(&self) -> u32 {
        self.0.most_cost()
    }
}

/// A password's hash, with the salt and the parameters it was made with.
/// It is held as a secret: a dump shows how it was made alone, and its
/// written form leaves it only as a `Secret`.
#[php_class]
#[php(name = "Lunarlight\\Crypto\\PasswordHash")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct PasswordHash(Option<password::PasswordHash>);

#[php_impl]
impl PasswordHash {
    /// The bytes of salt a hash is made with.
    const SALT_LENGTH: usize = password::SALT_LENGTH;

    /// The most bytes of a password bcrypt reads.
    const MOST_BCRYPT_BYTES: usize = password::MOST_BCRYPT_BYTES;

    /// The fewest characters of a password a person chooses, for a program
    /// that sets no other.
    const FEWEST_PASSWORD_CHARS: usize = password::FEWEST_PASSWORD_CHARS;

    /// The most bytes of a password that is chosen or checked, for a
    /// program that sets no other.
    const MOST_PASSWORD_BYTES: usize = password::MOST_PASSWORD_BYTES;

    /// The iterations a Qt hash is read with unless the caller says
    /// otherwise: the form names none.
    const QT_ITERATIONS: u32 = password::QT_ITERATIONS;

    /// The most bytes of a hash's text that is read.
    const MOST_WRITTEN_BYTES: usize = password::MOST_WRITTEN_BYTES;

    /// The hash `text` writes, in any of the three forms, held to `limits`,
    /// `PasswordLimits`' defaults where they are left out, with a Qt hash
    /// read at `qt_iterations`, `QT_ITERATIONS` where it is left out.
    ///
    /// # Errors
    ///
    /// A `PasswordError` of `PasswordReason::Malformed`, `Unsupported`,
    /// `Invalid` or `TooCostly`, asked in that order; a `ValueError` where
    /// `qt_iterations` is below zero or past 32 bits.
    #[php(sensitive(text))]
    pub fn read(
        text: &str,
        limits: Option<&PasswordLimits>,
        qt_iterations: Option<i64>,
    ) -> Result<Self, PhpException> {
        let iterations = given(
            qt_iterations,
            Some(password::QT_ITERATIONS),
            "qt_iterations",
        )?;
        let limits = limits.map_or_else(password::Limits::new, |limits| limits.0);
        let read = password::PasswordHash::read_within(text, &limits, iterations);
        read.map(|read| Self(Some(read)))
            .map_err(|error| PasswordError::thrown(error, None))
    }

    /// The hash of `password` made as `hashing` says, salted with
    /// `SALT_LENGTH` bytes drawn from `random`, a `Random\Randomizer`, PHP's
    /// own where it is left out.
    ///
    /// # Errors
    ///
    /// A `PasswordError` of `PasswordReason::Unsalted` where the randomizer
    /// gives no bytes, with what it threw before it, and otherwise as
    /// `salted()`; a `TypeError` for a randomizer of another type.
    #[php(sensitive(password))]
    pub fn make(
        hashing: &Hashing,
        password: &Secret,
        random: Option<&Zval>,
    ) -> Result<Self, PhpException> {
        let password = password.text()?;
        let made = drawing_or(
            random,
            |drawn| password::PasswordHash::make(hashing.0, &password, drawn),
            PasswordError::thrown,
        );
        made.map(|made| Self(Some(made)))
    }

    /// The hash of `password` made as `hashing` says with `salt`: the same
    /// hash every time, for a caller that keeps its own source of salt.
    ///
    /// # Errors
    ///
    /// A `PasswordError` of `PasswordReason::TooLong` and `NulByte` for
    /// bcrypt, `Invalid` where no hash is made with the parameters or the
    /// salt, and `BelowFloor` where it would cost less than the floor and
    /// `hashing` holds it there, asked in that order; a `ValueError` where
    /// the password is not UTF-8.
    #[php(sensitive(password, salt))]
    pub fn salted(
        hashing: &Hashing,
        password: &Secret,
        salt: BinarySlice<u8>,
    ) -> Result<Self, PhpException> {
        let made = password::PasswordHash::salted(hashing.0, &password.text()?, salt.into());
        made.map(|made| Self(Some(made)))
            .map_err(|error| PasswordError::thrown(error, None))
    }

    /// Whether `password` is the one it was made of, compared in time that
    /// says nothing of where it differs. bcrypt checks the first 72 bytes
    /// of a password, as every implementation does.
    ///
    /// # Errors
    ///
    /// An `Error` where the hash was not made by the extension, and a
    /// `ValueError` where the password is not UTF-8.
    #[php(sensitive(password))]
    pub fn verifies(&self, password: &Secret) -> Result<bool, PhpException> {
        Ok(self.held()?.verifies(&password.text()?))
    }

    /// How it was made, held to the floor, which says whether a hash read
    /// costs as much as one made today.
    ///
    /// # Errors
    ///
    /// An `Error` where the hash was not made by the extension.
    pub fn hashing(&self) -> Result<Hashing, PhpException> {
        Ok(Hashing::of(self.held()?.hashing()))
    }

    /// The hash in its form, as the program that reads it reads it: a
    /// secret, since whoever holds it can guess against it.
    ///
    /// # Errors
    ///
    /// As `hashing()`.
    pub fn written(&self) -> Result<Secret, PhpException> {
        // A hash is no copy of the password, and the crate gives it no
        // name and no hosts of the password's; it is handed over as made.
        Ok(Secret::of_text(&self.held()?.written()))
    }

    /// Whether `other` is the same hash, made the same way of the same salt,
    /// its hash compared in time that says nothing of where they differ.
    ///
    /// # Errors
    ///
    /// As `hashing()`.
    #[php(sensitive(other))]
    pub fn same_as(&self, other: &PasswordHash) -> Result<bool, PhpException> {
        Ok(self.held()? == other.held()?)
    }

    /// What a dump shows of it: how it was made, and nothing of its salt
    /// or its hash.
    ///
    /// # Errors
    ///
    /// As `hashing()`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        described(self.held()?.hashing())
    }
}

impl PasswordHash {
    /// The hash it holds.
    fn held(&self) -> Result<&password::PasswordHash, PhpException> {
        self.0.as_ref().ok_or_else(crate::thrown::unmade_object)
    }
}

/// Why a hash is not read or made, by the name each has in every language.
/// An object PHP makes with no constructor holds the first, which PHP never
/// makes of a final class of an extension.
#[php_enum]
#[php(name = "Lunarlight\\Crypto\\PasswordReason")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PasswordReason {
    /// The text is none of the forms, or written in a spelling none writes.
    #[default]
    #[php(value = "malformed")]
    Malformed,
    /// The text is a form of another variant or version.
    #[php(value = "unsupported")]
    Unsupported,
    /// The hash costs more than the limits it was read within allow.
    #[php(value = "too_costly")]
    TooCostly,
    /// No hash is made with the parameters or the salt.
    #[php(value = "invalid")]
    Invalid,
    /// The hash would cost less than the floor, and the way of hashing is
    /// held to it.
    #[php(value = "below_floor")]
    BelowFloor,
    /// The password is longer than the 72 bytes bcrypt reads.
    #[php(value = "too_long")]
    TooLong,
    /// The password holds a NUL, where bcrypt stops reading it.
    #[php(value = "nul_byte")]
    NulByte,
    /// The source of random bytes had none for the salt.
    #[php(value = "unsalted")]
    Unsalted,
}

/// A hash that is not read or made: why. It names what is wrong and never
/// the password or the hash, so it may be printed.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Crypto\\PasswordError")]
#[php(extends(ce = invalid_argument_exception, stub = "\\InvalidArgumentException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
pub struct PasswordError {
    reason: PasswordReason,
    refusal: password::PasswordError,
}

/// A text of no form, which PHP never makes of a final class of an
/// extension with no constructor.
impl Default for PasswordError {
    fn default() -> Self {
        Self {
            reason: PasswordReason::default(),
            refusal: password::PasswordError::Malformed,
        }
    }
}

#[php_impl]
impl PasswordError {
    /// Why the hash is not read or made.
    #[php(getter)]
    pub fn get_reason(&self) -> PasswordReason {
        self.reason
    }

    /// Why the hash is not read or made.
    pub fn reason(&self) -> PasswordReason {
        self.reason
    }

    /// Why, in `snake_case`: the name of the reason, the same in every
    /// language.
    pub fn kind(&self) -> &'static str {
        self.reason.into()
    }
}

impl PasswordError {
    /// The crate's refusal, to be thrown, with `previous` before it: what the
    /// source of random bytes threw. One of a kind PHP has no case for yet is
    /// an `Error` that names it, which no build of the extension's own crate
    /// makes.
    fn thrown(error: password::PasswordError, previous: Option<Zval>) -> PhpException {
        let unknown = error.kind();
        let made = PasswordReason::try_from(error.kind())
            .ok()
            .map(|reason| Made {
                fields: Self {
                    reason,
                    refusal: error,
                },
                message: error.to_string(),
                said: Some(error.said().into_owned()),
                previous,
            });
        made.map(Made::thrown)
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }
}

/// A hash that is not read or made turns into the problem its caller sees,
/// under the code the caller gives it, as the crate explains it.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for PasswordError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.refusal, code))
    }
}
