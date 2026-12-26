//! What answers a route: an `async fn` whose arguments are extractors.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use lunarlight_port::Boxed;

use crate::answer::{Answer, Answered};
use crate::extract::Extract;
use crate::incoming::Incoming;
use crate::wiring::Wiring;

/// What answers a route of an application whose context is `C`.
///
/// Every `async fn`, and every closure that returns a future, whose
/// arguments each [`Extract`] from the context `C`, up to eight of them,
/// and whose future can be sent and answers anything that is an
/// [`Answer`], is a handler: `Args` is the tuple of its arguments' types,
/// which tells the implementation for each number of arguments apart. Its
/// arguments are taken in their order, and the first that cannot be is
/// answered in the handler's place, which is then not called.
///
/// A handler's future is `Send`, as a port's is, so one application runs
/// on a host that spreads its requests over threads as well as on one that
/// does not.
pub trait Handler<C, Args>: Send + Sync + 'static {
    /// What its arguments are wired to, each as its
    /// [`Extract::wiring`] says, which the application asks once, as it
    /// adds the route.
    fn wiring() -> Wiring;

    /// The answer to `incoming`, which the route answers, with the
    /// application's `context`.
    fn call(&self, incoming: Incoming, context: &Arc<C>) -> Answering;
}

/// The answer a handler is working out: a future that can be sent, which
/// an application waits for.
pub struct Answering(Boxed<'static, Answered>);

impl Answering {
    /// The answer `future` works out.
    #[must_use]
    pub fn new(future: impl Future<Output = Answered> + Send + 'static) -> Self {
        Self(Box::pin(future))
    }

    /// The answer `answered`, which there is nothing to wait for.
    #[must_use]
    pub fn ready(answered: Answered) -> Self {
        Self::new(std::future::ready(answered))
    }
}

impl Future for Answering {
    type Output = Answered;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Answered> {
        self.0.as_mut().poll(context)
    }
}

impl fmt::Debug for Answering {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Answering").finish_non_exhaustive()
    }
}

impl<C, F, Fut, R> Handler<C, ()> for F
where
    F: Fn() -> Fut + Send + Sync + 'static,
    Fut: Future<Output = R> + Send + 'static,
    R: Answer,
{
    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn call(&self, _: Incoming, _: &Arc<C>) -> Answering {
        let running = self();
        Answering::new(async move { running.await.answer() })
    }
}

/// A handler of as many arguments as it is given pairs of a type and a
/// name: each argument taken in turn, and the first refused answered in
/// the handler's place.
macro_rules! handler {
    ($(($kind:ident, $value:ident)),+) => {
        impl<C, F, Fut, R, $($kind),+> Handler<C, ($($kind,)+)> for F
        where
            F: Fn($($kind),+) -> Fut + Send + Sync + 'static,
            Fut: Future<Output = R> + Send + 'static,
            R: Answer,
            $($kind: Extract<C>,)+
        {
            fn wiring() -> Wiring {
                Wiring::nothing()$(.and(<$kind as Extract<C>>::wiring()))+
            }

            fn call(&self, incoming: Incoming, context: &Arc<C>) -> Answering {
                $(
                    let $value = match <$kind as Extract<C>>::extract(&incoming, context) {
                        Ok(value) => value,
                        Err(refused) => return Answering::ready(refused.answer()),
                    };
                )+
                let running = self($($value),+);
                Answering::new(async move { running.await.answer() })
            }
        }
    };
}

handler!((A1, a1));
handler!((A1, a1), (A2, a2));
handler!((A1, a1), (A2, a2), (A3, a3));
handler!((A1, a1), (A2, a2), (A3, a3), (A4, a4));
handler!((A1, a1), (A2, a2), (A3, a3), (A4, a4), (A5, a5));
handler!((A1, a1), (A2, a2), (A3, a3), (A4, a4), (A5, a5), (A6, a6));
handler!(
    (A1, a1),
    (A2, a2),
    (A3, a3),
    (A4, a4),
    (A5, a5),
    (A6, a6),
    (A7, a7)
);
handler!(
    (A1, a1),
    (A2, a2),
    (A3, a3),
    (A4, a4),
    (A5, a5),
    (A6, a6),
    (A7, a7),
    (A8, a8)
);

#[cfg(test)]
mod tests;
