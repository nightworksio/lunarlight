//! Layer 3, edges, host: done once the process is told to stop, by a signal,
//! on tokio.
//!
//! A program that serves goes on until somebody tells it to stop: a
//! container's orchestrator or a service manager by `SIGTERM`, a person at a
//! terminal by ctrl-c, which is `SIGINT`. On Windows these are ctrl-c and
//! ctrl-break, a console that is closed and a system that shuts down. Where
//! nobody listens, the operating system ends it there and then, with a
//! request half answered.
//!
//! [`signalled`] listens for each and answers a future, which whoever serves
//! waits for beside its work, and then lets that work finish.
//!
//! ```no_run
//! use lunarlight_stop_tokio::signalled;
//!
//! # async fn served() -> std::io::Result<()> {
//! let stop = signalled()?;
//! // Bind the address or read the input here: a signal is heard already.
//! stop.await;
//! # Ok(())
//! # }
//! ```
//!
//! The signals are the whole process's: from the first call on, neither ends
//! the process by itself, whether the future is still there or not, as tokio
//! has it. So a program that has stopped serving returns from its `main`.
//!
//! It is a host crate: it reaches the operating system's signals, so no core
//! crate names it, and nothing of it is of use on a wasm32 target.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

use std::future::Future;
use std::io;

use lunarlight_port::first;

/// Done once the process is told to stop: by `SIGTERM`, as a container's
/// orchestrator tells it, or `SIGINT`, as ctrl-c does.
///
/// The signals are listened for from the moment this is called, so a
/// signal sent before the answer is awaited is not lost, and the process
/// is not ended by it. It is called on a runtime of tokio's whose I/O is
/// on.
///
/// # Errors
///
/// Where the operating system will not let the process listen for them.
#[cfg(unix)]
pub fn signalled() -> io::Result<impl Future<Output = ()> + Send> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    Ok(async move {
        first(terminate.recv(), interrupt.recv()).await;
    })
}

/// Done once the process is told to stop: by ctrl-c or ctrl-break at its
/// console, by its console being closed, or by the system shutting down,
/// which is what a Windows container is sent when it is stopped. Each is
/// listened for from the moment this is called, so one that comes before
/// the answer is awaited is not lost.
///
/// Windows waits a few seconds for a process whose console is closed or
/// whose system shuts down, and then ends it, so whoever serves finishes
/// what it holds within that.
///
/// # Errors
///
/// Where the operating system will not let the process listen for them.
#[cfg(not(unix))]
pub fn signalled() -> io::Result<impl Future<Output = ()> + Send> {
    use tokio::signal::windows::{ctrl_break, ctrl_c, ctrl_close, ctrl_shutdown};
    let mut interrupt = ctrl_c()?;
    let mut broken = ctrl_break()?;
    let mut closed = ctrl_close()?;
    let mut shutdown = ctrl_shutdown()?;
    Ok(async move {
        let told = first(interrupt.recv(), broken.recv());
        let ended = first(closed.recv(), shutdown.recv());
        first(told, ended).await;
    })
}
