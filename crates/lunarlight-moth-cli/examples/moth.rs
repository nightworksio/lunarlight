//! The program `moth`, whose command `new` writes a project to start from
//! into the directory it is run in.
//!
//! ```bash
//! cargo install --git https://github.com/nightworksio/lunarlight lunarlight-moth-cli --example moth
//! moth new field-notes
//! ```
//!
//! It is the crate's `moth` over the files of that directory, told whether
//! the project's own is there and holds something. It writes what the
//! command says to the standard output and the standard error, and ends
//! with its code.

use std::ffi::OsString;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;
use std::task::Poll;

use lunarlight_files_std::Directory;
use lunarlight_moth_cli::{Outcome, moth};

#[expect(
    clippy::disallowed_methods,
    reason = "a program's `main` reads its own arguments"
)]
fn main() -> io::Result<ExitCode> {
    let outcome = run(std::env::args_os(), Path::new("."))?;
    io::stdout().write_all(outcome.out().as_bytes())?;
    io::stderr().write_all(outcome.err().as_bytes())?;
    Ok(ExitCode::from(outcome.code()))
}

/// The command `args` name, run in `directory`: what it came to.
///
/// # Errors
///
/// Where the directory did not answer a write at once, which the host's
/// file system does.
pub fn run<I, A>(args: I, directory: &Path) -> io::Result<Outcome>
where
    I: IntoIterator<Item = A>,
    A: Into<OsString> + Clone,
{
    let files = Directory::new(directory);
    let run = moth(args, &files, |name| occupied(&directory.join(name)));
    match lunarlight_port::poll_once(run) {
        Poll::Ready(outcome) => Ok(outcome),
        Poll::Pending => Err(io::Error::other("the directory did not answer at once")),
    }
}

/// Whether `path` is anything but a directory that is not there or an
/// empty one. A file at it, and a directory that cannot be listed, hold
/// something too: neither is one to write a project into.
#[expect(
    clippy::disallowed_methods,
    reason = "the directory the program is run in is the program's to list"
)]
fn occupied(path: &Path) -> bool {
    match std::fs::read_dir(path) {
        Ok(mut entries) => entries.next().is_some(),
        Err(error) => error.kind() != io::ErrorKind::NotFound,
    }
}
