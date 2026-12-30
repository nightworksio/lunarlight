//! What an exception explains itself with, where the bridge answered the
//! refusal: the engine's own error, which the bridge's failure carries.
//!
//! An exception over the bridge keeps the names and numbers PHP reads of it
//! and never the engine's error, which the bridge keeps to itself. So the
//! failure brings the error along, and the exception hands it the code its
//! reader gives it, as the exception of a crate the extension wraps hands
//! the crate's. A build without `problem` has nothing to explain with.

#[cfg(any(feature = "statement", feature = "trace"))]
use ext_php_rs::class::RegisteredClass;
#[cfg(any(feature = "problem", feature = "statement", feature = "trace"))]
use ext_php_rs::exception::PhpException;
use lunarlight_bridge::Failure;

#[cfg(feature = "problem")]
use crate::failure::failed;
#[cfg(feature = "problem")]
use crate::problem::{Code, Problem, explained};
#[cfg(any(feature = "statement", feature = "trace"))]
use crate::thrown::Made;

/// The engine's own error, for the exception of a failure. It holds none
/// where PHP made the exception with no constructor, which PHP never does of
/// a final class of an extension.
#[derive(Default)]
pub(crate) struct Explanation {
    #[cfg(feature = "problem")]
    error: Option<lunarlight_bridge::Explained>,
}

impl Explanation {
    /// What `failure` is explained with: nothing, in a build without
    /// `problem`.
    ///
    /// The two builds share one body, so that what is mutated in the build
    /// the suite loads is what that build runs, and no body is left that it
    /// does not compile.
    pub(crate) fn of(failure: &Failure) -> Self {
        #[cfg(not(feature = "problem"))]
        let _ = failure;
        Self {
            #[cfg(feature = "problem")]
            error: failure.explained.clone(),
        }
    }

    /// The problem the engine makes of its error, under `code`.
    ///
    /// # Errors
    ///
    /// An `Error` where it holds none. It is made before it is known to be
    /// needed, as a closure for it would be code no exception runs.
    #[cfg(feature = "problem")]
    pub(crate) fn under(&self, code: &Code) -> Result<Problem, PhpException> {
        let unexplained = failed("the engine explained nothing", "the error is no engine's");
        let error = self.error.as_ref();
        error.map(|error| explained(error, code)).ok_or(unexplained)
    }
}

#[cfg(any(feature = "statement", feature = "trace"))]
/// The exception `made` makes of the kind of `failure` and what explains
/// it, saying what `failure` says, in its words and by the message its
/// engine said it with: a refusal over the bridge that holds its kind and
/// nothing else.
pub(crate) fn kinded<T: RegisteredClass>(
    failure: &Failure,
    made: impl FnOnce(&'static str, Explanation) -> T,
) -> PhpException {
    let fields = made(failure.kind, Explanation::of(failure));
    Made {
        said: failure.said.as_deref().cloned(),
        ..Made::new(fields, failure.message.clone())
    }
    .thrown()
}
