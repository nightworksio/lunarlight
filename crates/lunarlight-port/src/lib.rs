//! Layer 0, base: the plumbing every port of Lunarlight has, written once.
//!
//! A port is a plain trait whose waiting methods return
//! `impl Future + Send` (ADR-0002). Such a trait cannot be a trait object,
//! because each implementation names its own future, so beside each port is
//! a twin, `Dyn…`, with the futures boxed, for the caller that chooses an
//! implementation at run time. A `dyn Dyn…` is the port again, and so are a
//! reference to a port, a `Box` of one and an `Arc` of one, so code written
//! against `impl Port` takes any of them with no wrapper type between.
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
//! [`Boxed`] is the future a twin's methods return. The macro is declarative
//! and the crate has no dependencies, so it costs a port's crate nothing to
//! build, on any target.
//!
//! [`poll_once`] runs a port's future where nothing else would: a binding
//! that answers before its call returns, a fuzz target or a test, each with
//! an implementation that answers at once. It polls the future a single
//! time, with a waker that does nothing, so no runtime is brought in.
//!
//! ```
//! use std::task::Poll;
//!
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

/// Writes a port: the trait, its forwards for `&`, `Box` and `Arc`, and,
/// where the twin is named, the `Dyn…` twin with its two `dyn` impls.
///
/// The trait is written as it reads, `Sync` as every port is, with three
/// kinds of method, each taking `&self`:
///
/// - `fn name(&self, …) -> impl Future<Output = T> + Send => name_boxed;`, a
///   method that waits. Its twin returns [`Boxed`]`<'a, T>`, borrowing the
///   port and every argument that is a reference for `'a`.
/// - `fn name(&self, …) -> T => name_erased;`, a method that answers at once.
/// - the same followed by a block instead of `;`, a provided method. The
///   forwards forward it too, so an implementation that overrides it is
///   asked, and not the default.
///
/// The name after `=>` is the method's in the twin. It has a name of its own
/// because every port is also its twin, and a call by the port's name would
/// otherwise name two methods. A port without a twin leaves out the names
/// and the line `pub trait DynName;` after the trait, which carries the
/// twin's documentation. A twin's method carries its port method's.
///
/// An argument's type is copied as it is written. The twin of a waiting
/// method rewrites `&T`, `&mut T` and `Name<'_>` to borrow for `'a`; any
/// other type is taken to borrow nothing.
///
/// The `&` and `Box` forwards take any port, unsized ones included. The
/// `Arc` forward asks `Send` as well, because an `Arc` is `Sync`, as a port
/// must be, only where what it shares is both. The `dyn` impls are for
/// `dyn Dyn… + '_` and for `dyn Dyn… + Send + '_`, which the compiler counts
/// as another type.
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
            { [$(#[$attr])*] [$vis] $port [$( [$(#[$dyn_attr])*] [$dyn_vis] $dyn )?] }
            []
            $($methods)*
        );
    };

    // Each method in turn, into one group that the rules below read.
    (@methods $header:tt [$($done:tt)*]) => {
        $crate::port!(@emit $header $($done)*);
    };
    (@methods $header:tt [$($done:tt)*]
        $(#[$meta:meta])*
        fn $name:ident(&$this:ident $($args:tt)*)
            -> impl Future<Output = $out:ty> + Send $(=> $twin:ident)?;
        $($rest:tt)*
    ) => {
        $crate::port!(@args
            { $header [$($done)*] [async [$(#[$meta])*] $name [$($twin)?] $this [$out] []] [$($rest)*] }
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
            { $header [$($done)*] [now [$(#[$meta])*] $name [$($twin)?] $this [$out] []] [$($rest)*] }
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
            { $header [$($done)*] [now [$(#[$meta])*] $name [$($twin)?] $this [$out] [$body]] [$($rest)*] }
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

    // What is written from the methods.
    (@emit { [$($attr:tt)*] [$vis:vis] $port:ident [$($dyn:tt)*] } $($method:tt)*) => {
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

        $crate::port!(@twin $port [$($dyn)*] $($method)*);
    };

    (@twin $port:ident [] $($method:tt)*) => {};
    (@twin $port:ident [[$($attr:tt)*] [$vis:vis] $dyn:ident] $($method:tt)*) => {
        $($attr)*
        $vis trait $dyn: ::std::marker::Sync {
            $($crate::port!(@twin_declare $method);)*
        }

        impl<T: $port> $dyn for T {
            $($crate::port!(@twin_answer $port $method);)*
        }

        impl $port for dyn $dyn + '_ {
            $($crate::port!(@erased $dyn $method);)*
        }

        impl $port for dyn $dyn + ::std::marker::Send + '_ {
            $($crate::port!(@erased $dyn $method);)*
        }
    };

    // The port's own declaration of a method.
    (@declare { async [$($meta:tt)*] $name:ident [$($twin:ident)?] $this:ident [$out:ty] []
        ($([$arg:ident [$($type:tt)*] [$($boxed:tt)*]])*) }) => {
        $($meta)*
        fn $name(&$this, $($arg: $($type)*),*)
            -> impl ::std::future::Future<Output = $out> + ::std::marker::Send;
    };
    (@declare { now [$($meta:tt)*] $name:ident [$($twin:ident)?] $this:ident [$out:ty] []
        ($([$arg:ident [$($type:tt)*] [$($boxed:tt)*]])*) }) => {
        $($meta)*
        fn $name(&$this, $($arg: $($type)*),*) -> $out;
    };
    (@declare { now [$($meta:tt)*] $name:ident [$($twin:ident)?] $this:ident [$out:ty] [$body:block]
        ($([$arg:ident [$($type:tt)*] [$($boxed:tt)*]])*) }) => {
        $($meta)*
        fn $name(&$this, $($arg: $($type)*),*) -> $out $body
    };

    // A reference, a box or an `Arc` asks the port it holds.
    (@forward $port:ident { async [$($meta:tt)*] $name:ident [$($twin:ident)?] $this:ident [$out:ty] []
        ($([$arg:ident [$($type:tt)*] [$($boxed:tt)*]])*) }) => {
        fn $name(&$this, $($arg: $($type)*),*)
            -> impl ::std::future::Future<Output = $out> + ::std::marker::Send {
            <P as $port>::$name(&**$this, $($arg),*)
        }
    };
    (@forward $port:ident { now [$($meta:tt)*] $name:ident [$($twin:ident)?] $this:ident [$out:ty] [$($body:block)?]
        ($([$arg:ident [$($type:tt)*] [$($boxed:tt)*]])*) }) => {
        fn $name(&$this, $($arg: $($type)*),*) -> $out {
            <P as $port>::$name(&**$this, $($arg),*)
        }
    };

    // The twin's declaration of a method.
    (@twin_declare { async [$($meta:tt)*] $name:ident [$twin:ident] $this:ident [$out:ty] []
        ($([$arg:ident [$($type:tt)*] [$($boxed:tt)*]])*) }) => {
        $($meta)*
        fn $twin<'a>(&'a $this, $($arg: $($boxed)*),*) -> $crate::Boxed<'a, $out>;
    };
    (@twin_declare { now [$($meta:tt)*] $name:ident [$twin:ident] $this:ident [$out:ty] [$($body:block)?]
        ($([$arg:ident [$($type:tt)*] [$($boxed:tt)*]])*) }) => {
        $($meta)*
        fn $twin(&$this, $($arg: $($type)*),*) -> $out;
    };

    // Every port is its twin: the futures are boxed here, and only here.
    (@twin_answer $port:ident { async [$($meta:tt)*] $name:ident [$twin:ident] $this:ident [$out:ty] []
        ($([$arg:ident [$($type:tt)*] [$($boxed:tt)*]])*) }) => {
        fn $twin<'a>(&'a $this, $($arg: $($boxed)*),*) -> $crate::Boxed<'a, $out> {
            ::std::boxed::Box::pin(<Self as $port>::$name($this, $($arg),*))
        }
    };
    (@twin_answer $port:ident { now [$($meta:tt)*] $name:ident [$twin:ident] $this:ident [$out:ty] [$($body:block)?]
        ($([$arg:ident [$($type:tt)*] [$($boxed:tt)*]])*) }) => {
        fn $twin(&$this, $($arg: $($type)*),*) -> $out {
            <Self as $port>::$name($this, $($arg),*)
        }
    };

    // A twin is the port again.
    (@erased $dyn:ident { async [$($meta:tt)*] $name:ident [$twin:ident] $this:ident [$out:ty] []
        ($([$arg:ident [$($type:tt)*] [$($boxed:tt)*]])*) }) => {
        async fn $name(&$this, $($arg: $($type)*),*) -> $out {
            <Self as $dyn>::$twin($this, $($arg),*).await
        }
    };
    (@erased $dyn:ident { now [$($meta:tt)*] $name:ident [$twin:ident] $this:ident [$out:ty] [$($body:block)?]
        ($([$arg:ident [$($type:tt)*] [$($boxed:tt)*]])*) }) => {
        fn $name(&$this, $($arg: $($type)*),*) -> $out {
            <Self as $dyn>::$twin($this, $($arg),*)
        }
    };
}

#[cfg(test)]
mod tests;
