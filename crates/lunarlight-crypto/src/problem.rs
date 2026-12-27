//! A key that cannot be read, a signature or a sealed value that cannot be
//! made, a token that is refused, a VAPID token that cannot be signed, a
//! certificate that cannot be read, trusted or made, and a password hash
//! that cannot be read or made, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::jws::JwsError;
use crate::password::PasswordError;
use crate::pem::PemError;
use crate::vapid::VapidError;
use crate::x509::{ChainError, MOST_COMMON_NAME, MadeError, X509Error};
use crate::{CryptoError, KeyError, Reason};

/// What it means that a key cannot be read.
const UNREAD: &str = "Nothing was signed, checked or sealed with it.";

impl Explain for KeyError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self.reason() {
            Reason::Armour => {
                "Give the key as one PEM block, such as a PRIVATE KEY or a PUBLIC KEY, with no text around it and no password on it."
            }
            Reason::Encoding | Reason::Json => {
                "Copy the key again from where it was made, whole, in the form it was given in."
            }
            Reason::Unsupported => {
                "Give an RSA key, an EC key on P-256 or P-384, an Ed25519 key, or a shared secret."
            }
            Reason::Invalid => "Make a new key with a tool that writes keys, and give that one.",
            Reason::TooLarge => "Check that it is the key you meant, and give one key at a time.",
        };
        Problem::new(code, "The key cannot be read.", UNREAD, todo).with_detail(&self.to_string())
    }
}

impl Explain for CryptoError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::WrongKey { .. } => (
                "The key is not one for this algorithm.",
                "Nothing was signed or checked with it.",
                "Give a key of the kind the algorithm takes, or choose the algorithm the key was made for.",
            ),
            Self::Refused { .. } => (
                "The key is refused.",
                "Nothing was signed, checked, agreed or sealed with it.",
                "Make a new key of a common size with a tool that writes keys, such as RSA of 2048 to 4096 bits or EC on P-256, and give that one.",
            ),
            Self::Unsupported { .. } => (
                "The algorithm is not supported here.",
                "Nothing was signed or checked.",
                "Choose another algorithm, or an implementation that supports this one.",
            ),
            Self::UnsupportedKey { .. } => (
                "The kind of key is not supported here.",
                "No public key was given for it.",
                "Give a key of another kind, or choose an implementation built with this one.",
            ),
            // The key was never used: what to do is what a key that
            // cannot be read asks.
            Self::Unread(error) => return error.explain(code),
            Self::Unsealable { .. } => (
                "Nothing can be sealed here.",
                "The value was not sealed, and nothing was stored.",
                "Seal it on a host that has a source of random bytes.",
            ),
            Self::Unsealed { .. } => (
                "The sealed value cannot be opened.",
                "It was sealed under another key, for another purpose or bound to other data, or it was changed since.",
                "Check that the key is the one it was sealed under; if the key was replaced, seal the value again.",
            ),
            Self::TooLong { .. } => (
                "The value is too long to be sealed.",
                "Nothing was sealed or sent.",
                "Send less in the message, or less padding, and fetch the rest when it arrives.",
            ),
            Self::Uncodable => (
                "The body cannot be coded as asked.",
                "Nothing was sealed, and nothing was drawn for it.",
                "Code it in records of at least 18 bytes, under a key id of at most 255 bytes.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

impl Explain for JwsError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Malformed => (
                "The token is not a signed token in its compact form.",
                "Send the token as it was issued, whole: three parts in base64url joined by dots.",
            ),
            Self::Algorithm => (
                "The token is signed in a way that is not accepted.",
                "Have the issuer sign with an algorithm that is accepted here.",
            ),
            Self::Critical => (
                "The token asks for an extension that is not understood here.",
                "Have the issuer sign without critical extensions: a header that marks a member with `crit` is never accepted.",
            ),
            Self::UnknownKey => (
                "The token names a key that is not among the keys given.",
                "Fetch the issuer's keys again, and not more often than once in a while: anyone can name a key that does not exist.",
            ),
            Self::UnfitKey => (
                "The key the token names is not one for its algorithm.",
                "Check that the issuer's keys say what each is for, and that the token is signed with the algorithm of its key.",
            ),
            Self::UnusableKey => (
                "The key the token names cannot be used.",
                "Check the keys that were given: the key is of a kind, a size or a form that is not read or not taken here.",
            ),
            Self::WrongSignature => (
                "The token's signature is not its key's.",
                "Get a new token from the issuer; one that was changed, or signed by someone else, is never accepted.",
            ),
            Self::Chain(_) => (
                "The certificates the token carries do not vouch for its key.",
                "Check that the roots given are the issuer's, and that the clock is right; a token that carries certificates no root signed is never accepted.",
            ),
        };
        Problem::new(code, what, "Nothing the token says was believed.", todo)
            .with_detail(&self.to_string())
    }
}

/// A block that is not read or written is not handed on, so nothing was
/// made of it.
impl Explain for PemError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Armour => (
                "The text is not one PEM block.",
                "Give one block, whole, with no text around it and no headers in it.",
            ),
            Self::Label => (
                "The block's label is not one PEM allows.",
                "Name the block in printable ASCII, such as CERTIFICATE, with single spaces between words.",
            ),
            Self::Private => (
                "The block holds a private key.",
                "Read and write a private key as a PrivateKey, which keeps it secret.",
            ),
        };
        Problem::new(code, what, "Nothing was read from it or written.", todo)
            .with_detail(&self.to_string())
    }
}

impl Explain for VapidError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Curve => (
                "The key is not one a VAPID token is signed with.",
                "Make a key on P-256, such as a Web Push library makes, and give that one.",
            ),
            Self::Unpaired => (
                "The key carries no public half.",
                "Give the key as a JWK, as the pair of base64url texts a Web Push library writes, or as PEM written with its public point, as OpenSSL writes it.",
            ),
            Self::Subject => (
                "The contact is not a mail or web address.",
                "Give a mailto: address, such as mailto:push@example.com, or an https: address of a page that says who to contact.",
            ),
            Self::Audience => (
                "The push service is not named by its origin.",
                "Name the push service by the scheme and host of the subscription's endpoint, such as https://push.example.net.",
            ),
            Self::Lifetime => (
                "The token would not last as long as a push service allows.",
                "Ask for a token that lasts at least a second and at most 24 hours; 12 hours is usual.",
            ),
        };
        Problem::new(
            code,
            what,
            "No token was signed, and nothing was sent.",
            todo,
        )
        .with_detail(&self.to_string())
    }
}

/// A hash that is not read or made holds nothing, so no password was
/// checked against it or set with it.
impl Explain for PasswordError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Malformed => (
                "The text is not a password hash that is read here.",
                "Give the hash as the program that made it wrote it, whole: Argon2id in its PHC string, bcrypt from `$2b$`, or Qt's `@ByteArray(…)`.",
            ),
            Self::Unsupported => (
                "The hash is of a kind that is not read here.",
                "Have the program make it with Argon2id, version 19, or with bcrypt.",
            ),
            Self::TooCostly => (
                "The hash costs more to check than is allowed here.",
                "Make it again at a lower cost, or allow more where it is read.",
            ),
            Self::Invalid => (
                "No hash is made with these parameters.",
                "Give Argon2id at least 8 KiB a lane, one pass and one lane, bcrypt a cost of 4 to 31, and a salt of the length the form takes.",
            ),
            Self::BelowFloor => (
                "The hash would be cheap to guess against.",
                "Make it at the floor or above: Argon2id of at least 7 MiB and five passes, or 19 MiB and two, bcrypt at cost 10 or more, or Qt's form at 10000 iterations or more. A test, or a system that checks cheaper hashes it cannot change, makes it with `below_floor`.",
            ),
            Self::TooLong => (
                "The password is longer than bcrypt reads.",
                "Choose a password of at most 72 bytes, or a form that reads all of it, such as Argon2id.",
            ),
            Self::NulByte => (
                "The password holds a character bcrypt stops at.",
                "Choose a password without a NUL character.",
            ),
            Self::Unsalted => (
                "No salt could be drawn.",
                "Make the hash on a host that has a source of random bytes.",
            ),
        };
        Problem::new(code, what, "No password was set or checked with it.", todo)
            .with_detail(&self.to_string())
    }
}

impl Explain for X509Error {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::TooLarge => "Check that it is the certificate you meant, and give one at a time.",
            Self::Malformed => "Give the certificate as it was issued, whole, as DER.",
            Self::UnreadableKey => {
                "Give a certificate of an RSA key, an EC key on P-256 or P-384, an Ed25519 key or an ML-DSA key."
            }
            Self::NegativeSerial | Self::NullParameters => {
                "Read the certificate leniently, as RFC 5280 asks of a reader, or have its issuer write it as RFC 5280 has an authority write one."
            }
            Self::UnreadableName | Self::UnreadableConstraints => {
                "Have the certificate issued again by an authority that writes its names and its name constraints as RFC 5280 has them."
            }
            Self::UnreadableList => {
                "Give the whole list as its authority publishes it, as DER, with the time the next one comes."
            }
        };
        let what = match self {
            Self::UnreadableList => "The revocation list cannot be read.",
            _ => "The certificate cannot be read.",
        };
        Problem::new(code, what, "Nothing it says was believed.", todo)
            .with_detail(&self.to_string())
    }
}

impl Explain for ChainError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Empty | Self::TooLong => {
                "Send the key's certificate first, then each authority's above it, and no more."
            }
            Self::OutOfDate => {
                "Check the clock; otherwise a certificate has expired, and the key has to be certified again."
            }
            Self::NoRoot => {
                "Give the roots of whoever certifies these keys; a chain to no root given is never trusted."
            }
            Self::Revoked => {
                "Have the key certified again, and find out why its certificate or its authority's was taken back."
            }
            Self::RevocationUnknown => {
                "Fetch the revocation list of each certificate's issuer again, from where the certificate says it is, and hand over every one."
            }
            Self::UncomparedName | Self::OutsideConstraints => {
                "Have the key certified for names its authorities may vouch for, or by an authority whose name constraints permit them."
            }
            _ => {
                "Have the key certified again by an authority whose chain is issued as RFC 5280 has it."
            }
        };
        Problem::new(
            code,
            "The certificates do not vouch for the key.",
            "Nothing signed by the key was believed.",
            todo,
        )
        .with_detail(&self.to_string())
    }
}

impl Explain for MadeError {
    fn explain(&self, code: Code) -> Problem {
        let common_name;
        let (what, todo) = match self {
            Self::NoName => (
                "The certificate is made out to no one.",
                "Name each host and address the server is reached by, such as localhost and 127.0.0.1.",
            ),
            Self::Name => (
                "A name is not a host's name in DNS.",
                "Give each name as the host is looked up, such as example.org or *.example.org, without a trailing dot, in letters, digits and hyphens; give an address as an address.",
            ),
            Self::CommonName => {
                common_name = format!(
                    "Give a common name of one to {MOST_COMMON_NAME} characters on one line, or none, and the first name is taken."
                );
                ("The common name cannot be written.", common_name.as_str())
            }
            Self::Dates => (
                "The certificate's dates cannot be written.",
                "Give a first date before the last, each between the years 0 and 9999, or none, and it holds from 1970 to the end of 9999.",
            ),
            Self::Algorithm => (
                "The certificate cannot be signed under that algorithm with this key.",
                "Choose RSA with PKCS#1 v1.5, ECDSA on the key's curve or Ed25519, as the key is, or none, and the key's own is taken.",
            ),
            Self::NotAnAuthority => (
                "The certificate that was to issue it is no authority's.",
                "Give the certificate of an authority, whose basic constraints say it is one and whose key usage lets it sign certificates.",
            ),
            Self::UnreadableConstraints => (
                "What names the authority may vouch for cannot be read.",
                "Have the authority's certificate issued again with name constraints as RFC 5280 writes them.",
            ),
            Self::Unpaired => (
                "The authority's key is not its certificate's.",
                "Give the private key the authority's certificate was issued for.",
            ),
            Self::OutsideConstraints => (
                "The authority may not vouch for a name of the certificate.",
                "Make the certificate out to names the authority's name constraints permit, or issue it by another authority.",
            ),
            Self::Unread(_) => (
                "The certificate would be one no reader takes.",
                "Make it out to fewer names, of a key of RSA, EC on P-256 or P-384, or Ed25519.",
            ),
            Self::Signing(error) => return error.explain(code),
        };
        Problem::new(code, what, "No certificate was made.", todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NO_KEY = "ACME-1" { status: 422, title: "No key", docs: "Give another key." }
    }

    #[test]
    fn a_key_that_cannot_be_read_says_what_to_give_instead() {
        let cases = [
            (Reason::Armour, "one PEM block"),
            (Reason::Encoding, "Copy the key again"),
            (Reason::Json, "Copy the key again"),
            (Reason::Unsupported, "an RSA key"),
            (Reason::Invalid, "Make a new key"),
            (Reason::TooLarge, "one key at a time"),
        ];
        for (reason, todo) in cases {
            let error = KeyError::new(reason).named(Some("SIGNING_KEY"));
            let problem = error.explain(NO_KEY);
            assert_eq!(problem.code(), NO_KEY);
            assert_eq!(problem.what(), "The key cannot be read.");
            assert_eq!(problem.means(), UNREAD);
            assert!(problem.todo().contains(todo), "{reason:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }

    #[test]
    fn each_refusal_of_a_token_says_what_happened_and_what_to_do() {
        let cases = [
            (JwsError::Malformed, "three parts"),
            (JwsError::Algorithm, "accepted here"),
            (JwsError::Critical, "without critical extensions"),
            (JwsError::UnknownKey, "Fetch the issuer's keys again"),
            (JwsError::UnfitKey, "what each is for"),
            (JwsError::UnusableKey, "Check the keys"),
            (JwsError::WrongSignature, "new token"),
            (JwsError::Chain(ChainError::NoRoot), "no root signed"),
        ];
        for (error, todo) in cases {
            let problem = error.explain(NO_KEY);
            assert_eq!(problem.means(), "Nothing the token says was believed.");
            assert!(problem.todo().contains(todo), "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }

    #[test]
    fn each_refusal_of_a_block_says_what_happened_and_what_to_do() {
        for (error, todo) in [
            (PemError::Armour, "no headers"),
            (PemError::Label, "printable ASCII"),
            (PemError::Private, "as a PrivateKey"),
        ] {
            let problem = error.explain(NO_KEY);
            assert_eq!(problem.means(), "Nothing was read from it or written.");
            assert!(problem.todo().contains(todo), "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }

    #[test]
    fn each_crypto_error_says_what_happened_and_what_to_do() {
        let name = Some("APP_KEY".to_owned());
        let cases = [
            (
                CryptoError::WrongKey {
                    algorithm: crate::Algorithm::Ed25519,
                    name: name.clone(),
                },
                "The key is not one for this algorithm.",
                "choose the algorithm",
            ),
            (
                CryptoError::Refused { name: name.clone() },
                "The key is refused.",
                "2048 to 4096 bits",
            ),
            (
                CryptoError::Unsupported {
                    algorithm: crate::Algorithm::RsaPssSha384,
                },
                "The algorithm is not supported here.",
                "Choose another algorithm",
            ),
            (
                CryptoError::Unsealable { name: name.clone() },
                "Nothing can be sealed here.",
                "source of random bytes",
            ),
            (
                CryptoError::Unsealed { name },
                "The sealed value cannot be opened.",
                "seal the value again",
            ),
            (
                CryptoError::TooLong { limit: 3993 },
                "The value is too long to be sealed.",
                "less padding",
            ),
            (
                CryptoError::Uncodable,
                "The body cannot be coded as asked.",
                "at least 18 bytes",
            ),
            (
                CryptoError::UnsupportedKey {
                    kind: crate::KeyKind::Ed25519,
                    name: None,
                },
                "The kind of key is not supported here.",
                "built with this one",
            ),
        ];
        for (error, what, todo) in cases {
            let problem = error.explain(NO_KEY);
            assert_eq!(problem.what(), what);
            assert!(problem.todo().contains(todo), "{error:?}");
            assert_ne!(problem.means(), "");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }

    #[test]
    fn each_refusal_of_a_vapid_token_says_what_happened_and_what_to_do() {
        let cases = [
            (VapidError::Curve, "P-256"),
            (VapidError::Unpaired, "public point"),
            (VapidError::Subject, "mailto:push@example.com"),
            (VapidError::Audience, "https://push.example.net"),
            (VapidError::Lifetime, "24 hours"),
        ];
        for (error, todo) in cases {
            let problem = error.explain(NO_KEY);
            assert_eq!(
                problem.means(),
                "No token was signed, and nothing was sent."
            );
            assert!(problem.todo().contains(todo), "{error:?}");
            assert_ne!(problem.what(), "");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }

    #[test]
    fn a_certificate_or_a_chain_refused_says_what_to_give_instead() {
        let certificates = [
            (X509Error::TooLarge, "one at a time"),
            (X509Error::Malformed, "as DER"),
            (X509Error::UnreadableKey, "an ML-DSA key"),
            (X509Error::NegativeSerial, "leniently"),
            (X509Error::NullParameters, "leniently"),
            (X509Error::UnreadableName, "its names"),
            (X509Error::UnreadableConstraints, "its names"),
        ];
        for (error, todo) in certificates {
            let problem = error.explain(NO_KEY);
            assert_eq!(problem.what(), "The certificate cannot be read.");
            assert!(problem.todo().contains(todo), "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
        let list = X509Error::UnreadableList.explain(NO_KEY);
        assert_eq!(list.what(), "The revocation list cannot be read.");
        assert!(list.todo().contains("the whole list"), "{list:?}");
        let chains = [
            (ChainError::Empty, "and no more"),
            (ChainError::TooLong, "and no more"),
            (ChainError::OutOfDate, "the clock"),
            (ChainError::NoRoot, "the roots of whoever"),
            (ChainError::Unsigned, "RFC 5280"),
            (ChainError::Unlinked, "RFC 5280"),
            (ChainError::UnreadableConstraints, "RFC 5280"),
            (ChainError::UncomparedName, "may vouch for"),
            (ChainError::OutsideConstraints, "may vouch for"),
            (ChainError::Revoked, "taken back"),
            (ChainError::RevocationUnknown, "revocation list"),
        ];
        for (error, todo) in chains {
            let problem = error.explain(NO_KEY);
            assert_eq!(problem.means(), "Nothing signed by the key was believed.");
            assert!(problem.todo().contains(todo), "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }

    #[test]
    fn a_certificate_not_made_says_what_to_give_instead() {
        let cases = [
            (MadeError::NoName, "localhost and 127.0.0.1"),
            (MadeError::Name, "without a trailing dot"),
            (MadeError::CommonName, "one to 64 characters"),
            (MadeError::Dates, "the years 0 and 9999"),
            (MadeError::Algorithm, "the key's own"),
            (MadeError::NotAnAuthority, "basic constraints"),
            (MadeError::UnreadableConstraints, "RFC 5280"),
            (MadeError::Unpaired, "the private key"),
            (MadeError::OutsideConstraints, "permit"),
            (MadeError::Unread(X509Error::TooLarge), "fewer names"),
        ];
        for (error, todo) in cases {
            let problem = error.explain(NO_KEY);
            assert_eq!(problem.means(), "No certificate was made.");
            assert!(problem.todo().contains(todo), "{error:?}");
            assert_ne!(problem.what(), "");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
        let refused = CryptoError::Refused { name: None };
        let problem = MadeError::Signing(refused.clone()).explain(NO_KEY);
        assert_eq!(problem, refused.explain(NO_KEY));
    }

    #[test]
    fn a_key_unread_says_what_its_key_error_says() {
        let unread = KeyError::new(Reason::Invalid).named(Some("SIGNING_KEY"));
        assert_eq!(
            CryptoError::Unread(unread.clone()).explain(NO_KEY),
            unread.explain(NO_KEY)
        );
    }

    #[test]
    fn a_password_hash_refused_says_what_to_give_instead() {
        let cases = [
            (PasswordError::Malformed, "whole"),
            (PasswordError::Unsupported, "version 19"),
            (PasswordError::TooCostly, "lower cost"),
            (PasswordError::Invalid, "a cost of 4 to 31"),
            (PasswordError::BelowFloor, "bcrypt at cost 10 or more"),
            (PasswordError::TooLong, "at most 72 bytes"),
            (PasswordError::NulByte, "without a NUL"),
            (PasswordError::Unsalted, "source of random bytes"),
        ];
        for (error, todo) in cases {
            let problem = error.explain(NO_KEY);
            assert_eq!(problem.means(), "No password was set or checked with it.");
            assert!(problem.todo().contains(todo), "{error:?}");
            assert_eq!(problem.detail(), Some(error.to_string().as_str()));
        }
    }
}
