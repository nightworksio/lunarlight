//! What the tests of more than one module make: certificates, and PEM.

use rustls::pki_types::CertificateDer;

/// `der` in PEM, as a certificate.
pub(crate) fn pem(der: &[u8]) -> String {
    pem_as("CERTIFICATE", der)
}

/// `der` in PEM, under `label`.
pub(crate) fn pem_as(label: &str, der: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = format!("-----BEGIN {label}-----\n");
    for group in der.chunks(3) {
        let byte = |at: usize| u32::from(group.get(at).copied().unwrap_or(0));
        let bits = byte(0) << 16 | byte(1) << 8 | byte(2);
        for (at, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            let digit = DIGITS[(bits >> shift & 63) as usize];
            text.push(if at > group.len() {
                '='
            } else {
                char::from(digit)
            });
        }
    }
    text + &format!("\n-----END {label}-----\n")
}

/// A certificate for `name` and its key, made for one test.
pub(crate) struct Made {
    pub(crate) der: CertificateDer<'static>,
    pub(crate) key: Vec<u8>,
}

pub(crate) fn made(name: &str) -> Made {
    let made = rcgen::generate_simple_self_signed([name.to_owned()]).unwrap();
    Made {
        der: made.cert.der().clone(),
        key: made.signing_key.serialize_der(),
    }
}
