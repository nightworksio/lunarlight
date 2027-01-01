//! The contract's errors, explained.
//!
//! Each error's own sentence is its problem's detail, kept for the log
//! and left out of the document a client is answered with, as every
//! problem's detail is.

use lunarlight_problem::{Code, Explain, Problem};

use crate::diff::Breaking;
use crate::error::{Error, Kind};
use crate::messages;

/// An operation not taken, a contract not read back, or a client not
/// written: the application's own description, which is mended where it
/// is written.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let (what, means, todo) = match self.reason() {
            Kind::Unread => (
                messages::explained_unread_what(),
                messages::explained_unread_means(),
                messages::explained_unread_todo(),
            ),
            Kind::Version | Kind::TooLarge => (
                messages::explained_document_what(),
                messages::explained_document_means(),
                messages::explained_document_todo(),
            ),
            Kind::Namespace => (
                messages::explained_namespace_what(),
                messages::explained_unwritten(),
                messages::explained_namespace_todo(),
            ),
            Kind::Collided => (
                messages::explained_collided_what(),
                messages::explained_unwritten(),
                messages::explained_collided_todo(),
            ),
            Kind::Language => (
                messages::explained_language_what(),
                messages::explained_unwritten(),
                messages::explained_language_todo(),
            ),
            Kind::Rule => (
                messages::explained_rule_what(),
                messages::explained_rule_means(),
                messages::explained_rule_todo(),
            ),
            _ => (
                messages::explained_operation_what(),
                messages::explained_operation_means(),
                messages::explained_operation_todo(),
            ),
        };
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

/// A contract that breaks a client of the one released before it.
impl Explain for Breaking {
    fn explain(&self, code: Code) -> Problem {
        let what = messages::explained_breaking_what();
        let means = messages::explained_breaking_means();
        let todo = messages::explained_breaking_todo();
        Problem::saying(code, &what, &means, &todo).detailed(self)
    }
}

#[cfg(test)]
mod tests;
