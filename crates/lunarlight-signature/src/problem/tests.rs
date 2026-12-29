use lunarlight_crypto::{Algorithm, CryptoError};
use lunarlight_json::Kind;

use super::*;
use crate::digest::Hash;
use crate::proof::Shape;

lunarlight_problem::codes! {
    index: "https://acme.example/errors",
    SIGNATURE = "ACME-1" { status: 401, title: "Signature refused", docs: "Sign it again." }
}

const UNACTED: &str = "It was not acted on.";
const UNSIGNED: &str = "Nothing was signed or checked.";
const SENDER: &str = "If the sender did sign it, check that it signs with the key and the \
                      algorithm this receiver expects.";
const DEMANDED: &str = "Ask the sender to sign it as this receiver demands: the detail says what \
                        it left out.";
const CLOCKS: &str = "Check that the clocks of the sender and of this machine are right.";
const REFUSED: &str = "A message's signature was refused.";

/// What `explained` says, its code held and its detail the error's own
/// sentence, each with the id another language says it by.
fn said(explained: &Problem, error: &impl Says) -> [String; 3] {
    assert_eq!(explained.code(), SIGNATURE);
    assert_eq!(explained.detail(), Some(error.to_string().as_str()));
    assert!(explained.said().is_some());
    assert_eq!(
        explained.detail_said().map(lunarlight_said::Said::json),
        Some(error.said().json())
    );
    [explained.what(), explained.means(), explained.todo()].map(str::to_owned)
}

#[test]
fn a_base_that_cannot_be_made_is_the_signer_s_to_correct() {
    for base in [
        BaseError::Missing {
            component: "@authority".to_owned(),
        },
        BaseError::Target,
        BaseError::Unwritable,
    ] {
        assert_eq!(
            said(&base.explain(SIGNATURE), &base),
            [
                "No signature base could be made of the message.",
                UNSIGNED,
                "Cover only what the message holds, each part once and without a line break, \
                 as the detail says.",
            ]
        );
    }
}

#[test]
fn a_refused_message_signature_says_whose_it_is_to_correct() {
    let component = || "content-digest".to_owned();
    for (refused, todo) in [
        (message::Refused::Unsigned, SENDER),
        (message::Refused::Algorithm, SENDER),
        (
            message::Refused::Uncovered {
                component: component(),
            },
            DEMANDED,
        ),
        (message::Refused::Unnonced, DEMANDED),
        (message::Refused::Undated, DEMANDED),
        (message::Refused::Unexpiring, DEMANDED),
        (message::Refused::Lasting, DEMANDED),
        (message::Refused::Early, CLOCKS),
        (message::Refused::Expired, CLOCKS),
    ] {
        assert_eq!(
            said(&refused.explain(SIGNATURE), &refused),
            [REFUSED, UNACTED, todo],
            "{refused:?}"
        );
    }
}

#[test]
fn a_message_signature_not_made_is_explained_as_what_stopped_it() {
    let base = BaseError::Target;
    let error = message::SignatureError::Base(base.clone());
    assert_eq!(error.explain(SIGNATURE), base.explain(SIGNATURE));
    let crypto = CryptoError::Unsupported {
        algorithm: Algorithm::Ed25519,
    };
    let error = message::SignatureError::Crypto(crypto.clone());
    assert_eq!(error.explain(SIGNATURE), crypto.explain(SIGNATURE));
    let error = message::SignatureError::Algorithm {
        used: Algorithm::Ed25519,
    };
    assert_eq!(
        said(&error.explain(SIGNATURE), &error),
        [
            "A message's signature names another algorithm than its key's.",
            UNSIGNED,
            "Name the algorithm the key is used with, or leave the name out.",
        ]
    );
}

#[test]
fn a_refused_draft_signature_says_whose_it_is_to_correct() {
    let name = || "date".to_owned();
    for (refused, todo) in [
        (cavage::Refused::Unsigned, SENDER),
        (cavage::Refused::Missing { name: name() }, SENDER),
        (cavage::Refused::Uncovered { name: name() }, DEMANDED),
        (cavage::Refused::Undated, DEMANDED),
        (cavage::Refused::Early, CLOCKS),
        (cavage::Refused::Expired, CLOCKS),
        (cavage::Refused::Stale, CLOCKS),
        (
            cavage::Refused::KeyId,
            "Give the key an id of printable ASCII without a quote.",
        ),
    ] {
        assert_eq!(
            said(&refused.explain(SIGNATURE), &refused),
            [REFUSED, UNACTED, todo],
            "{refused:?}"
        );
    }
}

#[test]
fn a_draft_signature_not_made_is_explained_as_what_stopped_it() {
    let refused = cavage::Refused::Nothing;
    let error = cavage::SignatureError::Refused(refused.clone());
    assert_eq!(error.explain(SIGNATURE), refused.explain(SIGNATURE));
    let crypto = CryptoError::Refused { name: None };
    let error = cavage::SignatureError::Crypto(crypto.clone());
    assert_eq!(error.explain(SIGNATURE), crypto.explain(SIGNATURE));
    let error = cavage::SignatureError::Algorithm {
        used: Algorithm::Ed25519,
    };
    assert_eq!(
        said(&error.explain(SIGNATURE), &error),
        [
            "A message's signature names another algorithm than its key's.",
            UNSIGNED,
            "Name the algorithm the key is used with, or leave the name out.",
        ]
    );
}

#[test]
fn a_digest_refused_says_whether_the_body_changed() {
    let unread =
        "Ask the sender for a digest of SHA-256 or SHA-512, written as RFC 9530 writes one.";
    for (unnamed, todo) in [
        (
            Unnamed::Mismatch { hash: Hash::Sha256 },
            "If the sender did send it, check that nothing changed the body on the way.",
        ),
        (Unnamed::TooLong { most: 8 }, unread),
        (Unnamed::Malformed, unread),
        (Unnamed::Unknown, unread),
    ] {
        assert_eq!(
            said(&unnamed.explain(SIGNATURE), &unnamed),
            ["A body's digest was refused.", UNACTED, todo],
            "{unnamed:?}"
        );
    }
}

#[test]
fn a_proof_refused_or_not_made_says_what_to_correct() {
    let refused = "A document's proof was refused.";
    let sent = "Check that the document is the JSON object the sender sent, whole.";
    let kind = "If the sender did prove it, check that its proof is of the cryptosuite and the \
                purpose this receiver demands.";
    for (unproven, what, means, todo) in [
        (
            Unproven::Reserved {
                name: "proofValue".to_owned(),
            },
            "A document could not be proved.",
            UNSIGNED,
            "Leave out of the options the members a proof writes itself.",
        ),
        (Unproven::Unreadable(Kind::End), refused, UNACTED, sent),
        (Unproven::NotAnObject, refused, UNACTED, sent),
        (Unproven::Uncanonical(Kind::Number), refused, UNACTED, sent),
        (Unproven::Early, refused, UNACTED, CLOCKS),
        (Unproven::Expired, refused, UNACTED, CLOCKS),
        (Unproven::Undated, refused, UNACTED, DEMANDED),
        (Unproven::Unproved, refused, UNACTED, kind),
        (Unproven::Shape(Shape::Type), refused, UNACTED, kind),
        (Unproven::Purpose, refused, UNACTED, kind),
    ] {
        assert_eq!(
            said(&unproven.explain(SIGNATURE), &unproven),
            [what, means, todo],
            "{unproven:?}"
        );
    }
}

#[test]
fn a_signature_or_a_proof_that_does_not_hold_is_the_sender_s_to_correct() {
    let forged = message::SignatureError::Forged;
    assert_eq!(
        said(&forged.explain(SIGNATURE), &forged),
        [REFUSED, UNACTED, SENDER]
    );
    let forged = cavage::SignatureError::Forged;
    assert_eq!(
        said(&forged.explain(SIGNATURE), &forged),
        [REFUSED, UNACTED, SENDER]
    );
    let forged = proof::SignatureError::Forged;
    assert_eq!(
        said(&forged.explain(SIGNATURE), &forged),
        ["A document's proof was refused.", UNACTED, SENDER]
    );
    let crypto = CryptoError::Refused { name: None };
    let error = proof::SignatureError::Crypto(crypto.clone());
    assert_eq!(error.explain(SIGNATURE), crypto.explain(SIGNATURE));
}
