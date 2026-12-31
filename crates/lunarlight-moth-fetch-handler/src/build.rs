//! The function a host's `serve!` builds the application with: one that
//! answers at once, or one whose answer waits.

use std::future::{Future, ready};
use std::marker::PhantomData;
use std::pin::Pin;

/// A build under way: what was built, or why it could not be.
pub type Building<'a, T, E> = Pin<Box<dyn Future<Output = Result<T, E>> + 'a>>;

/// A function that builds what a host serves, `T`, with what the host hands
/// it, `I`: a Worker's `Env`, or the ports handed in.
///
/// It is either a function that answers at once, `Fn(&I) -> Result<T, E>`,
/// or an `async` one, `AsyncFn(&I) -> Result<T, E>`. An application that has
/// to ask before it can be built, as one that reads its sign-in
/// provider's metadata first, is built by the second, and every other by
/// either.
///
/// `M` says which of the two a function is, [`Now`] or [`Waits`], and is
/// never written: the compiler finds the one the function is. So a host's
/// `serve!` takes both alike.
pub trait Build<I, T, M>: 'static {
    /// Why it could not be built: a value of its own, which a host asks
    /// whether it is a [`Told`](crate::Told) before it says anything of it.
    type Error: 'static;

    /// What it builds with `given`, once it is built.
    fn build<'a>(&'a self, given: &'a I) -> Building<'a, T, Self::Error>;
}

/// A build of what a host serves, `T`, of the kind `M`, with its types kept
/// for the trait of the host's own that forgets them: each host writes its
/// start for it, and none writes the holder again.
pub struct Erased<B, T, M> {
    build: B,
    kind: PhantomData<fn() -> (T, M)>,
}

impl<B, T, M> Erased<B, T, M> {
    /// `build`, held with its types.
    pub const fn new(build: B) -> Self {
        Self {
            build,
            kind: PhantomData,
        }
    }

    /// The build it holds.
    pub const fn build(&self) -> &B {
        &self.build
    }
}

/// A [`Build`] that answers at once, of the error `E`.
///
/// It is a mark the compiler reads, and nothing makes one.
#[derive(Debug)]
pub struct Now<E>(PhantomData<fn() -> E>);

/// A [`Build`] whose answer waits, of the error `E`.
///
/// It is a mark the compiler reads, and nothing makes one.
#[derive(Debug)]
pub struct Waits<E>(PhantomData<fn() -> E>);

impl<I, T, E, F> Build<I, T, Now<E>> for F
where
    F: Fn(&I) -> Result<T, E> + 'static,
    T: 'static,
    E: 'static,
{
    type Error = E;

    fn build<'a>(&'a self, given: &'a I) -> Building<'a, T, E> {
        Box::pin(ready(self(given)))
    }
}

impl<I, T, E, F> Build<I, T, Waits<E>> for F
where
    F: AsyncFn(&I) -> Result<T, E> + 'static,
    T: 'static,
    E: 'static,
{
    type Error = E;

    fn build<'a>(&'a self, given: &'a I) -> Building<'a, T, E> {
        Box::pin(async move { self(given).await })
    }
}

#[cfg(test)]
mod tests;
