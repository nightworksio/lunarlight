//! What an application's answers carry besides what its handlers write, as
//! the application declares it.

use std::sync::Arc;

use http::Method;
use http::request::Parts;
use lunarlight_http::{Listening, SecurityHeaders};

use super::App;
use crate::answer::Response;
use crate::carried::Carried;
use crate::cors::Crossing;
use crate::held::Hold;
#[cfg(feature = "compression")]
use crate::packed::Compression;
use crate::peer::Encrypted;
use crate::pipeline::Stage;
use crate::proxies::TrustedProxies;

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// The application, answering with `headers`, in place of the strict
    /// ones it answers with otherwise.
    ///
    /// They are `lunarlight-http`'s [`SecurityHeaders`]: a
    /// `Content-Security-Policy`, `Strict-Transport-Security`,
    /// `X-Content-Type-Options`, `Referrer-Policy` and who may frame a
    /// page, each changed by a method of its own and left out by its name.
    /// Every answer carries them, a refusal among them, but one whose
    /// handler wrote a header of the same name, which is left as it is; and
    /// those of a group with headers of its own, as
    /// [`Group::security_headers`](crate::Group::security_headers) says.
    ///
    /// `Strict-Transport-Security` is written only where the application
    /// says it is served over TLS, by an encrypted [`App::listening`], or its
    /// host says the connection is, by an [`Encrypted`], or a proxy it trusts
    /// says the client's is, as [`App::trusting`] has it: it binds a browser to TLS for as long as it
    /// says, so no answer guesses it.
    ///
    /// ```
    /// use std::task::Poll;
    ///
    /// use lunarlight_http::{Referrer, SecurityHeaders, SecurityPart};
    /// use lunarlight_moth::App;
    ///
    /// let headers = SecurityHeaders::strict()
    ///     .referrer(Referrer::StrictOrigin)
    ///     .without(SecurityPart::Csp);
    /// let app = App::new(())
    ///     .security_headers(headers)
    ///     .get("/", || async { "notes" })?;
    /// let request = http::Request::get("/").body(Vec::<u8>::new())?;
    /// let Poll::Ready(answer) = lunarlight_port::poll_once(app.answer(request)) else {
    ///     return Err("the handler answers at once".into());
    /// };
    /// assert_eq!(answer.headers()["content-security-policy"], "frame-ancestors 'none'");
    /// assert_eq!(answer.headers()["referrer-policy"], "strict-origin");
    /// assert!(!answer.headers().contains_key("strict-transport-security"));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn security_headers(mut self, headers: SecurityHeaders) -> Self {
        self.pipeline.security = Arc::new(headers);
        self
    }

    /// Whether it has a source of random bytes, which a host gives it and a
    /// test with [`App::random`].
    pub(crate) fn draws(&self) -> bool {
        self.pipeline.ids.random().is_some()
    }

    /// The application, taking the word of `proxies` for whom a request
    /// came from, in place of any it trusted before: none unless it is
    /// told of one.
    ///
    /// The [`Peer`](crate::Peer) beside each request is then the client
    /// they name, before anything else reads it, so a rate limit holds the
    /// client and not the proxy, and a handler, a guard and a watch each
    /// see it. Where they say whether the client's connection is over TLS,
    /// that decides whether `Strict-Transport-Security` is written, and
    /// [`App::listening`] does where they do not.
    ///
    /// Which host the client asked for is not read from them:
    /// [`App::listening`] names the host, the port and the scheme the
    /// application's clients reach.
    #[must_use]
    pub fn trusting(mut self, proxies: TrustedProxies) -> Self {
        self.pipeline.proxies = Some(proxies);
        self
    }

    /// The application, packing the answers `compression` says, in place of
    /// those of at least 1024 bytes it packs otherwise.
    ///
    /// It packs none on a host whose platform does so itself, nor once it is
    /// [`App::without`] [`Stage::Compression`].
    #[cfg(feature = "compression")]
    #[must_use]
    pub fn compression(mut self, compression: Compression) -> Self {
        self.pipeline.compression = compression;
        self
    }

    /// `response`, to a request of `method`, as it is sent: with what its
    /// CORS says of it by `crossing`, what `carried` holds, packed where it is
    /// to be, and with no body where the request was a `HEAD`.
    pub(super) fn sent(
        mut response: Response,
        method: &Method,
        crossing: Option<Crossing>,
        carried: &Carried,
    ) -> Response {
        if let Some(crossing) = crossing {
            crossing.carry(response.headers_mut());
        }
        carried.write(response.status(), response.headers_mut());
        #[cfg(feature = "compression")]
        carried.pack(&mut response);
        if *method == Method::HEAD {
            response.body_mut().clear();
        }
        response
    }

    /// The proxies whose word it takes, where it trusts any: what a host that
    /// counts what each client holds of it asks who a request's client is.
    #[must_use]
    pub const fn proxies(&self) -> Option<&TrustedProxies> {
        self.pipeline.proxies.as_ref()
    }

    /// The slot of what the answer to the request of `parts` carries, put
    /// beside it for whatever it passes to add to, once the client the
    /// trusted proxies name is beside it.
    pub(super) fn carrying(&self, parts: &mut Parts) -> Carried {
        let proxies = self.pipeline.proxies.as_ref();
        let encrypted = proxies
            .and_then(|proxies| proxies.settle(parts))
            .or_else(|| parts.extensions.get::<Encrypted>().map(|_| true));
        let carried = self.carried(encrypted);
        #[cfg(feature = "compression")]
        if self.is_on(Stage::Compression) {
            carried.asked(&parts.headers, self.pipeline.compression);
        }
        parts.extensions.insert(carried.clone());
        carried
    }

    /// A slot that holds what the application itself declares, for a
    /// connection `encrypted` as a trusted proxy or the host says, or as the
    /// application says of where it listens where neither does.
    pub(super) fn carried(&self, encrypted: Option<bool>) -> Carried {
        let security = self
            .is_on(Stage::SecurityHeaders)
            .then(|| Arc::clone(&self.pipeline.security));
        let encrypted = encrypted.unwrap_or_else(|| {
            let listening = self.guards.listening.as_ref();
            listening.is_some_and(Listening::is_encrypted)
        });
        Carried::new(security, self.pipeline.ids.random(), encrypted)
    }
}
