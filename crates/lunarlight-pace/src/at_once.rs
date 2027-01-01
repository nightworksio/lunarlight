//! A client that sends no more than so many requests at once.

use std::num::NonZeroUsize;

use lunarlight_http::{Http, HttpError, Request, Response};

use crate::gate::Gate;

/// Any [`Http`], sending at most so many requests at once, the rest waiting
/// their turn in the order they came.
///
/// A [`Rate`](crate::Rate) says how often a request may start, and this how
/// many may be under way: a service that answers slowly is asked no more of
/// at once for being slow, and a run that fans out over a list holds as
/// many connections as it was allowed and no more.
///
/// A request holds its place from when it is sent until it is answered or
/// given up, and a request given up while it waits for a place gives that
/// up too. Nothing here reads the time, so it needs neither a clock nor a
/// timer.
///
/// One that several requests of a Cloudflare Worker share is waited for inside
/// `apart` of `lunarlight-apart`: the runtime ends a request that waits for
/// another alone, and never drops what one it cut still held.
///
/// ```
/// use std::num::NonZeroUsize;
///
/// use lunarlight_http::{Headers, Http, Method, Request, Response};
/// use lunarlight_pace::AtOnce;
/// use lunarlight_testkit::ScriptedHttp;
///
/// # lunarlight_testkit::StoppedTimer::default().ran(async {
/// let notes = "https://api.example/notes";
/// let http = ScriptedHttp::default()
///     .answering(Method::Get, notes, Response::new(200, Headers::new(), "[]"));
/// let two = NonZeroUsize::MIN.saturating_add(1);
/// let capped = AtOnce::new(&http, two);
/// assert!(capped.send(Request::new(Method::Get, notes.into())).await.is_ok());
/// // What the client it holds sent is read through it.
/// assert_eq!(capped.client().sent().len(), 1);
/// assert!(http.finish().is_ok());
/// # }).unwrap();
/// ```
#[derive(Debug)]
pub struct AtOnce<H> {
    client: H,
    gate: Gate,
}

impl<H> AtOnce<H> {
    /// `client`, sending at most `most` requests at once.
    #[must_use]
    pub fn new(client: H, most: NonZeroUsize) -> Self {
        Self {
            client,
            gate: Gate::new(most),
        }
    }

    /// The client it sends through, lent for what that client keeps of its
    /// own, such as a count of what it sent.
    ///
    /// A request sent through it directly takes no place and waits for
    /// none, so it is lent to be read, not to send around the cap.
    #[must_use]
    pub const fn client(&self) -> &H {
        &self.client
    }
}

impl<H: Http> Http for AtOnce<H> {
    async fn send(&self, request: Request) -> Result<Response, HttpError> {
        let _place = self.gate.enter().await;
        self.client.send(request).await
    }
}

#[cfg(test)]
mod tests;
