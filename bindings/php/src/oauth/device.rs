//! `Lunarlight\OAuth\DeviceAuthorization`, the request a device that has no
//! browser makes for a code its user enters on another device, `Device`,
//! the codes it is answered, and `Polling`, each answer of the token
//! endpoint read until the user has answered (RFC 8628), over the crate's.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::{Client, Encoding, Grant, OAuthError, Preview, Token, posting, seconds, whole_seconds};
use crate::http::{Request, Response, held};
use crate::secret::Secret;
use crate::steps::Steps;
use crate::thrown::never_made;

/// The request a device makes at the device authorization endpoint for
/// its codes (RFC 8628, section 3.1). Its body is the client's parameters
/// and then the `scope`, and any other parameter after them; it is written
/// as a `Grant` is, and takes the same settings.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\DeviceAuthorization")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct DeviceAuthorization(lunarlight_oauth::DeviceAuthorization);

#[php_impl]
impl DeviceAuthorization {
    /// A request that asks for no scope: the service's default.
    pub fn __construct() -> Self {
        Self(lunarlight_oauth::DeviceAuthorization::new())
    }

    /// The same request, asking for `scope`: the scopes, joined by spaces.
    pub fn scope(&self, scope: &str) -> Self {
        Self(self.0.clone().scope(scope))
    }

    /// The same request, with the parameter `name` set to `value`: one a
    /// service asks for that RFC 8628 does not define, such as the
    /// `audience` or the `resource` a token is for.
    pub fn with(&self, name: &str, value: &str) -> Self {
        Self(self.0.clone().with(name, value))
    }

    /// The same request, written for an endpoint that may be plain `http`
    /// to any host, as `Grant::allowingHttp()` says.
    pub fn allowing_http(&self) -> Self {
        Self(posting::allowed(&self.0))
    }

    /// The same request, writing its body's parameters in `names`' order,
    /// as `Grant::order()` says.
    pub fn order(&self, names: Steps<'_>) -> Self {
        Self(posting::ordered(&self.0, names))
    }

    /// The same request, written in `encoding`.
    pub fn encoding(&self, encoding: Encoding) -> Self {
        Self(posting::encoded(&self.0, encoding))
    }

    /// The same request, reading no more than `bytes` of the answer, nor
    /// more than `Grant::MOST_ANSWER_BYTES`, which `Device::read()` reads at
    /// most.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below zero.
    pub fn within(&self, bytes: i64) -> Result<Self, PhpException> {
        posting::within(&self.0, bytes).map(Self)
    }

    /// The same request, saying who sends it by its `User-Agent`, `agent`,
    /// as `Grant::identified()` says.
    pub fn identified(&self, agent: &str) -> Self {
        Self(posting::identified(&self.0, agent))
    }

    /// The request that asks the device authorization endpoint `endpoint`
    /// for a device's codes as `client`, which `Device::read()` reads the
    /// answer to: a sealed `POST` of a form that asks for JSON, as
    /// `Grant::request()` writes one.
    ///
    /// # Errors
    ///
    /// As `Grant::request()`.
    pub fn request(&self, endpoint: &str, client: &Client) -> Result<Request, PhpException> {
        posting::request(&self.0, endpoint, client)
    }

    /// The request `request()` writes, with the client's secret or
    /// assertion left empty, as a `Preview`.
    ///
    /// # Errors
    ///
    /// As `request()`, but for an empty credential.
    pub fn preview(&self, endpoint: &str, client: &Client) -> Result<Preview, PhpException> {
        posting::preview(&self.0, endpoint, client)
    }
}

/// What a device authorization endpoint answered (RFC 8628, section 3.2):
/// the code the device presents, the code its user enters, and where. Each
/// code is a `Secret`, and so is the verification URI that carries the user
/// code, each leaving through a method alone: the device shows the user
/// code and the verification URI to its user, and never the device code.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\Device")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Device(lunarlight_oauth::Device);

#[php_impl]
impl Device {
    /// How many seconds a device waits between two requests for its token
    /// where the service did not say (RFC 8628, section 3.2).
    const INTERVAL: u64 = lunarlight_oauth::Device::INTERVAL.as_secs();

    /// Refuses to make one: only `read()` does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The codes `response` gives. A success that holds an `error` and no
    /// `device_code` is a refusal, and a `verification_url` is read where
    /// there is no `verification_uri`, as some services name it so.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `busy`, `refused` and `too_large` as
    /// `Token::read()` throws them; of `tokenless` where it holds no
    /// `device_code`, or an empty one; of `malformed` where it is not one
    /// JSON object, each member once, with an empty or no `user_code`, no
    /// verification URI or no `expires_in`, or a member of another type
    /// than RFC 8628 gives it; and of `bad_url` where a verification URI is
    /// not `https`, or `http` to this machine. An `Error` where the
    /// response was not made by the extension.
    pub fn read(response: &Response) -> Result<Self, PhpException> {
        let response = held(response.0.as_ref())?.clone();
        let read = lunarlight_oauth::Device::read(response);
        read.map(Self).map_err(OAuthError::thrown)
    }

    /// The same, taking verification URIs that are plain `http` to any
    /// host, for a service on a network the caller trusts that serves no
    /// TLS.
    ///
    /// # Errors
    ///
    /// As `read()`, but for plain `http`.
    pub fn read_allowing_http(response: &Response) -> Result<Self, PhpException> {
        let response = held(response.0.as_ref())?.clone();
        let read = lunarlight_oauth::Device::read_allowing_http(response);
        read.map(Self).map_err(OAuthError::thrown)
    }

    /// The code the device presents for its token, which its user never
    /// sees.
    pub fn device_code(&self) -> Secret {
        Secret::of_text(self.0.device_code())
    }

    /// The code the user enters at the verification URI.
    pub fn user_code(&self) -> Secret {
        Secret::of_text(self.0.user_code())
    }

    /// Where the user enters the user code: short, for a person to type.
    #[php(getter)]
    pub fn get_verification_uri(&self) -> String {
        self.0.verification_uri().to_owned()
    }

    /// Where the user goes with the user code already in it, such as by a
    /// QR code, where the service gives one (section 3.3.1).
    pub fn verification_uri_complete(&self) -> Option<Secret> {
        self.0.verification_uri_complete().map(Secret::of_text)
    }

    /// How many seconds both codes last from when they were answered.
    #[php(getter)]
    pub fn get_expires_in(&self) -> i64 {
        whole_seconds(self.0.expires_in())
    }

    /// How many seconds the device waits at least between two requests for
    /// its token: as the service said, or `INTERVAL`, and
    /// `Polling::SHORTEST` at least.
    #[php(getter)]
    pub fn get_interval(&self) -> i64 {
        whole_seconds(self.0.interval())
    }

    /// The grant that presents its device code at the token endpoint.
    pub fn grant(&self) -> Grant {
        Grant(self.0.grant())
    }

    /// The polling for its token, starting at its interval.
    pub fn polling(&self) -> Polling {
        Polling(self.0.polling())
    }
}

/// A device asking for its token until its user has answered (RFC 8628,
/// section 3.5): how long it waits before it asks again, and how that
/// grows. Every refusal but a wait ends the polling, the user's denial
/// (`access_denied`) and the codes' end (`expired_token`) among them, named
/// by its code. It reads no clock: the caller waits, and stops at the
/// codes' end.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\Polling")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Polling(lunarlight_oauth::Polling);

#[php_impl]
impl Polling {
    /// How many seconds longer every wait is once the service has said the
    /// device asks too often (RFC 8628, section 3.5).
    const SLOWER: u64 = lunarlight_oauth::Polling::SLOWER.as_secs();

    /// The fewest seconds between two requests, whatever the service says.
    const SHORTEST: u64 = lunarlight_oauth::Polling::SHORTEST.as_secs();

    /// The polling that waits `interval` seconds between two requests, and
    /// `SHORTEST` at least.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `interval` is below zero.
    pub fn __construct(interval: i64) -> Result<Self, PhpException> {
        Ok(Self(lunarlight_oauth::Polling::every(seconds(interval)?)))
    }

    /// How many seconds it waits between two requests now.
    #[php(getter)]
    pub fn get_interval(&self) -> i64 {
        whole_seconds(self.0.interval())
    }

    /// The token `response`, the token endpoint's answer to the device's
    /// grant, gives; or `null`, where the user has not yet answered, and the
    /// device waits its `$interval` before it asks again.
    ///
    /// # Errors
    ///
    /// As `Token::read()`, but for a refusal named `authorization_pending`
    /// or `slow_down`, which are waits: `busy` is a wait the caller
    /// chooses, by `OAuthError::$retryAfter` where the service said.
    pub fn read(&mut self, response: &Response) -> Result<Option<Token>, PhpException> {
        let response = held(response.0.as_ref())?.clone();
        let read = self.0.read(response).map_err(OAuthError::thrown)?;
        Ok(read.map(Token))
    }

    /// It, after a request that had no answer for the time the caller
    /// allowed, which the device asks less often after (RFC 8628, section
    /// 3.5): every wait is twice as long. How many seconds it waits now.
    pub fn timed_out(&mut self) -> i64 {
        whole_seconds(self.0.timed_out())
    }
}
