//! A suite run inside a host: a script of the crate's starts the host with
//! the crate built for it, runs the suite there, and writes what failed, or
//! `it conforms`, as [`said`] words it.
//!
//! The host is no part of a test's process: workerd, wasmtime and Spin are
//! programs of their own, which `node` drives. So a test that runs one is
//! ignored where they are not installed, and asks only what the script
//! wrote.
//!
//! A component a host serves over `wasi:http` answers it through `serve`,
//! with the `component` feature on `wasm32-wasip2`, so each crate's
//! component of the test answers alike.
//!
//! [`kind_alone`] says whether a handle on what a host holds, such as a
//! binding, shows its kind and nothing more, as each adapter's handle
//! should.
//!
//! [`Timers`] reads a Worker's count of the timers it set, and says what
//! is wrong where a step set none or left one waiting, so that a Worker's
//! test holds an adapter to leaving no timer behind.
//!
//! `egress_conformance`, with the `egress` and `http` features on a wasm
//! target, is the suite of every host that connects by itself: each egress
//! adapter's component of the test runs the one suite, so each host is
//! held to the same, but for how it reads a header's byte past ASCII,
//! which `HeaderBytes` says of it. What every client does, it asks with
//! `conformance::http_conformance`, as a native adapter's test does.
//! `streamed_conformance` runs it again with a
//! client that reads each body as it arrives, and asks that one is handed
//! over before it has ended.

use std::fmt;
use std::io;
use std::process::Output;
use std::time::Duration;

#[cfg(all(
    feature = "egress",
    feature = "http",
    any(test, target_family = "wasm")
))]
mod egress;

#[cfg(all(feature = "egress", feature = "http", target_family = "wasm"))]
pub use egress::{HeaderBytes, egress_conformance, streamed_conformance};

mod timers;

pub use timers::Timers;

#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod component;

#[cfg(all(feature = "component", target_os = "wasi", target_env = "p2"))]
pub use component::serve;

/// What a script writes where the suite passed inside its host.
pub const CONFORMS: &str = "it conforms";

/// The script that runs another within a limit of time, which
/// [`conforms_in_node!`](crate::conforms_in_node) hands each to.
#[doc(hidden)]
pub const LIMITED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/node/limited.mjs");

/// Runs `node` on the script at `$script`, a path below the manifest of the
/// crate whose test this is, with each `$argument` after it, and answers
/// whether it wrote that the suite conforms, as [`conforms`] reads it.
///
/// ```no_run
/// lunarlight_testkit::conforms_in_node!("tests/workerd.mjs").unwrap();
/// ```
///
/// A script whose host never answers would wait for it without end. So one
/// that says nothing for two minutes, to either output, or that runs for four,
/// is ended with every program it started, and the error names it and holds its
/// last lines. What a script leaves behind as it ends by itself is ended too,
/// but on Windows. A suite that needs other limits says so, the silence first:
///
/// ```no_run
/// use std::time::Duration;
///
/// let (silent, whole) = (Duration::from_secs(10), Duration::from_secs(60));
/// lunarlight_testkit::conforms_in_node!(within(silent, whole), "tests/workerd.mjs").unwrap();
/// ```
#[macro_export]
macro_rules! conforms_in_node {
    (within($silent:expr, $whole:expr), $script:literal $(, $argument:expr)* $(,)?) => {
        $crate::conforms_in_node!(
            @given ::core::option::Option::Some($crate::hosted::within($silent, $whole)),
            $script $(, $argument)*
        )
    };
    (@given $limits:expr, $script:literal $(, $argument:expr)*) => {
        $crate::hosted::conforms(
            ::std::process::Command::new("node")
                .arg($crate::hosted::LIMITED)
                .args($limits)
                .arg(::core::concat!(::core::env!("CARGO_MANIFEST_DIR"), "/", $script))
                $(.arg($argument))*
                .output(),
        )
    };
    ($script:literal $(, $argument:expr)* $(,)?) => {
        $crate::conforms_in_node!(
            @given ::core::option::Option::<&str>::None,
            $script $(, $argument)*
        )
    };
}

/// The limits [`conforms_in_node!`](crate::conforms_in_node) hands
/// [`LIMITED`], in seconds.
#[doc(hidden)]
#[must_use]
pub fn within(silent: Duration, whole: Duration) -> String {
    format!("--within={},{}", silent.as_secs_f64(), whole.as_secs_f64())
}

/// What a suite run inside a host answers its script: [`CONFORMS`] where
/// nothing of `ran` failed, and otherwise what failed of each, a line for
/// each.
///
/// Each of `ran` is one suite's answer, or one check of the host's own, so
/// a host that runs several says each that failed, and not only the first.
///
/// ```
/// use lunarlight_testkit::hosted::{CONFORMS, said};
///
/// assert_eq!(said([Ok::<(), String>(()), Ok(())]), CONFORMS);
/// assert_eq!(said([Err("one"), Ok(()), Err("two")]), "one\ntwo");
/// ```
pub fn said<E: fmt::Display>(ran: impl IntoIterator<Item = Result<(), E>>) -> String {
    let failed: Vec<String> = ran
        .into_iter()
        .filter_map(Result::err)
        .map(|failed| failed.to_string())
        .collect();
    if failed.is_empty() {
        CONFORMS.to_owned()
    } else {
        failed.join("\n")
    }
}

/// Whether `value`, a handle on what its host holds, such as a binding,
/// shows its kind alone, `<kind> { .. }`: what it shows is all a log gets
/// of it, and what the host holds is no part of that. A line that says
/// what it shows instead where it does not, for [`said`] beside a suite's
/// answer.
///
/// ```
/// use lunarlight_testkit::hosted::kind_alone;
///
/// struct Bucket;
/// impl std::fmt::Debug for Bucket {
///     fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
///         f.debug_struct("Bucket").finish_non_exhaustive()
///     }
/// }
///
/// assert_eq!(kind_alone(&Bucket, "Bucket"), Ok(()));
/// assert_eq!(
///     kind_alone(&Bucket, "Objects"),
///     Err("Objects shows itself as Bucket { .. }".to_owned())
/// );
/// ```
///
/// # Errors
///
/// What `value` shows, where it is not its kind alone.
pub fn kind_alone(value: &impl fmt::Debug, kind: &str) -> Result<(), String> {
    let shown = format!("{value:?}");
    if shown == format!("{kind} {{ .. }}") {
        Ok(())
    } else {
        Err(format!("{kind} shows itself as {shown}"))
    }
}

/// Whether the script that `ran` wrote [`CONFORMS`], and nothing else, to
/// its standard output.
///
/// # Errors
///
/// Where it could not be started, or wrote anything else: what it wrote to
/// either output is in the error.
pub fn conforms(ran: io::Result<Output>) -> Result<(), Unconforming> {
    let ran = ran.map_err(|error| Unconforming(Why::Unstarted(error.to_string())))?;
    let said = String::from_utf8_lossy(&ran.stdout).trim().to_owned();
    if said == CONFORMS {
        return Ok(());
    }
    let failed = String::from_utf8_lossy(&ran.stderr).trim().to_owned();
    Err(Unconforming(Why::Said { said, failed }))
}

/// A suite that did not pass inside its host, or a host that did not run.
#[derive(Clone, PartialEq, Eq)]
pub struct Unconforming(Why);

#[derive(Clone, PartialEq, Eq)]
enum Why {
    Unstarted(String),
    Said { said: String, failed: String },
}

impl Unconforming {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as. It has one.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "unconforming"
    }
}

impl fmt::Display for Unconforming {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Why::Unstarted(error) => write!(f, "node could not be started: {error}"),
            Why::Said { said, failed } => {
                write!(f, "the suite said {said:?}, not {CONFORMS:?}")?;
                if failed.is_empty() {
                    return Ok(());
                }
                write!(f, "\n{failed}")
            }
        }
    }
}

/// What failed as it reads, for the test that unwraps it.
impl fmt::Debug for Unconforming {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl std::error::Error for Unconforming {}

#[cfg(test)]
mod tests {
    use std::process::ExitStatus;

    use super::*;

    /// A handle that shows what `shows` says, as its Debug.
    struct Shows(&'static str);

    impl fmt::Debug for Shows {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(self.0)
        }
    }

    #[test]
    fn a_handle_shows_its_kind_alone_or_is_told_what_it_shows() {
        assert_eq!(kind_alone(&Shows("D1 { .. }"), "D1"), Ok(()));
        for shown in [
            "D1",
            "D1 {}",
            "D1 { db: 1, .. }",
            "D1 { .. } ",
            "Kv { .. }",
            "",
        ] {
            assert_eq!(
                kind_alone(&Shows(shown), "D1"),
                Err(format!("D1 shows itself as {shown}")),
                "{shown:?}"
            );
        }
    }

    #[test]
    fn limits_are_handed_over_in_seconds() {
        let (silent, whole) = (Duration::from_millis(1500), Duration::from_mins(1));
        assert_eq!(within(silent, whole), "--within=1.5,60");
    }

    fn wrote(stdout: &str, stderr: &str) -> Output {
        Output {
            status: ExitStatus::default(),
            stdout: stdout.as_bytes().to_vec(),
            stderr: stderr.as_bytes().to_vec(),
        }
    }

    #[test]
    fn a_suite_conforms_where_the_script_wrote_so_and_nothing_else() {
        assert_eq!(conforms(Ok(wrote("it conforms\n", ""))), Ok(()));
        assert_eq!(conforms(Ok(wrote("  it conforms ", "a warning"))), Ok(()));
        let failed = conforms(Ok(wrote("kv: 1 of 9 cases failed\n", "a trace\n"))).unwrap_err();
        assert_eq!(failed.kind(), "unconforming");
        assert_eq!(
            failed.to_string(),
            "the suite said \"kv: 1 of 9 cases failed\", not \"it conforms\"\na trace"
        );
        assert_eq!(format!("{failed:?}"), failed.to_string());
        let quiet = conforms(Ok(wrote("it conforms, mostly", ""))).unwrap_err();
        assert_eq!(
            quiet.to_string(),
            "the suite said \"it conforms, mostly\", not \"it conforms\""
        );
    }

    #[test]
    fn a_host_says_it_conforms_or_each_failure_on_a_line() {
        assert_eq!(said(Vec::<Result<(), String>>::new()), "it conforms");
        assert_eq!(said([Ok::<(), &str>(()), Ok(())]), "it conforms");
        assert_eq!(
            said([Ok(()), Err("kv: 1 of 9 cases failed")]),
            "kv: 1 of 9 cases failed"
        );
        assert_eq!(said([Err("one"), Ok(()), Err("two")]), "one\ntwo");
    }

    #[test]
    fn a_host_that_did_not_start_is_said_to() {
        let missing = io::Error::new(io::ErrorKind::NotFound, "no node");
        let unstarted = conforms(Err(missing)).unwrap_err();
        assert_eq!(unstarted.to_string(), "node could not be started: no node");
        let error: &dyn std::error::Error = &unstarted;
        assert!(error.source().is_none());
    }
}
