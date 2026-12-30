//! The contract's errors, explained.
//!
//! Each error's own sentence is its problem's detail, kept for the log
//! and left out of the document a client is answered with, as every
//! problem's detail is.

use lunarlight_problem::{Code, Explain, Problem};

use crate::diff::Breaking;
use crate::error::{Error, Kind};

/// An operation not taken, a contract not read back, or a client not
/// written: the application's own description, which is mended where it
/// is written.
impl Explain for Error {
    fn explain(&self, code: Code) -> Problem {
        let said = match self.reason() {
            Kind::Unread => [
                "A contract could not be read back.",
                "It is not compared, and no client is written from it.",
                "Keep the contract released as the OpenAPI document this crate wrote of it.",
            ],
            Kind::Version | Kind::TooLarge => [
                "A document could not be read as a contract.",
                "No contract is read from it, and no client is written.",
                "Hand over an OpenAPI 3.2, 3.1 or 3.0 document within what the reader takes.",
            ],
            Kind::Namespace => [
                "A client's namespace is not one PHP writes.",
                "No client is written.",
                "Name the namespace by segments each written as PHP names a class.",
            ],
            Kind::Collided => [
                "Two names of a contract are written alike in a client.",
                "No client is written.",
                "Rename one of each two in its type's schema, or ask the client to number them.",
            ],
            Kind::Rule => [
                "A rule of a route is not named as a client can match on.",
                "The route is not added, or not described.",
                "Name the rule by a word in snake_case that is no keyword of a schema.",
            ],
            _ => [
                "An operation could not be taken into the contract.",
                "The application does not describe its routes as it was written to.",
                "Mend the operation, or the type it names, at the place the detail says.",
            ],
        };
        Problem::of(code, said, self)
    }
}

/// A contract that breaks a client of the one released before it.
impl Explain for Breaking {
    fn explain(&self, code: Code) -> Problem {
        let said = [
            "The contract breaks a client of the one released before it.",
            "A client written against the contract released fails on the service as it is.",
            "Keep what the clients use as it was, or release the contract as a new version.",
        ];
        Problem::of(code, said, self)
    }
}

#[cfg(test)]
mod tests;
