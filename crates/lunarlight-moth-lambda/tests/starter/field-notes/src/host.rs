//! What AWS Lambda gives the application, and how a function serves it: a
//! key-value store kept in a `DynamoDB` table of the function's region.

use std::error::Error;

use lunarlight_egress::Policy;
use lunarlight_moth_lambda::{Lambda, ServeError, serve};

use crate::app;

/// The `DynamoDB` table the notes are kept in.
const TABLE: &str = "field-notes";

/// Serves the application until Lambda's runtime API is gone, over the
/// table [`TABLE`], its requests sent out held to the standard egress
/// policy. `vars` is the process's environment, where Lambda says what the
/// function's region and its role's credentials are.
///
/// It answers why it ended, which is always a failure.
#[must_use]
pub fn served(vars: impl Fn(&str) -> Option<String>) -> ServeError {
    serve(vars, Policy::STANDARD, |host| async move {
        let notes = host.one_region_or_mrsc(TABLE)?;
        Ok::<_, Box<dyn Error>>(Lambda::new(app(notes)?)?)
    })
}
