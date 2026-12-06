//! The PEM armour keys travel in (RFC 7468): DER in base64, between a
//! `BEGIN` and an `END` line that name what it is.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use zeroize::Zeroizing;

/// The label of a PKCS#8 private key's block.
pub(crate) const PRIVATE_KEY: &str = "PRIVATE KEY";
/// The label of a PKCS#1 RSA private key's block, which is how some
/// services hand out a key they made.
pub(crate) const RSA_PRIVATE_KEY: &str = "RSA PRIVATE KEY";
/// The label of a SEC1 elliptic curve private key's block (RFC 5915), which
/// is how `openssl ecparam -genkey` writes the key it makes.
pub(crate) const EC_PRIVATE_KEY: &str = "EC PRIVATE KEY";
/// The label of a `SubjectPublicKeyInfo`'s block.
pub(crate) const PUBLIC_KEY: &str = "PUBLIC KEY";
/// The label of a PKCS#1 RSA public key's block.
pub(crate) const RSA_PUBLIC_KEY: &str = "RSA PUBLIC KEY";

/// The DER bytes one line of a block holds: 64 characters of base64.
const LINE: usize = 48;

/// What opens and closes the line that begins a block.
const BEGIN: (&str, &str) = ("-----BEGIN ", "-----");
/// What opens and closes the line that ends a block.
const END: (&str, &str) = ("-----END ", "-----");

/// The PEM block of `der` labelled `label`, in a buffer of exactly its
/// size, so a private key's block leaves no copy of itself behind in memory
/// that was given back as it grew.
pub(crate) fn armour(der: &[u8], label: &str) -> Zeroizing<String> {
    let line = |(open, close): (&str, &str)| {
        open.len()
            .saturating_add(label.len())
            .saturating_add(close.len())
            .saturating_add(1)
    };
    let body = der
        .len()
        .div_ceil(3)
        .saturating_mul(4)
        .saturating_add(der.len().div_ceil(LINE));
    let mut out = Zeroizing::new(String::with_capacity(
        line(BEGIN).saturating_add(body).saturating_add(line(END)),
    ));
    for (at, (open, close)) in [BEGIN, END].into_iter().enumerate() {
        out.push_str(open);
        out.push_str(label);
        out.push_str(close);
        out.push('\n');
        if at == 0 {
            for chunk in der.chunks(LINE) {
                STANDARD.encode_string(chunk, &mut out);
                out.push('\n');
            }
        }
    }
    out
}

/// The label and the DER of the one PEM block that is the whole of `text`,
/// with only whitespace around it.
///
/// The body is decoded four characters at a time into a buffer allocated
/// once, at its largest size, so no other copy of a private key is left on
/// the heap. Text before or after the block is refused, and so is a second
/// block: either would let a file hold another key than the one that is
/// read. A block with headers, which is how an encrypted key is written,
/// is refused for its colon.
pub(crate) fn unarmour(text: &str) -> Option<(&str, Zeroizing<Vec<u8>>)> {
    let text = text.trim();
    let rest = text.strip_prefix(BEGIN.0)?;
    let (label, rest) = rest.split_once(BEGIN.1)?;
    let rest = rest.strip_suffix(END.1)?;
    let (inner, ending) = rest.rsplit_once(END.0)?;
    if ending != label || inner.contains("-----") {
        return None;
    }
    Some((label, decoded(inner)?))
}

/// The bytes `inner` holds in base64, read across any whitespace and ending
/// at its padding.
fn decoded(inner: &str) -> Option<Zeroizing<Vec<u8>>> {
    let mut der = Zeroizing::new(Vec::with_capacity((inner.len() / 4).saturating_mul(3)));
    let mut quad = Zeroizing::new([0; 4]);
    let mut bytes = Zeroizing::new([0; 3]);
    let mut held = 0;
    let mut padded = false;
    for byte in inner.bytes().filter(|byte| !byte.is_ascii_whitespace()) {
        if padded {
            return None;
        }
        *quad.get_mut(held)? = byte;
        held = held.saturating_add(1);
        if held == quad.len() {
            let decoded = STANDARD
                .decode_slice(quad.as_slice(), bytes.as_mut_slice())
                .ok()?;
            der.extend_from_slice(bytes.get(..decoded)?);
            padded = decoded < bytes.len();
            held = 0;
        }
    }
    (held == 0).then_some(der)
}

#[cfg(test)]
mod tests;
