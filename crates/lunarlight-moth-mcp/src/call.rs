//! What a tool is: an `async fn` whose arguments are what the client gave
//! and what the application holds.

use std::any::type_name;
use std::fmt;
use std::future::Future;
use std::sync::Arc;

use lunarlight_json::strict::{self, Mark, Unread};
use lunarlight_mcp::ToolResult;
use lunarlight_moth::{Answer, Answered, Extract, Incoming, Wiring};
use lunarlight_moth_contract::{Described, Typed};
use lunarlight_port::Boxed;
use serde::de::DeserializeOwned;

use crate::gives::{Gives, ToolError};

/// The arguments a client called a tool with, read as a `T`: the first
/// argument of a tool that takes any.
///
/// The tool is listed with [`Typed::SCHEMA`], and a call's arguments are
/// held to it before the tool runs, each `format` among it, so what a tool
/// is handed is what its schema says. Arguments that are off it are the
/// tool's own failure, which says where and by which keyword, so that an
/// assistant corrects them.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Input<T>(pub T);

/// The type it holds alone: its value is the client's, which may carry a
/// credential.
impl<T> fmt::Debug for Input<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Input({})", type_name::<T>())
    }
}

/// Says that a tool's first argument is the client's own, an [`Input`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ByInput {}

/// Says that a tool's first argument is an extractor, as the others are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ByExtract {}

/// The first argument of a tool of an application whose context is `C`: an
/// [`Input`] or whatever [`Extract`]s, which `M` says, and which nobody has
/// to write, as a type is one of the two.
pub trait First<C, M>: Sized {
    /// The type of the client's arguments, where it is they.
    fn takes() -> Option<Described>;

    /// What it is wired to.
    fn wiring() -> Wiring;

    /// It, for a call with `arguments` in the post `incoming`: or why the
    /// tool failed, once the extractors after it had their say.
    ///
    /// # Errors
    ///
    /// The answer of an extractor that refused the post.
    fn first(
        arguments: &str,
        incoming: &Incoming,
        context: &Arc<C>,
    ) -> Result<Result<Self, ToolError>, Answered>;
}

impl<C, T: Typed + DeserializeOwned> First<C, ByInput> for Input<T> {
    fn takes() -> Option<Described> {
        Some(Described::of::<T>())
    }

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn first(
        arguments: &str,
        incoming: &Incoming,
        _: &Arc<C>,
    ) -> Result<Result<Self, ToolError>, Answered> {
        Ok(read(arguments, incoming).map_err(ToolError::from))
    }
}

impl<C, A: Extract<C>> First<C, ByExtract> for A {
    fn takes() -> Option<Described> {
        None
    }

    fn wiring() -> Wiring {
        <A as Extract<C>>::wiring()
    }

    fn first(
        _: &str,
        incoming: &Incoming,
        context: &Arc<C>,
    ) -> Result<Result<Self, ToolError>, Answered> {
        let extracted = A::extract(incoming, context);
        extracted.map(Ok).map_err(Answer::answer)
    }
}

/// A tool of an application whose context is `C`.
///
/// Every `async fn`, and every closure that returns a future, is one whose
/// first argument is an [`Input`], or that has none, whose others each
/// [`Extract`] from the context `C`, eight arguments at most, and that answers
/// anything that [`Gives`]. So a tool takes what a handler takes: a part of
/// the context as a `Part`, who calls it through the extractor of the
/// application's admission, and a `Logger`.
///
/// An extractor reads the post the call came in, and one that refuses it is
/// answered in the protocol's place, a `401` with its challenge or a `403`:
/// the tool is not called, and nor is any other of the same post, as every
/// extractor of each has read the post before the first tool is called. So what
/// one takes can be sent to another thread, as its future can.
pub trait Call<C, Args>: Send + Sync + 'static {
    /// The type of its arguments, where it takes any.
    fn takes() -> Option<Described>;

    /// The type of what it gives, where it promises one.
    fn promises() -> Option<Described>;

    /// What its extractors are wired to.
    fn wiring() -> Wiring;

    /// The tool as it will run with `arguments`, a JSON object that meets its
    /// schema, for the post `incoming`: each of its extractors has read the
    /// post, and nothing of the tool has run.
    fn call(self: &Arc<Self>, arguments: &str, incoming: &Incoming, context: &Arc<C>) -> Called;
}

/// A tool that is to run, or that is not.
pub struct Called(pub(crate) Reached);

/// How far a call came.
pub(crate) enum Reached {
    /// The tool is called once this is first polled, and gives this.
    Running(Boxed<'static, Result<ToolResult, ToolError>>),
    /// An extractor of the tool's refused the post, which is answered so.
    Refused(Answered),
}

/// Whether it runs, and nothing of what it gives.
impl fmt::Debug for Called {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.0 {
            Reached::Running(_) => "Called(running)",
            Reached::Refused(_) => "Called(refused)",
        })
    }
}

impl Called {
    /// A call that gives what `run` does, which is asked for nothing before it
    /// is waited for: a post may call several tools, and none is called before
    /// the extractors of each let the post past.
    fn running<Fut: Future<Output: Gives> + Send + 'static>(
        run: impl FnOnce() -> Fut + Send + 'static,
    ) -> Self {
        Self(Reached::Running(Box::pin(
            async move { run().await.given() },
        )))
    }

    /// A call that failed before the tool ran.
    pub(crate) fn failed(error: ToolError) -> Self {
        Self(Reached::Running(Box::pin(std::future::ready(Err(error)))))
    }

    /// A call an extractor refused, as `refused`.
    fn refused(refused: impl Answer) -> Self {
        Self(Reached::Refused(refused.answer()))
    }
}

/// `arguments` read as a `T`, within what the application reads of a body.
/// They meet `T`'s schema, so one that is no `T` is the application's to
/// mend, and its failure is one no client reads.
fn read<T: DeserializeOwned>(arguments: &str, incoming: &Incoming) -> Result<Input<T>, Unread> {
    strict::unique(arguments, incoming.limits().most_json(), Mark::Refused).map(Input)
}

impl<C, F, Fut> Call<C, ()> for F
where
    F: Fn() -> Fut + Send + Sync + 'static,
    Fut: Future<Output: Gives> + Send + 'static,
{
    fn takes() -> Option<Described> {
        None
    }

    fn promises() -> Option<Described> {
        <Fut::Output as Gives>::promises()
    }

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn call(self: &Arc<Self>, _: &str, _: &Incoming, _: &Arc<C>) -> Called {
        let tool = Arc::clone(self);
        Called::running(move || tool())
    }
}

/// A tool of a first argument and as many extractors after it as it is given
/// pairs of a type and a name. Each is taken in turn, and the first refused
/// answers the post, before the tool fails for arguments that are not read.
macro_rules! call {
    ($(($kind:ident, $value:ident)),*) => {
        impl<C, F, Fut, M, A, $($kind),*> Call<C, (M, A, $($kind),*)> for F
        where
            F: Fn(A, $($kind),*) -> Fut + Send + Sync + 'static,
            Fut: Future<Output: Gives> + Send + 'static,
            A: First<C, M> + Send + 'static,
            $($kind: Extract<C> + Send + 'static,)*
        {
            fn takes() -> Option<Described> {
                <A as First<C, M>>::takes()
            }

            fn promises() -> Option<Described> {
                <Fut::Output as Gives>::promises()
            }

            fn wiring() -> Wiring {
                <A as First<C, M>>::wiring()$(.and(<$kind as Extract<C>>::wiring()))*
            }

            fn call(
                self: &Arc<Self>,
                arguments: &str,
                incoming: &Incoming,
                context: &Arc<C>,
            ) -> Called {
                let first = match <A as First<C, M>>::first(arguments, incoming, context) {
                    Ok(first) => first,
                    Err(refused) => return Called::refused(refused),
                };
                $(
                    let $value = match <$kind as Extract<C>>::extract(incoming, context) {
                        Ok(value) => value,
                        Err(refused) => return Called::refused(refused),
                    };
                )*
                match first {
                    Ok(first) => {
                        let tool = Arc::clone(self);
                        Called::running(move || tool(first, $($value),*))
                    }
                    Err(failed) => Called::failed(failed),
                }
            }
        }
    };
}

call!();
call!((A1, a1));
call!((A1, a1), (A2, a2));
call!((A1, a1), (A2, a2), (A3, a3));
call!((A1, a1), (A2, a2), (A3, a3), (A4, a4));
call!((A1, a1), (A2, a2), (A3, a3), (A4, a4), (A5, a5));
call!((A1, a1), (A2, a2), (A3, a3), (A4, a4), (A5, a5), (A6, a6));
call!(
    (A1, a1),
    (A2, a2),
    (A3, a3),
    (A4, a4),
    (A5, a5),
    (A6, a6),
    (A7, a7)
);

#[cfg(test)]
mod tests;
