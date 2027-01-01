//! The handles the library hands over, and how a call is lent one: where a
//! call breaks off in a panic while it holds a handle, no later call is lent
//! it.

use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicBool, Ordering};

use lunarlight_bridge::Failure;

use super::{FAULT, missing};

/// The handle `handle`, which the host lends for the call, or hands over
/// for it to take.
///
/// # Errors
///
/// A [`Failure`] of kind `request` that names `what`, where it is null, and
/// one of kind [`FAULT`] where a call it was lent to broke off.
pub(crate) fn held<H: Held>(handle: Option<H>, what: &str) -> Result<H::Lent, Failure> {
    handle.ok_or_else(|| missing(what))?.lent()
}

/// Whether a call a handle was lent to broke off in a panic, which it
/// carries for as long as it lives. Such a call may have left what the
/// handle holds half-written, a stream that lost its place among the bytes
/// of a secret it was holding back, so every later call it is lent to is a
/// [`FAULT`], and the host frees it.
#[derive(Default)]
pub(crate) struct Broken(AtomicBool);

impl Broken {
    /// Refuses a handle a call broke off with.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind [`FAULT`] where a call it was lent to broke off.
    pub(crate) fn unbroken(&self) -> Result<(), Failure> {
        if self.0.load(Ordering::Relaxed) {
            Err(broken())
        } else {
            Ok(())
        }
    }
}

/// The refusal of a handle a call broke off with, which no code of the
/// library makes on purpose.
#[cold]
fn broken() -> Failure {
    Failure::new(
        FAULT,
        "the handle was lent to a call that broke off, and is used no more",
    )
}

/// A type the library hands over as a handle, which carries a [`Broken`].
/// The host orders the calls it lends one to itself, so whether one broke
/// off is read and written with no order of its own.
pub(crate) trait Handle {
    /// Whether a call it was lent to broke off.
    fn broken(&self) -> &Broken;
}

/// Makes the tuple struct `$handle`, whose fields are what it holds and
/// its [`Broken`], a [`Handle`], made with `$handle::of`.
macro_rules! handle {
    ($handle:ident($held:ty)) => {
        impl $handle {
            /// `held`, as a handle no call has broken.
            pub(crate) fn of(held: $held) -> Self {
                Self(held, $crate::abi::Broken::default())
            }
        }

        impl $crate::abi::Handle for $handle {
            fn broken(&self) -> &$crate::abi::Broken {
                &self.1
            }
        }
    };
}
pub(crate) use handle;

/// A handle a call is lent, for as long as the call holds it: where the
/// call breaks off in a panic while it does, the handle is marked broken as
/// the panic unwinds through it, before [`called`](super::called) catches the panic.
pub(crate) struct Lent<R: Deref<Target: Handle>> {
    handle: R,
}

impl<R: Deref<Target: Handle>> Deref for Lent<R> {
    type Target = R::Target;

    fn deref(&self) -> &Self::Target {
        &self.handle
    }
}

impl<R: DerefMut<Target: Handle>> DerefMut for Lent<R> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.handle
    }
}

impl<R: Deref<Target: Handle>> Drop for Lent<R> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.handle.broken().0.store(true, Ordering::Relaxed);
        }
    }
}

/// What a call is lent a handle as: one it reads or changes as a [`Lent`],
/// and one it takes whole as itself, which goes with the call.
pub(crate) trait Held: Sized {
    /// The handle as the call holds it.
    type Lent;

    /// The handle, lent to the call.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind [`FAULT`] where a call it was lent to broke off.
    fn lent(self) -> Result<Self::Lent, Failure>;
}

impl<'a, H: Handle> Held for &'a H {
    type Lent = Lent<&'a H>;

    fn lent(self) -> Result<Self::Lent, Failure> {
        self.broken().unbroken()?;
        Ok(Lent { handle: self })
    }
}

impl<'a, H: Handle> Held for &'a mut H {
    type Lent = Lent<&'a mut H>;

    fn lent(self) -> Result<Self::Lent, Failure> {
        self.broken().unbroken()?;
        Ok(Lent { handle: self })
    }
}

impl<H: Handle> Held for Box<H> {
    type Lent = Self;

    fn lent(self) -> Result<Self::Lent, Failure> {
        self.broken().unbroken()?;
        Ok(self)
    }
}
