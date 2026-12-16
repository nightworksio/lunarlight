//! Requests sent with reqwest.

use std::fmt;
use std::future::ready;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use lunarlight_egress::outward::literal;
use lunarlight_egress::{Outward, Policy, Proxy};
use lunarlight_http::{Capped, Headers, Http, HttpError, Request, Response, UnansweredKind};
use lunarlight_native::{BuildError, Carrying, Proxied, Proxies};
use lunarlight_url::Url;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use rustls::ClientConfig;

use crate::error::{Failure, failure, unmade};
use crate::tls;
use crate::tunnel::Tunnels;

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
///
/// A request a proxy reached over TLS carries goes through a tunnel of
/// `lunarlight_native`'s, over the proxy's own TLS, and not through
/// reqwest's connector, which would reach the proxy with the host's TLS.
#[derive(Clone)]
pub struct ReqwestHttp {
    policy: Policy,
    tls: ClientConfig,
    proxies: Proxies,
    tunnels: Tunnels,
    unheld: reqwest::Client,
}

impl ReqwestHttp {
    /// A client that connects as `policy` says, its proxy taken from the
    /// environment where it says so.
    ///
    /// Which proxy, and which hosts are reached directly, are
    /// `lunarlight_native`'s `Proxies`, as every native adapter reads them.
    /// A proxy reached over TLS is checked against the policy's roots and
    /// never its pins, and is shown no identity: those are the host's.
    ///
    /// # Errors
    ///
    /// When the policy leaves names unchecked, when it names a proxy and
    /// keeps requests out of internal addresses, when its roots or its
    /// identity cannot be read, or when a proxy cannot be read or would be
    /// told a user in the clear where the policy sends none so.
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
        let tls = tls::accepting(&policy)?;
        let tunnels = Tunnels::of(&policy, &tls)?;
        let builder = builder(&policy, &tls);
        let builder = if proxies.is_empty() {
            builder.no_proxy()
        } else {
            // A proxy reached over TLS is never reqwest's to reach; a
            // request it carries goes through a tunnel.
            let read = proxies.clone();
            builder.proxy(reqwest::Proxy::custom(move |url| {
                let to = (url.scheme(), url.host_str(), url.port_or_known_default());
                let via = proxied(&read, to).filter(|via| !via.secured())?;
                reqwest::Url::parse(&via.url().expose()).ok()
            }))
        };
        Ok(Self {
            unheld: builder.build().map_err(unmade)?,
            policy,
            tls,
            proxies,
            tunnels,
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
        // A request held to no address was refused before it came here.
        if written.is_some_and(|written| !addresses.contains(&written)) {
            return Err("its host stands for no address it may connect to");
        }
        if url.is_some_and(|url| proxied(&self.proxies, parts(&url)).is_some()) {
            return Err("it is held to addresses, and a proxy looks names up itself");
        }
        Ok(builder(&self.policy, &self.tls)
            .no_proxy()
            .dns_resolver(Arc::new(Held(addresses.clone())))
            .build())
    }
}

/// Where a request to `url` goes: its scheme, its host and its port, the
/// scheme's own where it names none.
type To<'u> = (&'u str, Option<&'u str>, Option<u16>);

/// Where `url` goes, as a proxy is chosen by it.
fn parts(url: &Url) -> To<'_> {
    (url.scheme(), url.host_str(), url.port_or_known_default())
}

/// The proxy a request to `to` goes through, or none where it reaches its
/// host directly. It is asked by the URL this crate reads and by the one
/// reqwest reads, which name the same scheme, host and port: both read a
/// URL as the URL Standard does.
fn proxied<'p>(proxies: &'p Proxies, (scheme, host, port): To<'_>) -> Option<&'p Proxied> {
    let carrying = match scheme {
        "http" => Carrying::Http,
        "https" => Carrying::Https,
        _ => return None,
    };
    proxies.through(carrying, host?, port?)
}

/// What every client of `policy` is built from. A redirect is the answer:
/// whether it is followed is for what checks the next host. Each read of a
/// connection waits no longer than the policy's idle, so a service that
/// goes quiet is given up on, whether or not the policy has a total.
fn builder(policy: &Policy, tls: &ClientConfig) -> reqwest::ClientBuilder {
    let builder = reqwest::Client::builder()
        .tls_backend_preconfigured(tls.clone())
        .https_only(policy.pins.is_some())
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(policy.connect.get())
        .read_timeout(policy.idle.get());
    match policy.total {
        Some(total) => builder.timeout(total.get()),
        None => builder,
    }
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
        if let Some(refused) = request.unsendable() {
            return Err(refused);
        }
        let url = request.url.clone();
        let client = self
            .client(&request)
            .map_err(|why| HttpError::new(UnansweredKind::Refused, &url, why))?;
        let at = Url::parse(&url.expose()).ok();
        let tunnelled = at
            .and_then(|at| proxied(&self.proxies, parts(&at)))
            .filter(|via| via.secured());
        let answered = match tunnelled {
            None => exchange(client, request, None, self.policy.idle.get()).await,
            // reqwest's own clock is not on a tunnel's request, so this one
            // is, over the whole of it, its body read included, where the
            // policy has a total.
            Some(via) => {
                let tunnel = Some((&self.tunnels, via));
                let sent = exchange(client, request, tunnel, self.policy.idle.get());
                match self.policy.total {
                    None => sent.await,
                    Some(total) => {
                        let timed = tokio::time::timeout(total.get(), sent).await;
                        timed.unwrap_or_else(|_| {
                            let why = "it was not answered in the time the policy gives";
                            Err((UnansweredKind::TimedOut, why.to_owned()))
                        })
                    }
                }
            }
        };
        answered.map_err(|(unanswered, why)| HttpError::new(unanswered, &url, why))
    }
}

/// What `request` is answered with: by the client, or through a tunnel
/// where `tunnelled` says so, the client building it alone. No part of the
/// answer's body is waited for longer than `idle`.
async fn exchange(
    client: reqwest::Result<reqwest::Client>,
    request: Request,
    tunnelled: Option<(&Tunnels, &Proxied)>,
    idle: Duration,
) -> Result<Response, Failure> {
    let client = client.map_err(failure)?;
    let method = match request.method {
        lunarlight_http::Method::Get => reqwest::Method::GET,
        lunarlight_http::Method::Head => reqwest::Method::HEAD,
        lunarlight_http::Method::Post => reqwest::Method::POST,
        lunarlight_http::Method::Put => reqwest::Method::PUT,
        lunarlight_http::Method::Patch => reqwest::Method::PATCH,
        lunarlight_http::Method::Delete => reqwest::Method::DELETE,
    };
    let most = request.reads();
    let mut builder = client.request(method, request.url.expose().as_str());
    for (name, value) in &request.headers {
        builder = builder.header(name, value.expose().as_str());
    }
    let built = builder.body(request.body).build().map_err(failure)?;
    let mut response = match tunnelled {
        None => client.execute(built).await.map_err(failure)?,
        Some((tunnels, via)) => tunnels.send(via, built).await?,
    };
    let mut answer = Response::new(
        response.status().as_u16(),
        // A value's bytes are read a character for each, as Fetch reads
        // them, so a byte past ASCII is read as every client reads it.
        Headers::received_bytes(
            response
                .headers()
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_bytes())),
        ),
        Vec::new(),
    )
    .within(most);
    if request.method.answered_with_body() {
        let announced = answer.announced_length();
        answer.body = body(&mut response, most, announced, idle).await?;
    }
    Ok(answer)
}

/// The body of `response`, or nothing where it is longer than `most`: not
/// read where its headers announce that, as every adapter reads them, and no
/// further than `most` where they do not. Each part is waited for no longer
/// than `idle`: reqwest's own clock between reads is not on a body that
/// came through a tunnel, so this one is, on every body alike.
async fn body(
    response: &mut reqwest::Response,
    most: usize,
    announced: Option<u64>,
    idle: Duration,
) -> Result<Option<Vec<u8>>, Failure> {
    let mut body = Capped::new(most);
    if body.announced(announced).is_err() {
        return Ok(None);
    }
    loop {
        let part = tokio::time::timeout(idle, response.chunk()).await;
        let Ok(part) = part else {
            return Err(quiet());
        };
        let Some(chunk) = part.map_err(failure)? else {
            break;
        };
        if body.push(&chunk).is_err() {
            return Ok(None);
        }
    }
    Ok(body.finish())
}

/// The failure of a request whose service went quiet for longer than the
/// policy's idle.
pub(crate) fn quiet() -> Failure {
    let why = "nothing came back in the time the policy gives between two parts";
    (UnansweredKind::TimedOut, why.to_owned())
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
