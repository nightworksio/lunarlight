//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

#[cfg(feature = "problem")]
use lunarlight_said::{Sentence, Whole};

/// A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.explained.certificate.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_certificate_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.certificate.what", "The certificate cannot be read.")
}

/// A revocation list is the certificates an authority has taken back.
///
/// `crypto.explained.certificate.what_list`
#[cfg(feature = "problem")]
pub(crate) const fn explained_certificate_what_list() -> Sentence<'static> {
    Sentence::plain("crypto.explained.certificate.what_list", "The revocation list cannot be read.")
}

/// A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.explained.certificate.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_certificate_means() -> Sentence<'static> {
    Sentence::plain("crypto.explained.certificate.means", "Nothing it says was believed.")
}

/// A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.explained.certificate.too_large`
#[cfg(feature = "problem")]
pub(crate) const fn explained_certificate_too_large() -> Sentence<'static> {
    Sentence::plain("crypto.explained.certificate.too_large", "Check that it is the certificate you meant, and give one at a time.")
}

/// A certificate says whose a key is, and is signed by its issuer. DER is the name of its form.
///
/// `crypto.explained.certificate.malformed`
#[cfg(feature = "problem")]
pub(crate) const fn explained_certificate_malformed() -> Sentence<'static> {
    Sentence::plain("crypto.explained.certificate.malformed", "Give the certificate as it was issued, whole, as DER.")
}

/// A certificate says whose a key is, and is signed by its issuer. RSA, EC, P-256, P-384, Ed25519 and ML-DSA are names.
///
/// `crypto.explained.certificate.unreadable_key`
#[cfg(feature = "problem")]
pub(crate) const fn explained_certificate_unreadable_key() -> Sentence<'static> {
    Sentence::plain("crypto.explained.certificate.unreadable_key", "Give a certificate of an RSA key, an EC key on P-256 or P-384, an Ed25519 key or an ML-DSA key.")
}

/// A certificate says whose a key is, and is signed by its issuer. RFC 5280 is the standard for certificates.
///
/// `crypto.explained.certificate.strict`
#[cfg(feature = "problem")]
pub(crate) const fn explained_certificate_strict() -> Sentence<'static> {
    Sentence::plain("crypto.explained.certificate.strict", "Read the certificate leniently, as RFC 5280 asks of a reader, or have its issuer write it as RFC 5280 has an authority write one.")
}

/// A certificate says whose a key is, and is signed by its issuer. Name constraints are the names an authority may vouch for. RFC 5280 is the standard for certificates.
///
/// `crypto.explained.certificate.names`
#[cfg(feature = "problem")]
pub(crate) const fn explained_certificate_names() -> Sentence<'static> {
    Sentence::plain("crypto.explained.certificate.names", "Have the certificate issued again by an authority that writes its names and its name constraints as RFC 5280 has them.")
}

/// A revocation list is the certificates an authority has taken back. DER is the name of its form.
///
/// `crypto.explained.certificate.unreadable_list`
#[cfg(feature = "problem")]
pub(crate) const fn explained_certificate_unreadable_list() -> Sentence<'static> {
    Sentence::plain("crypto.explained.certificate.unreadable_list", "Give the whole list as its authority publishes it, as DER, with the time the next one comes.")
}

/// A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.explained.chain.what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_chain_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.chain.what", "The certificates do not vouch for the key.")
}

/// A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.explained.chain.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_chain_means() -> Sentence<'static> {
    Sentence::plain("crypto.explained.chain.means", "Nothing signed by the key was believed.")
}

/// A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates.
///
/// `crypto.explained.chain.order`
#[cfg(feature = "problem")]
pub(crate) const fn explained_chain_order() -> Sentence<'static> {
    Sentence::plain("crypto.explained.chain.order", "Send the key's certificate first, then each authority's above it, and no more.")
}

/// A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates.
///
/// `crypto.explained.chain.out_of_date`
#[cfg(feature = "problem")]
pub(crate) const fn explained_chain_out_of_date() -> Sentence<'static> {
    Sentence::plain("crypto.explained.chain.out_of_date", "Check the clock; otherwise a certificate has expired, and the key has to be certified again.")
}

/// A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates.
///
/// `crypto.explained.chain.no_root`
#[cfg(feature = "problem")]
pub(crate) const fn explained_chain_no_root() -> Sentence<'static> {
    Sentence::plain("crypto.explained.chain.no_root", "Give the roots of whoever certifies these keys; a chain to no root given is never trusted.")
}

/// A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates.
///
/// `crypto.explained.chain.revoked`
#[cfg(feature = "problem")]
pub(crate) const fn explained_chain_revoked() -> Sentence<'static> {
    Sentence::plain("crypto.explained.chain.revoked", "Have the key certified again, and find out why its certificate or its authority's was taken back.")
}

/// A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates. A revocation list is the certificates an authority has taken back.
///
/// `crypto.explained.chain.revocation_unknown`
#[cfg(feature = "problem")]
pub(crate) const fn explained_chain_revocation_unknown() -> Sentence<'static> {
    Sentence::plain("crypto.explained.chain.revocation_unknown", "Fetch the revocation list of each certificate's issuer again, from where the certificate says it is, and hand over every one.")
}

/// A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates. Name constraints are the names an authority may vouch for.
///
/// `crypto.explained.chain.names`
#[cfg(feature = "problem")]
pub(crate) const fn explained_chain_names() -> Sentence<'static> {
    Sentence::plain("crypto.explained.chain.names", "Have the key certified for names its authorities may vouch for, or by an authority whose name constraints permit them.")
}

/// A chain is certificates each issued by the next one, up to a root that is trusted. An authority is one that issues certificates. RFC 5280 is the standard for certificates.
///
/// `crypto.explained.chain.reissue`
#[cfg(feature = "problem")]
pub(crate) const fn explained_chain_reissue() -> Sentence<'static> {
    Sentence::plain("crypto.explained.chain.reissue", "Have the key certified again by an authority whose chain is issued as RFC 5280 has it.")
}

/// A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.explained.made.means`
#[cfg(feature = "problem")]
pub(crate) const fn explained_made_means() -> Sentence<'static> {
    Sentence::plain("crypto.explained.made.means", "No certificate was made.")
}

/// A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.explained.made.no_name_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_made_no_name_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.made.no_name_what", "The certificate is made out to no one.")
}

/// A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.explained.made.no_name_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_made_no_name_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.made.no_name_todo", "Name each host and address the server is reached by, such as localhost and 127.0.0.1.")
}

/// A certificate says whose a key is, and is signed by its issuer. DNS is where the names of hosts are looked up.
///
/// `crypto.explained.made.name_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_made_name_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.made.name_what", "A name is not a host's name in DNS.")
}

/// A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.explained.made.name_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_made_name_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.made.name_todo", "Give each name as the host is looked up, such as example.org or *.example.org, without a trailing dot, in letters, digits and hyphens; give an address as an address.")
}

/// A certificate says whose a key is, and is signed by its issuer. The common name is a name within it.
///
/// `crypto.explained.made.common_name_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_made_common_name_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.made.common_name_what", "The common name cannot be written.")
}

/// A certificate says whose a key is, and is signed by its issuer. The common name is a name within it.
///
/// `crypto.explained.made.common_name_todo`
#[cfg(feature = "problem")]
pub(crate) fn explained_made_common_name_todo(most: impl Into<Whole>) -> Sentence<'static> {
    let most: Whole = most.into();
    let english = format!("Give a common name of one to {most} characters on one line, or none, and the first name is taken.");
    Sentence::new("crypto.explained.made.common_name_todo", english)
        .public("most", most)
}

/// A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.explained.made.dates_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_made_dates_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.made.dates_what", "The certificate's dates cannot be written.")
}

/// A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.explained.made.dates_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_made_dates_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.made.dates_todo", "Give a first date before the last, each between the years 0 and 9999, or none, and it holds from 1970 to the end of 9999.")
}

/// A certificate says whose a key is, and is signed by its issuer. An algorithm is a way to sign.
///
/// `crypto.explained.made.algorithm_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_made_algorithm_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.made.algorithm_what", "The certificate cannot be signed under that algorithm with this key.")
}

/// A certificate says whose a key is, and is signed by its issuer. RSA, PKCS#1 v1.5, ECDSA and Ed25519 are names of ways to sign.
///
/// `crypto.explained.made.algorithm_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_made_algorithm_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.made.algorithm_todo", "Choose RSA with PKCS#1 v1.5, ECDSA on the key's curve or Ed25519, as the key is, or none, and the key's own is taken.")
}

/// A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.explained.made.not_an_authority_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_made_not_an_authority_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.made.not_an_authority_what", "The certificate that was to issue it is no authority's.")
}

/// A certificate says whose a key is, and is signed by its issuer. The basic constraints and the key usage are parts of it.
///
/// `crypto.explained.made.not_an_authority_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_made_not_an_authority_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.made.not_an_authority_todo", "Give the certificate of an authority, whose basic constraints say it is one and whose key usage lets it sign certificates.")
}

/// A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.explained.made.unreadable_constraints_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_made_unreadable_constraints_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.made.unreadable_constraints_what", "What names the authority may vouch for cannot be read.")
}

/// A certificate says whose a key is, and is signed by its issuer. Name constraints are the names an authority may vouch for. RFC 5280 is the standard for certificates.
///
/// `crypto.explained.made.unreadable_constraints_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_made_unreadable_constraints_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.made.unreadable_constraints_todo", "Have the authority's certificate issued again with name constraints as RFC 5280 writes them.")
}

/// A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.explained.made.unpaired_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_made_unpaired_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.made.unpaired_what", "The authority's key is not its certificate's.")
}

/// A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.explained.made.unpaired_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_made_unpaired_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.made.unpaired_todo", "Give the private key the authority's certificate was issued for.")
}

/// A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.explained.made.outside_constraints_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_made_outside_constraints_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.made.outside_constraints_what", "The authority may not vouch for a name of the certificate.")
}

/// A certificate says whose a key is, and is signed by its issuer. Name constraints are the names an authority may vouch for.
///
/// `crypto.explained.made.outside_constraints_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_made_outside_constraints_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.made.outside_constraints_todo", "Make the certificate out to names the authority's name constraints permit, or issue it by another authority.")
}

/// A certificate says whose a key is, and is signed by its issuer.
///
/// `crypto.explained.made.unread_what`
#[cfg(feature = "problem")]
pub(crate) const fn explained_made_unread_what() -> Sentence<'static> {
    Sentence::plain("crypto.explained.made.unread_what", "The certificate would be one no reader takes.")
}

/// A certificate says whose a key is, and is signed by its issuer. RSA, EC, P-256, P-384 and Ed25519 are names.
///
/// `crypto.explained.made.unread_todo`
#[cfg(feature = "problem")]
pub(crate) const fn explained_made_unread_todo() -> Sentence<'static> {
    Sentence::plain("crypto.explained.made.unread_todo", "Make it out to fewer names, of a key of RSA, EC on P-256 or P-384, or Ed25519.")
}
