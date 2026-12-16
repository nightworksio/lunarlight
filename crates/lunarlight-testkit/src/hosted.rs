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
//! `egress_conformance`, with the `egress` and `http` features on a wasm
//! target, is the suite of every host that connects by itself: each egress
//! adapter's component of the test runs the one suite, so each host is
//! held to the same, but for how it reads a header's byte past ASCII,
//! which `HeaderBytes` says of it.

use std::fmt;
use std::io;
use std::process::Output;

#[cfg(all(
    feature = "egress",
    feature = "http",
    any(test, target_family = "wasm")
))]
mod egress;

#[cfg(all(feature = "egress", feature = "http", target_family = "wasm"))]
pub use egress::{HeaderBytes, egress_conformance};

/// What a script writes where the suite passed inside its host.
pub const CONFORMS: &str = "it conforms";

/// Runs `node` on the script at `$script`, a path below the manifest of the
/// crate whose test this is, with each `$argument` after it, and answers
/// whether it wrote that the suite conforms, as [`conforms`] reads it.
///
/// ```no_run
/// lunarlight_testkit::conforms_in_node!("tests/workerd.mjs").unwrap();
/// ```
#[macro_export]
macro_rules! conforms_in_node {
    ($script:literal $(, $argument:expr)* $(,)?) => {
        $crate::hosted::conforms(
            ::std::process::Command::new("node")
                .arg(::core::concat!(::core::env!("CARGO_MANIFEST_DIR"), "/", $script))
                $(.arg($argument))*
                .output(),
        )
    };
}

/// Answers the host that serves a test component, over `wasi:http`, with
/// what `said` answers when it is polled once, or that it waited: the body
/// of the response is what the host's script reads.
///
/// No executor runs in a component: the host answers each call before the
/// component runs on, so what the suite does is over by the time it is
/// polled once. With the `component` feature, on `wasm32-wasip2`.
#[cfg(all(feature = "component", target_os = "wasi", target_env = "p2"))]
pub fn serve(
    out: wasip2::exports::http::incoming_handler::ResponseOutparam,
    said: impl std::future::Future<Output = String>,
) {
    let said = crate::answered(said).unwrap_or_else(|waiting| waiting.to_string());
    answer(out, &said);
}

/// Answers `said`, or as much of it as the host takes: a part is not what
/// the test waits for, so it fails on it.
#[cfg(all(feature = "component", target_os = "wasi", target_env = "p2"))]
fn answer(
    out: wasip2::exports::http::incoming_handler::ResponseOutparam,
    said: &str,
) -> Option<()> {
    use wasip2::exports::http::incoming_handler::ResponseOutparam;
    use wasip2::http::types::{Fields, OutgoingBody, OutgoingResponse};

    let response = OutgoingResponse::new(Fields::new());
    let body = response.body().ok()?;
    ResponseOutparam::set(out, Ok(response));
    let stream = body.write().ok()?;
    for part in said.as_bytes().chunks(4096) {
        stream.blocking_write_and_flush(part).ok()?;
    }
    drop(stream);
    OutgoingBody::finish(body, None).ok()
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
