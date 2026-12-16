//! The application every host is held to, `lunarlight_moth::conformance`,
//! as a Lambda function, which `tests/conformance.mjs` runs in Lambda's
//! runtime interface emulator and asks the shared suite of
//! `vectors/moth/hosts/` through it.
//!
//! Its rate limit's buckets are kept in the `DynamoDB` table `conformance`,
//! at the endpoint `AWS_ENDPOINT_URL_DYNAMODB` names: the script's
//! `DynamoDB` Local, on this machine, which the function's policy lets it
//! reach as no deployed function's would.

use std::error::Error;
use std::io::Write as _;
use std::process::ExitCode;
use std::task::Poll;

use lunarlight_egress::{Outward, Policy};
use lunarlight_moth::conformance;
use lunarlight_moth_lambda::{Lambda, serve};
use lunarlight_port::poll_once;
use lunarlight_secret::{EnvSecrets, Secrets as _};
use lunarlight_store::Limiter;

/// The table the rate limit's buckets are kept in.
const TABLE: &str = "conformance";

fn main() -> ExitCode {
    let environment = EnvSecrets::from_env();
    let vars = |name: &str| match poll_once(environment.get(name)) {
        Poll::Ready(Ok(value)) => Some(value.expose().clone()),
        Poll::Ready(Err(_)) | Poll::Pending => None,
    };
    let policy = Policy::STANDARD.outward(Outward::InternalAllowed);
    let ended = serve(vars, policy, |host| async move {
        let limiter = Limiter::new(host.store(TABLE)?, host.clock(), vec!["limits".to_owned()]);
        Ok::<_, Box<dyn Error>>(Lambda::new(conformance::application(limiter)?)?)
    });
    writeln!(std::io::stderr(), "{ended}").ok();
    ExitCode::FAILURE
}
