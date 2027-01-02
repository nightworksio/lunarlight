//! What the host hands an application to build itself over: its
//! environment, its outbound HTTP, its files in a bucket, its clock and its
//! randomness. This file compiles only for a component.

use lunarlight_clock::SystemClock;
use lunarlight_egress::{Egress, HostedError, NoResolver, Policy};
use lunarlight_egress_wasi::WasiHttp;
use lunarlight_files::ObjectsError;
use lunarlight_files_s3::{Bucket, Credentials, S3Files};
use lunarlight_http::Http;
use lunarlight_log::{Log, LogForm, LogLines};
use lunarlight_rand::SystemRandom;
use lunarlight_secret::EnvSecrets;
use wasip2::cli::environment::get_environment;

/// What a component's host hands its application, once for each request:
/// a host of `wasi:http` makes a new instance of the component for each.
///
/// It holds nothing, so a host of one's own that gives more holds one beside
/// what it gives.
#[derive(Debug, Default)]
#[non_exhaustive]
pub struct Host;

impl Host {
    /// The host of a component.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// The component's environment, as `wasi:cli` hands it over, as secrets:
    /// what its host was told to set, as `wasmtime serve --env` is.
    #[must_use]
    pub fn environment(&self) -> EnvSecrets {
        EnvSecrets::from_vars(get_environment())
    }

    /// The variable `name` of the component's environment, where it is set:
    /// for what reads a setting by a function of its name, as
    /// `lunarlight_files_s3`'s `Bucket::configured` does.
    #[must_use]
    pub fn var(&self, name: &str) -> Option<String> {
        let mut given = get_environment().into_iter();
        given.find_map(|(named, value)| (named == name).then_some(value))
    }

    /// A client of outbound HTTP that sends what `policy` allows, through
    /// `wasi:http`'s outgoing handler, which `lunarlight-egress-wasi` sends
    /// through on any host of components; the host may hold it to rules of
    /// its own beneath.
    ///
    /// # Errors
    ///
    /// When `policy` asks what the host cannot keep, as [`HostedError`] says.
    pub fn egress(&self, policy: Policy) -> Result<Egress<WasiHttp, NoResolver>, HostedError> {
        lunarlight_egress_wasi::client(policy)
    }

    /// The files kept in `bucket`, a bucket of S3's or of a service that
    /// speaks its API, behind the kit's files port, signed with
    /// `credentials` and sent through `http`: a component reaches no store of
    /// files but over outbound HTTP.
    ///
    /// `http` is a client of [`egress`](Self::egress). The credentials are
    /// the component's to read, as from its environment.
    ///
    /// # Errors
    ///
    /// [`ObjectsError`] where the bucket's region is not the name of one,
    /// its endpoint is no base URL of a host, or its name is not one S3
    /// gives a bucket.
    pub fn files<H: Http>(
        &self,
        bucket: &Bucket,
        credentials: Credentials,
        http: H,
    ) -> Result<S3Files<H, SystemClock>, ObjectsError> {
        lunarlight_files_s3::files(bucket, credentials, http, SystemClock)
    }

    /// The clock of the machine the component runs on.
    #[must_use]
    pub const fn clock(&self) -> SystemClock {
        SystemClock
    }

    /// Randomness from the machine the component runs on, through WASI.
    #[must_use]
    pub const fn random(&self) -> SystemRandom {
        SystemRandom
    }

    /// A sink for the application's lines that writes each to the
    /// component's standard error, which its host keeps in its log, as an
    /// object of JSON on a line of its own, for whatever gathers that log to
    /// read its fields. Each has passed through the application's redactor by
    /// then.
    ///
    /// An application read by a person takes
    /// `LogLines::stderr(LogForm::Text)` in its place.
    #[must_use]
    pub fn log(&self) -> impl Log + 'static {
        LogLines::stderr(LogForm::Json)
    }
}
