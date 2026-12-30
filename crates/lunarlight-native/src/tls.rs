//! Which certificates a client accepts, and which it shows.

use std::error::Error;
use std::fmt;
use std::sync::Arc;

use lunarlight_crypto::der::{self, Reader, Tag};
use lunarlight_secret::Secret;
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, verify_tls12_signature, verify_tls13_signature};
use rustls::pki_types::pem::PemObject as _;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime};
use rustls::{
    CertificateError, ClientConfig, DigitallySignedStruct, RootCertStore, SignatureScheme,
};

/// The bytes of a pin: a SHA-256.
pub const PIN: usize = aws_lc_rs::digest::SHA256_OUTPUT_LEN;

/// The pin of the certificate whose DER encoding is `der`: the SHA-256 of
/// it, whole.
#[must_use]
pub fn pin(der: &[u8]) -> [u8; PIN] {
    let digest = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, der);
    let mut bytes = [0; PIN];
    bytes.copy_from_slice(digest.as_ref());
    bytes
}

/// What a client's TLS accepts and shows, as its adapter's configuration
/// says.
///
/// Every field is plain, so an adapter of any configuration hands it over:
/// `Accepting { roots: Some(roots), ..Accepting::PUBLIC }`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accepting<'a> {
    /// The certificate authorities trusted beside Mozilla's.
    pub roots: Option<Roots<'a>>,
    /// The certificates accepted, each by its [`pin`], in place of any an
    /// authority signed. A pin trusts no root, so where there are pins the
    /// roots are not asked. A pinned certificate is taken whatever name it
    /// is for and whatever its dates say, past its end too: the pin names
    /// the one certificate, and its owner rotates it. An empty list accepts
    /// no certificate at all: a list that came out empty is a mistake, and
    /// reading it as no pins would trust every authority there is.
    ///
    /// A pinned certificate is still held to its dates: one whose end has
    /// passed, or whose start has not come, is refused, so a pin left in
    /// place past its certificate's life is found at once. The name it is
    /// for is not asked, as a pin names the one certificate itself.
    pub pins: Option<Vec<[u8; PIN]>>,
    /// The certificate shown to a service that asks who connects.
    pub identity: Option<Identity<'a>>,
}

impl Accepting<'_> {
    /// What an authority Mozilla trusts signed, with nothing shown.
    pub const PUBLIC: Self = Self {
        roots: None,
        pins: None,
        identity: None,
    };
}

#[cfg(feature = "policy")]
impl<'a> Accepting<'a> {
    /// What `policy` accepts and shows: its roots, its pins and its
    /// identity, each as the policy holds it.
    #[must_use]
    pub fn of(policy: &'a lunarlight_egress::Policy) -> Self {
        Self {
            roots: policy.roots.as_ref().map(|roots| Roots {
                origin: &roots.origin,
                pem: &roots.pem,
            }),
            pins: policy
                .pins
                .as_ref()
                .map(|pins| pins.iter().map(lunarlight_egress::Pin::digest).collect()),
            identity: policy.identity.as_ref().map(|identity| Identity {
                chain: &identity.chain,
                key: &identity.key,
            }),
        }
    }

    /// What a proxy that `policy` reaches over TLS is accepted by: its
    /// roots, beside Mozilla's, and nothing else of the host's.
    ///
    /// A pin is the certificate of the host a connection is for, which no
    /// proxy shows, and the identity says who connects to that host, which
    /// is not the proxy's to be told: a proxy that showed the host's pinned
    /// certificate, or was shown the client's, would be taken for the host.
    #[must_use]
    pub fn proxy_of(policy: &'a lunarlight_egress::Policy) -> Self {
        Self {
            roots: Self::of(policy).roots,
            ..Self::PUBLIC
        }
    }
}

/// Certificate authorities in PEM, for a service whose certificate its own
/// company signed, and where they were read from, for the error that says
/// they could not be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Roots<'a> {
    /// Where they were read from, as an error names it: a file, a setting.
    pub origin: &'a str,
    /// The certificates, in PEM.
    pub pem: &'a str,
}

/// A certificate and its key: a client's, shown to a service that asks who
/// connects, or a server's, shown to whoever connects.
///
/// The key stays a [`Secret`] until it is read, once, into the form rustls
/// holds a key in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Identity<'a> {
    /// The certificate, and after it any between it and the authority that
    /// signed it, in PEM.
    pub chain: &'a str,
    /// Its private key in PEM: PKCS #8, SEC 1 or PKCS #1.
    pub key: &'a Secret<String>,
}

/// TLS that accepts what `accepting` does: the pinned certificates alone
/// where it pins any, and otherwise what the Mozilla roots or its own
/// signed. It shows its identity to a service that asks who connects.
///
/// # Errors
///
/// Where the roots or the identity cannot be read, or rustls cannot be set
/// up with them, as [`TlsError`] says.
pub fn client(accepting: &Accepting<'_>) -> Result<ClientConfig, TlsError> {
    made(accepting, rustls::crypto::aws_lc_rs::default_provider())
}

/// [`client`], over `provider`.
fn made(accepting: &Accepting<'_>, provider: CryptoProvider) -> Result<ClientConfig, TlsError> {
    let provider = Arc::new(provider);
    let config = ClientConfig::builder_with_provider(Arc::clone(&provider))
        .with_safe_default_protocol_versions()
        .map_err(|error| TlsError::Unmade {
            reason: error.to_string(),
        })?;
    let config = match &accepting.pins {
        Some(pins) => config
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(Pinned {
                pins: pins.clone(),
                provider,
            })),
        None => config.with_root_certificates(trusted(accepting.roots)?),
    };
    match accepting.identity {
        None => Ok(config.with_no_client_auth()),
        Some(identity) => {
            let (chain, key) = shown(identity, |reason| TlsError::Identity { reason })?;
            config
                .with_client_auth_cert(chain, key)
                .map_err(|error| TlsError::Identity {
                    reason: error.to_string(),
                })
        }
    }
}

/// The certificates and the key of `identity`, read from their PEM, once.
///
/// What is wrong with the key is said in words of this crate's own: a
/// reader's account of a key it could not read may quote a piece of it.
pub(crate) fn shown(
    identity: Identity<'_>,
    unread: fn(String) -> TlsError,
) -> Result<(Vec<CertificateDer<'static>>, PrivateKeyDer<'static>), TlsError> {
    let chain: Vec<CertificateDer<'static>> =
        CertificateDer::pem_slice_iter(identity.chain.as_bytes())
            .collect::<Result<_, _>>()
            .map_err(|error| unread(error.to_string()))?;
    if chain.is_empty() {
        return Err(unread("there is no certificate in its chain".to_owned()));
    }
    let key = PrivateKeyDer::from_pem_slice(identity.key.expose().as_bytes())
        .map_err(|_| unread("its key is no private key in PEM".to_owned()))?;
    Ok((chain, key))
}

/// The Mozilla roots, and `roots` beside them.
fn trusted(roots: Option<Roots<'_>>) -> Result<RootCertStore, TlsError> {
    let public: RootCertStore = webpki_roots::TLS_SERVER_ROOTS.iter().cloned().collect();
    match roots {
        Some(roots) => beside(public, roots),
        None => Ok(public),
    }
}

/// `trusted`, and `roots` beside them.
pub(crate) fn beside(
    mut trusted: RootCertStore,
    roots: Roots<'_>,
) -> Result<RootCertStore, TlsError> {
    let unread = |reason: String| TlsError::Roots {
        origin: roots.origin.to_owned(),
        reason,
    };
    let held = trusted.len();
    for certificate in CertificateDer::pem_slice_iter(roots.pem.as_bytes()) {
        let certificate = certificate.map_err(|error| unread(error.to_string()))?;
        trusted
            .add(certificate)
            .map_err(|error| unread(error.to_string()))?;
    }
    if trusted.len() == held {
        return Err(unread("there is no certificate in them".to_owned()));
    }
    Ok(trusted)
}

/// A verifier that accepts only a pinned certificate within its dates, and
/// still checks every signature the handshake makes with it: the certificate
/// is public, and only the signature shows that whoever presents it holds its
/// key.
#[derive(Debug)]
struct Pinned {
    pins: Vec<[u8; PIN]>,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if !self.pins.contains(&pin(end_entity)) {
            return Err(CertificateError::ApplicationVerificationFailure.into());
        }
        let (first, last) = dates(end_entity).ok_or(CertificateError::BadEncoding)?;
        // A moment past what a second count holds is past every end.
        let now = i64::try_from(now.as_secs()).unwrap_or(i64::MAX);
        if now < first {
            Err(CertificateError::NotValidYet.into())
        } else if now > last {
            Err(CertificateError::Expired.into())
        } else {
            Ok(ServerCertVerified::assertion())
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        let algorithms = &self.provider.signature_verification_algorithms;
        verify_tls12_signature(message, cert, dss, algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        let algorithms = &self.provider.signature_verification_algorithms;
        verify_tls13_signature(message, cert, dss, algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// The first and the last second the certificate `shown` holds, both
/// included, in seconds since the Unix epoch.
///
/// Only what comes before its dates is walked, so a certificate of any key
/// is read: a pin is what trusts it, and its key is the handshake's to check.
fn dates(shown: &[u8]) -> Option<(i64, i64)> {
    let mut certificate = Reader::new(der::whole(shown, Tag::SEQUENCE)?);
    let mut signed = Reader::new(certificate.element(Tag::SEQUENCE)?);
    signed.optional(Tag::explicit(0));
    // Its serial number, the algorithm it is signed with and its issuer.
    signed.element(Tag::INTEGER)?;
    signed.element(Tag::SEQUENCE)?;
    signed.element(Tag::SEQUENCE)?;
    let mut validity = Reader::new(signed.element(Tag::SEQUENCE)?);
    let first = moment(&mut validity)?;
    let last = moment(&mut validity)?;
    validity.end()?;
    Some((first, last))
}

/// The instant the seconds of a certificate's dates are counted from.
const EPOCH: jiff::civil::DateTime = jiff::civil::date(1970, 1, 1).at(0, 0, 0, 0);

/// The moment the next element of `reader` writes, in seconds since the Unix
/// epoch: a `UTCTime` of `YYMMDDHHMMSSZ`, whose years from 50 are of the
/// 1900s, or a `GeneralizedTime` of `YYYYMMDDHHMMSSZ`, each in whole seconds
/// of UTC, as RFC 5280 has a certificate write them.
fn moment(reader: &mut Reader<'_>) -> Option<i64> {
    let century = reader.peek()? == Tag::UTC_TIME;
    let written = reader.element(if century {
        Tag::UTC_TIME
    } else {
        Tag::GENERALIZED_TIME
    })?;
    let digits = written.strip_suffix(b"Z")?;
    let text = std::str::from_utf8(digits).ok()?;
    if !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let (year, rest) = if century {
        let year: i16 = text.get(..2)?.parse().ok()?;
        let first = if year >= 50 { 1900 } else { 2000 };
        (first + year, text.get(2..)?)
    } else {
        (text.get(..4)?.parse().ok()?, text.get(4..)?)
    };
    if rest.len() != 10 {
        return None;
    }
    let part = |at: usize| rest.get(at..at + 2)?.parse::<i8>().ok();
    let written =
        jiff::civil::DateTime::new(year, part(0)?, part(2)?, part(4)?, part(6)?, part(8)?, 0);
    // Counted by the calendar: the last day of 9999, which a certificate
    // writes for no end at all (RFC 5280, 4.1.2.5), is past the last instant
    // a `Timestamp` holds.
    Some(written.ok()?.duration_since(EPOCH).as_secs())
}

/// Why TLS could not be made.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum TlsError {
    /// The certificate authorities trusted beside the public ones cannot be
    /// read.
    Roots {
        /// Where they were read from.
        origin: String,
        /// Why they cannot be read.
        reason: String,
    },
    /// The certificate shown, or its key, cannot be read.
    Identity {
        /// Why, without the key.
        reason: String,
    },
    /// The certificate a server shows, or its key, cannot be read.
    Certificate {
        /// Why, without the key.
        reason: String,
    },
    /// rustls could not be set up as asked.
    Unmade {
        /// Why.
        reason: String,
    },
}

impl TlsError {
    /// The reason's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Roots { .. } => "roots",
            Self::Identity { .. } => "identity",
            Self::Certificate { .. } => "certificate",
            Self::Unmade { .. } => "unmade",
        }
    }
}

impl fmt::Display for TlsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Roots { origin, reason } => {
                write!(
                    f,
                    "the certificate authorities in {origin} could not be read: {reason}"
                )
            }
            Self::Identity { reason } => {
                write!(f, "the client's certificate could not be read: {reason}")
            }
            Self::Certificate { reason } => {
                write!(f, "the server's certificate could not be read: {reason}")
            }
            Self::Unmade { reason } => write!(f, "TLS could not be set up: {reason}"),
        }
    }
}

impl Error for TlsError {}

#[cfg(test)]
mod tests;
