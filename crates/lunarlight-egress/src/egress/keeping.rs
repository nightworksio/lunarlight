//! A client that keeps the cookies it is answered with, and sends each back
//! where it may go.
//!
//! What a cookie is kept for and which requests it goes with is the `Jar`'s
//! to say, `lunarlight_http`'s, which checks each as RFC 6265bis has it. What
//! is here is when it is asked: for every request that leaves, each redirect
//! followed among them, by the URL of that request and no other. So a host a
//! redirect leads to is sent the cookies that are its own, and none of those
//! of the host that led there, and what each answer sets is kept for the
//! host that answered.

use lunarlight_clock::{Clock, Timer};
use lunarlight_http::{Http, HttpError, Jar, Request, Response};
use lunarlight_secret::{Secret, SecretText};

use super::streamed::Sends;
use super::{Egress, Following};
use crate::origins::Origins;
use crate::resolver::Resolver;

/// The header a request's cookies are in.
const COOKIE: &str = "Cookie";

/// An [`Egress`] that keeps cookies across the requests it sends, made by
/// [`Egress::keeping`].
///
/// Every request and every redirect it follows carries the cookies its jar
/// holds for its URL, and the cookies of every answer are kept, a redirect's
/// among them. A cookie the jar refuses is passed over, as a browser passes
/// it over. A request its caller gave a `Cookie` header goes as it was
/// given, with none of the jar's beside it, and a redirect to another origin
/// leaves that header behind.
///
/// It is an [`Http`] itself, and its `Debug` shows no cookie: the jar's says
/// how many it holds, and the header each request carries is one secret,
/// names and values alike.
#[derive(Debug)]
pub struct Keeping<H, R, C> {
    egress: Egress<H, R>,
    jar: Jar<C>,
}

impl<H, R> Egress<H, R> {
    /// This client, keeping the cookies of its answers in `jar` and sending
    /// them back where they may go.
    ///
    /// The jar says how widely: by origin as [`Jar::new`] makes one, or by
    /// host as RFC 6265 does with
    /// [`Scope::Host`](lunarlight_http::Scope::Host), for which it is told
    /// the public suffixes no cookie may be set for.
    ///
    /// ```
    /// use lunarlight_egress::{Egress, Policy};
    /// use lunarlight_http::{Headers, Http, Jar, Method, Request, Response};
    /// use lunarlight_testkit::{FakeResolver, ScriptedHttp, StoppedClock, answered};
    ///
    /// let url = "https://shop.out-there/cart";
    /// let set = Headers::received([("Set-Cookie", "basket=7; Secure")]);
    /// let http = ScriptedHttp::default()
    ///     .answering(Method::Get, url, Response::new(200, set, ""))
    ///     .answering(Method::Get, url, Response::new(200, Headers::new(), ""));
    /// let names = FakeResolver::default().with("shop.out-there", [[192, 88, 99, 10]]);
    /// let client = Egress::new(&http, names, Policy::STANDARD)
    ///     .keeping(Jar::new(StoppedClock::default()));
    ///
    /// for _ in 0..2 {
    ///     answered(client.send(Request::new(Method::Get, url.into())))??;
    /// }
    /// let sent = http.sent();
    /// assert!(sent[0].headers.get("cookie").is_none());
    /// let carried = sent[1].headers.get("cookie").map(|held| held.expose().to_string());
    /// assert_eq!(carried.as_deref(), Some("basket=7"));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn keeping<C>(self, jar: Jar<C>) -> Keeping<H, R, C> {
        Keeping { egress: self, jar }
    }
}

impl<H, R, C> Keeping<H, R, C> {
    /// The client whose cookies these are.
    pub(super) const fn egress(&self) -> &Egress<H, R> {
        &self.egress
    }

    /// The jar, to let its cookies go, as at the end of a session, or to
    /// put one in it that no answer set.
    #[must_use]
    pub const fn jar(&self) -> &Jar<C> {
        &self.jar
    }

    /// This client, with each request sent through it let follow redirects
    /// to its own origin and to `origins`, as [`Egress::following`] lets one,
    /// and the cookies of every hop kept and sent as they are here.
    #[must_use]
    pub const fn following<'a>(&'a self, origins: &'a Origins) -> Following<'a, H, R, C> {
        Following {
            egress: &self.egress,
            origins,
            jar: Some(&self.jar),
        }
    }
}

impl<H: Http, R: Resolver + Timer + Clock, C: Clock> Http for Keeping<H, R, C> {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        let jar = Some(&self.jar);
        self.egress.by_deadline(request, None, jar).await
    }
}

/// What `client` answers `request`, which the policy let through, with the
/// cookies `jar` holds for its URL on it, and those of the answer kept for
/// that URL.
pub(super) async fn exchanged<S: Sends, C: Clock>(
    client: &S,
    request: Request,
    jar: Option<&Jar<C>>,
) -> Result<S::Answer, HttpError> {
    let Some(jar) = jar else {
        return client.exchange(request).await;
    };
    let url = request.url.clone();
    let response = client.exchange(carrying(request, jar)).await?;
    // A cookie the jar refuses is not kept, and the answer stands.
    let _refused = jar.store(&url.expose(), S::head(&response));
    Ok(response)
}

/// `request` with the cookies `jar` holds for its URL, where it carries none
/// of its caller's.
///
/// The whole header is one secret: a cookie's name may say whose it is.
fn carrying<C: Clock>(request: Request, jar: &Jar<C>) -> Request {
    if request.headers.get(COOKIE).is_some() {
        return request;
    }
    match jar.header(&request.url.expose()) {
        Some(held) => {
            let cookies: Secret<String> = Secret::named("COOKIE", held.expose().as_str());
            request.header(COOKIE, SecretText::secret(cookies))
        }
        None => request,
    }
}
