//! Layer 0, base: the plumbing every port of Lunarlight has, written once.
//!
//! A port is a plain trait whose waiting methods return
//! `impl Future + Send` (ADR-0002). Such a trait cannot be a trait object,
//! because each implementation names its own future, so beside each port is
//! a twin, `Dyn…`, with the futures boxed, for the caller that chooses an
//! implementation at run time.
//!
//! A `dyn Dyn…` is the port again, and so are a reference to a port, a
//! `Box` of one and an `Arc` of one, so code written against `impl Port`
//! takes any of them with no wrapper type between.
//!
//! That is the same dozen impls for every port, and a port that forgets one
//! is a port some caller cannot use. [`port!`] writes them from the trait:
//!
//! ```
//! use std::future::Future;
//! use std::time::Duration;
//!
//! lunarlight_port::port! {
//!     /// What waits for a while to pass.
//!     pub trait Timer: Sync {
//!         /// Completes once `duration` has passed.
//!         fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send => sleep_boxed;
//!     }
//!     /// [`Timer`] as a trait object: every `Timer` is one.
//!     pub trait DynTimer;
//! }
//!
//! struct Now;
//!
//! impl Timer for Now {
//!     async fn sleep(&self, _: Duration) {}
//! }
//!
//! let chosen: Box<dyn DynTimer> = Box::new(Now);
//! let _wait = chosen.sleep(Duration::from_secs(1));
//! ```
//!
//! A connection is a port too: one stream or socket, held by one task at a
//! time, whose waiting methods take `&mut self`. It is written with `Send`
//! where a service is written with `Sync`, and gets the forwards that fit
//! it, for `&mut` and `Box`:
//!
//! ```
//! use std::future::Future;
//!
//! lunarlight_port::port! {
//!     /// Bytes that arrive in turn.
//!     pub trait Source: Send {
//!         /// The next bytes into `buffer`, and how many.
//!         fn read(&mut self, buffer: &mut [u8]) -> impl Future<Output = usize> + Send => read_boxed;
//!     }
//!     /// [`Source`] as a trait object: every `Source` is one.
//!     pub trait DynSource;
//! }
//!
//! struct Sevens;
//!
//! impl Source for Sevens {
//!     async fn read(&mut self, buffer: &mut [u8]) -> usize {
//!         buffer.fill(7);
//!         buffer.len()
//!     }
//! }
//!
//! let mut chosen: Box<dyn DynSource> = Box::new(Sevens);
//! let mut buffer = [0; 2];
//! let _read = chosen.read(&mut buffer);
//! ```
//!
//! [`Boxed`] is the future a twin's methods return. The macro is declarative
//! and the crate has no dependencies, so it costs a port's crate nothing to
//! build, on any target.
//!
//! [`poll_once`] runs a port's future where nothing else would: a binding
//! that answers before its call returns, a fuzz target or a test, each with
//! an implementation that answers at once. It polls the future a single
//! time, with a waker that does nothing, so no runtime is brought in.
//!
//! [`first`] waits for whichever of two futures is done first, which is how a
//! read is given up on at a deadline the caller's own timer keeps: the
//! connection's read is cancelled where it stands, and a connection whose
//! reads lose nothing when they are can be read again.
//!
//! [`all`] does several pieces of work beside each other, so that a slow one
//! holds none of the others up, and is done once each of them is.
//!
//! ```
//! use std::task::Poll;
//!
//! use lunarlight_port::{Raced, first};
//!
//! let raced = first(std::future::pending::<u8>(), async { "late" });
//! assert_eq!(lunarlight_port::poll_once(raced), Poll::Ready(Raced::Other("late")));
//! assert_eq!(lunarlight_port::poll_once(async { 7 }), Poll::Ready(7));
//! assert_eq!(
//!     lunarlight_port::poll_once(std::future::pending::<u8>()),
//!     Poll::Pending,
//! );
//! ```

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

use std::future::Future;
use std::pin::{Pin, pin};
use std::task::{Context, Poll, Waker};

/// A future boxed, as a trait object's methods return one.
///
/// It is `Send` because a port's futures are: a host that spawns its work
/// across threads can hold a trait object's future as readily as the
/// port's own.
pub type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Polls `future` once, with a waker that does nothing, and drops it.
///
/// For a host with no executor that runs an implementation which answers at
/// once: what has not answered by then waits for something that host never
/// wakes, and [`Poll::Pending`] says so, for the caller to name as its own
/// failure.
pub fn poll_once<F: Future>(future: F) -> Poll<F::Output> {
    pin!(future).poll(&mut Context::from_waker(Waker::noop()))
}

/// Which of two futures raced by [`first`] was done first, and what it
/// answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Raced<A, B> {
    /// The first of the two, `one`.
    One(A),
    /// The second, `other`.
    Other(B),
}

/// The answer of whichever of `one` and `other` is done first; the other is
/// dropped where it stands.
///
/// `one` is asked first each time the two are polled, so where both are
/// done at once, `one` answers: a read raced against a deadline keeps what
/// it read. Nothing is spawned and no runtime is named, so it serves every
/// host a port does.
pub async fn first<A: Future, B: Future>(one: A, other: B) -> Raced<A::Output, B::Output> {
    let mut one = pin!(one);
    let mut other = pin!(other);
    std::future::poll_fn(|context| {
        if let Poll::Ready(answer) = one.as_mut().poll(context) {
            return Poll::Ready(Raced::One(answer));
        }
        other.as_mut().poll(context).map(Raced::Other)
    })
    .await
}

/// Done once every one of `works` is, each done beside the others: one that
/// waits holds none of the others up.
///
/// They are asked in their order each time any of them is woken, and one
/// that is done is let go of at once. Nothing is spawned, so work that never
/// waits is done in its turn, and it serves a host with one thread and no
/// runtime. It is for a handful: each waking asks every one still under way.
pub async fn all(mut works: Vec<Boxed<'_, ()>>) {
    std::future::poll_fn(|context| {
        works.retain_mut(|work| work.as_mut().poll(context).is_pending());
        if works.is_empty() {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
}

/// Writes a port: the trait, its forwards, and, where the twin is named, the
/// `Dyn…` twin with its two `dyn` impls.
///
/// A port comes in one of two forms, told apart by the bound it is written
/// with.
///
/// A **service**, `pub trait Name: Sync { … }`, is what most ports are: a
/// client, a clock, a store, which many tasks share and ask at once. Its
/// methods take `&self`, and it is forwarded for `&`, `Box` and `Arc`.
///
/// A **connection**, `pub trait Name: Send { … }`, is one stream or socket,
/// which one task holds and moves between threads. A read and a write each
/// change it, so its methods that wait take `&mut self`, and a method that
/// answers at once may take `&self`. It is forwarded for `&mut` and `Box`
/// alone: a shared reference cannot read from it, and an `Arc` hands out
/// nothing but shared ones.
///
/// Each form has three kinds of method:
///
/// - `fn name(&self, …) -> impl Future<Output = T> + Send => name_boxed;`
///   (`&mut self` in a connection), a method that waits. Its twin returns
///   [`Boxed`]`<'a, T>`, borrowing the port and every argument that is a
///   reference for `'a`.
/// - `fn name(&self, …) -> T => name_erased;`, a method that answers at once.
/// - either of them followed by a block instead of `;`, a provided method.
///   The forwards forward it too, so an implementation that overrides it is
///   asked, and not the default. A port adds a waiting method so, and every
///   implementation it has keeps building.
///
/// The name after `=>` is the method's in the twin. It has a name of its own
/// because every port is also its twin, and a call by the port's name would
/// otherwise name two methods. A port without a twin leaves out the names
/// and the line `pub trait DynName;` after the trait, which carries the
/// twin's documentation. A twin's method carries its port method's.
///
/// A port with a twin names each of its methods there, and one that leaves a
/// name out does not build, with an error that says which:
///
/// ```compile_fail
/// lunarlight_port::port! {
///     /// What counts.
///     pub trait Count: Sync {
///         /// How many there are, which names no method of the twin.
///         fn count(&self) -> u64;
///     }
///     /// [`Count`] as a trait object.
///     pub trait DynCount;
/// }
/// ```
///
/// An argument's type is copied as it is written. The twin of a waiting
/// method rewrites `&T`, `&mut T` and `Name<'_>` to borrow for `'a`; any
/// other type is taken to borrow nothing. So a type that borrows within
/// another, as `Option<&str>` and `&[&str]` do, does not build in a method
/// that waits:
///
/// ```compile_fail
/// use std::future::Future;
///
/// lunarlight_port::port! {
///     /// What is listed.
///     pub trait List: Sync {
///         /// How many there are after `after`, where one is given.
///         fn count(&self, after: Option<&str>) -> impl Future<Output = u64> + Send => count_boxed;
///     }
///     /// [`List`] as a trait object.
///     pub trait DynList;
/// }
/// ```
///
/// Such an argument is given a type with a name and a lifetime of its own,
/// and is written by both:
///
/// ```
/// use std::future::Future;
///
/// /// Where a list goes on from, where it does.
/// pub struct After<'a>(pub Option<&'a str>);
///
/// lunarlight_port::port! {
///     /// What is listed.
///     pub trait List: Sync {
///         /// How many there are after `after`, where one is given.
///         fn count(&self, after: After<'_>) -> impl Future<Output = u64> + Send => count_boxed;
///     }
///     /// [`List`] as a trait object.
///     pub trait DynList;
/// }
/// ```
///
/// The `&` and `Box` forwards of a service take any port, unsized ones
/// included. The `Arc` forward asks `Send` as well, because an `Arc` is
/// `Sync`, as a port must be, only where what it shares is both. The `dyn`
/// impls of a service are for `dyn Dyn… + '_` and for
/// `dyn Dyn… + Send + '_`, and those of a connection for `dyn Dyn… + '_`
/// and `dyn Dyn… + Sync + '_`: the compiler counts each pair as two types.
#[macro_export]
macro_rules! port {
    (
        $(#[$attr:meta])*
        $vis:vis trait $port:ident: Sync { $($methods:tt)* }
        $(
            $(#[$dyn_attr:meta])*
            $dyn_vis:vis trait $dyn:ident;
        )?
    ) => {
        $crate::port!(@methods
            { service [$(#[$attr])*] [$vis] $port [$( [$(#[$dyn_attr])*] [$dyn_vis] $dyn )?] }
            []
            $($methods)*
        );
    };
    (
        $(#[$attr:meta])*
        $vis:vis trait $port:ident: Send { $($methods:tt)* }
        $(
            $(#[$dyn_attr:meta])*
            $dyn_vis:vis trait $dyn:ident;
        )?
    ) => {
        $crate::port!(@methods
            { connection [$(#[$attr])*] [$vis] $port [$( [$(#[$dyn_attr])*] [$dyn_vis] $dyn )?] }
            []
            $($methods)*
        );
    };

    // Each method in turn, into one group that the rules below read. A
    // method that takes `&mut self` is read first: `mut` is a word the rules
    // for `&self` would otherwise take as the receiver's name.
    (@methods $header:tt [$($done:tt)*]) => {
        $crate::port!(@emit $header $($done)*);
    };
    (@methods $header:tt [$($done:tt)*]
        $(#[$meta:meta])*
        fn $name:ident(&mut $this:ident $($args:tt)*)
            -> impl Future<Output = $out:ty> + Send $(=> $twin:ident)?;
        $($rest:tt)*
    ) => {
        $crate::port!(@args
            { $header [$($done)*] [async [$(#[$meta])*] $name [$($twin)?] [mut] $this [$out] []] [$($rest)*] }
            []
            $($args)*
        );
    };
    (@methods $header:tt [$($done:tt)*]
        $(#[$meta:meta])*
        fn $name:ident(&$this:ident $($args:tt)*)
            -> impl Future<Output = $out:ty> + Send $(=> $twin:ident)?;
        $($rest:tt)*
    ) => {
        $crate::port!(@args
            { $header [$($done)*] [async [$(#[$meta])*] $name [$($twin)?] [] $this [$out] []] [$($rest)*] }
            []
            $($args)*
        );
    };
    (@methods $header:tt [$($done:tt)*]
        $(#[$meta:meta])*
        fn $name:ident(&mut $this:ident $($args:tt)*)
            -> impl Future<Output = $out:ty> + Send $(=> $twin:ident)? $body:block
        $($rest:tt)*
    ) => {
        $crate::port!(@args
            { $header [$($done)*] [async [$(#[$meta])*] $name [$($twin)?] [mut] $this [$out] [$body]] [$($rest)*] }
            []
            $($args)*
        );
    };
    (@methods $header:tt [$($done:tt)*]
        $(#[$meta:meta])*
        fn $name:ident(&$this:ident $($args:tt)*)
            -> impl Future<Output = $out:ty> + Send $(=> $twin:ident)? $body:block
        $($rest:tt)*
    ) => {
        $crate::port!(@args
            { $header [$($done)*] [async [$(#[$meta])*] $name [$($twin)?] [] $this [$out] [$body]] [$($rest)*] }
            []
            $($args)*
        );
    };
    (@methods $header:tt [$($done:tt)*]
        $(#[$meta:meta])*
        fn $name:ident(&mut $this:ident $($args:tt)*) -> $out:ty $(=> $twin:ident)?;
        $($rest:tt)*
    ) => {
        $crate::port!(@args
            { $header [$($done)*] [now [$(#[$meta])*] $name [$($twin)?] [mut] $this [$out] []] [$($rest)*] }
            []
            $($args)*
        );
    };
    (@methods $header:tt [$($done:tt)*]
        $(#[$meta:meta])*
        fn $name:ident(&$this:ident $($args:tt)*) -> $out:ty $(=> $twin:ident)?;
        $($rest:tt)*
    ) => {
        $crate::port!(@args
            { $header [$($done)*] [now [$(#[$meta])*] $name [$($twin)?] [] $this [$out] []] [$($rest)*] }
            []
            $($args)*
        );
    };
    (@methods $header:tt [$($done:tt)*]
        $(#[$meta:meta])*
        fn $name:ident(&mut $this:ident $($args:tt)*) -> $out:ty $(=> $twin:ident)? $body:block
        $($rest:tt)*
    ) => {
        $crate::port!(@args
            { $header [$($done)*] [now [$(#[$meta])*] $name [$($twin)?] [mut] $this [$out] [$body]] [$($rest)*] }
            []
            $($args)*
        );
    };
    (@methods $header:tt [$($done:tt)*]
        $(#[$meta:meta])*
        fn $name:ident(&$this:ident $($args:tt)*) -> $out:ty $(=> $twin:ident)? $body:block
        $($rest:tt)*
    ) => {
        $crate::port!(@args
            { $header [$($done)*] [now [$(#[$meta])*] $name [$($twin)?] [] $this [$out] [$body]] [$($rest)*] }
            []
            $($args)*
        );
    };

    // Each argument of one method in turn: its name, its type, and its type
    // in a twin that borrows for `'a`.
    (@args { $header:tt [$($done:tt)*] [$($method:tt)*] [$($rest:tt)*] } [$($got:tt)*] $(,)?) => {
        $crate::port!(@methods $header [$($done)* { $($method)* ($($got)*) }] $($rest)*);
    };
    (@args $next:tt [$($got:tt)*], $arg:ident: &mut $type:ty $(, $($more:tt)*)?) => {
        $crate::port!(@args $next [$($got)* [$arg [&mut $type] [&'a mut $type]]] $(, $($more)*)?);
    };
    (@args $next:tt [$($got:tt)*], $arg:ident: &$type:ty $(, $($more:tt)*)?) => {
        $crate::port!(@args $next [$($got)* [$arg [&$type] [&'a $type]]] $(, $($more)*)?);
    };
    (@args $next:tt [$($got:tt)*], $arg:ident: $type:ident<'_> $(, $($more:tt)*)?) => {
        $crate::port!(@args $next [$($got)* [$arg [$type<'_>] [$type<'a>]]] $(, $($more)*)?);
    };
    (@args $next:tt [$($got:tt)*], $arg:ident: $type:ty $(, $($more:tt)*)?) => {
        $crate::port!(@args $next [$($got)* [$arg [$type] [$type]]] $(, $($more)*)?);
    };

    // What is written from the methods: a service, shared by reference.
    (@emit { service [$($attr:tt)*] [$vis:vis] $port:ident [$($dyn:tt)*] } $($method:tt)*) => {
        $($attr)*
        $vis trait $port: ::std::marker::Sync {
            $($crate::port!(@declare $method);)*
        }

        impl<P: $port + ?::std::marker::Sized> $port for &P {
            $($crate::port!(@forward $port $method);)*
        }

        impl<P: $port + ?::std::marker::Sized> $port for ::std::boxed::Box<P> {
            $($crate::port!(@forward $port $method);)*
        }

        impl<P: $port + ::std::marker::Send + ?::std::marker::Sized> $port for ::std::sync::Arc<P> {
            $($crate::port!(@forward $port $method);)*
        }

        $crate::port!(@twin $port [::std::marker::Sync] [::std::marker::Send] [$($dyn)*] $($method)*);
    };

    // A connection, held by one owner at a time.
    (@emit { connection [$($attr:tt)*] [$vis:vis] $port:ident [$($dyn:tt)*] } $($method:tt)*) => {
        $($attr)*
        $vis trait $port: ::std::marker::Send {
            $($crate::port!(@declare $method);)*
        }

        impl<P: $port + ?::std::marker::Sized> $port for &mut P {
            $($crate::port!(@forward $port $method);)*
        }

        impl<P: $port + ?::std::marker::Sized> $port for ::std::boxed::Box<P> {
            $($crate::port!(@forward $port $method);)*
        }

        $crate::port!(@twin $port [::std::marker::Send] [::std::marker::Sync] [$($dyn)*] $($method)*);
    };

    // The twin, bound as its port is, and the port again as a trait object
    // with and without the other bound.
    (@twin $port:ident [$($bound:tt)*] [$($other:tt)*] [] $($method:tt)*) => {};
    (@twin $port:ident [$($bound:tt)*] [$($other:tt)*] [$($dyn:tt)*] $($method:tt)*) => {
        $crate::port!(@named [$port [$($bound)*] [$($other)*] [$($dyn)*] $($method)*] $($method)*);
    };

    // Each method in turn, once more: one that names none in the twin has no
    // twin to write, and is said by its name rather than by the rule below
    // that it would match no part of.
    (@named [$($twin:tt)*]) => {
        $crate::port!(@twinned $($twin)*);
    };
    (@named $twin:tt { $kind:ident [$($meta:tt)*] $name:ident [] $($method:tt)* } $($more:tt)*) => {
        ::core::compile_error! {
            ::core::concat!(
                "`",
                ::core::stringify!($name),
                "` names no method of the port's twin; write one after its answer, as in `=> name_boxed`, or leave out the line that names the twin"
            )
        }
    };
    (@named $twin:tt $method:tt $($more:tt)*) => {
        $crate::port!(@named $twin $($more)*);
    };
    (@twinned $port:ident [$($bound:tt)*] [$($other:tt)*] [[$($attr:tt)*] [$vis:vis] $dyn:ident] $($method:tt)*) => {
        $($attr)*
        $vis trait $dyn: $($bound)* {
            $($crate::port!(@twin_declare $method);)*
        }

        impl<T: $port> $dyn for T {
            $($crate::port!(@twin_answer $port $method);)*
        }

        impl $port for dyn $dyn + '_ {
            $($crate::port!(@erased $dyn $method);)*
        }

        impl $port for dyn $dyn + $($other)* + '_ {
            $($crate::port!(@erased $dyn $method);)*
        }
    };

    // The port's own declaration of a method.
    (@declare { async [$($meta:tt)*] $name:ident [$($twin:ident)?] [$($mut:tt)?] $this:ident [$out:ty] []
        ($([$arg:ident [$($type:tt)*] [$($boxed:tt)*]])*) }) => {
        $($meta)*
        fn $name(&$($mut)? $this, $($arg: $($type)*),*)
            -> impl ::std::future::Future<Output = $out> + ::std::marker::Send;
    };
    (@declare { async [$($meta:tt)*] $name:ident [$($twin:ident)?] [$($mut:tt)?] $this:ident [$out:ty] [$body:block]
        ($([$arg:ident [$($type:tt)*] [$($boxed:tt)*]])*) }) => {
        $($meta)*
        fn $name(&$($mut)? $this, $($arg: $($type)*),*)
            -> impl ::std::future::Future<Output = $out> + ::std::marker::Send $body
    };
    (@declare { now [$($meta:tt)*] $name:ident [$($twin:ident)?] [$($mut:tt)?] $this:ident [$out:ty] []
        ($([$arg:ident [$($type:tt)*] [$($boxed:tt)*]])*) }) => {
        $($meta)*
        fn $name(&$($mut)? $this, $($arg: $($type)*),*) -> $out;
    };
    (@declare { now [$($meta:tt)*] $name:ident [$($twin:ident)?] [$($mut:tt)?] $this:ident [$out:ty] [$body:block]
        ($([$arg:ident [$($type:tt)*] [$($boxed:tt)*]])*) }) => {
        $($meta)*
        fn $name(&$($mut)? $this, $($arg: $($type)*),*) -> $out $body
    };

    // A reference, a box or an `Arc` asks the port it holds.
    (@forward $port:ident { async [$($meta:tt)*] $name:ident [$($twin:ident)?] [$($mut:tt)?] $this:ident [$out:ty] [$($body:block)?]
        ($([$arg:ident [$($type:tt)*] [$($boxed:tt)*]])*) }) => {
        fn $name(&$($mut)? $this, $($arg: $($type)*),*)
            -> impl ::std::future::Future<Output = $out> + ::std::marker::Send {
            <P as $port>::$name(&$($mut)? **$this, $($arg),*)
        }
    };
    (@forward $port:ident { now [$($meta:tt)*] $name:ident [$($twin:ident)?] [$($mut:tt)?] $this:ident [$out:ty] [$($body:block)?]
        ($([$arg:ident [$($type:tt)*] [$($boxed:tt)*]])*) }) => {
        fn $name(&$($mut)? $this, $($arg: $($type)*),*) -> $out {
            <P as $port>::$name(&$($mut)? **$this, $($arg),*)
        }
    };

    // The twin's declaration of a method.
    (@twin_declare { async [$($meta:tt)*] $name:ident [$twin:ident] [$($mut:tt)?] $this:ident [$out:ty] [$($body:block)?]
        ($([$arg:ident [$($type:tt)*] [$($boxed:tt)*]])*) }) => {
        $($meta)*
        fn $twin<'a>(&'a $($mut)? $this, $($arg: $($boxed)*),*) -> $crate::Boxed<'a, $out>;
    };
    (@twin_declare { now [$($meta:tt)*] $name:ident [$twin:ident] [$($mut:tt)?] $this:ident [$out:ty] [$($body:block)?]
        ($([$arg:ident [$($type:tt)*] [$($boxed:tt)*]])*) }) => {
        $($meta)*
        fn $twin(&$($mut)? $this, $($arg: $($type)*),*) -> $out;
    };

    // Every port is its twin: the futures are boxed here, and only here.
    (@twin_answer $port:ident { async [$($meta:tt)*] $name:ident [$twin:ident] [$($mut:tt)?] $this:ident [$out:ty] [$($body:block)?]
        ($([$arg:ident [$($type:tt)*] [$($boxed:tt)*]])*) }) => {
        fn $twin<'a>(&'a $($mut)? $this, $($arg: $($boxed)*),*) -> $crate::Boxed<'a, $out> {
            ::std::boxed::Box::pin(<Self as $port>::$name($this, $($arg),*))
        }
    };
    (@twin_answer $port:ident { now [$($meta:tt)*] $name:ident [$twin:ident] [$($mut:tt)?] $this:ident [$out:ty] [$($body:block)?]
        ($([$arg:ident [$($type:tt)*] [$($boxed:tt)*]])*) }) => {
        fn $twin(&$($mut)? $this, $($arg: $($type)*),*) -> $out {
            <Self as $port>::$name($this, $($arg),*)
        }
    };

    // A twin is the port again.
    (@erased $dyn:ident { async [$($meta:tt)*] $name:ident [$twin:ident] [$($mut:tt)?] $this:ident [$out:ty] [$($body:block)?]
        ($([$arg:ident [$($type:tt)*] [$($boxed:tt)*]])*) }) => {
        async fn $name(&$($mut)? $this, $($arg: $($type)*),*) -> $out {
            <Self as $dyn>::$twin($this, $($arg),*).await
        }
    };
    (@erased $dyn:ident { now [$($meta:tt)*] $name:ident [$twin:ident] [$($mut:tt)?] $this:ident [$out:ty] [$($body:block)?]
        ($([$arg:ident [$($type:tt)*] [$($boxed:tt)*]])*) }) => {
        fn $name(&$($mut)? $this, $($arg: $($type)*),*) -> $out {
            <Self as $dyn>::$twin($this, $($arg),*)
        }
    };
}

#[cfg(test)]
mod tests;
