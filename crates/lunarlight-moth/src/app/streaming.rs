//! How an application is handed a request whose body is read as its handler
//! asks for it.

use std::future::Future;
use std::sync::Arc;

use http::Request;
use http::request::Parts;
use lunarlight_clock::Timer;

use super::App;
use super::answering::{Admits, Arrived};
use crate::answer::Response;
use crate::held::Hold;
use crate::router::Found;
use crate::stream::StreamBounds;
use crate::stream::read::{Arriving, BodySource};

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// What a body its handlers read piece by piece is held to, by its
    /// [`Limits::reading`](crate::Limits::reading): for a host whose own wait
    /// for a client ends by the time it says.
    #[must_use]
    pub const fn most_read(&self) -> StreamBounds {
        self.pipeline.limits.most_read()
    }

    /// What an answer its handlers write piece by piece is held to, by its
    /// [`Limits::writing`](crate::Limits::writing), as
    /// [`App::most_read`] says it of a body.
    #[must_use]
    pub const fn most_written(&self) -> StreamBounds {
        self.pipeline.limits.most_written()
    }

    /// Whether what answers the request of `head` takes its body piece by
    /// piece, as a [`BodyStream`](crate::BodyStream): what a host that streams
    /// asks before it reads a body, and hands the request to
    /// [`App::answer_pieces`] where it does.
    #[must_use]
    pub fn reads_pieces(&self, head: &Parts) -> bool {
        let pieces = &self.pipeline.pieces;
        match self.router.find(&head.method, head.uri.path(), &mut 0) {
            Found::Route(route) => {
                let mut routes = pieces.routes.iter();
                routes.any(|template| Arc::ptr_eq(template, &route.template))
            }
            Found::Unrouted => self.has_fallback() && pieces.fallback,
            Found::Unallowed(_) => false,
        }
    }

    /// The answer to `request`, whose body its handler reads from its host as
    /// it asks for it, within the time of
    /// [`Limits::reading`](crate::Limits::reading) by `timer`, the host's; and
    /// which `admits`, where there is one, lets in as
    /// [`App::answer_admitting`] says.
    ///
    /// It is answered as [`App::answer`] answers any request, but nothing of
    /// its body is read until its handler asks. One that says it is longer
    /// than the bound is refused before any route sees it, and one a guard, a
    /// limit or an admission refuses costs no more than its head.
    ///
    /// A host asks [`App::reads_pieces`] first: a request whose handler reads
    /// its body whole is refused here, as [`Refusal::Broken`], since nobody
    /// read it.
    ///
    /// [`Refusal::Broken`]: crate::Refusal::Broken
    pub fn answer_pieces<'a, S, T>(
        &'a self,
        request: Request<S>,
        timer: T,
        admits: Option<Admits<'a>>,
    ) -> impl Future<Output = Response> + Send + 'a
    where
        S: BodySource,
        T: Timer + Send + 'static,
    {
        let bounds = self.most_read();
        let arriving = |source| Ok(Arrived::Pieces(Arriving::new(source, bounds, timer)));
        self.answering(request.map(arriving), admits)
    }
}

#[cfg(test)]
pub(crate) mod tests;
