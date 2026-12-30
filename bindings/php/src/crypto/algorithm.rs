//! `Lunarlight\Crypto\Algorithm`, `KeyKind` and `Curve`: the signature
//! algorithms by the names the crate gives them, each found again by the
//! name JWS or HTTP Message Signatures give it or the number COSE gives
//! it, the kinds of key each takes, and the curves a key is on.
//!
//! Each case answers what the crate answers of it, through a method of
//! its own (`cases`), so that `Algorithm::EcdsaP256Sha256->jws()` is the
//! crate's `Algorithm::jws`, and no name is written twice.

use ext_php_rs::args::Arg;
use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::builders::FunctionBuilder;
use ext_php_rs::class::RegisteredClass;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::enum_::RegisteredEnum;
use ext_php_rs::exception::PhpException;
use ext_php_rs::flags::DataType;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ExecuteData;

use crate::cases;
use crate::failure;
use crate::number::whole;

/// A signature algorithm, by the name the crate gives it. Two are checked
/// and never made, as `signs()` says: RSA over SHA-1, which a TPM still
/// attests with, and ML-DSA, whose private keys are not read here. An
/// ECDSA signature is `r` and `s` at the full length of the curve, one
/// after the other, as JWS writes it.
#[php_enum]
#[php(name = "Lunarlight\\Crypto\\Algorithm")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Algorithm {
    /// HMAC over SHA-256.
    #[php(value = "HmacSha256")]
    HmacSha256,
    /// HMAC over SHA-384.
    #[php(value = "HmacSha384")]
    HmacSha384,
    /// HMAC over SHA-512.
    #[php(value = "HmacSha512")]
    HmacSha512,
    /// RSASSA-PKCS1-v1_5 over SHA-256.
    #[php(value = "RsaPkcs1Sha256")]
    RsaPkcs1Sha256,
    /// RSASSA-PKCS1-v1_5 over SHA-384.
    #[php(value = "RsaPkcs1Sha384")]
    RsaPkcs1Sha384,
    /// RSASSA-PKCS1-v1_5 over SHA-512.
    #[php(value = "RsaPkcs1Sha512")]
    RsaPkcs1Sha512,
    /// RSASSA-PKCS1-v1_5 over SHA-1, checked and never made.
    #[php(value = "RsaPkcs1Sha1")]
    RsaPkcs1Sha1,
    /// RSASSA-PSS over SHA-256.
    #[php(value = "RsaPssSha256")]
    RsaPssSha256,
    /// RSASSA-PSS over SHA-384.
    #[php(value = "RsaPssSha384")]
    RsaPssSha384,
    /// RSASSA-PSS over SHA-512.
    #[php(value = "RsaPssSha512")]
    RsaPssSha512,
    /// ECDSA on P-256 over SHA-256.
    #[php(value = "EcdsaP256Sha256")]
    EcdsaP256Sha256,
    /// ECDSA on P-256 over SHA-384, as a certificate may be signed.
    #[php(value = "EcdsaP256Sha384")]
    EcdsaP256Sha384,
    /// ECDSA on P-384 over SHA-256, as a certificate may be signed.
    #[php(value = "EcdsaP384Sha256")]
    EcdsaP384Sha256,
    /// ECDSA on P-384 over SHA-384.
    #[php(value = "EcdsaP384Sha384")]
    EcdsaP384Sha384,
    /// Ed25519, which hashes the message itself.
    #[php(value = "Ed25519")]
    Ed25519,
    /// ML-DSA-44 (FIPS 204), checked and never made.
    #[php(value = "MlDsa44")]
    MlDsa44,
    /// ML-DSA-65, checked and never made.
    #[php(value = "MlDsa65")]
    MlDsa65,
    /// ML-DSA-87, checked and never made.
    #[php(value = "MlDsa87")]
    MlDsa87,
}

impl Algorithm {
    /// Every case, in the order they are declared.
    const ALL: [Self; 18] = [
        Self::HmacSha256,
        Self::HmacSha384,
        Self::HmacSha512,
        Self::RsaPkcs1Sha256,
        Self::RsaPkcs1Sha384,
        Self::RsaPkcs1Sha512,
        Self::RsaPkcs1Sha1,
        Self::RsaPssSha256,
        Self::RsaPssSha384,
        Self::RsaPssSha512,
        Self::EcdsaP256Sha256,
        Self::EcdsaP256Sha384,
        Self::EcdsaP384Sha256,
        Self::EcdsaP384Sha384,
        Self::Ed25519,
        Self::MlDsa44,
        Self::MlDsa65,
        Self::MlDsa87,
    ];

    /// The crate's algorithm this case is.
    pub(crate) const fn read(self) -> lunarlight_crypto::Algorithm {
        use lunarlight_crypto::Algorithm as A;
        match self {
            Self::HmacSha256 => A::HmacSha256,
            Self::HmacSha384 => A::HmacSha384,
            Self::HmacSha512 => A::HmacSha512,
            Self::RsaPkcs1Sha256 => A::RsaPkcs1Sha256,
            Self::RsaPkcs1Sha384 => A::RsaPkcs1Sha384,
            Self::RsaPkcs1Sha512 => A::RsaPkcs1Sha512,
            Self::RsaPkcs1Sha1 => A::RsaPkcs1Sha1,
            Self::RsaPssSha256 => A::RsaPssSha256,
            Self::RsaPssSha384 => A::RsaPssSha384,
            Self::RsaPssSha512 => A::RsaPssSha512,
            Self::EcdsaP256Sha256 => A::EcdsaP256Sha256,
            Self::EcdsaP256Sha384 => A::EcdsaP256Sha384,
            Self::EcdsaP384Sha256 => A::EcdsaP384Sha256,
            Self::EcdsaP384Sha384 => A::EcdsaP384Sha384,
            Self::Ed25519 => A::Ed25519,
            Self::MlDsa44 => A::MlDsa44,
            Self::MlDsa65 => A::MlDsa65,
            Self::MlDsa87 => A::MlDsa87,
        }
    }

    /// The case that is the crate's `algorithm`.
    fn of(algorithm: lunarlight_crypto::Algorithm) -> Option<Self> {
        Self::ALL.into_iter().find(|case| case.read() == algorithm)
    }

    /// The case that is the crate's `algorithm`, which every algorithm the
    /// crate names has.
    ///
    /// # Errors
    ///
    /// An `Error` that names an algorithm PHP has no case for, which no build
    /// of the extension's own crate makes.
    pub(crate) fn of_crate(algorithm: lunarlight_crypto::Algorithm) -> Result<Self, PhpException> {
        Self::of(algorithm)
            .ok_or(algorithm)
            .map_err(uncased_algorithm)
    }

    /// The crate's algorithms `list` holds, in its order.
    ///
    /// # Errors
    ///
    /// A `TypeError` where one of them is no `Algorithm`.
    pub(crate) fn list(
        list: &ext_php_rs::types::ZendHashTable,
    ) -> Result<Vec<lunarlight_crypto::Algorithm>, PhpException> {
        list.values()
            .map(|algorithm| {
                let algorithm = algorithm.extract::<Self>();
                algorithm.map(Self::read).ok_or_else(|| {
                    failure::type_error("an algorithm is a Lunarlight\\Crypto\\Algorithm")
                })
            })
            .collect()
    }
}

/// The `Error` of an algorithm of the crate PHP has no case for, named as
/// the crate's `Debug` writes it. It is cold and passed by its name, so an
/// algorithm that has its case makes nothing of it.
#[cold]
pub(crate) fn uncased_algorithm(algorithm: lunarlight_crypto::Algorithm) -> PhpException {
    failure::uncased(format!("{algorithm:?}"))
}

/// The kind of key a signature is made or checked with, by its name in
/// every language. A curve is part of it.
#[php_enum]
#[php(name = "Lunarlight\\Crypto\\KeyKind")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    /// A secret both sides hold, for an HMAC.
    #[php(value = "shared")]
    Shared,
    /// An RSA key.
    #[php(value = "rsa")]
    Rsa,
    /// An elliptic curve key on P-256.
    #[php(value = "ec_p256")]
    EcP256,
    /// An elliptic curve key on P-384.
    #[php(value = "ec_p384")]
    EcP384,
    /// An Ed25519 key.
    #[php(value = "ed25519")]
    Ed25519,
    /// An ML-DSA-44 key (FIPS 204), of 1312 bytes.
    #[php(value = "ml_dsa_44")]
    MlDsa44,
    /// An ML-DSA-65 key, of 1952 bytes.
    #[php(value = "ml_dsa_65")]
    MlDsa65,
    /// An ML-DSA-87 key, of 2592 bytes.
    #[php(value = "ml_dsa_87")]
    MlDsa87,
}

impl KeyKind {
    /// The crate's kind this case is.
    pub(crate) const fn read(self) -> lunarlight_crypto::KeyKind {
        use lunarlight_crypto::{Curve as C, KeyKind as K};
        match self {
            Self::Shared => K::Shared,
            Self::Rsa => K::Rsa,
            Self::EcP256 => K::Ec(C::P256),
            Self::EcP384 => K::Ec(C::P384),
            Self::Ed25519 => K::Ed25519,
            Self::MlDsa44 => K::MlDsa44,
            Self::MlDsa65 => K::MlDsa65,
            Self::MlDsa87 => K::MlDsa87,
        }
    }

    /// The case that is the crate's `kind`, found by the name it has in
    /// every language.
    ///
    /// # Errors
    ///
    /// An `Error` that names a kind PHP has no case for, which no build of the
    /// extension's own crate makes.
    pub(crate) fn of(kind: lunarlight_crypto::KeyKind) -> Result<Self, PhpException> {
        failure::cased(kind.name())
    }
}

/// An elliptic curve a key is on, by the name a JWK's `crv` gives it.
#[php_enum]
#[php(name = "Lunarlight\\Crypto\\Curve")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Curve {
    /// NIST P-256, `secp256r1`.
    #[php(value = "P-256")]
    P256,
    /// NIST P-384, `secp384r1`.
    #[php(value = "P-384")]
    P384,
}

impl Curve {
    /// The crate's curve this case is.
    pub(crate) const fn read(self) -> lunarlight_crypto::Curve {
        match self {
            Self::P256 => lunarlight_crypto::Curve::P256,
            Self::P384 => lunarlight_crypto::Curve::P384,
        }
    }
}

/// Registers `Algorithm`, `KeyKind` and `Curve`, whose cases answer what
/// the crate answers of them.
///
/// # Errors
///
/// Where PHP refuses one, which it does only for a name in use.
pub(super) fn startup() -> ext_php_rs::error::Result<()> {
    let kind = || DataType::object(KeyKind::CLASS_NAME);
    let algorithm = || DataType::object(Algorithm::CLASS_NAME);
    let curve_methods = vec![
        FunctionBuilder::new("length", length).returns(DataType::Long, false, false),
        FunctionBuilder::new("kind", kind_of_curve).returns(kind(), false, false),
        FunctionBuilder::new("signatureFromDer", signature_from_der)
            .arg(Arg::new("der", DataType::String))
            .returns(DataType::String, false, true),
        FunctionBuilder::new("signatureToDer", signature_to_der)
            .arg(Arg::new("fixed", DataType::String))
            .returns(DataType::String, false, true),
    ];
    let kind_methods = vec![FunctionBuilder::new("curve", curve).returns(
        DataType::object(Curve::CLASS_NAME),
        false,
        true,
    )];
    cases::register_with::<Algorithm>(
        vec![
            FunctionBuilder::new("key", key).returns(kind(), false, false),
            FunctionBuilder::new("signs", signs).returns(DataType::Bool, false, false),
            FunctionBuilder::new("jws", jws).returns(DataType::String, false, true),
            FunctionBuilder::new("http", http).returns(DataType::String, false, true),
            FunctionBuilder::new("cose", cose).returns(DataType::Long, false, true),
            FunctionBuilder::new("fits", fits)
                .arg(Arg::new("kind", kind()))
                .returns(DataType::Bool, false, false),
        ],
        vec![
            FunctionBuilder::new("fromJws", from_jws)
                .arg(Arg::new("name", DataType::String))
                .returns(algorithm(), false, true),
            FunctionBuilder::new("fromHttp", from_http)
                .arg(Arg::new("name", DataType::String))
                .returns(algorithm(), false, true),
            FunctionBuilder::new("fromCose", from_cose)
                .arg(Arg::new("number", DataType::Long))
                .returns(algorithm(), false, true),
        ],
    )
    .and_then(|()| cases::register::<KeyKind>(kind_methods))
    .and_then(|()| cases::register::<Curve>(curve_methods))
}

/// Answers a method of a case of `T` that takes nothing with what
/// `method` answers of the case.
fn of_case<T: RegisteredEnum, A: IntoZval>(
    call: &mut ExecuteData,
    answered: &mut Zval,
    method: impl FnOnce(T) -> Result<A, PhpException>,
) {
    crate::fault::caught(|| {
        if call.parser().parse().is_err() {
            return;
        }
        let answer = cases::this::<T>(call).and_then(method);
        cases::answer(answered, answer);
    });
}

/// `Algorithm::key()`: the kind of key it signs and checks with.
extern "C" fn key(call: &mut ExecuteData, answered: &mut Zval) {
    of_case(call, answered, |case: Algorithm| {
        KeyKind::of(case.read().key())
    });
}

/// `Algorithm::signs()`: whether a signature is made under it here, and
/// not only checked.
extern "C" fn signs(call: &mut ExecuteData, answered: &mut Zval) {
    of_case(call, answered, |case: Algorithm| Ok(case.read().signs()));
}

/// `Algorithm::jws()`: the name JWS gives it, or `null` where it gives
/// none.
extern "C" fn jws(call: &mut ExecuteData, answered: &mut Zval) {
    of_case(call, answered, |case: Algorithm| Ok(case.read().jws()));
}

/// `Algorithm::http()`: the name HTTP Message Signatures give it, or
/// `null` where their registry has none.
extern "C" fn http(call: &mut ExecuteData, answered: &mut Zval) {
    of_case(call, answered, |case: Algorithm| Ok(case.read().http()));
}

/// `Algorithm::cose()`: the number COSE gives it, or `null` where it gives
/// none.
extern "C" fn cose(call: &mut ExecuteData, answered: &mut Zval) {
    of_case(call, answered, |case: Algorithm| Ok(case.read().cose()));
}

/// `Algorithm::fits()`: whether a key of `kind` is one it takes.
extern "C" fn fits(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        let algorithm = cases::this::<Algorithm>(call);
        let mut kind = Arg::new("kind", DataType::object(KeyKind::CLASS_NAME));
        if call.parser().arg(&mut kind).parse().is_err() {
            return;
        }
        let fits = algorithm.and_then(|algorithm| {
            let kind = cases::given::<KeyKind>(&mut kind, "kind")?;
            Ok(algorithm.read().fits(kind.read()))
        });
        cases::answer(answered, fits);
    });
}

/// Answers a static method of `Algorithm` that finds a case by its one
/// argument, `argument`, with the case `find` finds there, or `null`.
fn found<'a>(
    call: &'a mut ExecuteData,
    answered: &mut Zval,
    mut argument: Arg<'a>,
    find: impl FnOnce(&mut Arg<'_>) -> Result<Option<lunarlight_crypto::Algorithm>, PhpException>,
) {
    crate::fault::caught(|| {
        if call.parser().arg(&mut argument).parse().is_err() {
            return;
        }
        let found = find(&mut argument).map(|found| found.and_then(Algorithm::of));
        cases::answer(answered, found);
    });
}

/// `Algorithm::fromJws()`: the algorithm JWS names `name`, compared as it
/// is written; `Ed25519` is read as well as `EdDSA`.
extern "C" fn from_jws(call: &mut ExecuteData, answered: &mut Zval) {
    let name = Arg::new("name", DataType::String);
    found(call, answered, name, |name| {
        let name = cases::given::<&str>(name, "name")?;
        Ok(lunarlight_crypto::Algorithm::from_jws(name))
    });
}

/// `Algorithm::fromHttp()`: the algorithm HTTP Message Signatures name
/// `name`.
extern "C" fn from_http(call: &mut ExecuteData, answered: &mut Zval) {
    let name = Arg::new("name", DataType::String);
    found(call, answered, name, |name| {
        let name = cases::given::<&str>(name, "name")?;
        Ok(lunarlight_crypto::Algorithm::from_http(name))
    });
}

/// `Algorithm::fromCose()`: the algorithm COSE numbers `number`, those RFC
/// 9864 gives by curve among them.
extern "C" fn from_cose(call: &mut ExecuteData, answered: &mut Zval) {
    let number = Arg::new("number", DataType::Long);
    found(call, answered, number, |number| {
        let number = cases::given::<i64>(number, "number")?;
        Ok(lunarlight_crypto::Algorithm::from_cose(number))
    });
}

/// `KeyKind::curve()`: the curve a key of the kind is on, or `null` where
/// it is on none.
extern "C" fn curve(call: &mut ExecuteData, answered: &mut Zval) {
    of_case(call, answered, |case: KeyKind| {
        Ok(match case {
            KeyKind::EcP256 => Some(Curve::P256),
            KeyKind::EcP384 => Some(Curve::P384),
            _ => None,
        })
    });
}

/// `Curve::length()`: the bytes of one coordinate of a point, and of a
/// private key, on the curve.
extern "C" fn length(call: &mut ExecuteData, answered: &mut Zval) {
    of_case(call, answered, |case: Curve| {
        Ok(whole(case.read().length()))
    });
}

/// `Curve::kind()`: the kind of a key on the curve.
extern "C" fn kind_of_curve(call: &mut ExecuteData, answered: &mut Zval) {
    of_case(call, answered, |case: Curve| {
        KeyKind::of(lunarlight_crypto::KeyKind::Ec(case.read()))
    });
}

/// Answers a method of a `Curve` that turns a signature of one form into
/// the other, its one argument `name`, with what `turn` answers, or
/// `null` where it is no signature on the curve.
fn turned(
    call: &mut ExecuteData,
    answered: &mut Zval,
    name: &str,
    turn: impl FnOnce(lunarlight_crypto::Curve, &[u8]) -> Option<Vec<u8>>,
) {
    crate::fault::caught(|| {
        let curve = cases::this::<Curve>(call);
        let mut signature = Arg::new(name, DataType::String);
        if call.parser().arg(&mut signature).parse().is_err() {
            return;
        }
        let turned = curve.and_then(|curve| {
            let given = cases::given::<BinarySlice<u8>>(&mut signature, name)?;
            Ok(turn(curve.read(), given.into()).map(Binary::from))
        });
        cases::answer(answered, turned);
    });
}

/// `Curve::signatureFromDer()`: the ECDSA signature `der`, as X.509 and
/// COSE write one, as `r` and `s` at the length of the curve, or `null`
/// where it is no signature on the curve.
extern "C" fn signature_from_der(call: &mut ExecuteData, answered: &mut Zval) {
    turned(
        call,
        answered,
        "der",
        lunarlight_crypto::Curve::signature_from_der,
    );
}

/// `Curve::signatureToDer()`: the ECDSA signature `fixed`, `r` and `s` at
/// the length of the curve, as DER, or `null` where it is not as long as
/// a signature on the curve.
extern "C" fn signature_to_der(call: &mut ExecuteData, answered: &mut Zval) {
    turned(
        call,
        answered,
        "fixed",
        lunarlight_crypto::Curve::signature_to_der,
    );
}
