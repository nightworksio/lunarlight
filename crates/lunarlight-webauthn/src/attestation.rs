//! The attestation object, and the formats its statement is checked in.
//!
//! A statement is read whole, as its format writes it: each member of the
//! type its format gives, none its format does not name, and a chain of
//! 1 to [`MOST_CHAIN`] certificates where it has one. Each format then
//! makes its own checks, in one order across the formats, so that every
//! implementation names the same refusal: the certificates are read, the
//! attestation's own certificate is held to what its format requires, the
//! authenticator's model it names is the authenticator data's, the
//! algorithm fits, what the format describes is of this key and this
//! ceremony, the signature holds, and last the chain is checked to the
//! relying party's roots for the format, or to those of the authenticator's
//! model where the relying party takes models, at the moment of the
//! ceremony.
//!
//! A `compound` statement is a list of 2 to [`MOST_STATEMENTS`] others,
//! each a map of its format's name and its statement and of a format
//! other than `compound`. Section 8.9 of Web Authentication leaves to the
//! relying party how many must hold; here every one must, each of a
//! format the relying party allows and checked as that format is, to its
//! roots, so that a statement the relying party would refuse alone is
//! not taken because another beside it holds. The list is read whole,
//! each statement's format read and allowed in turn, before any is
//! checked, and the record says what the most of them vouched for.

use jiff::Timestamp;
use lunarlight_cbor::{Document, Item, Limits};
use lunarlight_crypto::der::{self, Tag};
use lunarlight_crypto::x509::{BasicConstraints, Certificate, ChainError, Check, MOST_CHAIN};
use lunarlight_crypto::{Algorithm, CoseKey, Digest, KeyKind, PublicKey, Verifier};

use crate::error::{Error, Kind};
use crate::models::{Models, Named};
use crate::party::{Format, Keystore, RelyingParty, Unrooted};
use crate::record::Attestation;
use crate::status::StatusList;

mod android;
mod apple;
mod packed;
mod tpm;
mod u2f;

pub(crate) use android::{Description, described};
pub(crate) use apple::{NONCE, nonce};

/// The most statements a `compound` attestation carries: room for one of
/// each kind of key an authenticator may hold, with every statement's
/// chain checked, and no more.
pub const MOST_STATEMENTS: usize = 4;

/// The extension a certificate names its authenticator's model in
/// (`id-fido-gen-ce-aaguid`).
const AAGUID: &str = "1.3.6.1.4.1.45724.1.1.4";

/// The attestation object, read: its format's name, its statement as the
/// CBOR it is written in, and the authenticator data.
///
/// Each is copied out, as an item of a CBOR document lives no longer than
/// the document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AttestationObject {
    pub(crate) format: String,
    pub(crate) statement: Vec<u8>,
    pub(crate) auth_data: Vec<u8>,
}

impl AttestationObject {
    /// The attestation object `bytes` hold: a CBOR map of `fmt`, a text,
    /// `attStmt`, a map, or a list in its place where the format is
    /// `compound`, and
    /// `authData`, bytes, each once and nothing else, read within
    /// `lunarlight-cbor`'s own limits, and nothing after it.
    pub(crate) fn read(bytes: &[u8]) -> Result<Self, Error> {
        let document = Document::read(bytes, Limits::new())
            .map_err(|_| Error::new(Kind::AttestationObject))?;
        let members = document.root().map().ok_or(Kind::AttestationObject)?;
        let (mut format, mut statement, mut auth_data) = (None, None, None);
        for (name, value) in members {
            match name.text() {
                Some("fmt") => format = value.text(),
                Some("attStmt") => {
                    let shape = (value.map().is_some(), value.array().is_some());
                    statement = Some((value.raw(), shape));
                }
                Some("authData") => auth_data = value.bytes(),
                _ => return Err(Kind::AttestationObject.into()),
            }
        }
        let compound = format == Some(Format::Compound.name());
        let statement = statement.filter(|(_, (map, list))| if compound { *list } else { *map });
        match (format, statement.map(|(raw, _)| raw), auth_data) {
            (Some(format), Some(statement), Some(auth_data)) => Ok(Self {
                format: format.to_owned(),
                statement: statement.to_vec(),
                auth_data: auth_data.to_vec(),
            }),
            _ => Err(Kind::AttestationObject.into()),
        }
    }
}

/// What a statement is checked against: the ceremony's data, and the
/// passkey the authenticator data attests.
pub(crate) struct Signed<'a> {
    /// The authenticator data, as it is written.
    pub(crate) auth_data: &'a [u8],
    /// The SHA-256 of the client data.
    pub(crate) client_hash: &'a [u8],
    /// The SHA-256 of the relying party's id the authenticator data names.
    pub(crate) rp_id_hash: &'a [u8],
    /// The passkey's id.
    pub(crate) id: &'a [u8],
    /// The AAGUID of the authenticator's model.
    pub(crate) aaguid: &'a [u8; 16],
    /// The passkey's key.
    pub(crate) key: &'a CoseKey,
    /// The COSE number the passkey's key names its algorithm by.
    pub(crate) algorithm: i64,
}

impl Signed<'_> {
    /// What every format but `fido-u2f` signs or names: the authenticator
    /// data, then the SHA-256 of the client data.
    fn message(&self) -> Vec<u8> {
        [self.auth_data, self.client_hash].concat()
    }
}

/// What a chain is checked to, and what is taken of an attestation: the
/// roots the relying party gives for the format, whether a chain that
/// reaches none is taken, where an Android key may be kept and the status
/// list its chain is checked against, the models it takes in place of the
/// roots, with what the attestation names its own by, and the moment of the
/// ceremony.
#[derive(Clone, Copy)]
pub(crate) struct Trust<'a> {
    pub(crate) roots: &'a [Certificate],
    pub(crate) unrooted: Unrooted,
    pub(crate) keystore: Keystore,
    pub(crate) status_list: Option<&'a StatusList>,
    pub(crate) models: Option<(&'a Models, Named<'a>)>,
    pub(crate) now: Timestamp,
}

/// A statement's members, each read where it is written and is of its
/// type.
#[derive(Debug, Default)]
struct Statement<'d> {
    alg: Option<i128>,
    sig: Option<&'d [u8]>,
    x5c: Option<X5c<'d>>,
    ver: Option<&'d str>,
    cert_info: Option<&'d [u8]>,
    pub_area: Option<&'d [u8]>,
}

impl<'d> Statement<'d> {
    /// The members of `item`, a map, where each is one of `names` and of
    /// its type: `alg` an integer, `ver` a text, `x5c` 1 to [`MOST_CHAIN`]
    /// certificates' bytes, and the rest bytes.
    fn read(item: &Item<'d>, names: &[&str]) -> Result<Self, Error> {
        let members = item.map().ok_or(Kind::AttestationStatement)?;
        let mut statement = Self::default();
        for (name, value) in members {
            let name = name.text().filter(|name| names.contains(name));
            let read = match name.ok_or(Kind::AttestationStatement)? {
                "alg" => value
                    .integer()
                    .map(|alg| statement.alg = Some(alg.to_i128())),
                "sig" => value.bytes().map(|sig| statement.sig = Some(sig)),
                "x5c" => chain(&value).map(|x5c| statement.x5c = Some(x5c)),
                "ver" => value.text().map(|ver| statement.ver = Some(ver)),
                "certInfo" => value.bytes().map(|info| statement.cert_info = Some(info)),
                _ => value.bytes().map(|area| statement.pub_area = Some(area)),
            };
            read.ok_or(Kind::AttestationStatement)?;
        }
        Ok(statement)
    }
}

/// The certificates' bytes an `x5c` holds: the attestation's own, then
/// those of the authorities above it, [`MOST_CHAIN`] at most in all.
#[derive(Debug)]
pub(crate) struct X5c<'d> {
    pub(crate) own: &'d [u8],
    pub(crate) above: Vec<&'d [u8]>,
}

/// The `x5c` `item` is: a list of 1 to [`MOST_CHAIN`] certificates'
/// bytes, as every statement and App Attest's write one.
pub(crate) fn chain<'d>(item: &Item<'d>) -> Option<X5c<'d>> {
    let mut items = item.array()?;
    if items.len() > MOST_CHAIN {
        return None;
    }
    let own = items.next()?.bytes()?;
    let above = items
        .map(|certificate| certificate.bytes())
        .collect::<Option<_>>()?;
    Some(X5c { own, above })
}

impl RelyingParty {
    /// What a chain of `format` that attests `signed` is checked to at
    /// `now`.
    fn trust<'a>(&'a self, format: Format, signed: &Signed<'a>, now: Timestamp) -> Trust<'a> {
        Trust {
            roots: self.roots(format),
            unrooted: self.unrooted,
            keystore: self.keystore,
            status_list: self.status_list.as_ref(),
            models: self
                .models
                .as_ref()
                .map(|models| (models, Named::Aaguid(signed.aaguid))),
            now,
        }
    }
}

/// Checks the statement of `format`, written as `statement`, over
/// `signed`, each chain to the roots `party` gives for its format at
/// `now`, and says what it vouched for.
pub(crate) async fn checked<V: Verifier + ?Sized>(
    verifier: &V,
    format: Format,
    statement: &[u8],
    signed: &Signed<'_>,
    party: &RelyingParty,
    now: Timestamp,
) -> Result<Attestation, Error> {
    let document = Document::read(statement, Limits::new())
        .map_err(|_| Error::new(Kind::AttestationStatement))?;
    let root = document.root();
    if format != Format::Compound {
        return single(
            verifier,
            format,
            &root,
            signed,
            &party.trust(format, signed, now),
        )
        .await;
    }
    let mut vouched = Attestation::None;
    for (format, statement) in compound(&root, party)? {
        let trust = party.trust(format, signed, now);
        let attested = single(verifier, format, &statement, signed, &trust).await?;
        // Each strength is one attestation's, so of two that are as strong
        // either is the answer.
        vouched = std::cmp::max_by_key(vouched, attested, |attestation| attestation.strength());
    }
    Ok(vouched)
}

/// The statements of the `compound` statement `root`, each with its
/// format: a list of 2 to [`MOST_STATEMENTS`] maps of `fmt`, a text, and
/// `attStmt`, a map, each once and nothing else, each of a format read
/// here that is not `compound` and that `party` allows.
fn compound<'d>(root: &Item<'d>, party: &RelyingParty) -> Result<Vec<(Format, Item<'d>)>, Error> {
    let items = root.array().ok_or(Kind::AttestationStatement)?;
    if !(2..=MOST_STATEMENTS).contains(&items.len()) {
        return Err(Kind::AttestationStatement.into());
    }
    let mut statements = Vec::with_capacity(items.len());
    for item in items {
        let members = item.map().ok_or(Kind::AttestationStatement)?;
        let (mut name, mut statement) = (None, None);
        for (member, value) in members {
            match member.text() {
                Some("fmt") => name = value.text(),
                Some("attStmt") => statement = value.map().map(|_| value),
                _ => return Err(Kind::AttestationStatement.into()),
            }
        }
        let (Some(name), Some(statement)) = (name, statement) else {
            return Err(Kind::AttestationStatement.into());
        };
        let format = Format::named(name).ok_or(Kind::UnsupportedFormat)?;
        if format == Format::Compound {
            return Err(Kind::AttestationStatement.into());
        }
        if !party.formats.contains(&format) {
            return Err(Kind::FormatNotAllowed.into());
        }
        statements.push((format, statement));
    }
    Ok(statements)
}

/// Checks the statement `root` of `format`, which is not `compound`, over
/// `signed`, its chain to what `trust` gives, and says what it vouched
/// for.
///
/// A relying party that takes models takes only what a root of one vouches
/// for, so a passkey's word for itself, which names whatever model it
/// likes, is refused then, in every statement of a `compound` one too.
async fn single<V: Verifier + ?Sized>(
    verifier: &V,
    format: Format,
    root: &Item<'_>,
    signed: &Signed<'_>,
    trust: &Trust<'_>,
) -> Result<Attestation, Error> {
    let attested = match format {
        // `compound` never comes here, as `checked` takes it apart into
        // statements of other formats, and would hold none of its own.
        Format::None | Format::Compound => {
            Statement::read(root, &[])?;
            Ok(Attestation::None)
        }
        Format::Packed => {
            let statement = Statement::read(root, &["alg", "sig", "x5c"])?;
            packed::checked(verifier, &statement, signed, trust).await
        }
        Format::Tpm => {
            let names = ["ver", "alg", "x5c", "sig", "certInfo", "pubArea"];
            let statement = Statement::read(root, &names)?;
            tpm::checked(verifier, &statement, signed, trust).await
        }
        Format::AndroidKey => {
            let statement = Statement::read(root, &["alg", "sig", "x5c"])?;
            android::checked(verifier, &statement, signed, trust).await
        }
        Format::FidoU2f => {
            let statement = Statement::read(root, &["sig", "x5c"])?;
            u2f::checked(verifier, &statement, signed, trust).await
        }
        Format::Apple => {
            let statement = Statement::read(root, &["x5c"])?;
            apple::checked(verifier, &statement, signed, trust).await
        }
    }?;
    let of_a_model = matches!(
        attested,
        Attestation::Certified | Attestation::CertifiedExpired
    );
    if trust.models.is_some() && !of_a_model {
        return Err(Kind::Model.into());
    }
    Ok(attested)
}

/// The certificates of an `x5c`, read: the attestation's own, and the
/// whole chain, that one first.
pub(crate) fn certificates(x5c: &X5c<'_>) -> Result<(Certificate, Vec<Certificate>), Error> {
    let own = Certificate::read(x5c.own).map_err(Error::certificate)?;
    let mut chain = vec![own.clone()];
    for der in &x5c.above {
        chain.push(Certificate::read(der).map_err(Error::certificate)?);
    }
    Ok((own, chain))
}

/// Whether the AAGUID `own` names, where it names one, is `aaguid`: an
/// `OCTET STRING` of 16 bytes inside the extension's own.
fn same_model(own: &Certificate, aaguid: &[u8; 16]) -> Result<(), Error> {
    match own.extension(AAGUID) {
        Some(extension) if der::whole(extension.value(), Tag::OCTET_STRING) != Some(aaguid) => {
            Err(Kind::Aaguid.into())
        }
        _ => Ok(()),
    }
}

/// Whether an AAGUID extension `own` carries is one a reader that does not
/// understand it may pass over, as Web Authentication requires.
fn aaguid_not_critical(own: &Certificate) -> bool {
    own.extension(AAGUID)
        .is_none_or(|extension| !extension.critical())
}

/// The algorithm the COSE number `alg` names, where it signs with a key of
/// `key`'s kind: RSA over SHA-1 only where `sha1` says a TPM's attestation
/// may be signed with it.
fn signing_algorithm(alg: i128, key: &PublicKey, sha1: bool) -> Result<Algorithm, Error> {
    i64::try_from(alg)
        .ok()
        .and_then(Algorithm::from_cose)
        .filter(|algorithm| algorithm.fits(key.kind()))
        .filter(|algorithm| sha1 || *algorithm != Algorithm::RsaPkcs1Sha1)
        .ok_or_else(|| Error::new(Kind::AttestationAlgorithm))
}

/// Checks the attestation's signature `signature` of `message` by `key`
/// under `algorithm`.
async fn signed_by<V: Verifier + ?Sized>(
    verifier: &V,
    algorithm: Algorithm,
    key: &PublicKey,
    message: &[u8],
    signature: &[u8],
) -> Result<(), Error> {
    if holds(verifier, algorithm, key, message, signature).await? {
        Ok(())
    } else {
        Err(Kind::AttestationSignature.into())
    }
}

/// What `chain` vouches for, checked to `trust`'s roots, with the dates of
/// the attestation's own certificate set aside where `dated` is false, as
/// only an Android key's are, whose factory's certificates hold past their
/// end as [`android::past_its_end`] says:
/// [`Attestation::Certified`] where it reaches one of them, and
/// [`Attestation::Uncertified`] where it reaches none and the relying party
/// allows that. A relying party that takes models has it checked to the
/// roots of the attestation's own.
pub(crate) async fn rooted<V: Verifier + ?Sized>(
    verifier: &V,
    trust: &Trust<'_>,
    chain: &[Certificate],
    dated: bool,
) -> Result<Attestation, Error> {
    if let Some((models, named)) = trust.models {
        let anchors = models.roots_for(named, trust.now)?;
        let (chain, roots) = anchored(chain, anchors);
        return if chain.is_empty() {
            Ok(Attestation::Certified)
        } else {
            reached(verifier, trust, &roots, chain, dated).await
        };
    }
    reached(verifier, trust, trust.roots, chain, dated).await
}

/// The certificates of `chain` below the first of `anchors` in it, and the
/// anchors that may vouch for another certificate: every one but those that
/// say they are no authority, which stand for themselves alone.
fn anchored(
    chain: &[Certificate],
    mut anchors: Vec<Certificate>,
) -> (&[Certificate], Vec<Certificate>) {
    let below = chain
        .iter()
        .position(|certificate| anchors.contains(certificate))
        .unwrap_or(chain.len());
    anchors.retain(|anchor| {
        anchor
            .basic_constraints()
            .is_none_or(BasicConstraints::authority)
    });
    (chain.get(..below).unwrap_or(chain), anchors)
}

/// What `chain` vouches for, checked to `roots` alone, as [`rooted`] says.
async fn reached<V: Verifier + ?Sized>(
    verifier: &V,
    trust: &Trust<'_>,
    roots: &[Certificate],
    chain: &[Certificate],
    dated: bool,
) -> Result<Attestation, Error> {
    let check = Check::new(roots, trust.now);
    let check = if dated {
        check
    } else {
        check.ignoring_the_keys_dates()
    };
    let checked = check.verify(&verifier, chain).await;
    // Whether a root signed it is not known where nobody checks the algorithm
    // it is signed under, which a party that takes one with no root takes too.
    let rootless = matches!(
        checked,
        Err(ChainError::NoRoot | ChainError::UnsupportedAlgorithm)
    );
    if rootless && trust.unrooted == Unrooted::Allowed {
        return Ok(Attestation::Uncertified);
    }
    match checked {
        Ok(()) => Ok(Attestation::Certified),
        Err(ChainError::OutOfDate) if !dated => {
            let listed = trust.status_list.is_some();
            android::past_its_end(verifier, (roots, trust.now), chain, listed)
                .await
                .ok_or(Error::chain(ChainError::OutOfDate))
        }
        Err(ChainError::NoRoot) => Err(Kind::NoRoot.into()),
        Err(error) => Err(Error::chain(error)),
    }
}

/// The SHA-256 of `bytes`.
fn sha256(bytes: &[u8]) -> [u8; 32] {
    *Digest::of(bytes).as_bytes()
}

/// Whether `signature` is `key`'s of `message`, under `algorithm`.
///
/// Web Authentication writes an ECDSA signature as DER, and the ports take
/// `r` and `s` at the length of the curve, so it is converted here; one
/// that is not DER does not hold.
pub(crate) async fn holds<V: Verifier + ?Sized>(
    verifier: &V,
    algorithm: Algorithm,
    key: &PublicKey,
    message: &[u8],
    signature: &[u8],
) -> Result<bool, Error> {
    let signature = match key.kind() {
        KeyKind::Ec(curve) => match curve.signature_from_der(signature) {
            Some(fixed) => fixed,
            None => return Ok(false),
        },
        _ => signature.to_vec(),
    };
    verifier
        .verify(algorithm, key.into(), message, &signature)
        .await
        .map_err(Error::unverifiable)
}

#[cfg(test)]
mod tests;
