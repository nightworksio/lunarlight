//! A key that cannot be read, a signature or a sealed value that cannot be
//! made, a token that is refused, a VAPID token that cannot be signed, a
//! certificate that cannot be read, trusted or made, and a password hash
//! that cannot be read or made, explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::jws::JwsError;
use crate::password::PasswordError;
use crate::pem::PemError;
use crate::vapid::VapidError;
use crate::x509::{ChainError, MOST_COMMON_NAME, MadeError, X509Error, explained as certified};
use crate::{CryptoError, KeyError, Reason, explained};

impl Explain for KeyError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self.reason() {
            Reason::Armour => explained::explained_key_armour(),
            Reason::Encoding | Reason::Json => explained::explained_key_copy(),
            Reason::Unsupported => explained::explained_key_unsupported(),
            Reason::Invalid => explained::explained_key_invalid(),
            Reason::TooLarge => explained::explained_key_too_large(),
        };
        Problem::saying(
            code,
            &explained::explained_key_what(),
            &explained::explained_key_means(),
            &todo,
        )
        .detailed(self)
    }
}

impl Explain for CryptoError {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::WrongKey { .. } => (
                explained::explained_failure_wrong_key_what(),
                explained::explained_failure_wrong_key_means(),
                explained::explained_failure_wrong_key_todo(),
            ),
            Self::Refused { .. } => (
                explained::explained_failure_refused_what(),
                explained::explained_failure_refused_means(),
                explained::explained_failure_refused_todo(),
            ),
            Self::Unsupported { .. } => (
                explained::explained_failure_unsupported_what(),
                explained::explained_failure_unsupported_means(),
                explained::explained_failure_unsupported_todo(),
            ),
            Self::UnsupportedKey { .. } => (
                explained::explained_failure_unsupported_key_what(),
                explained::explained_failure_unsupported_key_means(),
                explained::explained_failure_unsupported_key_todo(),
            ),
            // The key was never used: what to do is what a key that
            // cannot be read asks.
            Self::Unread(error) => return error.explain(code),
            Self::Unsealable { .. } => (
                explained::explained_failure_unsealable_what(),
                explained::explained_failure_unsealable_means(),
                explained::explained_failure_unsealable_todo(),
            ),
            Self::Unsealed { .. } => (
                explained::explained_failure_unsealed_what(),
                explained::explained_failure_unsealed_means(),
                explained::explained_failure_unsealed_todo(),
            ),
            Self::TooLong { .. } => (
                explained::explained_failure_too_long_what(),
                explained::explained_failure_too_long_means(),
                explained::explained_failure_too_long_todo(),
            ),
            Self::Uncodable => (
                explained::explained_failure_uncodable_what(),
                explained::explained_failure_uncodable_means(),
                explained::explained_failure_uncodable_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

impl Explain for JwsError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Malformed => (
                explained::explained_jws_malformed_what(),
                explained::explained_jws_malformed_todo(),
            ),
            Self::Algorithm => (
                explained::explained_jws_algorithm_what(),
                explained::explained_jws_algorithm_todo(),
            ),
            Self::Critical => (
                explained::explained_jws_critical_what(),
                explained::explained_jws_critical_todo(),
            ),
            Self::UnknownKey => (
                explained::explained_jws_unknown_key_what(),
                explained::explained_jws_unknown_key_todo(),
            ),
            Self::UnfitKey => (
                explained::explained_jws_unfit_key_what(),
                explained::explained_jws_unfit_key_todo(),
            ),
            Self::UnusableKey => (
                explained::explained_jws_unusable_key_what(),
                explained::explained_jws_unusable_key_todo(),
            ),
            Self::WrongSignature => (
                explained::explained_jws_wrong_signature_what(),
                explained::explained_jws_wrong_signature_todo(),
            ),
            Self::Chain(_) => (
                explained::explained_jws_chain_what(),
                explained::explained_jws_chain_todo(),
            ),
        };
        Problem::saying(code, &what, &explained::explained_jws_means(), &todo).detailed(self)
    }
}

/// A block that is not read or written is not handed on, so nothing was
/// made of it.
impl Explain for PemError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Armour => (
                explained::explained_pem_armour_what(),
                explained::explained_pem_armour_todo(),
            ),
            Self::Label => (
                explained::explained_pem_label_what(),
                explained::explained_pem_label_todo(),
            ),
            Self::Private => (
                explained::explained_pem_private_what(),
                explained::explained_pem_private_todo(),
            ),
        };
        Problem::saying(code, &what, &explained::explained_pem_means(), &todo).detailed(self)
    }
}

impl Explain for VapidError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Curve => (
                explained::explained_vapid_curve_what(),
                explained::explained_vapid_curve_todo(),
            ),
            Self::Unpaired => (
                explained::explained_vapid_unpaired_what(),
                explained::explained_vapid_unpaired_todo(),
            ),
            Self::Subject => (
                explained::explained_vapid_subject_what(),
                explained::explained_vapid_subject_todo(),
            ),
            Self::Audience => (
                explained::explained_vapid_audience_what(),
                explained::explained_vapid_audience_todo(),
            ),
            Self::Lifetime => (
                explained::explained_vapid_lifetime_what(),
                explained::explained_vapid_lifetime_todo(),
            ),
        };
        Problem::saying(code, &what, &explained::explained_vapid_means(), &todo).detailed(self)
    }
}

/// A hash that is not read or made holds nothing, so no password was
/// checked against it or set with it.
impl Explain for PasswordError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Malformed => (
                explained::explained_password_malformed_what(),
                explained::explained_password_malformed_todo(),
            ),
            Self::Unsupported => (
                explained::explained_password_unsupported_what(),
                explained::explained_password_unsupported_todo(),
            ),
            Self::TooCostly => (
                explained::explained_password_too_costly_what(),
                explained::explained_password_too_costly_todo(),
            ),
            Self::Invalid => (
                explained::explained_password_invalid_what(),
                explained::explained_password_invalid_todo(),
            ),
            Self::BelowFloor => (
                explained::explained_password_below_floor_what(),
                explained::explained_password_below_floor_todo(),
            ),
            Self::TooLong => (
                explained::explained_password_too_long_what(),
                explained::explained_password_too_long_todo(),
            ),
            Self::NulByte => (
                explained::explained_password_nul_byte_what(),
                explained::explained_password_nul_byte_todo(),
            ),
            Self::Unsalted => (
                explained::explained_password_unsalted_what(),
                explained::explained_password_unsalted_todo(),
            ),
        };
        Problem::saying(code, &what, &explained::explained_password_means(), &todo).detailed(self)
    }
}

impl Explain for X509Error {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::TooLarge => certified::explained_certificate_too_large(),
            Self::Malformed => certified::explained_certificate_malformed(),
            Self::UnreadableKey => certified::explained_certificate_unreadable_key(),
            Self::NegativeSerial | Self::NullParameters => {
                certified::explained_certificate_strict()
            }
            Self::UnreadableName | Self::UnreadableConstraints => {
                certified::explained_certificate_names()
            }
            Self::UnreadableList => certified::explained_certificate_unreadable_list(),
        };
        let what = match self {
            Self::UnreadableList => certified::explained_certificate_what_list(),
            _ => certified::explained_certificate_what(),
        };
        Problem::saying(
            code,
            &what,
            &certified::explained_certificate_means(),
            &todo,
        )
        .detailed(self)
    }
}

impl Explain for ChainError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Empty | Self::TooLong => certified::explained_chain_order(),
            Self::OutOfDate => certified::explained_chain_out_of_date(),
            Self::NoRoot => certified::explained_chain_no_root(),
            Self::UnsupportedAlgorithm => certified::explained_chain_unsupported_algorithm(),
            Self::RootOutOfDate => certified::explained_chain_root_out_of_date(),
            Self::Revoked => certified::explained_chain_revoked(),
            Self::RevocationUnknown => certified::explained_chain_revocation_unknown(),
            Self::UncomparedName | Self::OutsideConstraints => certified::explained_chain_names(),
            _ => certified::explained_chain_reissue(),
        };
        Problem::saying(
            code,
            &certified::explained_chain_what(),
            &certified::explained_chain_means(),
            &todo,
        )
        .detailed(self)
    }
}

impl Explain for MadeError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::NoName => (
                certified::explained_made_no_name_what(),
                certified::explained_made_no_name_todo(),
            ),
            Self::Name => (
                certified::explained_made_name_what(),
                certified::explained_made_name_todo(),
            ),
            Self::Network => (
                certified::explained_made_network_what(),
                certified::explained_made_network_todo(),
            ),
            Self::CommonName => (
                certified::explained_made_common_name_what(),
                certified::explained_made_common_name_todo(MOST_COMMON_NAME),
            ),
            Self::Dates => (
                certified::explained_made_dates_what(),
                certified::explained_made_dates_todo(),
            ),
            Self::Algorithm => (
                certified::explained_made_algorithm_what(),
                certified::explained_made_algorithm_todo(),
            ),
            Self::NotAnAuthority => (
                certified::explained_made_not_an_authority_what(),
                certified::explained_made_not_an_authority_todo(),
            ),
            Self::UnreadableConstraints => (
                certified::explained_made_unreadable_constraints_what(),
                certified::explained_made_unreadable_constraints_todo(),
            ),
            Self::Unpaired => (
                certified::explained_made_unpaired_what(),
                certified::explained_made_unpaired_todo(),
            ),
            Self::OutsideConstraints => (
                certified::explained_made_outside_constraints_what(),
                certified::explained_made_outside_constraints_todo(),
            ),
            Self::Unread(_) => (
                certified::explained_made_unread_what(),
                certified::explained_made_unread_todo(),
            ),
            Self::Signing(error) => return error.explain(code),
        };
        Problem::saying(code, &what, &certified::explained_made_means(), &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNREAD: &str = "Nothing was signed, checked or sealed with it.";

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
            (ChainError::UnsupportedAlgorithm, "carries the algorithm"),
            (ChainError::RootOutOfDate, "newer issue"),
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
            (MadeError::Network, "the first address"),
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
