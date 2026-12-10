//! Requests sent with reqwest.

use std::fmt;
use std::future::ready;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use lunarlight_egress::outward::literal;
use lunarlight_egress::{Outward, Policy, Proxy};
use lunarlight_http::{Capped, Headers, Http, HttpError, Request, Response, UnansweredKind};
use reqwest::Url;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use rustls::ClientConfig;

use crate::error::{BuildError, reason};
use crate::tls;

/// [`Http`] over reqwest, with rustls.
///
/// It translates and decides nothing: where a request may lead was decided
/// before it came here, by [`Egress`](lunarlight_egress::Egress). It keeps
/// what the request says of itself, and refuses one that was not checked
/// where the policy has requests checked.
///
/// A request held to addresses gets a client of its own. What a name stands
/// for is a setting of a client, and so is the pool of open connections, in
/// which one to an address this request may not reach could be waiting.
#[derive(Clone)]
pub struct ReqwestHttp {
    policy: Policy,
    tls: ClientConfig,
    unheld: reqwest::Client,
}

impl ReqwestHttp {
    /// A client that connects as `policy` says.
    ///
    /// # Errors
    ///
    /// When the policy leaves names unchecked, when it names a proxy and keeps
    /// requests out of internal addresses, when a proxy reached over `http`
    /// is given a user, or when its roots or its proxy cannot be read.
    pub fn new(policy: Policy) -> Result<Self, BuildError> {
        if policy.outward == Outward::NamesUnchecked {
            return Err(BuildError::Unchecked);
        }
        let tls = tls::accepting(&policy)?;
        let builder = builder(&policy, &tls);
        let builder = match policy.through() {
            Proxy::Direct => builder.no_proxy(),
            _ if policy.outward == Outward::Only => return Err(BuildError::Proxied),
            Proxy::Environment => {
                let named = ENVIRONMENT
                    .iter()
                    .filter_map(|name| std::env::var(name).ok());
                refuse_a_user_in_the_clear(named)?;
                builder
            }
            Proxy::At(url) => {
                refuse_a_user_in_the_clear([url.expose().as_str()])?;
                builder.proxy(reqwest::Proxy::all(url.expose().as_str())?)
            }
        };
        Ok(Self {
            unheld: builder.build()?,
            policy,
            tls,
        })
    }

    /// The client `request` is sent with, or why it is not sent.
    fn client(&self, request: &Request) -> Result<reqwest::Result<reqwest::Client>, &'static str> {
        let Some(addresses) = &request.addresses else {
            return match self.policy.outward {
                Outward::InternalAllowed => Ok(Ok(self.unheld.clone())),
                _ => Err("the addresses its host stands for were not checked"),
            };
        };
        // A host written as an address is connected to as written, and no
        // resolver is asked.
        let written = Url::parse(&request.url.expose())
            .ok()
            .and_then(|url| literal(url.host_str()?));
        if addresses.is_empty() || written.is_some_and(|written| !addresses.contains(&written)) {
            return Err("its host stands for no address it may connect to");
        }
        if *self.policy.through() != Proxy::Direct {
            return Err("it is held to addresses, and a proxy looks names up itself");
        }
        Ok(builder(&self.policy, &self.tls)
            .no_proxy()
            .dns_resolver(Arc::new(Held(addresses.clone())))
            .build())
    }
}

/// The variables a client takes a proxy from, in either case.
const ENVIRONMENT: [&str; 6] = [
    "HTTPS_PROXY",
    "https_proxy",
    "HTTP_PROXY",
    "http_proxy",
    "ALL_PROXY",
    "all_proxy",
];

/// Refuses a proxy reached over `http` whose URL carries a user: no policy
/// allows a secret in the clear (see [`Proxy`]). A URL that cannot be read
/// is left to the client, which refuses it without showing it.
fn refuse_a_user_in_the_clear<S: AsRef<str>>(
    proxies: impl IntoIterator<Item = S>,
) -> Result<(), BuildError> {
    let told_in_the_clear = proxies.into_iter().any(|proxy| {
        Url::parse(proxy.as_ref())
            .is_ok_and(|url| url.scheme() == "http" && !url.username().is_empty())
    });
    if told_in_the_clear {
        return Err(BuildError::Proxy {
            reason:
                "its user would be sent in the clear, so it is reached over https or told no user"
                    .to_owned(),
        });
    }
    Ok(())
}

/// What every client of `policy` is built from. A redirect is the answer:
/// whether it is followed is for what checks the next host.
fn builder(policy: &Policy, tls: &ClientConfig) -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .tls_backend_preconfigured(tls.clone())
        .https_only(policy.pins.is_some())
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(policy.connect)
        .timeout(policy.total)
}

/// A resolver that answers every name with the addresses a request is held
/// to. It asks nobody, so there is no name under which it could answer with
/// any other.
struct Held(Vec<IpAddr>);

impl Resolve for Held {
    fn resolve(&self, _: Name) -> Resolving {
        // Port 0 is the URL's port.
        let at = |address: &IpAddr| SocketAddr::new(*address, 0);
        let addresses: Vec<SocketAddr> = self.0.iter().map(at).collect();
        let addresses: Addrs = Box::new(addresses.into_iter());
        Box::pin(ready(Ok(addresses)))
    }
}

impl Http for ReqwestHttp {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        let url = request.url.clone();
        match self.client(&request) {
            Ok(client) => exchange(client, request)
                .await
                .map_err(|error| HttpError::new(unanswered(&error), &url, reason(error))),
            Err(why) => Err(HttpError::new(UnansweredKind::Refused, &url, why)),
        }
    }
}

/// What the client answers `request` with.
async fn exchange(
    client: reqwest::Result<reqwest::Client>,
    request: Request,
) -> reqwest::Result<Response> {
    let method = match request.method {
        lunarlight_http::Method::Get => reqwest::Method::GET,
        lunarlight_http::Method::Head => reqwest::Method::HEAD,
        lunarlight_http::Method::Post => reqwest::Method::POST,
        lunarlight_http::Method::Put => reqwest::Method::PUT,
        lunarlight_http::Method::Patch => reqwest::Method::PATCH,
        lunarlight_http::Method::Delete => reqwest::Method::DELETE,
    };
    let mut builder = client?.request(method, request.url.expose().as_str());
    for (name, value) in &request.headers {
        builder = builder.header(name, value.expose().as_str());
    }
    let mut response = builder.body(request.body).send().await?;
    Ok(Response {
        status: response.status().as_u16(),
        headers: Headers::received(response.headers().iter().map(|(name, value)| {
            let value = String::from_utf8_lossy(value.as_bytes());
            (name.as_str(), value.into_owned())
        })),
        body: if request.method.answered_with_body() {
            body(&mut response, request.most).await?
        } else {
            Some(Vec::new())
        },
    })
}

/// The body of `response`, or nothing where it is longer than `most`: not
/// read where it announces that, and no further than `most` where it does not.
async fn body(response: &mut reqwest::Response, most: usize) -> reqwest::Result<Option<Vec<u8>>> {
    let mut body = Capped::new(most);
    if body.announced(response.content_length()).is_err() {
        return Ok(None);
    }
    while let Some(chunk) = response.chunk().await? {
        if body.push(&chunk).is_err() {
            return Ok(None);
        }
    }
    Ok(body.finish())
}

/// How far a request got that failed with `error`. Whether it connected is
/// asked before whether it ran out of time, because a connection that took
/// too long to open carried nothing.
fn unanswered(error: &reqwest::Error) -> UnansweredKind {
    if error.is_builder() {
        UnansweredKind::Refused
    } else if error.is_connect() {
        UnansweredKind::Unconnected
    } else if error.is_timeout() {
        UnansweredKind::TimedOut
    } else {
        UnansweredKind::Broken
    }
}

/// The policy alone: a client's own `Debug` shows the proxy it goes through.
impl fmt::Debug for ReqwestHttp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReqwestHttp")
            .field("policy", &self.policy)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
