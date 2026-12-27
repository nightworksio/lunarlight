//! Spin's own interface to a component's variables. This file compiles only
//! for a component.

use std::future::{Future, ready};

use lunarlight_secret::{Secret, SecretError, Secrets};

use crate::variables::{Ungiven, read};

/// The interface, as `wit/deps/variables/` describes it.
mod host {
    wit_bindgen::generate!({ world: "reader", path: "wit/deps/variables" });
}

use host::fermyon::spin::variables::{Error, get};

/// A component's variables, as the manifest gives them to it under
/// `[component.<name>.variables]`: where its settings are read through
/// `lunarlight_settings`' `Reader`, each a secret from the moment it is read.
///
/// The setting `DATABASE_URL` is the variable `database_url`: Spin has
/// variables of lower-case letters, digits and `_` alone. A name it has none
/// of is told with every other fault as the settings are read, before anything
/// starts.
///
/// A variable a provider keeps, such as a vault, is asked of it each time.
#[derive(Debug, Clone, Copy, Default)]
pub struct Variables;

impl Secrets for Variables {
    fn get(&self, name: &str) -> impl Future<Output = Result<Secret<String>, SecretError>> + Send {
        ready(read(name, |variable| {
            get(variable).map_err(|error| match error {
                Error::Undefined(_) => Ungiven::Undefined,
                Error::InvalidName(why) | Error::Provider(why) | Error::Other(why) => {
                    Ungiven::Unanswered(why)
                }
            })
        }))
    }
}
