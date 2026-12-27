//! Where a question's requests may lead, and how long it has.

use std::time::Duration;

use lunarlight_egress::{Hosts, Outward, Policy, Timeout};
use lunarlight_problem::{Explain, Problem};

use super::call::{Call, INSIDE, TIMEOUT};
use super::explain::{ASK_FAILED, late, unasked, usage};

/// The most seconds a question may be given.
const MOST_SECONDS: usize = 600;

/// The time a question has where it is given none.
const GIVEN: Timeout = Timeout::seconds::<60>();

/// The most redirects followed: a repository that was renamed takes one, a
/// registry that sends to a mirror near its caller another.
const MOST_REDIRECTS: u8 = 5;

/// How long the whole of `call` may take.
///
/// # Errors
///
/// Where `--timeout` is no number of seconds it takes.
pub(super) fn limit(call: &Call) -> Result<Timeout, Problem> {
    let seconds = call.count(TIMEOUT, MOST_SECONDS)?;
    let limit = seconds
        .and_then(|seconds| u64::try_from(seconds).ok())
        .and_then(|seconds| Timeout::new(Duration::from_secs(seconds)).ok());
    Ok(limit.unwrap_or(GIVEN))
}

/// What each request of `call` is held to: the public internet, or, where
/// the call names hosts of its own, those hosts and no other.
///
/// The two are never mixed. A policy that let every request inside for the
/// sake of one named host would let a redirect of any other service there.
///
/// # Errors
///
/// Where a host named is none.
pub(super) fn policy(call: &Call, limit: Timeout) -> Result<Policy, Problem> {
    let policy = Policy {
        total: Some(limit),
        redirects: MOST_REDIRECTS,
        ..Policy::STANDARD
    };
    if !call.has(INSIDE) {
        return Ok(policy);
    }
    let hosts = Hosts::new(call.each(INSIDE)).map_err(|error| unasked(&error))?;
    Ok(policy.only(hosts).outward(Outward::InternalAllowed))
}

/// Whether `call` may reach `url` as it is written: over plain HTTP only
/// where it names the hosts of its own its requests are held to.
///
/// # Errors
///
/// Where it may not.
pub(super) fn secure(call: &Call, url: &str) -> Result<(), Problem> {
    let plain = url
        .get(.."http:".len())
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("http:"));
    if plain && !call.has(INSIDE) {
        return Err(usage(format!(
            "A service is reached over HTTPS, but for a host `{INSIDE}` names."
        )));
    }
    Ok(())
}

/// What `asking` answers within `limit`, or that it came too late.
///
/// # Errors
///
/// As `asking` fails, and where the time passes first.
pub(super) async fn within<T>(
    limit: Timeout,
    asking: impl Future<Output = Result<T, Problem>>,
) -> Result<T, Problem> {
    tokio::time::timeout(limit.get(), asking)
        .await
        .unwrap_or_else(|_| Err(late()))
}

/// The client `made` of a policy, or why there is none.
///
/// # Errors
///
/// Where the policy cannot be carried out on this machine.
pub(super) fn client<H, E: Explain>(made: Result<H, E>) -> Result<H, Problem> {
    made.map_err(|error| error.explain(ASK_FAILED))
}
