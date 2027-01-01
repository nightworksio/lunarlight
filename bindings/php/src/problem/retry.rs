//! `Lunarlight\Problem\Retry`: how often to try, how long to wait in
//! between, and how a failure that survived it reads.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::backoff::{Backoff, count, drawn};
use crate::number::ms;

/// How often to try, and how long to wait in between, each wait twice the
/// one before as `Backoff` works it out. Nothing here waits: the caller
/// does, and hands over how many attempts it made.
#[php_class]
#[php(name = "Lunarlight\\Problem\\Retry")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Retry(lunarlight_problem::Retry);

#[php_impl]
impl Retry {
    /// `attempts` tries in all, waiting as `backoff` says between them: by
    /// default three, the first wait 200 milliseconds, each twice the one
    /// before, spread by no jitter.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `attempts` is below 0 or past what 32 bits hold.
    #[php(defaults(attempts = 3))]
    pub fn __construct(attempts: i64, backoff: Option<&Backoff>) -> Result<Self, PhpException> {
        let default = lunarlight_problem::Retry::DEFAULT;
        Ok(Self(lunarlight_problem::Retry {
            attempts: count(attempts, "the attempts")?,
            backoff: backoff.map_or(default.backoff, Backoff::held),
        }))
    }

    /// How many tries in all.
    #[php(getter)]
    pub fn get_attempts(&self) -> i64 {
        i64::from(self.0.attempts)
    }

    /// How long to wait between them.
    #[php(getter)]
    pub fn get_backoff(&self) -> Backoff {
        Backoff::of(self.0.backoff)
    }

    /// The wait in milliseconds before trying again after `attempt`
    /// attempts, moved by `draw` where the backoff is jittered and there is
    /// one, or `null` where no attempt is left.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `attempt` is below 0 or past what 32 bits hold,
    /// or `draw` is not from 0 to 65,535.
    pub fn again(&self, attempt: i64, draw: Option<i64>) -> Result<Option<i64>, PhpException> {
        let attempt = count(attempt, "the attempts made")?;
        Ok(self.0.again(attempt, drawn(draw)?).map(ms))
    }

    /// How a failure reads after `attempts` attempts, or `null` after one.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `attempts` is below 0 or past what 32 bits hold.
    pub fn said(&self, attempts: i64) -> Result<Option<String>, PhpException> {
        let attempts = count(attempts, "the attempts made")?;
        Ok(self.0.still_failing(attempts).map(|said| said.to_string()))
    }

    /// How a failure reads after `attempts` attempts, `still failing after 3
    /// attempts`, or `null` after one.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `attempts` is below 0 or past what 32 bits hold.
    pub fn still_failing(attempts: i64) -> Result<Option<String>, PhpException> {
        let attempts = count(attempts, "the attempts made")?;
        Ok(lunarlight_problem::still_failing(attempts).map(|said| said.to_string()))
    }
}
