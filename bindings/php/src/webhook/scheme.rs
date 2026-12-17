//! How a vendor proves that a delivery is its own: a scheme of the
//! catalogue or one made here, as the bridge's requests name it, with the
//! tolerance of its signed time and the bound on the signatures a delivery
//! carries that its caller set.

use ext_php_rs::class::RegisteredClass;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_bridge::webhook as bridge;
use serde_json::{Map, Value, json};

use super::{Encoding, Hash, Vendor};
use crate::{bridged, failure, php};

/// What a scheme is made of, as the bridge's requests name it.
#[derive(Clone)]
pub(super) enum Made {
    Vendor(String),
    Body {
        header: String,
        prefix: String,
        hash: &'static str,
        encoding: &'static str,
    },
    Stamped {
        header: String,
        label: String,
    },
    Token(String),
}

impl Made {
    /// Writes the scheme into the bridge's `request`: the vendor by its
    /// name, or a scheme of one's own.
    pub(super) fn written(&self, request: &mut Map<String, Value>) {
        let (name, scheme) = match self {
            Self::Vendor(name) => ("vendor", json!(name)),
            Self::Body {
                header,
                prefix,
                hash,
                encoding,
            } => (
                "scheme",
                json!({ "kind": "body", "header": header, "prefix": prefix, "hash": hash, "encoding": encoding }),
            ),
            Self::Stamped { header, label } => (
                "scheme",
                json!({ "kind": "stamped", "header": header, "label": label }),
            ),
            Self::Token(header) => ("scheme", json!({ "kind": "token", "header": header })),
        };
        request.insert(name.to_owned(), scheme);
    }

    /// The vendor's name, or the header of a scheme made here: the name
    /// the engine gives the scheme.
    pub(super) fn name(&self) -> &str {
        match self {
            Self::Vendor(name)
            | Self::Body { header: name, .. }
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
    /// Writes the bounds the caller set into the bridge's `request`, each
    /// as it was given, as the bridge takes one of any language.
    pub(super) fn written(self, request: &mut Map<String, Value>) {
        if let Some(seconds) = self.tolerance {
            request.insert("tolerance".to_owned(), seconds.written());
        }
        if let Some(most) = self.most_signatures {
            request.insert("most_signatures".to_owned(), most.written());
        }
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

    /// The number as JSON writes it.
    fn written(self) -> Value {
        match self {
            Self::Whole(whole) => json!(whole),
            Self::Part(number) => json!(number),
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
    let name = php::backed(vendor, Vendor::CLASS_NAME)?;
    let vendors: Vec<String> = bridged::typed(bridge::vendors())?;
    if vendors.contains(&name) {
        Ok(Made::Vendor(name))
    } else {
        Err(failure::value_error(format!(
            "{name:?} is not a vendor of the catalogue"
        )))
    }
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
    const MOST_TOLERANCE: i64 = bridge::MOST_TOLERANCE;

    /// The most signatures of one delivery that are tried, and the most a
    /// caller may let one carry: the engine's own.
    const MOST_SIGNATURES: usize = bridge::MOST_SIGNATURES;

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
            None | Some("sha256") => "sha256",
            Some("sha1") => "sha1",
            Some(other) => return Err(unknown("hash", other)),
        };
        let encoding = match encoding
            .filter(|encoding| !encoding.is_null())
            .map(|encoding| php::backed(encoding, Encoding::CLASS_NAME))
            .transpose()?
            .as_deref()
        {
            None | Some("hex") => "hex",
            Some("base64") => "base64",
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
