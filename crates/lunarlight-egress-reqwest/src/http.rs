//! Requests sent with reqwest.

use std::fmt;
use std::future::ready;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use lunarlight_egress::outward::literal;
use lunarlight_egress::{Failed, Outward, Policy, Proxy, Timeout, as_judged};
use lunarlight_http::{
    BodyPieces, Headers, Http, HttpError, Request, Response, ShownHeaders, Streamed, StreamedHttp,
    UnansweredKind,
};
use lunarlight_native::{BuildError, Carrying, Proxied, Proxies};
use lunarlight_secret::SecretText;
use lunarlight_url::{Host, Url};
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::header::HeaderValue;
use rustls::ClientConfig;
use tokio::time::Instant;

use crate::error::{failure, unmade};
use crate::tls;
use crate::tunnel::Tunnels;

/// [`Http`] over reqwest, with rustls.
///
/// It translates and decides nothing: where a request may lead was decided
/// before it came here, by [`Egress`](lunarlight_egress::Egress). It keeps
/// what the request says of itself, and refuses one that was not checked
/// where the policy has requests checked.
///
/// A URL is read once, as the policy reads it. reqwest is handed that
/// reading, and a request reqwest reads as leading to another scheme, host
/// or port is not sent, as `egress`'s [`as_judged`] says: what it connects
/// to, and the `Host` and the name it shows TLS, are those that were
/// judged. A proxy it reaches in the clear is the one `native` read, at
/// the host and the port it read, told who asks in the words it wrote.
///
/// A request held to addresses is sent with a client of those addresses.
/// What a name stands for is a setting of a client, and so is the pool of
/// open connections, so a client whose resolver answers with the addresses
/// a request is held to, and no others, holds no connection to an address
/// that request may not reach. So is how long a connection may take to
/// open, which is the request's own `connect` where it carries one, what
/// the lookup of its name left of the policy's, and never more than the
/// policy's; a shorter one is rounded down to its step, as below. The last
/// 16 such clients are kept, each by its set of addresses and its
/// step, so the requests a crawl or a sender makes to one host keep their
/// connections, and none opens one it may not. The answer is held to the
/// policy's idle and total alone.
///
/// A request held to no address is sent with the one client whose
/// connections are kept, which opens each within the policy's `connect`,
/// unless the request carries a `connect` shorter than that. Then it is
/// sent with a client of that `connect`, built as the kept one is, so the
/// caller's time holds, rounded down to one of four steps in each doubling
/// of milliseconds; the last few such clients are kept too, each by its
/// step, so a caller whose time drifts, as one worked out from a deadline
/// does, keeps its connections as well. A request a tunnel carries is only
/// built by a client, and so always by the kept one; the tunnel opens
/// within the shorter of the two times.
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
    /// The proxies reached in the clear, as reqwest is handed them, which
    /// every client of a request held to no address goes through.
    cleartext: Vec<reqwest::Proxy>,
    unheld: reqwest::Client,
    /// The clients of the requests held to no address whose `connect` is
    /// shorter than the policy's, each by the step of that `connect`.
    shorter: Arc<Kept<Duration>>,
    /// The clients of the requests held to addresses, each by its set of
    /// addresses, in order, and its step of `connect`.
    held: Arc<Kept<(Vec<IpAddr>, Duration)>>,
}

/// How many clients of a shorter `connect` are kept: enough for the few
/// times a caller asks for, and few enough that a caller asking a new time
/// each time holds no more than these.
const SHORTER: usize = 4;

/// How many clients of requests held to addresses are kept: enough for the
/// hosts a crawl or a sender sends to at once, and few enough that one
/// that sends to a new host each time holds no more pools than these.
pub(crate) const HELD: usize = 16;

/// Clients kept by what they were built for, at most `most` of them, the
/// one used last at the end. Shared by every clone of the adapter, as the
/// kept client's connections are.
pub(crate) struct Kept<K> {
    most: usize,
    clients: Mutex<Vec<(K, reqwest::Client)>>,
}

impl<K: PartialEq> Kept<K> {
    /// None yet, and at most `most`.
    const fn new(most: usize) -> Self {
        Self {
            most,
            clients: Mutex::new(Vec::new()),
        }
    }

    /// The clients kept, held while the guard is.
    fn clients(&self) -> MutexGuard<'_, Vec<(K, reqwest::Client)>> {
        self.clients.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The client kept for `key`, now the one used last, or the one `make`
    /// builds, kept as [`keep`](Self::keep) keeps it. The client is built
    /// with the lock let go of.
    fn or_made(
        &self,
        key: K,
        make: impl FnOnce() -> reqwest::Result<reqwest::Client>,
    ) -> reqwest::Result<reqwest::Client> {
        let found = used(&mut self.clients(), &key);
        if let Some(client) = found {
            return Ok(client);
        }
        Ok(self.keep(key, make()?))
    }

    /// `made`, kept for `key` in place of the client used longest ago; or
    /// the one another call kept for `key` while `made` was built, which
    /// is taken instead.
    pub(crate) fn keep(&self, key: K, made: reqwest::Client) -> reqwest::Client {
        let mut kept = self.clients();
        if let Some(client) = used(&mut kept, &key) {
            return client;
        }
        if kept.len() >= self.most {
            kept.remove(0);
        }
        kept.push((key, made.clone()));
        made
    }

    /// What each client kept was built for, the one used last at the end.
    #[cfg(test)]
    pub(crate) fn keys(&self) -> Vec<K>
    where
        K: Clone,
    {
        self.clients().iter().map(|(key, _)| key.clone()).collect()
    }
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
        // A proxy reached over TLS is never reqwest's to reach; a request
        // it carries goes through a tunnel.
        let cleartext = proxies
            .each()
            .filter(|via| !via.secured())
            .map(|via| cleartext(&proxies, via))
            .collect::<Result<Vec<_>, _>>()?;
        let unheld = cleartext_proxied(builder(&policy, &tls), &cleartext);
        Ok(Self {
            unheld: unheld.build().map_err(unmade)?,
            policy,
            tls,
            proxies,
            tunnels,
            cleartext,
            shorter: Arc::new(Kept::new(SHORTER)),
            held: Arc::new(Kept::new(HELD)),
        })
    }

    /// The client of a request held to no address that may take `connect`
    /// to open its connection: the kept one, unless that is shorter than the
    /// policy's, and then the one kept for that `connect`, or one made and
    /// kept in place of the one used longest ago.
    ///
    /// A shorter `connect` is rounded down to its [`step`], so a time worked
    /// out from a deadline, a little shorter each request, finds the client
    /// of the ones before it, and no client waits longer than it was asked
    /// to. A client is built with the lock let go of, and one another call
    /// kept for the same step meanwhile is taken instead.
    fn unheld(&self, connect: Duration) -> reqwest::Result<reqwest::Client> {
        if connect >= self.policy.connect.get() {
            return Ok(self.unheld.clone());
        }
        let connect = step(connect);
        self.shorter.or_made(connect, || {
            let builder = builder(&self.policy, &self.tls).connect_timeout(connect);
            cleartext_proxied(builder, &self.cleartext).build()
        })
    }

    /// The client of a request held to `addresses` that may take `connect`
    /// to open its connection: the one kept for that set of addresses and
    /// that step of `connect`, or one made and kept in place of the one used
    /// longest ago. The set is in order, so the same addresses in another
    /// order find the same client; a client made answers them in the order
    /// its request was held to them.
    fn held(&self, addresses: &[IpAddr], connect: Duration) -> reqwest::Result<reqwest::Client> {
        // Never longer than the policy's, and a shorter one rounded down to
        // its step, as a request held to no address is.
        let most = self.policy.connect.get();
        let connect = if connect >= most { most } else { step(connect) };
        let mut set = addresses.to_vec();
        set.sort_unstable();
        set.dedup();
        self.held.or_made((set, connect), || {
            builder(&self.policy, &self.tls)
                .no_proxy()
                .connect_timeout(connect)
                .dns_resolver(Arc::new(Held(addresses.to_vec())))
                .build()
        })
    }

    /// The times of the clients of a shorter `connect` kept, the one used
    /// last at the end.
    #[cfg(test)]
    pub(crate) fn shorter_kept(&self) -> Vec<Duration> {
        self.shorter.keys()
    }

    /// The sets of addresses and the times of the clients of requests held
    /// to addresses kept, the one used last at the end.
    #[cfg(test)]
    pub(crate) fn held_kept(&self) -> Vec<(Vec<IpAddr>, Duration)> {
        self.held.keys()
    }

    /// The client `request`, whose URL reads as `url`, is sent with, or why
    /// it is not sent. Where a tunnel carries it, the client only builds it,
    /// and the kept one does.
    fn client(
        &self,
        request: &Request,
        url: &Url,
        tunnelled: bool,
    ) -> Result<reqwest::Result<reqwest::Client>, &'static str> {
        let Some(addresses) = &request.addresses else {
            let most = self.policy.connect.get();
            let opens = if tunnelled {
                most
            } else {
                request.connect_within(most)
            };
            return match self.policy.outward {
                Outward::InternalAllowed => Ok(self.unheld(opens)),
                _ => Err("the addresses its host stands for were not checked"),
            };
        };
        // A host written as an address is connected to as written, and no
        // resolver is asked.
        let written = url.host_str().and_then(literal);
        // A request held to no address was refused before it came here.
        if written.is_some_and(|written| !addresses.contains(&written)) {
            return Err("its host stands for no address it may connect to");
        }
        if proxied(&self.proxies, parts(url)).is_some() {
            return Err("it is held to addresses, and a proxy looks names up itself");
        }
        // Never longer than the policy's, whoever wrote the request's.
        let connect = request.connect_within(self.policy.connect.get());
        Ok(self.held(addresses, connect))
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
/// reqwest reads, which name the same scheme, host and port: a request
/// reqwest reads otherwise is not sent.
fn proxied<'p>(proxies: &'p Proxies, (scheme, host, port): To<'_>) -> Option<&'p Proxied> {
    let carrying = match scheme {
        "http" => Carrying::Http,
        "https" => Carrying::Https,
        _ => return None,
    };
    proxies.through(carrying, host?, port?)
}

/// reqwest's proxy for the requests `via`, a proxy reached in the clear,
/// carries, of all `proxies`.
///
/// reqwest is not handed the proxy's URL, which it would read again, and
/// read a user from by its own rules. It is handed the host and the port
/// `native` read, and the `Proxy-Authorization` `native` wrote of the user,
/// where the policy sends one in the clear.
fn cleartext(proxies: &Proxies, via: &Proxied) -> Result<reqwest::Proxy, BuildError> {
    let unread = |reason: &str| BuildError::Proxy {
        reason: reason.to_owned(),
    };
    // `native` hands over an IPv6 address without its brackets, which the
    // URL Standard's writer of a host puts back.
    let host = via
        .host()
        .parse::<Ipv6Addr>()
        .map_or_else(|_| Host::Domain(via.host()), Host::Ipv6);
    let at = format!("http://{host}:{}/", via.port());
    let target = reqwest::Url::parse(&at).map_err(|_| unread("the client cannot read its URL"))?;
    let target = as_judged(&at, target).map_err(unread)?;
    let (read, url) = (proxies.clone(), via.url().clone());
    let proxy = reqwest::Proxy::custom(move |asked| {
        let to = (
            asked.scheme(),
            asked.host_str(),
            asked.port_or_known_default(),
        );
        let carried = proxied(&read, to).is_some_and(|carrying| *carrying.url() == url);
        carried.then(|| target.clone())
    });
    let Some(told) = via.authorization() else {
        return Ok(proxy);
    };
    let mut told = HeaderValue::from_str(&told.expose())
        .map_err(|_| unread("who asks cannot be written as a header"))?;
    told.set_sensitive(true);
    Ok(proxy.custom_http_auth(told))
}

/// The client of `kept` for `key`, now the one used last, where one is.
fn used<K: PartialEq>(kept: &mut Vec<(K, reqwest::Client)>, key: &K) -> Option<reqwest::Client> {
    let at = kept.iter().position(|(held, _)| held == key)?;
    let used = kept.remove(at);
    let client = used.1.clone();
    kept.push(used);
    Some(client)
}

/// `connect` rounded down to the largest step at or below it: in whole
/// milliseconds, below 4 ms each one, and from there four steps to each
/// doubling, 4, 5, 6 and 7 times a power of two (2048, 2560, 3072, 3584,
/// 4096, …).
///
/// Whole milliseconds alone would give a time that drifts, 3987 ms and then
/// 3941 ms, a client each; powers of two alone would cut a time by up to a
/// half. Four steps to a doubling keep a drift of an eighth of the time or
/// more on one client, cut no time by more than a fifth, and make at most
/// four clients for each doubling a deadline passes through. Rounding down
/// keeps the caller's limit: a time under a millisecond is none, and its
/// connection is given up on at once.
fn step(connect: Duration) -> Duration {
    let millis = u64::try_from(connect.as_millis()).unwrap_or(u64::MAX);
    let Some(power) = millis.checked_ilog2() else {
        return Duration::ZERO;
    };
    // The power is below 64, so no bit is shifted out.
    let doubling = 1_u64.wrapping_shl(power);
    // Below 4 ms a quarter of the doubling is less than one, and each
    // millisecond is a step.
    let quarter = (doubling / 4).max(1);
    let steps = millis
        .saturating_sub(doubling)
        .checked_div(quarter)
        .unwrap_or_default();
    Duration::from_millis(doubling.saturating_add(steps.saturating_mul(quarter)))
}

/// `builder` for a request held to no address: through `cleartext`, the
/// proxies reqwest reaches, and no other.
fn cleartext_proxied(
    builder: reqwest::ClientBuilder,
    cleartext: &[reqwest::Proxy],
) -> reqwest::ClientBuilder {
    cleartext.iter().fold(builder.no_proxy(), |builder, via| {
        builder.proxy(via.clone())
    })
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

/// The whole of what is streamed, so that one path sends both.
impl Http for ReqwestHttp {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        self.stream(request).await?.whole().await
    }
}

impl StreamedHttp for ReqwestHttp {
    async fn stream(&self, request: Request) -> Result<Streamed, HttpError> {
        if let Some(refused) = request.unsendable() {
            return Err(refused);
        }
        let url = request.url.clone();
        let refused = |why: &str| HttpError::new(UnansweredKind::Refused, &url, why);
        let (judged, sent) = read(&url).map_err(refused)?;
        let tunnelled = proxied(&self.proxies, parts(&judged)).filter(|via| via.secured());
        let client = self
            .client(&request, &judged, tunnelled.is_some())
            .map_err(refused)?;
        let bodied = request.method.answered_with_body();
        // reqwest's own clock is not on a tunnel's request, so this one is,
        // over the whole of it, its body read included, where the policy has
        // a total.
        let mut until = None;
        let answered = match tunnelled {
            None => exchange(client, request, sent, None, &self.policy.shown).await,
            Some(via) => {
                let given = request.connect_within(self.policy.connect.get());
                let tunnel = Some((&self.tunnels, via, given));
                let sent = exchange(client, request, sent, tunnel, &self.policy.shown);
                // A total past the longest time there is never passes.
                let total = self.policy.total.map(Timeout::get);
                until = total.and_then(|total| Instant::now().checked_add(total));
                match until {
                    None => sent.await,
                    Some(until) => {
                        let timed = tokio::time::timeout_at(until, sent).await;
                        timed.unwrap_or_else(|_| Err(spent()))
                    }
                }
            }
        };
        let (head, response) = answered.map_err(|failure| failure.of(&url))?;
        if !bodied {
            return Ok(Streamed::bare(head));
        }
        let idle = self.policy.idle.get();
        Ok(Streamed::new(
            head,
            Arriving {
                response,
                idle,
                until,
                url,
            },
        ))
    }
}

/// A body as reqwest reads it. Given up on as it is dropped, its connection
/// is closed, and kept for the next request where it was read to its end.
struct Arriving {
    response: reqwest::Response,
    /// How long each part is waited for: reqwest's own clock between reads is
    /// not on a body that came through a tunnel, so this one is, on every
    /// body alike.
    idle: Duration,
    /// When a tunnel's request has had all its time. reqwest keeps it for
    /// every other.
    until: Option<Instant>,
    url: SecretText,
}

impl Arriving {
    /// The next part of the body. reqwest's read is given up on where it
    /// stands and loses nothing.
    async fn part(&mut self) -> Result<Option<Vec<u8>>, Failed> {
        // Asked before the part is, as a body that always has more ready
        // would never come to its time.
        if self.until.is_some_and(|until| Instant::now() >= until) {
            return Err(spent());
        }
        let part = tokio::time::timeout(self.idle, self.response.chunk());
        let part = match self.until {
            None => part.await,
            Some(until) => match tokio::time::timeout_at(until, part).await {
                Ok(part) => part,
                Err(_) => return Err(spent()),
            },
        };
        let part = part.map_err(|_| quiet())?.map_err(failure)?;
        Ok(part.map(|part| part.to_vec()))
    }
}

impl BodyPieces for Arriving {
    async fn piece(&mut self) -> Result<Option<Vec<u8>>, HttpError> {
        let part = self.part().await;
        part.map_err(|failure| failure.of(&self.url))
    }
}

/// `url` as this crate reads it, and as reqwest reads that reading, or why
/// it is not sent: it cannot be read, or reqwest reads it as leading
/// elsewhere.
fn read(url: &SecretText) -> Result<(Url, reqwest::Url), &'static str> {
    let judged = Url::parse(&url.expose()).map_err(|_| "its URL cannot be read")?;
    let sent =
        reqwest::Url::parse(judged.expose_href()).map_err(|_| "the client cannot read its URL")?;
    let sent = as_judged(judged.expose_href(), sent)?;
    Ok((judged, sent))
}

/// What `request`, to `url`, is answered with, its head as the port has it
/// and reqwest's own answer to read the body from: by the client, or through
/// a tunnel where `tunnelled` says so, the client building it alone. The
/// headers of the answer that are shown are those of `shown`.
async fn exchange(
    client: reqwest::Result<reqwest::Client>,
    request: Request,
    url: reqwest::Url,
    tunnelled: Option<(&Tunnels, &Proxied, Duration)>,
    shown: &ShownHeaders,
) -> Result<(Response, reqwest::Response), Failed> {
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
    let mut builder = client.request(method, url);
    for (name, value) in &request.headers {
        builder = builder.header(name, value.expose().as_str());
    }
    let built = builder.body(request.body).build().map_err(failure)?;
    let response = match tunnelled {
        None => client.execute(built).await.map_err(failure)?,
        Some((tunnels, via, given)) => tunnels.send(via, built, given).await?,
    };
    let head = Response::new(
        response.status().as_u16(),
        // A value's bytes are read a character for each, as Fetch reads
        // them, so a byte past ASCII is read as every client reads it.
        Headers::received_bytes_showing(
            response
                .headers()
                .iter()
                .map(|(name, value)| (name.as_str(), value.as_bytes())),
            shown,
        ),
        Vec::new(),
    )
    .within(most);
    Ok((head, response))
}

/// The failure of a request through a tunnel that had all its time.
fn spent() -> Failed {
    Failed::timed_out(Policy::TOTAL_PASSED)
}

/// The failure of a request whose service went quiet for longer than the
/// policy's idle.
pub(crate) fn quiet() -> Failed {
    Failed::timed_out(Policy::IDLE_PASSED)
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
