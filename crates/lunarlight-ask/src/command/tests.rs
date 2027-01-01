//! Each question asked of a client that answers as a test scripted, and
//! what the command writes, says and exits with.

mod answers;
mod forge;
mod image;
mod package;
mod reach;
mod version;

use std::io;

use lunarlight_egress_reqwest::BuildError;
use lunarlight_http::{Method, Response};
use lunarlight_secret::EnvSecrets;
use lunarlight_testkit::ScriptedHttp;
use lunarlight_testkit::exchange::response;

use super::*;

/// What a run came to.
struct Ran {
    code: u8,
    out: String,
    err: String,
    policy: Option<Policy>,
}

impl Ran {
    /// Its answer, alone on the standard output.
    fn answer(&self) -> Value {
        assert_eq!(
            (self.code, self.err.as_str()),
            (ANSWERED, ""),
            "{}",
            self.out
        );
        assert_eq!(self.out.matches('\n').count(), 1, "{}", self.out);
        serde_json::from_str(&self.out).unwrap()
    }

    /// Its problem, alone on the standard error, of the code `code`, whose
    /// exit code it ended with.
    fn problem(&self, code: &str) -> Value {
        assert_eq!(self.out, "", "{}", self.err);
        let problem: Value = serde_json::from_str(&self.err).unwrap();
        assert_eq!(problem["code"], code, "{}", self.err);
        let declared = CODES.iter().find(|declared| declared.code == code);
        assert_eq!(declared.map(|declared| declared.exit), Some(self.code));
        problem
    }
}

/// The command run with `arguments`, with `variables` as its environment
/// and `input` on its standard input, over `http`.
fn ran_with(
    http: &ScriptedHttp,
    arguments: &[&str],
    variables: &[(&str, &str)],
    input: &str,
) -> Ran {
    let arguments: Vec<String> = arguments.iter().copied().map(str::to_owned).collect();
    let secrets = EnvSecrets::from_vars(
        variables
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned())),
    );
    let (mut out, mut err, mut held) = (Vec::new(), Vec::new(), None);
    let code = run_over(
        &arguments,
        &secrets,
        &mut input.as_bytes(),
        &mut out,
        &mut err,
        |policy| {
            held = Some(policy);
            Ok::<_, BuildError>(http)
        },
    );
    Ran {
        code,
        out: String::from_utf8(out).unwrap(),
        err: String::from_utf8(err).unwrap(),
        policy: held,
    }
}

/// The command run with `arguments` alone.
fn ran(http: &ScriptedHttp, arguments: &[&str]) -> Ran {
    ran_with(http, arguments, &[], "")
}

/// A client that answers a `GET` of `url` with `body`.
fn answering(url: &str, body: &str) -> ScriptedHttp {
    ScriptedHttp::default().answering(Method::Get, url, ok(body))
}

fn ok(body: &str) -> Response {
    response(200, &[], body)
}

/// A writer that takes nothing, as a pipe whose reader has gone.
struct Closed;

impl Write for Closed {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A reader that cannot be read.
struct Unreadable;

impl Read for Unreadable {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::ErrorKind::PermissionDenied.into())
    }
}

#[test]
fn where_nothing_can_be_sent_on_the_problem_says_so_and_why() {
    let refused = started(Err(io::Error::other("no descriptor is left"))).unwrap_err();
    assert_eq!(refused.code(), explain::ASK_FAILED);
    assert_eq!(refused.what(), "No request can be sent from here.");
    assert_eq!(refused.detail(), Some("no descriptor is left"));
}
