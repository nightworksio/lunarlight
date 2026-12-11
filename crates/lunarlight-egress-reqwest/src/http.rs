//! Requests sent with reqwest.

use std::fmt;
use std::future::ready;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use lunarlight_egress::outward::literal;
use lunarlight_egress::{Outward, Policy, Proxy};
use lunarlight_http::{Capped, Headers, Http, HttpError, Request, Response, UnansweredKind};
use lunarlight_native::{BuildError, Carrying, Proxied, Proxies};
use reqwest::Url;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use rustls::ClientConfig;

use crate::error::{reason, unmade};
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
    proxies: Proxies,
    unheld: reqwest::Client,
}

impl ReqwestHttp {
    /// A client that connects as `policy` says, its proxy taken from the
    /// environment where it says so.
    ///
    /// Which proxy, and which hosts are reached directly, are
    /// `lunarlight_native`'s `Proxies`, as every native adapter reads them.
    /// reqwest reaches a proxy over TLS with the TLS it speaks to the host,
    /// so a policy that pins certificates or shows an identity takes no
    /// proxy reached over `https`: its certificate would be held to the
    /// host's pins, and it would be shown who connects to the host.
    ///
    /// # Errors
    ///
    /// When the policy leaves names unchecked, when it names a proxy and
    /// keeps requests out of internal addresses, when its roots or its
    /// identity cannot be read, or when a proxy cannot be read, would be
    /// told a user in the clear, or is reached over `https` by a policy
    /// that pins certificates or shows an identity.
    pub fn new(policy: Policy) -> Result<Self, BuildError> {
        Self::made(policy, |name| std::env::var(name).ok())
    }

    /// [`new`](Self::new), with the environment read through `environment`.
    pub(crate) fn made(
        policy: Policy,
        environment: impl Fn(&str) -> Option<String>,
    ) -> Result<Self, BuildError> {
        if policy.outward == Outward::NamesUnchecked {
            return Err(BuildError::Unchecked);
        }
        if *policy.through() != Proxy::Direct && policy.outward == Outward::Only {
            return Err(BuildError::Proxied);
        }
        let proxies = Proxies::of(&policy, environment)?;
        let hosts_tls = policy.pins.is_some() || policy.identity.is_some();
        if hosts_tls && proxies.each().any(Proxied::secured) {
            return Err(BuildError::Proxy {
                reason: "it is reached over https with the host's own TLS here, which would hold it to the host's pins and show it the host's identity".to_owned(),
            });
        }
        // What the policy asks for is judged before its roots and its
        // identity are read: one it cannot be kept as is refused whatever
        // they hold.
        let tls = tls::accepting(&policy)?;
        let builder = builder(&policy, &tls);
        let builder = if proxies.is_empty() {
            builder.no_proxy()
        } else {
            let read = proxies.clone();
            builder.proxy(reqwest::Proxy::custom(move |url| through(&read, url)))
        };
        Ok(Self {
            unheld: builder.build().map_err(unmade)?,
            policy,
            tls,
            proxies,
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
        let url = Url::parse(&request.url.expose()).ok();
        let written = url.as_ref().and_then(|url| literal(url.host_str()?));
        if addresses.is_empty() || written.is_some_and(|written| !addresses.contains(&written)) {
            return Err("its host stands for no address it may connect to");
        }
        if url.is_some_and(|url| through(&self.proxies, &url).is_some()) {
            return Err("it is held to addresses, and a proxy looks names up itself");
        }
        Ok(builder(&self.policy, &self.tls)
            .no_proxy()
            .dns_resolver(Arc::new(Held(addresses.clone())))
            .build())
    }
}

/// The proxy a request to `url` goes through, as its URL, or none where it
/// reaches its host directly.
fn through(proxies: &Proxies, url: &Url) -> Option<Url> {
    let carrying = match url.scheme() {
        "http" => Carrying::Http,
        "https" => Carrying::Https,
        _ => return None,
    };
    let via = proxies.through(carrying, url.host_str()?, url.port_or_known_default()?)?;
    Url::parse(&via.url().expose()).ok()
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
