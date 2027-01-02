//! A client whose every request and connection has passed the policy.

use std::pin::pin;
use std::time::Duration;

use lunarlight_clock::{Clock, Timer};
use lunarlight_http::{Http, HttpError, Jar, Request, Response, UnansweredKind};
use lunarlight_secret::SecretText;

use crate::destination::Destination;
use crate::failed::unopened;
use crate::hosted::{HostedError, NoResolver, Timed};
use crate::origins::{self, Origins};
use crate::outward::{self, InwardError, Names};
use crate::policy::{Outward, Policy, SpecialUse};
use crate::redirect;
use crate::resolver::Resolver;
use streamed::{Sends, Whole};

mod connect;
mod keeping;
mod streamed;

pub use keeping::Keeping;

/// Any [`Http`], sending only what the policy allows.
///
/// It stands in front of the client and is one itself, so nothing that takes
/// an [`Http`] can tell it from one that checks nothing. It decides; the
/// client it wraps has to keep what the request says of itself, as [`Http`]
/// asks, and to follow no redirect of its own.
#[derive(Debug, Clone)]
pub struct Egress<H, R> {
    client: H,
    resolver: R,
    policy: Policy,
}

impl<H, R> Egress<H, R> {
    /// `client`, held to `policy`, with the names its requests lead to looked
    /// up through `resolver`.
    #[must_use]
    pub const fn new(client: H, resolver: R, policy: Policy) -> Self {
        Self {
            client,
            resolver,
            policy,
        }
    }

    /// The policy each request is held to: for a component that is handed a
    /// client and sends to addresses somebody else chose, which refuses one
    /// whose policy lets a request lead further than it may.
    #[must_use]
    pub const fn policy(&self) -> &Policy {
        &self.policy
    }
}

impl<H, R: Resolver> Egress<H, R> {
    /// Whether this client can look a name up before it sends, as its
    /// resolver says: for a component that takes a policy under which
    /// [names go unchecked](Outward::NamesUnchecked) only from a host that
    /// can do no better.
    #[must_use]
    pub fn can_check_names(&self) -> bool {
        self.resolver.looks_up()
    }
}

impl<H, R> Egress<H, R> {
    /// This client, with each request sent through it let follow redirects
    /// to its own origin and to `origins`, as many as they say, and to
    /// nowhere else.
    ///
    /// For the request that is known to be redirected, and to where, while
    /// every other request keeps the policy's
    /// [`redirects`](Policy::redirects). A redirect to an origin that is not
    /// named is the answer, so the caller can read where it led. The rest of
    /// the policy holds on every hop: [`Origins`] says what.
    #[must_use]
    pub const fn following<'a>(&'a self, origins: &'a Origins) -> Following<'a, H, R> {
        Following {
            egress: self,
            origins,
            jar: None,
        }
    }
}

impl<H> Egress<H, NoResolver> {
    /// `client`, held to `policy` on a host that looks names up and trusts
    /// certificates by its own rules, for the adapter of such a host.
    ///
    /// # Errors
    ///
    /// Where the policy asks what no such host can keep, as [`HostedError`] says.
    /// [`Policy::STANDARD`] does: how names are left has to be said, as
    /// [`Outward::NamesUnchecked`] or [`Outward::InternalAllowed`], through
    /// [`Policy::outward`]. So does one with a [`deadline`](Policy::deadline),
    /// which a host with a timer keeps through
    /// [`hosted_on`](Egress::hosted_on).
    pub fn hosted(client: H, policy: Policy) -> Result<Self, HostedError> {
        let untimed = policy.deadline.map(|_| HostedError::Deadline);
        match HostedError::of(&policy).or(untimed) {
            Some(unkept) => Err(unkept),
            None => Ok(Self::new(client, NoResolver, policy)),
        }
    }
}

impl<H, T> Egress<H, Timed<T>> {
    /// `client`, held to `policy` as [`hosted`](Egress::hosted) holds one, on
    /// a host whose `timer` a request is given up by, so that it keeps a
    /// [`deadline`](Policy::deadline) as well.
    ///
    /// # Errors
    ///
    /// As [`hosted`](Egress::hosted), but for the deadline.
    pub fn hosted_on(client: H, timer: T, policy: Policy) -> Result<Self, HostedError> {
        match HostedError::of(&policy) {
            Some(unkept) => Err(unkept),
            None => Ok(Self::new(client, Timed::new(timer), policy)),
        }
    }
}

impl<H: Sync, R: Resolver + Timer + Clock> Egress<H, R> {
    /// `request`, as the policy lets it be sent, and how long its
    /// connection may take to open.
    ///
    /// Every request passes here, each redirect followed included, so a rule
    /// held here holds for every hop. The lookup is held to `connect`, on
    /// the resolver's timer, and timed on its clock; the request carries
    /// what is left as its own `connect`, which a client that opens its own
    /// connections holds the opening to, so the lookup and the connection
    /// take no longer than `connect` together, and the answer is not cut
    /// off by it. Where the caller gave the opening less time than is left,
    /// the caller's time holds, and a request with no time to open in is
    /// not sent.
    ///
    /// A request held to no address was looked up by nobody here, so
    /// nothing was spent of the policy's `connect`: it carries the caller's
    /// time, at most the policy's, or none, and a client that keeps its
    /// connections keeps them for it.
    ///
    /// A request that carries a secret bound to other hosts than its
    /// URL's, or bound to `https` and sent in the clear, is refused before
    /// anything is looked up, as `judged` refuses it.
    ///
    /// The answer is read to at most `most` bytes, the policy's own.
    async fn allowed(&self, request: Request, most: usize) -> Result<Request, HttpError> {
        let url = request.url.clone();
        let began = self.resolver.now();
        let judging = pin!(self.judged(request.within(most)));
        let judged = self.in_time(judging).await;
        let judged = judged.ok_or_else(|| unopened(&url))?;
        let judged = judged.map_err(|why| connect::unsent(&url, why))?;
        let whole = self.policy.connect.get();
        let connect = match judged.addresses {
            Some(_) => {
                // A clock stepped back reads as no time taken.
                let took = self.resolver.now().duration_since(began);
                let took = Duration::try_from(took).unwrap_or_default();
                Some(judged.connect_within(whole.saturating_sub(took)))
            }
            None => judged.connect.map(|_| judged.connect_within(whole)),
        };
        if connect.is_some_and(|connect| connect.is_zero()) {
            return Err(unopened(&url).into());
        }
        Ok(Request { connect, ..judged })
    }
}

impl<C, R: Resolver> Egress<C, R> {
    /// `request`, as the policy lets it be sent, or why it may not be.
    ///
    /// Every request passes here, each hop and the request a WebSocket's
    /// handshake is among them, whether this client sends it or a host is
    /// told that it may. So the secrets it carries are held to their hosts
    /// here, before anything else.
    async fn judged(&self, request: Request) -> Result<Request, InwardError> {
        outward::held_to_its_secrets(&request)?;
        // Before anything is looked up: a host that is not listed is not
        // asked about.
        if let Some(hosts) = &self.policy.hosts {
            hosts.admit(&Destination::of(&request.url)?)?;
        }
        let names = self.policy.names();
        let judged = match self.policy.outward {
            // A request held to addresses is judged by them, and no resolver
            // is asked for others.
            Outward::NamesUnchecked if request.addresses.is_none() => {
                outward::written(request, names.one_label)
            }
            // Where names go unchecked a special-use name is refused as it
            // is written, whatever the policy says of looking one up: a
            // request held to addresses is judged by them, and nothing is
            // looked up for it either.
            Outward::NamesUnchecked => {
                let special_use = SpecialUse::Refused;
                let names = Names {
                    special_use,
                    ..names
                };
                outward::checking(&self.resolver, request, names).await
            }
            Outward::Only => outward::checking(&self.resolver, request, names).await,
            Outward::InternalAllowed => anywhere(request),
        }?;
        // Wherever else it may lead, it does not lead back here.
        let destination = Destination::of(&judged.url)?;
        outward::elsewhere(
            &self.policy,
            destination.host(),
            judged.addresses.as_deref(),
        )?;
        Ok(judged)
    }
}

/// `request`, to wherever it leads, with its URL spelled so that any client
/// reads the same host in it.
fn anywhere(request: Request) -> Result<Request, InwardError> {
    let destination = Destination::of(&request.url)?;
    Ok(Request {
        url: destination.spelled(request.url),
        ..request
    })
}

impl<H: Http, R: Resolver + Timer + Clock> Egress<H, R> {
    /// The answer to `request` by the policy's deadline, where it has one:
    /// what [`sent`](Self::sent) comes to, or that it timed out, with
    /// whatever was under way dropped.
    ///
    /// What it comes to is on the heap: it holds the client's own future for
    /// each hop, some kilobytes of one that speaks TLS, and a future raced
    /// against a time is held several times over. So whoever sends a request
    /// holds a small future, whatever the client's is.
    async fn by_deadline<C: Clock>(
        &self,
        request: Request,
        origins: Option<&Origins>,
        jar: Option<&Jar<C>>,
    ) -> Result<Response, HttpError> {
        let url = request.url.clone();
        let client = Whole(&self.client);
        let sending = Box::pin(self.sent(&client, request, origins, jar));
        let Some(deadline) = self.policy.deadline else {
            return sending.await;
        };
        let sent = self.within(deadline, sending).await;
        sent.unwrap_or_else(|| Err(passed(&url)))
    }
}

impl<H: Sync, R: Resolver + Timer + Clock> Egress<H, R> {
    /// The answer `client` has to `request`, with its redirects followed as
    /// the policy says, or as `origins` say where it is sent with them, and
    /// the cookies of every hop kept in `jar` and sent from it, where there
    /// is one.
    ///
    /// The request a redirect leads on from is the one the policy let
    /// through, without the jar's cookies: each hop is given those of its
    /// own URL as it leaves, so none is carried from one to the next.
    async fn sent<S: Sends, C: Clock>(
        &self,
        client: &S,
        request: Request,
        origins: Option<&Origins>,
        jar: Option<&Jar<C>>,
    ) -> Result<S::Answer, HttpError> {
        let most = client.reads(&self.policy);
        // A request held to addresses before it came here was checked for one
        // host, and by somebody else: no other host is theirs to have meant.
        let follows = match (&request.addresses, origins) {
            (Some(_), _) => 0,
            (None, None) => self.policy.follows(),
            (None, Some(origins)) => self.policy.follows_at_most(origins.most()),
        };
        // The caller's own time for each hop's opening, which the time
        // left after the hop before it is not.
        let asked = request.connect;
        let mut request = self.allowed(request, most).await?;
        // Where the request began, which its redirects may always lead back
        // to, read from the URL the policy let through.
        let named = origins.map(|origins| {
            let own = origins::origin(&request.url.expose()).unwrap_or_default();
            (origins, own)
        });
        for _ in 0..follows {
            let response = keeping::exchanged(client, request.clone(), jar).await?;
            let Some(next) = redirect::next(&request, S::head(&response)) else {
                return Ok(response);
            };
            if let Some((origins, own)) = &named
                && !origins.lead(own, &next.url)
            {
                return Ok(response);
            }
            // A redirect that would be followed is refused where it leads
            // off the hosts a secret of the request is bound to, and not
            // followed without the secret: the secret's owner said where
            // the request may go, and a service that sends it elsewhere is
            // not one to follow quietly. The request it leads to is held
            // to what this one carried, so it is refused as any request
            // is, before its name is looked up.
            // A body that leads on is wanted by nobody, one still arriving
            // least of all, so it is let go of before the next host is asked.
            drop(response);
            let next = Request {
                connect: asked,
                ..next
            };
            request = self.allowed(next, most).await?;
        }
        keeping::exchanged(client, request, jar).await
    }
}

/// That the policy's deadline passed before the request to `url` was
/// answered to its end.
fn passed(url: &SecretText) -> HttpError {
    HttpError::new(UnansweredKind::TimedOut, url, Policy::DEADLINE_PASSED)
}

impl<H: Http, R: Resolver + Timer + Clock> Http for Egress<H, R> {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        self.by_deadline(request, None, None::<&Jar<NoResolver>>)
            .await
    }
}

/// An [`Egress`] whose requests may each follow redirects to the origins
/// named for them, made by [`Egress::following`], or by
/// [`Keeping::following`] with the cookies it keeps.
///
/// It is an [`Http`] itself, so it can be handed to whatever sends the
/// requests that are known to be redirected.
#[derive(Debug)]
pub struct Following<'a, H, R, C = NoResolver> {
    egress: &'a Egress<H, R>,
    origins: &'a Origins,
    /// The cookies it keeps, where it keeps any, by the clock `C`.
    jar: Option<&'a Jar<C>>,
}

impl<H: Http, R: Resolver + Timer + Clock, C: Clock> Http for Following<'_, H, R, C> {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        self.egress
            .by_deadline(request, Some(self.origins), self.jar)
            .await
    }
}
