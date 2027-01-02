//! How a host hands an application a request: its head, and its body as the
//! runtime holds it.

use std::future::Future;
use std::sync::Arc;

use http::Request;
use http::request::Parts;
use lunarlight_clock::{DynTimer, Timer};

use super::App;
use super::answering::{Admits, Arrived};
use crate::handover::{Handed, HostBody};
use crate::held::Hold;
#[cfg(feature = "idempotency")]
use crate::idempotency::Waits;
use crate::later::Leave;
use crate::stream::read::Arriving;

/// How the body of a request handed over is read: by its handler, as it asks,
/// or whole, by the host, before the request is answered.
enum Reading<W> {
    /// Read piece by piece, as its handler asks.
    Pieces(Arriving),
    /// Read whole by the future the host gave.
    Whole(W),
}

impl<C: Send + Sync + 'static, K: Hold> App<C, K> {
    /// The answer to the request of `head`, whose body its host holds as
    /// `body`, and which `admits`, where there is one, lets in as
    /// [`App::answer_admitting`] says.
    ///
    /// It is what every host does with a request, written once: where its
    /// handler reads the body piece by piece ([`App::reads_pieces`]), the body
    /// is handed over as [`HostBody::pieces`], held to the time of
    /// [`Limits::reading`](crate::Limits::reading) by `timer`, and the request
    /// answered as [`App::answer_pieces`] answers it. Every other body is read
    /// whole with [`HostBody::whole`], as far as [`App::taken`] says, and the
    /// request answered as [`App::answer`] answers it; one that could not be
    /// read is refused as [`App::answer_unread`] refuses it, and
    /// [`Handed::unread`] says why. A body is never read both ways, and the
    /// route is looked for once, before it is read.
    ///
    /// `admits` reaches the request whichever way its body is read. One whose
    /// body was not read reaches no route, so nothing asks it there.
    ///
    /// `timer` is the request's own: beside its body, it cuts the work its
    /// handler leaves through a [`Leave`] at its deadline, as
    /// [`App::later`] says, so a host hands every request one that wakes
    /// what waits for it. One sent again waits by it for the first of its
    /// `Idempotency-Key`, where its group says so.
    pub fn answer_from<'a, B, T>(
        &'a self,
        mut head: Parts,
        body: B,
        timer: T,
        admits: Option<Admits<'a>>,
    ) -> impl Future<Output = Handed> + Send + 'a
    where
        B: HostBody + 'a,
        T: Timer + Send + 'static,
    {
        let timer = Arc::new(timer);
        if let Some(left) = &self.later {
            let shared: Arc<T> = Arc::clone(&timer);
            let cutting: Arc<dyn DynTimer + Send> = shared;
            head.extensions
                .insert(Leave::within(Arc::clone(left), cutting));
        }
        #[cfg(feature = "idempotency")]
        if !self.pipeline.asking.is_empty() {
            let shared: Arc<T> = Arc::clone(&timer);
            head.extensions.insert(Waits(shared));
        }
        let routed = self.routed(&head.method, &head.uri);
        let reading = if routed.pieces {
            Reading::Pieces(Arriving::new(body.pieces(), self.most_read(), timer))
        } else {
            Reading::Whole(body.whole(self.taken(&head.headers)))
        };
        async move {
            let arrived = match reading {
                Reading::Pieces(arriving) => Ok(Arrived::Pieces(arriving)),
                Reading::Whole(whole) => whole.await.map(Arrived::Whole),
            };
            let unread = arrived.as_ref().err().copied();
            let request = Request::from_parts(head, arrived);
            let response = self.answering(request, admits, routed).await;
            Handed { response, unread }
        }
    }
}

#[cfg(test)]
mod tests;
