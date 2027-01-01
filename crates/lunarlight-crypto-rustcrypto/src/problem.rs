//! Why no key was drawn, and why a bundle was not written or read,
//! explained.

use lunarlight_problem::{Code, Explain, Problem};

use crate::DrawError;
#[cfg(feature = "pkcs12")]
use crate::{BundleError, UnbundleError};

/// What it means that no key was drawn.
const UNDRAWN: &str = "No key was made, and nothing was signed with one.";

/// What it means that a bundle was not written.
#[cfg(feature = "pkcs12")]
const UNWRITTEN: &str = "No bundle was written, and the certificate and its key are as they were.";

/// What it means that a bundle was not read.
#[cfg(feature = "pkcs12")]
const UNREAD: &str = "No key and no certificate was taken from it.";

impl Explain for DrawError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Unsupported { .. } => (
                "A key of this kind cannot be drawn here.",
                "Ask for a kind that is drawn, or build the program with the feature that draws it.",
            ),
            Self::Random(_) => (
                "The source of random bytes gave none.",
                "Look at the source as the detail says, then draw the key again.",
            ),
            Self::OutOfRange => (
                "The source of random bytes gave none a key on the curve can be made of.",
                "Draw from another source: a working one fails so less than once in a lifetime.",
            ),
            Self::UnsupportedBits { .. } => (
                "An RSA key of this size cannot be drawn.",
                "Ask for a key of 2048, 3072, 4096 or 8192 bits.",
            ),
        };
        Problem::new(code, what, UNDRAWN, todo).with_detail(&self.to_string())
    }
}

/// What the crypto crate refused is explained as that crate explains it.
#[cfg(feature = "pkcs12")]
impl Explain for BundleError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::Iterations => (
                "The bundle's keys cannot be derived with this many iterations.",
                "Ask for as many as the detail says, or leave the number out.",
            ),
            Self::BelowFloor => (
                "The bundle's keys would be derived with too few iterations to keep a guess slow.",
                "Ask for more, or write it below the floor by name where its reader takes no more.",
            ),
            Self::Name => (
                "The bundle's name cannot be written in it.",
                "Name it with at least one character, and with none outside Unicode's first plane, such as an emoji.",
            ),
            Self::Unpaired => (
                "The key is not the one the certificate is for.",
                "Give the key the certificate was made with.",
            ),
            Self::Crypto(error) => return error.explain(code),
        };
        Problem::new(code, what, UNWRITTEN, todo).with_detail(&self.to_string())
    }
}

/// A key or a certificate the crypto crate does not read is explained as that
/// crate explains it.
#[cfg(feature = "pkcs12")]
impl Explain for UnbundleError {
    fn explain(&self, code: Code) -> Problem {
        let (what, todo) = match self {
            Self::TooLarge => (
                "The bundle is larger than a bundle is read from.",
                "Check that it is the file you meant, and export one certificate with its chain alone.",
            ),
            Self::Malformed => (
                "The file is not a PKCS#12 bundle.",
                "Ask for a copy that is whole, in the binary form and not as text.",
            ),
            Self::Unauthenticated => (
                "Nothing in the bundle says it is what its writer wrote.",
                "Export it again with a password, by a program that writes a MAC.",
            ),
            Self::OldAlgorithm(_) => (
                "The bundle is encrypted in a way that is not safe.",
                "Export it again with AES and SHA-256, or allow the old algorithm the detail names.",
            ),
            Self::Unsupported => (
                "The bundle is written in a way that is not read here.",
                "Export it again with AES and SHA-256, under a password.",
            ),
            Self::Iterations => (
                "The bundle asks for more work than is done to open one, or for none.",
                "Export it again with fewer iterations, or raise the most that are read.",
            ),
            Self::WrongPassword => (
                "The password does not open the bundle.",
                "Give the password it was exported with; if it is the right one, the file was altered.",
            ),
            Self::Undeciphered => (
                "The bundle was opened, and a part of it does not decrypt.",
                "Export it again: the program that wrote it encrypted a part under another password.",
            ),
            Self::UnreadableKey(error) => return error.explain(code),
            Self::UnreadableCertificate(error) => return error.explain(code),
            Self::SeveralKeys => (
                "The bundle holds more than one private key.",
                "Export the one key that is meant, with its certificates.",
            ),
            Self::Unpaired => (
                "No certificate in the bundle is for its key.",
                "Export the key with the certificate that was made for it.",
            ),
            Self::Crypto(error) => return error.explain(code),
        };
        Problem::new(code, what, UNREAD, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_crypto::KeyKind;
    use lunarlight_rand::RandomError;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        KEYS = "ACME-8" { status: 500, title: "No key", docs: "Look at the key." }
    }

    /// `error` explained with `means`, its own sentence in the detail, and
    /// what happened and what to do beginning as they are given.
    fn explained<E: Explain + std::fmt::Display>(
        error: &E,
        (what, means, todo): (&str, &str, &str),
    ) {
        let problem = error.explain(KEYS);
        assert_eq!(problem.code(), KEYS);
        assert!(problem.what().starts_with(what), "{error}");
        assert_eq!(problem.means(), means, "{error}");
        assert!(problem.todo().starts_with(todo), "{error}");
        assert_eq!(problem.detail(), Some(error.to_string().as_str()));
    }

    #[test]
    fn a_key_that_is_not_drawn_says_what_was_in_the_way() {
        for (error, what, todo) in [
            (
                DrawError::Unsupported {
                    kind: KeyKind::Shared,
                },
                "A key of this kind",
                "Ask for a kind",
            ),
            (
                DrawError::Random(RandomError::unavailable("no source")),
                "The source of random bytes gave none.",
                "Look at the source",
            ),
            (
                DrawError::OutOfRange,
                "The source of random bytes gave none a key",
                "Draw from another",
            ),
            (
                DrawError::UnsupportedBits { bits: 1024 },
                "An RSA key of this size",
                "Ask for a key of 2048",
            ),
        ] {
            explained(&error, (what, UNDRAWN, todo));
        }
    }

    #[cfg(feature = "pkcs12")]
    #[test]
    fn a_bundle_that_is_not_written_says_what_to_ask_for() {
        for (error, what, todo) in [
            (
                BundleError::Iterations,
                "The bundle's keys cannot",
                "Ask for as many",
            ),
            (
                BundleError::BelowFloor,
                "The bundle's keys would",
                "Ask for more",
            ),
            (BundleError::Name, "The bundle's name", "Name it with"),
            (
                BundleError::Unpaired,
                "The key is not the one",
                "Give the key",
            ),
        ] {
            explained(&error, (what, UNWRITTEN, todo));
        }
    }

    #[cfg(feature = "pkcs12")]
    #[test]
    fn a_bundle_that_is_not_read_says_how_to_export_one_that_is() {
        for (error, what, todo) in [
            (
                UnbundleError::TooLarge,
                "The bundle is larger",
                "Check that it is",
            ),
            (
                UnbundleError::Malformed,
                "The file is not a PKCS#12",
                "Ask for a copy",
            ),
            (
                UnbundleError::Unauthenticated,
                "Nothing in the bundle",
                "Export it again with a password",
            ),
            (
                UnbundleError::OldAlgorithm(crate::OldAlgorithm::Rc2),
                "The bundle is encrypted",
                "Export it again with AES",
            ),
            (
                UnbundleError::Unsupported,
                "The bundle is written",
                "Export it again with AES",
            ),
            (
                UnbundleError::Iterations,
                "The bundle asks for more work",
                "Export it again with fewer",
            ),
            (
                UnbundleError::WrongPassword,
                "The password does not open",
                "Give the password",
            ),
            (
                UnbundleError::Undeciphered,
                "The bundle was opened",
                "Export it again: the program",
            ),
            (
                UnbundleError::SeveralKeys,
                "The bundle holds more than one",
                "Export the one key",
            ),
            (
                UnbundleError::Unpaired,
                "No certificate in the bundle",
                "Export the key with",
            ),
        ] {
            explained(&error, (what, UNREAD, todo));
        }
    }

    #[cfg(feature = "pkcs12")]
    #[test]
    fn what_the_crypto_crate_refused_is_explained_as_it_explains_it() {
        use lunarlight_crypto::x509::X509Error;
        use lunarlight_crypto::{CryptoError, SharedKey};
        use lunarlight_secret::Secret;

        let key = SharedKey::new(Secret::new(Vec::new())).unwrap_err();
        let crypto = CryptoError::Unread(key.clone());
        assert_eq!(
            BundleError::Crypto(crypto.clone()).explain(KEYS),
            crypto.explain(KEYS)
        );
        assert_eq!(
            UnbundleError::Crypto(crypto.clone()).explain(KEYS),
            crypto.explain(KEYS)
        );
        assert_eq!(
            UnbundleError::UnreadableKey(key.clone()).explain(KEYS),
            key.explain(KEYS)
        );
        assert_eq!(
            UnbundleError::UnreadableCertificate(X509Error::Malformed).explain(KEYS),
            X509Error::Malformed.explain(KEYS)
        );
    }
}
