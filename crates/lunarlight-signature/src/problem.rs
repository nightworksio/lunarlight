//! A signature that could not be made, and one that was refused, explained.
//!
//! A refusal is for the log and the operator, and not for the answer to the
//! message: what it says to correct would help whoever forged one. None of
//! the errors holds a value of the message, so each one's own sentence is
//! the detail.

use lunarlight_problem::{Code, Explain, Problem};
use lunarlight_said::{Says, Sentence};

use crate::cavage;
use crate::digest::DigestError;
use crate::message::{self, BaseError};
use crate::messages;
use crate::proof::{self, ProofError};

/// The parts of a message a signature covers are named by the signer, so
/// each fault is the signer's to correct.
impl Explain for BaseError {
    fn explain(&self, code: Code) -> Problem {
        Problem::saying(
            code,
            &messages::explained_base_what(),
            &messages::explained_unsigned(),
            &messages::explained_base_todo(),
        )
        .detailed(self)
    }
}

impl Explain for message::CheckError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Uncovered { .. }
            | Self::Unnonced
            | Self::Undated
            | Self::Unexpiring
            | Self::Lasting => messages::explained_demanded(),
            Self::Early | Self::Expired => messages::explained_clocks(),
            _ => messages::explained_sender(),
        };
        refused(code, &messages::explained_refused_what(), &todo, self)
    }
}

/// A base the message cannot make and a key the implementation refuses
/// are explained as themselves; a signature that does not hold is the
/// sender's to make with the key the receiver knows it by.
impl Explain for message::SignatureError {
    fn explain(&self, code: Code) -> Problem {
        match self {
            Self::Base(base) => base.explain(code),
            Self::Crypto(crypto) => crypto.explain(code),
            Self::Algorithm { .. } => algorithm(code, self),
            Self::Forged => forged(code, self),
        }
    }
}

/// The draft's refusals are read and signed alike: a request that cannot
/// be signed is the signer's to correct, and one whose signature is
/// refused the sender's.
impl Explain for cavage::CheckError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Uncovered { .. } | Self::Undated => messages::explained_demanded(),
            Self::Early | Self::Expired | Self::Stale => messages::explained_clocks(),
            Self::KeyId => messages::explained_key_id_todo(),
            _ => messages::explained_sender(),
        };
        refused(code, &messages::explained_refused_what(), &todo, self)
    }
}

impl Explain for cavage::SignatureError {
    fn explain(&self, code: Code) -> Problem {
        match self {
            Self::Refused(refused) => refused.explain(code),
            Self::Crypto(crypto) => crypto.explain(code),
            Self::Algorithm { .. } => algorithm(code, self),
            Self::Forged => forged(code, self),
        }
    }
}

/// A signature that does not hold, which a sender that signs with the key
/// and the algorithm the receiver expects corrects.
fn forged(code: Code, error: &impl Says) -> Problem {
    refused(
        code,
        &messages::explained_refused_what(),
        &messages::explained_sender(),
        error,
    )
}

/// A signature that names another algorithm than its key's, which a
/// signer that names its own algorithm corrects.
fn algorithm(code: Code, error: &impl Says) -> Problem {
    Problem::saying(
        code,
        &messages::explained_algorithm_what(),
        &messages::explained_unsigned(),
        &messages::explained_algorithm_todo(),
    )
    .detailed(error)
}

/// A digest that differs is a body changed on the way, or a forgery; one
/// that is not read is the sender's to write as RFC 9530 does.
impl Explain for DigestError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Mismatch { .. } => messages::explained_digest_mismatch_todo(),
            _ => messages::explained_digest_todo(),
        };
        refused(code, &messages::explained_digest_what(), &todo, self)
    }
}

/// A document that is no JSON object is not what was sent; one whose
/// proof is not the receiver's kind is the sender's to prove again, and one
/// that says no time where the receiver demands one is the sender's to
/// prove as it demands, as a signature that leaves one out is; and an
/// option that names a member a proof writes is the prover's own.
impl Explain for ProofError {
    fn explain(&self, code: Code) -> Problem {
        let todo = match self {
            Self::Reserved { .. } => {
                return Problem::saying(
                    code,
                    &messages::explained_unproved_what(),
                    &messages::explained_unsigned(),
                    &messages::explained_unproved_todo(),
                )
                .detailed(self);
            }
            Self::Unreadable(_) | Self::NotAnObject | Self::Uncanonical(_) => {
                messages::explained_document_todo()
            }
            Self::Early | Self::Expired => messages::explained_clocks(),
            Self::Undated => messages::explained_demanded(),
            _ => messages::explained_proof_todo(),
        };
        refused(code, &messages::explained_proof_what(), &todo, self)
    }
}

/// A key the implementation refuses is explained as itself; a proof that
/// does not hold is the sender's to make with the key the receiver knows
/// it by.
impl Explain for proof::SignatureError {
    fn explain(&self, code: Code) -> Problem {
        match self {
            Self::Crypto(crypto) => crypto.explain(code),
            Self::Forged => refused(
                code,
                &messages::explained_proof_what(),
                &messages::explained_sender(),
                self,
            ),
        }
    }
}

/// What a receiver refused, as `what` says, so that it was not acted on.
fn refused(code: Code, what: &Sentence<'_>, todo: &Sentence<'_>, error: &impl Says) -> Problem {
    Problem::saying(code, what, &messages::explained_unacted(), todo).detailed(error)
}

#[cfg(test)]
mod tests;
