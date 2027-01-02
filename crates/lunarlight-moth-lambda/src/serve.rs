//! The program: Lambda's runtime API asked for each invocation until it is
//! gone, on a runtime of tokio's, through clients of `egress-reqwest`'s.

use std::fmt;
use std::io;

use lunarlight_aws_lambda::{Failure, RunError, Runtime, RuntimeError, step, unstarted};
use lunarlight_clock::{SystemClock, Timeout};
use lunarlight_egress::{Egress, Outward, Policy};
use lunarlight_egress_reqwest::{BuildError, ReqwestHttp, SystemResolver, client};
use lunarlight_http::Http;
use lunarlight_log::{Log as _, LogForm, LogLines};
use lunarlight_moth::Then;
use lunarlight_rand::SystemRandom;
use lunarlight_withheld::Quoted;

use crate::host::Host;
use crate::lambda::Lambda;

/// The client an application's requests are sent through on Lambda: one
/// of `egress-reqwest`'s, held to the application's policy.
pub type Client = Egress<ReqwestHttp, SystemResolver>;

/// What Lambda gives an application, as [`serve`] makes it.
pub type LambdaHost = Host<Client, SystemClock, SystemRandom>;

/// The kind of the failure Lambda is told of where the function did not
/// start: its host, its build or one of its application's start steps
/// failed.
pub const UNSTARTED: &str = "Moth.Unstarted";

/// The longest a request to the runtime API waits with nothing coming
/// back: as long as Lambda lets an invocation run. The request for the
/// next invocation is a waiting call, answered nothing until there is one,
/// so its policy has no total, and one that timed out is asked again.
const WAITED: Timeout = Timeout::seconds::<900>();

/// Runs a Moth application as the function of the process Lambda started:
/// what a program's `main` does, and all it does.
///
/// `vars` is the process's environment, which it reads where Lambda's
/// runtime API is, the function's region and its role's credentials.
/// `build` is handed the [`Host`], whose ports are each sent through a
/// client held to `policy`, and answers the application's [`Lambda`]. The
/// application's start steps then run, and each invocation is taken and
/// answered until the runtime API is gone. After each, before the next is
/// asked for, the work the application does once it has answered is done,
/// through [`App::afterwards`](lunarlight_moth::App::afterwards), as all
/// that is held: Lambda lets the function run until it asks again, and may
/// freeze it then.
///
/// Where the host cannot be read, `build` fails or a start step does,
/// Lambda is told the function could not start, as [`UNSTARTED`], with
/// the error's words, every credential in them withheld, and asks no
/// invocation of it; Lambda then starts the function again for the next
/// invocation.
///
/// Everything runs on one thread of a runtime of tokio's, which drives the
/// requests `egress-reqwest`'s clients send: one invocation at a time is
/// all Lambda hands a function's process. The runtime API is reached
/// through a client of its own, which allows the internal address it is
/// at and which no URL of the application's is sent through.
///
/// It answers why it ended, which is always a failure: a program prints it
/// and exits with a failure's status, and Lambda starts another process.
pub fn serve<C, B, F, E>(
    vars: impl Fn(&str) -> Option<String>,
    policy: Policy,
    build: B,
) -> ServeError
where
    C: Send + Sync + 'static,
    B: FnOnce(LambdaHost) -> F,
    F: Future<Output = Result<Lambda<C>, E>>,
    E: fmt::Display,
{
    match hosted(vars, policy, build) {
        Ok(ended) | Err(ended) => ended,
    }
}

/// What [`serve`] ends with: an error where it ends before the runtime API
/// is asked anything.
fn hosted<C, B, F, E>(
    vars: impl Fn(&str) -> Option<String>,
    policy: Policy,
    build: B,
) -> Result<ServeError, ServeError>
where
    C: Send + Sync + 'static,
    B: FnOnce(LambdaHost) -> F,
    F: Future<Output = Result<Lambda<C>, E>>,
    E: fmt::Display,
{
    let runtime = Runtime::from_vars(&vars).map_err(ServeError::NotLambda)?;
    let executor = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(ServeError::NoRuntime)?;
    // The clients are built where tokio's runtime is, which their
    // connections are made on.
    let entered = executor.enter();
    let waiting = Policy::STANDARD.idle(WAITED).without_total();
    let api = client(waiting.outward(Outward::InternalAllowed)).map_err(ServeError::NoClient)?;
    let host = client(policy)
        .map_err(|error| Failure::new(UNSTARTED, error.to_string()))
        .and_then(|http| {
            Host::from_vars(&vars, http, SystemClock, SystemRandom)
                .map_err(|unset| Failure::new(UNSTARTED, unset.to_string()))
        });
    drop(entered);
    Ok(executor.block_on(served(&runtime, &api, host, build)))
}

/// What comes of `host` once the runtime API is at `runtime` and reached
/// through `api`: the application `build` makes of it started, and run
/// until the runtime API is gone; or Lambda told why it did not start.
pub(crate) async fn served<A, H, K, R, C, B, F, E>(
    runtime: &Runtime,
    api: &A,
    host: Result<Host<H, K, R>, Failure>,
    build: B,
) -> ServeError
where
    A: Http,
    C: Send + Sync + 'static,
    B: FnOnce(Host<H, K, R>) -> F,
    F: Future<Output = Result<Lambda<C>, E>>,
    E: fmt::Display,
{
    let made = match host {
        Ok(host) => build(host)
            .await
            .map_err(|error| Failure::new(UNSTARTED, Quoted::new(error).as_str())),
        Err(failure) => Err(failure),
    };
    let started = match made {
        Ok(lambda) => lambda
            .start()
            .await
            .map_err(|error| Failure::new(UNSTARTED, error.to_string())),
        Err(failure) => Err(failure),
    };
    match started {
        Ok(lambda) => ServeError::Stopped(invoked(runtime, api, lambda).await),
        Err(failure) => match unstarted(runtime, api, &failure).await {
            Ok(_) => ServeError::Unstarted(failure),
            Err(stopped) => ServeError::Stopped(stopped),
        },
    }
}

/// Takes invocations from `runtime` through `api`, and answers each with
/// `lambda`, until the runtime API is gone or broken; and after each, before
/// the next is asked for, does the work its application does once it has
/// answered, as Lambda lets the function run until it asks again, and may
/// freeze it then. The process's panics are written through its redactor.
async fn invoked<A, C>(runtime: &Runtime, api: &A, lambda: Lambda<C>) -> RunError
where
    A: Http,
    C: Send + Sync + 'static,
{
    let (function, app) = lambda.shared();
    // Lambda keeps the standard error in the function's log, and reads the
    // level and the time of a line of JSON, as `Host::log` writes one.
    let log = LogLines::stderr(LogForm::Json);
    app.note_panics(move |line| log.write(line));
    loop {
        if let Err(stopped) = step(runtime, api, &function).await {
            return stopped;
        }
        if let Some(work) = app.afterwards(Then::Stops) {
            work.await;
        }
    }
}

/// Why a function's process ended.
#[derive(Debug)]
#[non_exhaustive]
pub enum ServeError {
    /// It is not running as a Lambda function: the runtime API is not
    /// named, or is named as no host and port.
    NotLambda(RuntimeError),
    /// Tokio's runtime could not be made.
    NoRuntime(io::Error),
    /// The client of the runtime API could not be built.
    NoClient(BuildError),
    /// The function did not start, and Lambda was told so with this
    /// failure.
    Unstarted(Failure),
    /// The runtime API is gone or broken, as the runtime says.
    Stopped(RunError),
}

impl ServeError {
    /// The kind of the reason, in `snake_case`: the name it has whatever
    /// its message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::NotLambda(_) => "not_lambda",
            Self::NoRuntime(_) => "no_runtime",
            Self::NoClient(_) => "no_client",
            Self::Unstarted(_) => "unstarted",
            Self::Stopped(_) => "stopped",
        }
    }
}

impl fmt::Display for ServeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotLambda(error) => write!(f, "this is no Lambda function: {error}"),
            Self::NoRuntime(error) => write!(f, "tokio's runtime could not be made: {error}"),
            Self::NoClient(error) => {
                write!(
                    f,
                    "the client of the runtime API could not be built: {error}"
                )
            }
            Self::Unstarted(failure) => write!(f, "the function did not start: {failure}"),
            Self::Stopped(stopped) => write!(f, "the function stopped: {stopped}"),
        }
    }
}

impl std::error::Error for ServeError {}

#[cfg(test)]
mod tests;
