//! A terminal, and its echo turned off for as long as a secret is typed.
//!
//! A terminal shows each key as it is typed, which is its echo. A secret is
//! typed with it off, so that nobody beside the person, and no recording of
//! the screen, reads it. The echo is the terminal's and not the process's:
//! it stays as it was set until it is set back, so [`Hidden`] sets it back
//! when it is dropped, whatever the read came to.

use std::io;

#[cfg(unix)]
use rustix::termios::{LocalModes, OptionalActions, Termios, tcgetattr, tcsetattr};
#[cfg(windows)]
use winapi_util::{HandleRef, console};

/// The terminal's descriptor, which lives as long as the process does.
#[cfg(unix)]
type Handle = std::os::fd::BorrowedFd<'static>;

/// Nothing: the console's input is reached by the handle the standard
/// library holds for as long as the process runs, and a platform with no
/// terminal of its own has no echo to set.
#[cfg(not(unix))]
type Handle = ();

/// A terminal, and how it was set before its echo was turned off.
#[cfg(unix)]
struct Was {
    handle: Handle,
    set: Termios,
}

/// The mode the console was in before its echo was turned off.
#[cfg(windows)]
struct Was {
    mode: u32,
}

/// Never made, as no echo is turned off where there is no terminal.
#[cfg(not(any(unix, windows)))]
type Was = std::convert::Infallible;

/// The console's flag that shows each key as it is typed, as
/// `consoleapi.h` numbers it.
#[cfg(any(windows, all(test, any(target_os = "linux", target_os = "macos"))))]
const ENABLE_ECHO_INPUT: u32 = 0x0004;

/// The console's `mode` with its echo off and the rest as it was. It is
/// built for the tests on every platform, which hold it to what it answers
/// on the one it serves.
#[cfg(any(windows, all(test, any(target_os = "linux", target_os = "macos"))))]
const fn quiet(mode: u32) -> u32 {
    mode & !ENABLE_ECHO_INPUT
}

/// The terminal a program's questions are answered at: its standard input,
/// where that is one.
///
/// Each platform's calls are written in the functions below rather than in
/// a module of each, so that the one a run is built for tests the whole of
/// each function, and the others' leave nothing to mutate untested.
#[derive(Clone, Copy)]
pub(crate) struct Terminal(Handle);

impl Terminal {
    /// The standard input, which the caller has found is a terminal.
    pub(crate) fn standard() -> Self {
        #[cfg(unix)]
        let handle = rustix::stdio::stdin();
        #[cfg(not(unix))]
        let handle = ();
        Self(handle)
    }

    /// Its echo, turned off until what is answered is dropped. On Unix the
    /// newline's echo goes with it: what the person types shows nothing at
    /// all, and the caller ends the line itself.
    ///
    /// # Errors
    ///
    /// What the terminal answered where it could not be read or set, and
    /// [`io::ErrorKind::Unsupported`] on a platform with no echo to set.
    pub(crate) fn hide(self) -> io::Result<Hidden> {
        #[cfg(unix)]
        let was = {
            let set = tcgetattr(self.0)?;
            let mut hushed = set.clone();
            hushed.local_modes.remove(LocalModes::ECHO);
            hushed.local_modes.remove(LocalModes::ECHONL);
            tcsetattr(self.0, OptionalActions::Now, &hushed)?;
            Was {
                handle: self.0,
                set,
            }
        };
        #[cfg(windows)]
        let was = {
            let () = self.0;
            let mode = console::mode(HandleRef::stdin())?;
            console::set_mode(HandleRef::stdin(), quiet(mode))?;
            Was { mode }
        };
        #[cfg(not(any(unix, windows)))]
        let was: Was = {
            let () = self.0;
            Err::<Was, _>(io::Error::from(io::ErrorKind::Unsupported))?
        };
        Ok(Hidden(was))
    }
}

/// A terminal with its echo off, which is set back as it was when this is
/// dropped.
pub(crate) struct Hidden(Was);

impl Drop for Hidden {
    fn drop(&mut self) {
        // Nothing is left to do where the terminal refuses to be set back:
        // it is gone, or another program took it over.
        #[cfg(unix)]
        let _restored = tcsetattr(self.0.handle, OptionalActions::Now, &self.0.set);
        #[cfg(windows)]
        let _restored = console::set_mode(HandleRef::stdin(), self.0.mode);
        #[cfg(not(any(unix, windows)))]
        match self.0 {}
    }
}

#[cfg(test)]
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(crate) mod tests;
