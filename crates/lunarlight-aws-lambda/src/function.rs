//! What a function does with an invocation, and a function that serves
//! HTTP requests.

use lunarlight_aws::lambda::{self, Limits, PayloadError, RequestPayload};
use lunarlight_http::Response;
use lunarlight_secret::SecretText;

use crate::failure::Failure;
use crate::invocation::{Context, Invocation};

lunarlight_port::port! {
    /// What a function does with each invocation.
    ///
    /// A plain trait whose method returns a `Send` future, with no runtime
    /// named, as every port of the kit is (ADR-0002): the loop that asks
    /// for invocations runs on whatever executor the program has.
    pub trait Function: Sync {
        /// The answer to `invocation`, which Lambda hands to whoever
        /// invoked the function: the text of a JSON document, whose
        /// secrets are held as such. Or the failure Lambda hands over in
        /// its place.
        fn invoked(&self, invocation: Invocation) -> impl Future<Output = Result<SecretText, Failure>> + Send => invoked_boxed;
    }
    /// [`Function`] as a trait object: every `Function` is one.
    pub trait DynFunction;
}

lunarlight_port::port! {
    /// What answers an HTTP request a function URL or an API Gateway HTTP
    /// API hands the function, for [`Served`].
    pub trait Serve: Sync {
        /// The response to `request`, made in `context`.
        fn serve(&self, request: RequestPayload, context: Context) -> impl Future<Output = Response> + Send => serve_boxed;
    }
    /// [`Serve`] as a trait object: every `Serve` is one.
    pub trait DynServe;
}

/// A [`Function`] that serves the HTTP requests it is handed in payload
/// 2.0, and hands every other event to a function of its own.
///
/// An event is read as a request with `lunarlight_aws::lambda`, within
/// [`Limits`], its cookies joined into its `cookie` header again, and the
/// [`Serve`]r's response is written back as payload 2.0, each
/// `Set-Cookie` in `cookies`. An event that is no HTTP request, a
/// scheduled one or a queue's say, goes to the function
/// [`otherwise`](Self::otherwise) names, which by default fails it as
/// [`Failure::UNHANDLED_EVENT`]. An event that cannot be read at all fails
/// as [`Failure::UNREADABLE_EVENT`], and a response whose status Lambda
/// does not answer with as [`Failure::UNWRITABLE_RESPONSE`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Served<S, O = Unhandled> {
    serve: S,
    otherwise: O,
    limits: Limits,
}

impl<S> Served<S> {
    /// The function that serves with `serve`, and fails every other event.
    #[must_use]
    pub const fn new(serve: S) -> Self {
        Self {
            serve,
            otherwise: Unhandled,
            limits: Limits::new(),
        }
    }
}

impl<S, O> Served<S, O> {
    /// The function, handing every event that is no HTTP request of payload
    /// 2.0 to `otherwise`.
    #[must_use]
    pub fn otherwise<P>(self, otherwise: P) -> Served<S, P> {
        Served {
            serve: self.serve,
            otherwise,
            limits: self.limits,
        }
    }

    /// The function, reading each request within `limits`.
    #[must_use]
    pub const fn within(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }
}

impl<S: Serve, O: Function> Function for Served<S, O> {
    async fn invoked(&self, invocation: Invocation) -> Result<SecretText, Failure> {
        let request = match RequestPayload::read_within(invocation.event(), self.limits) {
            Ok(request) => request,
            Err(PayloadError::NotHttp) => return self.otherwise.invoked(invocation).await,
            Err(error) => return Err(Failure::new(Failure::UNREADABLE_EVENT, error.to_string())),
        };
        let (context, _) = invocation.into_parts();
        let response = self.serve.serve(request, context).await;
        lambda::response(&response)
            .map_err(|error| Failure::new(Failure::UNWRITABLE_RESPONSE, error.to_string()))
    }
}

/// The function that answers no invocation: each fails as
/// [`Failure::UNHANDLED_EVENT`]. What a [`Served`] hands an event that is
/// no HTTP request to, unless it is given another.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Unhandled;

impl Function for Unhandled {
    fn invoked(&self, _: Invocation) -> impl Future<Output = Result<SecretText, Failure>> + Send {
        core::future::ready(Err(Failure::new(
            Failure::UNHANDLED_EVENT,
            "the function takes HTTP requests of payload 2.0 alone",
        )))
    }
}

#[cfg(test)]
mod tests;
