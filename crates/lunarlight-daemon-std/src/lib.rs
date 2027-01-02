//! Layer 3, edges, adapter: a program kept running by the manager of this
//! machine: `lunarlight-daemon`'s port over `systemctl`, `launchctl` and
//! `schtasks`, and which of them this machine has.
//!
//! - [`installer`] is what installs, asks after and removes a program here,
//!   for one owner and one [`Scope`](lunarlight_daemon::Scope): it finds the
//!   manager and the directory it reads.
//! - [`StdCommands`] is the `Commands` port: it runs the manager's program with
//!   each argument as it is and through no shell, with what it is to read, on
//!   a thread of its own, and ends one that takes too long.
//! - [`ManagerError`] is why there is none. With the `problem` feature, which is off
//!   by default, it explains itself as a `lunarlight_problem::Problem`.
//!
//! ```no_run
//! use lunarlight_clock::Timer;
//! use lunarlight_daemon::{Daemon, Name, Scope};
//! use lunarlight_daemon_std::installer;
//!
//! # async fn installed(timer: impl Timer) -> Result<(), Box<dyn std::error::Error>> {
//! let installer = installer(Name::new("acme")?, Scope::User, timer)?;
//! let agent = Daemon::new(Name::new("nl.acme.agent")?, "/opt/acme/bin/agent");
//! installer.install(&agent).await?;
//! # Ok(())
//! # }
//! ```
//!
//! # Where the definitions are
//!
//! | | a person's | the machine's |
//! |---|---|---|
//! | Linux, with systemd | `$XDG_CONFIG_HOME/systemd/user`, or `~/.config/systemd/user` | `/etc/systemd/system` |
//! | macOS | `~/Library/LaunchAgents` | `/Library/LaunchDaemons` |
//! | Windows | Task Scheduler's own | the same |
//!
//! A task is handed to Task Scheduler through no file, on the input of
//! Windows' own shell: a file another program of the same person could change
//! before it is read would have the machine run what that program says.
//!
//! [`installer`] makes a person's directory where it is not there. A Linux
//! that was not started by systemd, a container among them, and every other
//! system has no manager that is known here.
//!
//! # What only a real machine proves
//!
//! The definitions are held to vectors, and what is run in which order to
//! answers a test gives. That a manager takes them is shown by
//! `tests/live.rs`, which installs, asks after and removes a real program:
//! on Windows in CI, and on Linux and macOS where `LUNARLIGHT_DAEMON_LIVE`
//! is set, as it needs a person who is signed in and leaves a program
//! running if it is cut short.
//!
//! No run shows that a program starts with the machine or the sign-in, which
//! takes one.
//!
//! The manager's program is run, and waited for, on a thread of its own that
//! starts when the future is first polled: a manager may take a minute to stop
//! a program, and no thread of an async runtime sleeps through it. A future
//! made and dropped runs nothing.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod host;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
#[cfg(feature = "problem")]
mod problem;
mod programs;

pub use host::{ManagerError, installer};
pub use programs::StdCommands;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why a
/// machine has no manager to install a program with into its reader's
/// language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
