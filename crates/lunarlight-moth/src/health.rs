//! Whether an application is up, whether it is ready, and what its doctor
//! finds: three routes an application mounts where it chooses.
//!
//! Liveness says the process answers, and asks nothing else, so an
//! orchestrator restarts one that has hung and leaves alone one whose
//! database is down: a restart does not bring a database back. Readiness
//! asks the application's own checks, its store and the services it
//! reaches, so that a load balancer sends nothing to an instance that
//! cannot serve. Each answers as the IETF draft "Health Check Response
//! Format for HTTP APIs" has a check answer: `application/health+json`,
//! a `status` of `pass`, `warn` or `fail`, and `200` for the first two
//! and `503` for the last, which is what an orchestrator or a balancer
//! reads. Neither says which check failed, as both are open to whoever
//! reaches the application; the log does, for the operator.
//!
//! Doctor's report is every check, readiness's and those the report
//! alone runs, each with what it found, in the format `lunarlight-doctor`
//! publishes. It names the application's parts and what they hold, so it
//! is answered only past a guard the application chooses, and is never
//! open by default. The checks are `lunarlight-doctor`'s, so that a check
//! written once serves the command-line doctor and these routes alike, and
//! its evidence is held so that no answer prints a credential.

use std::fmt;
use std::sync::Arc;

use http::StatusCode;
use http::header::{CACHE_CONTROL, HeaderValue};
use lunarlight_doctor::{Check, DynCheck, Report, Status};

use crate::answer::{Answer, Answered, Outcome, Response, written};
use crate::app::App;
use crate::extract::Extract;
use crate::held::Hold;
use crate::json::Json;
use crate::log::Logger;
use crate::router::RouteError;

/// The media type of a liveness's and a readiness's answer, as the draft
/// names it.
pub const HEALTH_JSON: &str = "application/health+json";

/// What an application that holds answers: the draft's `status` alone.
const PASS: &[u8] = br#"{"status":"pass"}"#;

/// What one that holds, with a warning, answers.
const WARN: &[u8] = br#"{"status":"warn"}"#;

/// What one that does not hold answers.
const FAIL: &[u8] = br#"{"status":"fail"}"#;

/// A check as the routes keep it, shared by each that runs it.
type Kept = Arc<dyn DynCheck + Send>;

/// What an application checks of itself: the checks its readiness asks,
/// and those doctor's report runs besides, each a `lunarlight-doctor`
/// [`Check`].
///
/// It is made with [`Health::new`], given its checks with
/// [`Health::ready`] and [`Health::reported`], and mounted with
/// [`App::readiness`] and [`App::doctor`]. A check holds what it looks at,
/// a clone of the store the context holds, say, so it is made where the
/// context is.
#[derive(Clone)]
pub struct Health {
    /// The name doctor's report is written under, such as `notes doctor`.
    name: String,
    /// The checks readiness asks, in the order they were given.
    ready: Vec<Kept>,
    /// Every check, readiness's among them, in the order they were given:
    /// what the report runs.
    all: Vec<Kept>,
}

impl Health {
    /// The health of an application whose doctor's report is written under
    /// `name`, with no check yet.
    #[must_use]
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ready: Vec::new(),
            all: Vec::new(),
        }
    }

    /// It, with `check` asked by readiness and run by the report: what an
    /// instance cannot serve without, such as its store answering.
    #[must_use]
    pub fn ready(mut self, check: impl Check + Send + 'static) -> Self {
        let check: Kept = Arc::new(check);
        self.ready.push(Arc::clone(&check));
        self.all.push(check);
        self
    }

    /// It, with `check` run by the report alone: what an operator wants to
    /// know and an instance serves without, such as a setting that is off
    /// or a key close to its end.
    #[must_use]
    pub fn reported(mut self, check: impl Check + Send + 'static) -> Self {
        self.all.push(Arc::new(check));
        self
    }

    /// The answer to a readiness's request, its checks run one after
    /// another; each that did not hold is named in a line of `logger`'s.
    async fn readiness(&self, logger: &Logger) -> Response {
        let report = Report::run(self.name.as_str(), &self.ready).await;
        for checked in report.checks() {
            let status = checked.finding().status();
            if matches!(status, Status::Warn | Status::Fail) {
                logger.warning(&format!(
                    "readiness: the check `{}` came out {status}",
                    checked.id()
                ));
            }
        }
        let (status, body) = match report.status() {
            Status::Ok | Status::Skip => (StatusCode::OK, PASS),
            Status::Warn => (StatusCode::OK, WARN),
            Status::Fail => (StatusCode::SERVICE_UNAVAILABLE, FAIL),
        };
        health(status, body)
    }

    /// The answer to a request for doctor's report: every check run, the
    /// report written as `lunarlight-doctor`'s JSON, `503` where it fails.
    async fn report(&self) -> Answered {
        let report = Report::run(self.name.as_str(), &self.all).await;
        let status = match report.status() {
            Status::Fail => StatusCode::SERVICE_UNAVAILABLE,
            Status::Ok | Status::Warn | Status::Skip => StatusCode::OK,
        };
        let mut answered = (status, Json(report)).answer();
        if let Outcome::Response(response) = &mut answered.0 {
            uncached(response);
        }
        answered
    }
}

/// Its name and its checks' ids; a check is the application's to show.
impl fmt::Debug for Health {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ids = |checks: &[Kept]| -> Vec<String> {
            checks.iter().map(|check| check.id().to_owned()).collect()
        };
        f.debug_struct("Health")
            .field("name", &self.name)
            .field("ready", &ids(&self.ready))
            .field("all", &ids(&self.all))
            .finish()
    }
}

/// A health check's answer: `body` as `application/health+json`, of
/// `status`, which no cache keeps, as a probe asks what holds now.
fn health(status: StatusCode, body: &[u8]) -> Response {
    let mut response = written(HEALTH_JSON, body.to_vec());
    *response.status_mut() = status;
    uncached(&mut response);
    response
}

/// `response`, kept by no cache.
fn uncached(response: &mut Response) {
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
}

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// The application, with a `GET` of `template` that answers whether it
    /// is up: `200`, `{"status":"pass"}` as `application/health+json`,
    /// whatever else holds, as an orchestrator that restarts a process
    /// whose database is down gains nothing. `/livez` is the usual path.
    ///
    /// It asks nothing, names nothing of the application and costs nothing
    /// to answer, so it is open; every guard the application declared holds
    /// its request as it holds any other.
    ///
    /// # Errors
    ///
    /// As [`App::route`] says.
    pub fn liveness(self, template: &str) -> Result<Self, RouteError> {
        self.get(template, || async { health(StatusCode::OK, PASS) })
    }

    /// The application, with a `GET` of `template` that answers whether it
    /// is ready to serve, as `health`'s readiness checks say: `200` and a
    /// `status` of `pass` where each holds or none was asked, `200` and
    /// `warn` where one warned and none failed, and `503` and `fail` where
    /// one failed, each as `application/health+json`, which no cache
    /// keeps. `/readyz` is the usual path.
    ///
    /// The answer names no check, as it is open: each that warned or failed
    /// is named in a line of the log instead. Its checks run each time it
    /// is asked, so an application whose checks reach a service holds the
    /// route to a rate limit, as it may any route.
    ///
    /// # Errors
    ///
    /// As [`App::route`] says.
    pub fn readiness(self, template: &str, health: &Health) -> Result<Self, RouteError> {
        let health = Arc::new(health.clone());
        self.get(template, move |logger: Logger| {
            let health = Arc::clone(&health);
            async move { health.readiness(&logger).await }
        })
    }

    /// The application, with a `GET` of `template` that answers doctor's
    /// report of every check `health` holds, to a request the guard `G`
    /// lets past: `lunarlight-doctor`'s JSON, `200`, or `503` where a check
    /// failed, which no cache keeps.
    ///
    /// `G` is an extractor the application chooses, such as a bearer token
    /// or a session of an operator's, and a request it refuses is answered
    /// with its refusal and runs no check: the report names the
    /// application's parts and what they hold, so there is no form of this
    /// route without a guard. Each value of the report's evidence is
    /// written redacted, and one that is a credential alone as `null`, as
    /// `lunarlight-doctor` writes it.
    ///
    /// # Errors
    ///
    /// As [`App::route`] says.
    pub fn doctor<G>(self, template: &str, health: &Health) -> Result<Self, RouteError>
    where
        G: Extract<C> + 'static,
    {
        let health = Arc::new(health.clone());
        self.get(template, move |_: G| {
            let health = Arc::clone(&health);
            async move { health.report().await }
        })
    }
}

#[cfg(test)]
mod tests;
