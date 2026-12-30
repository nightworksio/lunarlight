//! What the tests of several modules share: an environment a test writes.
//! What they share with the serving below them, the lines a host says and
//! the errands of its queues, is `lunarlight_moth_hyper::testing`.

use lunarlight_secret::EnvSecrets;
use lunarlight_testkit::pairs;

/// An environment of `variables`.
pub(crate) fn set(variables: &[(&str, &str)]) -> EnvSecrets {
    EnvSecrets::from_vars(pairs(variables))
}
