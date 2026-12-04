//! A client whose every request has passed the policy.

use lunarlight_http::{Http, HttpError, Request, Response};

use crate::destination::Destination;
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

impl<H: Http, R: Resolver> Egress<H, R> {
    /// `request`, as the policy lets it be sent.
    async fn allowed(&self, request: Request) -> Result<Request, HttpError> {
        let url = request.url.clone();
        let request = request.within(self.policy.reads());
        match self.policy.outward {
            Outward::Only => outward::checked(&self.resolver, request).await,
            Outward::InternalAllowed => anywhere(request),
        }
        .map_err(|why| HttpError::new(why.unanswered(), &url, why))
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

#[cfg(test)]
mod tests;
