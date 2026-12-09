//! A signature that could not be made, and one that was refused, explained.
//!
//! A refusal is for the log and the operator, and not for the answer to the
//! message: what it says to correct would help whoever forged one. None of
//! the errors holds a value of the message, so each one's own sentence is
//! the detail.

use lunarlight_problem::{Code, Explain, Problem};

use crate::cavage;
use crate::digest::Unnamed;
use crate::message::{self, BaseError};
use crate::proof::Unproven;

/// What it means that a message's signature, digest or proof was refused.
const UNACTED: &str = "It was not acted on.";

/// What it means that nothing could be signed.
const UNSIGNED: &str = "Nothing was signed or checked.";

/// What to do about a signature that may be a sender's mistake or a
/// forgery.
const SENDER: &str = "If the sender did sign it, check that it signs with the key and the \
                      algorithm this receiver expects.";

/// What to do about a signature that leaves out what the receiver
/// demands.
const DEMANDED: &str = "Ask the sender to sign it as this receiver demands: the detail says what \
                        it left out.";

/// What to do about a time that is not now.
const CLOCKS: &str = "Check that the clocks of the sender and of this machine are right.";

/// What a signature that was refused is called.
const REFUSED: &str = "A message's signature was refused.";

/// The parts of a message a signature covers are named by the signer, so
/// each fault is the signer's to correct.
impl Explain for BaseError {
    fn explain(&self, code: Code) -> Problem {
        Problem::new(
            code,
            "No signature base could be made of the message.",
            UNSIGNED,
            "Cover only what the message holds, each part once and without a line break, as \
             the detail says.",
        )
        .with_detail(&self.to_string())
    }
}

impl Explain for message::Refused {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Uncovered { .. }
            | Self::Unnonced
            | Self::Undated
            | Self::Unexpiring
            | Self::Lasting => DEMANDED,
            Self::Early | Self::Expired => CLOCKS,
            _ => SENDER,
        };
        Problem::new(code, REFUSED, UNACTED, todo).with_detail(&self.to_string())
    }
}

/// A base the message cannot make and a key the implementation refuses
/// are explained as themselves.
impl Explain for message::SignatureError {
    fn explain(&self, code: Code) -> Problem {
        match self {
            Self::Base(base) => base.explain(code),
            Self::Crypto(crypto) => crypto.explain(code),
            Self::Algorithm { .. } => algorithm(code, &self.to_string()),
        }
    }
}

/// The draft's refusals are read and signed alike: a request that cannot
/// be signed is the signer's to correct, and one whose signature is
/// refused the sender's.
impl Explain for cavage::Refused {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Uncovered { .. } | Self::Undated => DEMANDED,
            Self::Early | Self::Expired | Self::Stale => CLOCKS,
            Self::KeyId => "Give the key an id of printable ASCII without a quote.",
            _ => SENDER,
        };
        Problem::new(code, REFUSED, UNACTED, todo).with_detail(&self.to_string())
    }
}

impl Explain for cavage::SignatureError {
    fn explain(&self, code: Code) -> Problem {
        match self {
            Self::Refused(refused) => refused.explain(code),
            Self::Crypto(crypto) => crypto.explain(code),
            Self::Algorithm { .. } => algorithm(code, &self.to_string()),
        }
    }
}

/// A signature that names another algorithm than its key's, which a
/// signer that names its own algorithm corrects.
fn algorithm(code: Code, detail: &str) -> Problem {
    Problem::new(
        code,
        "A message's signature names another algorithm than its key's.",
        UNSIGNED,
        "Name the algorithm the key is used with, or leave the name out.",
    )
    .with_detail(detail)
}

/// A digest that differs is a body changed on the way, or a forgery; one
/// that is not read is the sender's to write as RFC 9530 does.
impl Explain for Unnamed {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Mismatch { .. } => {
                "If the sender did send it, check that nothing changed the body on the way."
            }
            _ => {
                "Ask the sender for a digest of SHA-256 or SHA-512, written as RFC 9530 writes \
                  one."
            }
        };
        Problem::new(code, "A body's digest was refused.", UNACTED, todo)
            .with_detail(&self.to_string())
    }
}

/// A document that is no JSON object is not what was sent; one whose
/// proof is not the receiver's kind is the sender's to prove again, and one
/// that says no time where the receiver demands one is the sender's to
/// prove as it demands, as a signature that leaves one out is; and an
/// option that names a member a proof writes is the prover's own.
impl Explain for Unproven {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self {
            Self::Reserved { .. } => (
                "A document could not be proved.",
                UNSIGNED,
                "Leave out of the options the members a proof writes itself.",
            ),
            Self::Unreadable(_) | Self::NotAnObject | Self::Uncanonical(_) => (
                "A document's proof was refused.",
                UNACTED,
                "Check that the document is the JSON object the sender sent, whole.",
            ),
            Self::Early | Self::Expired => ("A document's proof was refused.", UNACTED, CLOCKS),
            Self::Undated => ("A document's proof was refused.", UNACTED, DEMANDED),
            _ => (
                "A document's proof was refused.",
                UNACTED,
                "If the sender did prove it, check that its proof is of the cryptosuite and the \
                 purpose this receiver demands.",
            ),
        };
        Problem::new(code, what, means, todo).with_detail(&self.to_string())
    }
}

#[cfg(test)]
mod tests;
