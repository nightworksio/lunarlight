//! The application every host is held to, `lunarlight_moth::conformance`,
//! as a Lambda function, which `tests/conformance.mjs` runs in Lambda's
//! runtime interface emulator and asks the shared suite of
//! `vectors/moth/hosts/` through it.
//!
//! Its rate limit's buckets and the keys of its receipts are kept in the
//! `DynamoDB` table `conformance`, at the endpoint
//! `AWS_ENDPOINT_URL_DYNAMODB` names: the script's `DynamoDB` Local, on this
//! machine, which the function's policy lets it reach as no deployed
//! function's would.

use std::error::Error;
use std::io::Write as _;
use std::process::ExitCode;
use std::task::Poll;

use lunarlight_egress::{Outward, Policy};
use lunarlight_moth::conformance;
use lunarlight_moth_lambda::{Lambda, serve};
use lunarlight_port::poll_once;
use lunarlight_rand::SystemRandom;
use lunarlight_secret::{EnvSecrets, Secrets as _};
use lunarlight_store::{Limiter, Once};

/// The table the rate limit's buckets and the receipts' keys are kept in.
const TABLE: &str = "conformance";

fn main() -> ExitCode {
    let environment = EnvSecrets::from_env();
    let vars = |name: &str| match poll_once(environment.get(name)) {
        Poll::Ready(Ok(value)) => Some(value.expose().clone()),
        Poll::Ready(Err(_)) | Poll::Pending => None,
    };
    let policy = Policy::STANDARD.outward(Outward::InternalAllowed);
    let ended = serve(vars, policy, |host| async move {
        let limiter = Limiter::new(
            host.one_region_or_mrsc(TABLE)?,
            host.clock(),
            vec!["limits".to_owned()],
        );
        let receipts = vec!["receipts".to_owned()];
        let once = Once::new(
            host.one_region_or_mrsc(TABLE)?,
            host.clock(),
            SystemRandom,
            receipts,
        );
        let app = conformance::later(conformance::application(limiter, once)?)?;
        Ok::<_, Box<dyn Error>>(Lambda::new(app)?)
    });
    writeln!(std::io::stderr(), "{ended}").ok();
    ExitCode::FAILURE
}
