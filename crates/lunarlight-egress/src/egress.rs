//! A client whose every request has passed the policy.

use lunarlight_http::{Http, HttpError, Request, Response};

use crate::destination::Destination;
use crate::hosted::{NoResolver, Unkept};
use crate::outward::{self, Inward};
use crate::policy::{Outward, Policy};
use crate::redirect;
use crate::resolver::Resolver;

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
}

impl<H> Egress<H, NoResolver> {
    /// `client`, held to `policy` on a host that looks names up and trusts
    /// certificates by its own rules, for the adapter of such a host.
    ///
    /// # Errors
    ///
    /// Where the policy asks what no such host can keep, as [`Unkept`] says.
    /// [`Policy::STANDARD`] does: how names are left has to be said, as
    /// [`names_unchecked`](Policy::names_unchecked) or
    /// [`internal_allowed`](Policy::internal_allowed).
    pub fn hosted(client: H, policy: Policy) -> Result<Self, Unkept> {
        match Unkept::of(&policy) {
            Some(unkept) => Err(unkept),
            None => Ok(Self::new(client, NoResolver, policy)),
        }
    }
}

impl<H: Http, R: Resolver> Egress<H, R> {
    /// `request`, as the policy lets it be sent.
    ///
    /// Every request passes here, each redirect followed included, so a rule
    /// held here holds for every hop.
    async fn allowed(&self, request: Request) -> Result<Request, HttpError> {
        let url = request.url.clone();
        self.judged(request)
            .await
            .map_err(|why| HttpError::new(why.unanswered(), &url, why))
    }

    /// `request`, as the policy lets it be sent, or why it may not be.
    async fn judged(&self, request: Request) -> Result<Request, Inward> {
        let request = request.within(self.policy.reads());
        // Before anything is looked up: a host that is not listed is not
        // asked about.
        if let Some(hosts) = &self.policy.hosts {
            hosts.admit(&Destination::of(&request.url)?)?;
        }
        match self.policy.outward {
            // A request held to addresses is judged by them, and no resolver
            // is asked for others.
            Outward::NamesUnchecked if request.addresses.is_none() => outward::written(request),
            Outward::Only | Outward::NamesUnchecked => {
                outward::checked(&self.resolver, request).await
            }
            Outward::InternalAllowed => anywhere(request),
        }
    }
}

/// `request`, to wherever it leads, with its URL spelled so that any client
/// reads the same host in it.
fn anywhere(request: Request) -> Result<Request, Inward> {
    let destination = Destination::of(&request.url)?;
    Ok(Request {
        url: destination.spelled(request.url),
        ..request
    })
}

impl<H: Http, R: Resolver> Http for Egress<H, R> {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        // A request held to addresses before it came here was checked for one
        // host, and by somebody else: no other host is theirs to have meant.
        let follows = match request.addresses {
            Some(_) => 0,
            None => self.policy.follows(),
        };
        let mut request = self.allowed(request).await?;
        for _ in 0..follows {
            let response = self.client.send(request.clone()).await?;
            let Some(next) = redirect::next(&request, &response) else {
                return Ok(response);
            };
            request = self.allowed(next).await?;
        }
        self.client.send(request).await
    }
}
