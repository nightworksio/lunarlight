//! Which certificates a client accepts.

use std::sync::Arc;

use lunarlight_egress::{Identity, Pin, Policy, Roots};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{CryptoProvider, verify_tls12_signature, verify_tls13_signature};
use rustls::pki_types::pem::PemObject as _;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime};
use rustls::{
    CertificateError, ClientConfig, DigitallySignedStruct, RootCertStore, SignatureScheme,
};

use crate::error::BuildError;

/// The pin of the certificate whose DER encoding is `der`.
#[must_use]
pub fn pin(der: &[u8]) -> Pin {
    let digest = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, der);
    let mut bytes = [0; aws_lc_rs::digest::SHA256_OUTPUT_LEN];
    bytes.copy_from_slice(digest.as_ref());
    Pin::new(bytes)
}

/// TLS that accepts what `policy` does: the pinned certificates alone where
/// it pins any, and otherwise what the Mozilla roots or its own signed. It
/// shows the policy's identity to a service that asks who connects.
pub(crate) fn accepting(
    policy: &Policy,
    provider: CryptoProvider,
) -> Result<ClientConfig, BuildError> {
    let provider = Arc::new(provider);
    let config = ClientConfig::builder_with_provider(Arc::clone(&provider))
        .with_safe_default_protocol_versions()?;
    let config = match &policy.pins {
        Some(pins) => config
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(Pinned {
                pins: pins.clone(),
                provider,
            })),
        None => config.with_root_certificates(trusted(policy.roots.as_ref())?),
    };
    match &policy.identity {
        None => Ok(config.with_no_client_auth()),
        Some(identity) => {
            let (chain, key) = shown(identity)?;
            config
                .with_client_auth_cert(chain, key)
                .map_err(|error| BuildError::Identity {
                    reason: error.to_string(),
                })
        }
    }
}

/// The certificates and the key of `identity`, read from their PEM, once.
///
/// What is wrong with the key is said in words of this crate's own: a
/// reader's account of a key it could not read may quote a piece of it.
fn shown(
    identity: &Identity,
) -> Result<(Vec<CertificateDer<'static>>, PrivateKeyDer<'static>), BuildError> {
    let unread = |reason: String| BuildError::Identity { reason };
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
fn trusted(roots: Option<&Roots>) -> Result<RootCertStore, BuildError> {
    let mut trusted: RootCertStore = webpki_roots::TLS_SERVER_ROOTS.iter().cloned().collect();
    if let Some(roots) = roots {
        let unread = |reason: String| BuildError::Roots {
            origin: roots.origin.clone(),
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
            return Err(unread("there is no certificate in it".to_owned()));
        }
    }
    Ok(trusted)
}

/// A verifier that accepts only a pinned certificate, and still checks every
/// signature the handshake makes with it: the certificate is public, and only
/// the signature shows that whoever presents it holds its key.
#[derive(Debug)]
struct Pinned {
    pins: Vec<Pin>,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if self.pins.contains(&pin(end_entity)) {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(CertificateError::ApplicationVerificationFailure.into())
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

#[cfg(test)]
mod tests;
