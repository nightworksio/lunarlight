//! Layer 3, edges: whether the holder of a claim lives, over the host's file
//! system: the `Presence` port of `lunarlight-claim`.
//!
//! [`StdPresence`] makes a holder a file of its own, under a name drawn for it,
//! and locks it. The system holds that lock for as long as the file is open
//! and lets it go as the process ends, however it ends: by a panic, a
//! signal or a machine that stops. So whoever asks tries the lock. One that
//! is held is a holder that lives, and one that is free is a holder that is
//! gone.
//!
//! A process id would be asked after with less, and says less: the system
//! gives it to another process once the first has ended, and the claim of a
//! holder that is gone would be kept by a stranger.
//!
//! ```
//! use lunarlight_claim::{Life, Presence};
//! use lunarlight_claim_std::StdPresence;
//! use lunarlight_rand::SystemRandom;
//! use lunarlight_testkit::{Scratch, answered};
//!
//! let run = Scratch::new("claims")?;
//! let marks = StdPresence::new(run.path(), SystemRandom);
//! let present = answered(marks.enter())??;
//! let name = present.name().unwrap_or_default().to_owned();
//! assert_eq!(answered(marks.ask(&name))?, Life::Lives);
//! drop(present);
//! assert_eq!(answered(marks.ask(&name))?, Life::Gone);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Which directory
//!
//! One on this machine's own disk, which every process that shares the
//! claim names: `/run/user/1000/acme`, or a directory beside the program's
//! state. It is made where it is not there, for its owner alone. The claims
//! themselves may be elsewhere, on a disk several machines share.
//!
//! On Unix one that everybody may write in, as `/tmp`, is refused: whoever
//! puts a file in a mark's place has a holder that lives taken for gone.
//!
//! # What it does not know
//!
//! It says [`Life::Unknown`](lunarlight_claim::Life::Unknown), and the
//! claim's holder is judged by its silence, for:
//!
//! - a holder on another machine, told by the machine's name in the mark;
//! - one whose mark is not in the directory, as one another container made,
//!   or one a sweep of a temporary directory took away;
//! - one whose mark this user may not open;
//! - a file system that takes a lock and does not hold it. Each holder looks
//!   at its own mark as another would before it trusts it, and one that
//!   finds its lock free makes no mark.
//!
//! Two machines of one name that share the directory itself, over a network
//! disk whose locks do not reach the other, would each take the other's
//! holders for gone. The directory is therefore never a shared disk's.
//!
//! A process that forks and does not run another program shares its open
//! files with its child, and its presence lasts until both have ended. The
//! standard library closes them in every program it starts.
//!
//! # What is left behind
//!
//! A mark is a file of no bytes. The claim that is let go of or taken over
//! takes its holder's mark away, that of a holder who lives and whose claim
//! was seized among them. The mark of a process that ended is left
//! until then, and holds nothing.
//!
//! The work is done on the thread that calls it, a few calls to the file
//! system each, and the future it answers is ready.
//!
//! # Where it is tested
//!
//! The tests run on Linux and on Windows, among them processes that take
//! turns at one claim, one that is killed as it holds it and one whose claim
//! is seized while it lives.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod marks;

pub use marks::StdPresence;
