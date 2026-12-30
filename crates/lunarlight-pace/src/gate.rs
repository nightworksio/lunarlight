//! A gate that lets so many through at once, the rest waiting their turn
//! in the order they came.
//!
//! It is `lunarlight-lock`'s line under the names a sender knows it by:
//! the line is the one place the kit keeps waits in order with no runtime,
//! and a gate is that line counting what is under way. It is public, so
//! that a crate that must not hold a runtime takes its turns through this
//! one rather than writing another.

use std::future::Future;
use std::num::NonZeroUsize;
use std::pin::Pin;
use std::task::{Context, Poll};

use lunarlight_lock::{Line, Turn};

/// A gate that lets so many through at once, the rest waiting their turn
/// in the order they came: with room for one, a lock held across an
/// `await`, which needs no runtime.
///
/// ```
/// use std::num::NonZeroUsize;
///
/// use lunarlight_pace::Gate;
///
/// # lunarlight_testkit::StoppedTimer::default().ran(async {
/// let gate = Gate::new(NonZeroUsize::MIN);
/// let inside = gate.enter().await;
/// // What enters next waits until `inside` is dropped.
/// drop(inside);
/// let _again = gate.enter().await;
/// # }).unwrap();
/// ```
#[derive(Debug)]
pub struct Gate {
    line: Line,
}

impl Gate {
    /// A gate that lets `most` through at once.
    #[must_use]
    pub fn new(most: NonZeroUsize) -> Self {
        Self {
            line: Line::new(most),
        }
    }

    /// Waits for room, and holds it until what this answers is dropped.
    pub const fn enter(&self) -> Entering<'_> {
        Entering {
            turn: self.line.enter(),
        }
    }

    /// How many are inside.
    #[cfg(test)]
    pub(crate) fn inside(&self) -> usize {
        self.line.holders()
    }

    /// How many wait.
    #[cfg(test)]
    pub(crate) fn waiting(&self) -> usize {
        self.line.waiting()
    }
}

/// Waiting for room at a gate. Dropped while it waits, it gives its place
/// in the queue up, and wakes the next where there is room for it.
#[derive(Debug)]
#[must_use = "a gate is entered only once what enter answers is awaited"]
pub struct Entering<'g> {
    turn: lunarlight_lock::Entering<'g>,
}

impl<'g> Future for Entering<'g> {
    type Output = Inside<'g>;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Inside<'g>> {
        Pin::new(&mut self.get_mut().turn)
            .poll(context)
            .map(|turn| Inside { _turn: turn })
    }
}

/// Room held at a gate, given back when it is dropped.
#[derive(Debug)]
#[must_use = "the room is given back as soon as it is dropped"]
pub struct Inside<'g> {
    /// The turn at the line, let go of as this is dropped.
    _turn: Turn<'g>,
}

#[cfg(test)]
mod tests;
