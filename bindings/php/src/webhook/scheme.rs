//! How a vendor proves that a delivery is its own: a scheme of the
//! catalogue or one made here, as the crate makes it, with the tolerance of
//! its signed time and the bound on the signatures a delivery carries that
//! its caller set.

use std::cmp::Ordering;

use ext_php_rs::class::RegisteredClass;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use jiff::SignedDuration;
use lunarlight_webhook::vendors;

use super::{Encoding, Hash, Vendor};
use crate::{failure, php};

/// What a scheme is made of: one of the catalogue, or what a scheme of
/// one's own is made from, which the crate's borrows.
#[derive(Clone)]
pub(super) enum Made {
    Vendor(lunarlight_webhook::Scheme<'static>),
    Body {
        header: String,
        prefix: String,
        hash: lunarlight_webhook::Hash,
        encoding: lunarlight_webhook::Encoding,
    },
    Stamped {
        header: String,
        label: String,
    },
    Token(String),
}

impl Made {
    /// The scheme, as the crate takes it.
    pub(super) fn engine(&self) -> lunarlight_webhook::Scheme<'_> {
        use lunarlight_webhook::Scheme as Engine;

        match self {
            Self::Vendor(scheme) => *scheme,
            Self::Body {
                header,
                prefix,
                hash,
                encoding,
            } => Engine::body(header, prefix, *hash, *encoding),
            Self::Stamped { header, label } => Engine::stamped_labelled(header, label),
            Self::Token(header) => Engine::token(header),
        }
    }

    /// The vendor's name, or the header of a scheme made here: the name
    /// the engine gives the scheme.
    pub(super) fn name(&self) -> &str {
        match self {
            Self::Vendor(scheme) => scheme.name(),
            Self::Body { header: name, .. }
            | Self::Stamped { header: name, .. }
            | Self::Token(name) => name,
        }
    }
}

/// How far a signed time may be from now, in seconds, and how many
/// signatures a delivery may carry, where the caller narrows them: the
/// engine takes each whole, within its bound.
#[derive(Clone, Copy, Default)]
pub(super) struct Bounds {
    tolerance: Option<Number>,
    most_signatures: Option<Number>,
}

impl Bounds {
    /// `scheme`, with the bounds the caller set, each taken as the crate
    /// takes one of any language: whole, its fraction dropped, and the
    /// nearer end of its bound where it is past it, however far.
    pub(super) fn applied(
        self,
        scheme: lunarlight_webhook::Scheme<'_>,
    ) -> lunarlight_webhook::Scheme<'_> {
        let mut scheme = scheme;
        if let Some(seconds) = self.tolerance {
            scheme = scheme.tolerance(seconds.lasting());
        }
        if let Some(most) = self.most_signatures {
            scheme = scheme.most_signatures(most.counted());
        }
        scheme
    }
}

/// A number a caller bounds a scheme by: an `int`, or a `float` with a
/// fraction, which the engine drops, or past every `int`, which it takes
/// as the nearer end of the bound.
#[derive(Clone, Copy)]
enum Number {
    Whole(i64),
    Part(f64),
}

impl Number {
    /// `given`, where it is an `int` or a finite `float`.
    ///
    /// # Errors
    ///
    /// A `TypeError`, saying `refused`, where it is neither.
    fn of(given: &Zval, refused: &str) -> Result<Self, PhpException> {
        if let Some(whole) = given.long() {
            return Ok(Self::Whole(whole));
        }
        match given.double() {
            Some(number) if number.is_finite() => Ok(Self::Part(number)),
            _ => Err(failure::type_error(refused)),
        }
    }

    /// The number, a tolerance in seconds, as a duration the engine takes
    /// in whole seconds: one past what a duration holds as the longest or
    /// the shortest there is, which the engine takes as its bound or as
    /// none.
    fn lasting(self) -> SignedDuration {
        match self {
            Self::Whole(seconds) => SignedDuration::from_secs(seconds),
            Self::Part(seconds) => SignedDuration::try_from_secs_f64(seconds).unwrap_or(
                match seconds.partial_cmp(&0.0) {
                    Some(Ordering::Less) => SignedDuration::MIN,
                    // Past the longest: the engine holds it to its own
                    // bound.
                    _ => SignedDuration::MAX,
                },
            ),
        }
    }

    /// The number, a bound on the signatures, as the whole number the
    /// engine takes: its fraction dropped, and none below none. The engine
    /// holds what is past its bound, however far, to the bound, and none to
    /// one.
    fn counted(self) -> usize {
        match self {
            Self::Whole(count) => usize::try_from(count).unwrap_or_default(),
            Self::Part(count) => (1..=lunarlight_webhook::MOST_SIGNATURES)
                .rev()
                .find(|&whole| u32::try_from(whole).is_ok_and(|whole| count >= f64::from(whole)))
                .unwrap_or_default(),
        }
    }
}

/// How one vendor proves that a delivery is its own.
#[php_class]
#[php(name = "Lunarlight\\Webhook\\Scheme")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Scheme(pub(super) Made, pub(super) Bounds);

/// The prefix of a signature that is written alone.
const NO_PREFIX: &str = "";

/// What the signatures of a stamped scheme are named, where nothing else is
/// asked.
const STAMP_LABEL: &str = "v1";

/// The scheme of the vendor `vendor` names, a case of `Vendor` or the
/// case's value.
fn vendor_of(vendor: &Zval) -> Result<Made, PhpException> {
    vendor_named(&php::backed(vendor, Vendor::CLASS_NAME)?)
}

/// The scheme of the vendor of the catalogue named `name`.
///
/// # Errors
///
/// A `ValueError` where the catalogue has no vendor of that name.
pub(super) fn vendor_named(name: &str) -> Result<Made, PhpException> {
    vendors::named(name)
        .map(Made::Vendor)
        .ok_or_else(|| failure::value_error(format!("{name:?} is not a vendor of the catalogue")))
}

/// The scheme `vendor` names: a `Scheme`, or a vendor as `vendor_of` reads
/// one.
#[cfg(feature = "webhook-sign")]
pub(super) fn scheme_of(vendor: &Zval) -> Result<Made, PhpException> {
    bounded_of(vendor).map(|(scheme, _)| scheme)
}

/// The scheme `vendor` names, as `scheme_of` reads it, with the bounds a
/// `Scheme` was given, and none for a vendor.
pub(super) fn bounded_of(vendor: &Zval) -> Result<(Made, Bounds), PhpException> {
    match vendor.extract::<ClassRef<Scheme>>() {
        Some(scheme) => Ok((scheme.0.clone(), scheme.1)),
        None => vendor_of(vendor).map(|scheme| (scheme, Bounds::default())),
    }
}

#[php_impl]
impl Scheme {
    /// The most seconds a caller may let a signed time be from now, to
    /// either side: twenty minutes, the engine's own.
    const MOST_TOLERANCE: i64 = lunarlight_webhook::MOST_TOLERANCE.as_secs();

    /// The most signatures of one delivery that are tried, and the most a
    /// caller may let one carry: the engine's own.
    const MOST_SIGNATURES: usize = lunarlight_webhook::MOST_SIGNATURES;

    /// The scheme of a vendor of the catalogue, by its case of `Vendor` or
    /// the case's value.
    ///
    /// # Errors
    ///
    /// A `ValueError` where no vendor has that name.
    pub fn vendor(vendor: &Zval) -> Result<Self, PhpException> {
        vendor_of(vendor).map(|scheme| Self(scheme, Bounds::default()))
    }

    /// The same scheme, with a signed time accepted as far as `seconds`
    /// from now to either side, in place of the vendor's own: taken whole,
    /// its fraction dropped, from none to `MOST_TOLERANCE`, one below none
    /// being none and one past the bound the bound, however far. A scheme
    /// that signs no time is the same with any.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `seconds` is no `int` and no finite `float`.
    pub fn with_tolerance(&self, seconds: &Zval) -> Result<Self, PhpException> {
        let seconds = Number::of(
            seconds,
            "a tolerance is a number of seconds, and this is none",
        )?;
        let bounds = Bounds {
            tolerance: Some(seconds),
            ..self.1
        };
        Ok(Self(self.0.clone(), bounds))
    }

    /// The same scheme, refusing a delivery that carries more than `most`
    /// signatures of its version as malformed, before any is checked: taken
    /// whole, its fraction dropped, from one to `MOST_SIGNATURES`, one
    /// below one being one and one past the bound the bound, however far.
    /// Without it, the first `MOST_SIGNATURES` are tried and the rest
    /// passed over.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `most` is no `int` and no finite `float`.
    pub fn with_most_signatures(&self, most: &Zval) -> Result<Self, PhpException> {
        let most = Number::of(most, "the most signatures is a number, and this is none")?;
        let bounds = Bounds {
            most_signatures: Some(most),
            ..self.1
        };
        Ok(Self(self.0.clone(), bounds))
    }

    /// An HMAC of the body, keyed by a shared secret and written in `header`
    /// after `prefix`. A hash or an encoding that is null, or left out, is
    /// SHA-256 or hexadecimal.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a hash or an encoding is not a case of its
    /// enum, or its value, and a `ValueError` where it names none.
    #[php(defaults(prefix = NO_PREFIX))]
    pub fn body(
        header: String,
        prefix: String,
        hash: Option<&Zval>,
        encoding: Option<&Zval>,
    ) -> Result<Self, PhpException> {
        // PHP hands a null it is given, or one a call leaves out by naming a
        // later argument, as a value, which is no case.
        let hash = match hash
            .filter(|hash| !hash.is_null())
            .map(|hash| php::backed(hash, Hash::CLASS_NAME))
            .transpose()?
            .as_deref()
        {
            None | Some("sha256") => lunarlight_webhook::Hash::Sha256,
            Some("sha1") => lunarlight_webhook::Hash::Sha1,
            Some(other) => return Err(unknown("hash", other)),
        };
        let encoding = match encoding
            .filter(|encoding| !encoding.is_null())
            .map(|encoding| php::backed(encoding, Encoding::CLASS_NAME))
            .transpose()?
            .as_deref()
        {
            None | Some("hex") => lunarlight_webhook::Encoding::Hex,
            Some("base64") => lunarlight_webhook::Encoding::Base64,
            Some(other) => return Err(unknown("encoding of a signature", other)),
        };
        let made = Made::Body {
            header,
            prefix,
            hash,
            encoding,
        };
        Ok(Self(made, Bounds::default()))
    }

    /// An HMAC-SHA256 of the time and the body, written in `header` as
    /// `t=<unix seconds>,<label>=<hex>`.
    #[php(defaults(label = STAMP_LABEL))]
    pub fn stamped(header: String, label: String) -> Self {
        Self(Made::Stamped { header, label }, Bounds::default())
    }

    /// A token both sides know, sent in `header` as it is.
    pub fn token(header: String) -> Self {
        Self(Made::Token(header), Bounds::default())
    }

    /// The vendor's name, or the header of a scheme made here.
    #[php(getter)]
    pub fn get_name(&self) -> String {
        self.0.name().to_owned()
    }
}

fn unknown(what: &str, value: &str) -> PhpException {
    failure::value_error(format!("{value:?} is no {what}"))
}
