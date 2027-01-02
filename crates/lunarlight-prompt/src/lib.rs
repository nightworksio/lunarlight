//! Layer 3, edges, host: questions asked at a terminal, and a secret typed
//! with the echo off.
//!
//! A command asks for a name, a yes or a no, one of a few choices, or a
//! token. Each is a line read and a few rules every command writes again,
//! and the one that matters is the last: a token typed with the terminal's
//! echo on is on the screen, in its scrollback and in any recording of it.
//!
//! So here the echo is off while a secret is typed, and set back once it is
//! read, whatever the read came to, and the secret is a
//! `lunarlight_secret::Secret`, which never prints its value.
//!
//! ```
//! use lunarlight_prompt::Prompt;
//!
//! // A script's answers, one on each line; at a terminal, a person's.
//! let answers = &b"notes\n\n80a\n8080\nyes\n\nhunter2\n"[..];
//! let mut written = Vec::new();
//! let mut prompt = Prompt::new(answers, &mut written).secrets_piped();
//! assert_eq!(prompt.ask("Name")?, "notes");
//! assert_eq!(prompt.ask_or("Region", "eu")?, "eu");
//! let port = prompt.ask_checked("Port", Some("80"), |typed| typed.parse::<u16>())?;
//! assert_eq!(port, 8080);
//! assert!(prompt.confirm("Deploy now?", Some(false))?);
//! assert_eq!(prompt.choose("Plan", &["free", "team"], Some(1))?, 1);
//! let token = prompt.secret("Token")?;
//! assert_eq!(token.expose(), "hunter2");
//! assert!(!format!("{token:?}").contains("hunter2"));
//! # Ok::<(), lunarlight_prompt::PromptError>(())
//! ```
//!
//! What is here:
//!
//! - [`Prompt`], whose questions are written to an output and answered by
//!   lines of an input. [`Prompt::standard`] writes them to the standard
//!   error, so that the standard output holds the program's output alone,
//!   and reads the standard input.
//! - [`Prompt::ask`] and [`Prompt::ask_or`], a text, and a default where
//!   none is typed; [`Prompt::ask_checked`], what the caller's own check
//!   makes of an answer; [`Prompt::confirm`], a yes or a no; and
//!   [`Prompt::choose`], one of a list, by its number or its text. A wrong
//!   answer is asked again, [`MOST_TRIES`] times in all, the reason of the
//!   caller's check written first.
//! - [`Prompt::secret`], a secret typed with the echo off.
//! - [`PromptError`], why a question has no answer. None holds what was
//!   typed.
//! - With the `problem` feature, which is off by default, a `PromptError`
//!   explains itself as a `lunarlight_problem::Problem`.
//!
//! # Where the input is no terminal
//!
//! A script pipes its answers in, and each question reads a line of them.
//! A secret is refused there, so that a line of a file handed in by mistake
//! is not taken for one, unless the program says that it may be read so
//! with [`Prompt::secrets_piped`], as one does that is told to take its
//! token from the standard input.
//!
//! # What is shown
//!
//! A question, a default and a choice may hold a name from elsewhere, such
//! as a branch's, so each is written as `lunarlight-shown` writes text, its
//! control characters escaped. The crate writes no words of its own: the
//! marks of a yes or a no, `[y/n]`, and the numbers of a choice, are all it
//! adds, so a question is in whatever language the program asks in.
//!
//! # What the echo does not cover
//!
//! An answer is at most [`MOST_ANSWER`] bytes, read into room that is never
//! moved and cleared once it is dropped. The standard input's own buffer is
//! the standard library's, and is not. A process ended by a signal while a
//! secret is typed leaves its terminal's echo off: `stty echo`, or `reset`,
//! sets it back.
//!
//! It is a host crate: a terminal is the operating system's, so no core
//! crate names it. Its echo is set through `termios` on Unix and the
//! console's mode on Windows; elsewhere, a secret at a terminal is refused.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod echo;
mod error;
#[cfg(feature = "problem")]
mod problem;
mod prompt;

pub use error::PromptError;
pub use prompt::{MOST_ANSWER, MOST_TRIES, Prompt};
