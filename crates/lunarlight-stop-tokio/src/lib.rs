//! Layer 3, edges, host: done once the process is told to stop, by a signal,
//! on tokio.
//!
//! A program that serves goes on until somebody tells it to stop: a
//! container's orchestrator or a service manager by `SIGTERM`, a person at a
//! terminal by ctrl-c, which is `SIGINT`. Where nobody listens, the operating
//! system ends it there and then, with a request half answered.
//!
//! [`signalled`] listens for both and answers a future, which whoever serves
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

use std::future::Future;
use std::io;

#[cfg(unix)]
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

/// Done once the process is told to stop by ctrl-c, which is listened for
/// from the moment this is called, so one that comes before the answer is
/// awaited is not lost.
///
/// # Errors
///
/// Where the operating system will not let the process listen for it.
#[cfg(not(unix))]
pub fn signalled() -> io::Result<impl Future<Output = ()> + Send> {
    let mut interrupt = tokio::signal::windows::ctrl_c()?;
    Ok(async move {
        interrupt.recv().await;
    })
}
