//! What every implementation of a port must do, as cases one suite holds.
//!
//! A port's signature says what may be called and not what has to be true
//! afterwards. Each implementation's own tests say what its author thought of.
//! A suite says it once, beside the port's other promises, and every
//! implementation is run through the same one.
//!
//! [`suite!`] declares a suite for any trait. A case is an `async fn` over a
//! reference to the implementation, and its name is the sentence that has to be
//! true:
//!
//! ```
//! use lunarlight_testkit::conformance::{self, Failure, ensure};
//!
//! trait Counter {
//!     fn next(&self) -> impl Future<Output = u64>;
//! }
//!
//! conformance::suite! {
//!     /// What every [`Counter`] does.
//!     pub fn counter<C: Counter>: a_number_is_given_out_once
//! }
//!
//! async fn a_number_is_given_out_once<C: Counter>(counter: &C) -> Result<(), Failure> {
//!     ensure(counter.next().await != counter.next().await, "the same number came twice")
//! }
//!
//! struct Stuck;
//!
//! impl Counter for Stuck {
//!     async fn next(&self) -> u64 {
//!         7
//!     }
//! }
//!
//! # lunarlight_testkit::answered(async {
//! let failures = counter().run(&Stuck).await.unwrap_err();
//! assert_eq!(
//!     failures.to_string(),
//!     "counter: 1 of 1 cases failed\n- a number is given out once: the same number came twice"
//! );
//! # }).unwrap();
//! ```

use std::fmt;
use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::task::Poll;

use crate::round_trip::guarded;

#[cfg(feature = "signin")]
mod accounts;
#[cfg(feature = "crypto")]
mod crypto;
#[cfg(feature = "files")]
mod files;
/// The stores written wrong that the suites standing on `Kv` must fail.
#[cfg(all(test, any(feature = "lease", feature = "limit", feature = "queue")))]
mod flawed;
#[cfg(all(feature = "egress", feature = "http"))]
mod http;
#[cfg(feature = "store")]
mod kv;
#[cfg(feature = "lease")]
mod lease;
#[cfg(feature = "limit")]
mod limit;
#[cfg(feature = "files")]
mod objects;
#[cfg(feature = "files")]
mod opened;
#[cfg(feature = "queue")]
mod queue;
#[cfg(feature = "files")]
mod read_only;
#[cfg(feature = "socket")]
mod socket;
#[cfg(feature = "store")]
mod sql;
#[cfg(all(feature = "lease", feature = "limit"))]
mod sql_kv;
#[cfg(feature = "files")]
mod staged;

#[doc(inline)]
pub use crate::suite;
#[cfg(feature = "signin")]
pub use accounts::{accounts_conformance, first_password};
#[cfg(feature = "crypto")]
pub use crypto::{
    box_sealer_conformance, key_agreement_conformance, push_sealer_conformance, sealer_conformance,
    signing_conformance,
};
#[cfg(feature = "files")]
pub use files::files_conformance;
#[cfg(all(
    feature = "egress",
    feature = "http",
    any(test, target_family = "wasm")
))]
pub(crate) use http::came;
#[cfg(all(feature = "egress", feature = "http"))]
pub use http::{HeaderBytes, HttpPeer, http_conformance};
#[cfg(feature = "store")]
pub use kv::{kv_conformance, reads_a_longer_key, reads_a_page_alone};
#[cfg(feature = "lease")]
pub use lease::lease_conformance;
#[cfg(feature = "limit")]
pub use limit::limit_conformance;
#[cfg(feature = "files")]
pub use objects::{objects_conformance, parted_conformance, ranged_conformance};
#[cfg(feature = "files")]
pub use opened::opened_conformance;
#[cfg(feature = "queue")]
pub use queue::{Timed, TimedBacklog, queue_conformance};
#[cfg(feature = "files")]
pub use read_only::{READ_ONLY_FILES, read_only_files_conformance};
#[cfg(feature = "socket")]
pub use socket::{Acts, Said, SocketPeer, StreamPeer, stream_conformance, websocket_conformance};
#[cfg(feature = "store")]
pub use sql::{Spread, sql_conformance};
#[cfg(all(feature = "lease", feature = "limit"))]
pub use sql_kv::sql_kv_conformance;
#[cfg(feature = "files")]
pub use staged::staged_conformance;

/// Why a case failed, as a sentence.
///
/// It is no [`std::error::Error`] itself, so that `?` in a case turns any error
/// a port has into one: a port that fails where it should answer has failed the
/// case.
#[derive(Clone, PartialEq, Eq)]
pub struct Failure(String);

impl Failure {
    /// The case failed because of `why`.
    #[must_use]
    pub fn new(why: impl fmt::Display) -> Self {
        Self(why.to_string())
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The sentence, so that a test that unwraps a failure shows it as it reads.
impl fmt::Debug for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl<E: std::error::Error> From<E> for Failure {
    fn from(error: E) -> Self {
        Self::new(error)
    }
}

/// Fails the case with `otherwise` unless `holds`.
///
/// # Errors
///
/// When it does not hold.
pub fn ensure(holds: bool, otherwise: &str) -> Result<(), Failure> {
    if holds {
        Ok(())
    } else {
        Err(Failure::new(otherwise))
    }
}

/// A case as it runs. It is not asked to be `Send`, so a port of a host with one
/// thread can be held to a suite as well.
pub type Running<'a> = Pin<Box<dyn Future<Output = Result<(), Failure>> + 'a>>;

/// The cases every implementation of a port must pass, made by [`suite!`].
pub struct Suite<T> {
    name: &'static str,
    cases: Vec<Case<T>>,
}

/// A case: its name as the function has it, and the function.
type Case<T> = (&'static str, for<'a> fn(&'a T) -> Running<'a>);

impl<T> Suite<T> {
    /// The suite `name` of `cases`, each with its name in `snake_case`. Use
    /// [`suite!`], which takes the names from the functions.
    #[must_use]
    pub fn new(name: &'static str, cases: Vec<Case<T>>) -> Self {
        Self { name, cases }
    }

    /// Whether `implementation` passes every case. All of them are run, one
    /// after the other, so one answer names everything that is wrong: a
    /// case that panics has failed with what it said, and the next runs.
    ///
    /// # Errors
    ///
    /// Each case that failed, and why.
    pub async fn run(&self, implementation: &T) -> Result<(), FailedCases> {
        let mut failed = Vec::new();
        for (name, case) in &self.cases {
            let mut running = case(implementation);
            // The case is not polled again once it panicked.
            let answer = poll_fn(|cx| match guarded(|| running.as_mut().poll(cx)) {
                Ok(polled) => polled,
                Err(said) => Poll::Ready(Err(Failure::new(format!("panicked: {said}")))),
            })
            .await;
            if let Err(failure) = answer {
                failed.push((name.replace('_', " "), failure));
            }
        }
        if failed.is_empty() {
            return Ok(());
        }
        Err(FailedCases {
            suite: self.name,
            of: self.cases.len(),
            failed,
        })
    }
}

/// The cases an implementation failed.
#[derive(Clone, PartialEq, Eq)]
pub struct FailedCases {
    suite: &'static str,
    of: usize,
    failed: Vec<(String, Failure)>,
}

impl FailedCases {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as. It has one.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "failed_cases"
    }

    /// The names of the cases that failed, each the sentence that is not true.
    pub fn cases(&self) -> impl Iterator<Item = &str> {
        self.failed.iter().map(|(name, _)| name.as_str())
    }
}

impl fmt::Display for FailedCases {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (suite, failed, of) = (self.suite, self.failed.len(), self.of);
        write!(f, "{suite}: {failed} of {of} cases failed")?;
        for (name, failure) in &self.failed {
            write!(f, "\n- {name}: {failure}")?;
        }
        Ok(())
    }
}

/// The list as it reads, for the test that unwraps it.
impl fmt::Debug for FailedCases {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl std::error::Error for FailedCases {}

/// Declares a suite: a function that makes the [`Suite`] of the cases it names,
/// for any implementation of a trait. The [module](self) has an example.
///
/// A suite of a port whose cases need another port beside it names both,
/// `<C: Signer + Verifier>`, each by a name in scope: a signature is checked
/// by what checks signatures.
#[macro_export]
macro_rules! suite {
    ($(#[$about:meta])* $visible:vis fn $name:ident<$port:ident: $first:ident $(+ $more:ident)+>: $($case:ident),+ $(,)?) => {
        $(#[$about])*
        #[must_use]
        $visible fn $name<$port: $first $(+ $more)+>() -> $crate::conformance::Suite<$port> {
            $crate::conformance::Suite::new(
                stringify!($name),
                vec![$((stringify!($case), |port| Box::pin($case(port)))),+],
            )
        }
    };
    ($(#[$about:meta])* $visible:vis fn $name:ident<$port:ident: $bound:path>: $($case:ident),+ $(,)?) => {
        $(#[$about])*
        #[must_use]
        $visible fn $name<$port: $bound>() -> $crate::conformance::Suite<$port> {
            $crate::conformance::Suite::new(
                stringify!($name),
                vec![$((stringify!($case), |port| Box::pin($case(port)))),+],
            )
        }
    };
}

/// Runs `futures` at the same time and answers what each did, in their order:
/// how a case has several callers race for one thing.
///
/// They take turns on one thread. That is a race wherever a port waits for
/// something between looking and writing, which is where one is lost.
pub async fn together<F: Future>(futures: impl IntoIterator<Item = F>) -> Vec<F::Output> {
    let mut running: Vec<_> = futures.into_iter().map(Box::pin).collect();
    let mut outputs: Vec<_> = running.iter().map(|_| None).collect();
    poll_fn(|context| {
        let mut done = Poll::Ready(());
        for (future, output) in running.iter_mut().zip(&mut outputs) {
            if output.is_some() {
                continue;
            }
            match future.as_mut().poll(context) {
                Poll::Ready(ready) => *output = Some(ready),
                Poll::Pending => done = Poll::Pending,
            }
        }
        done
    })
    .await;
    outputs.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests;
