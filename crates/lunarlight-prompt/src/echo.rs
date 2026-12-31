//! A terminal, and its echo turned off for as long as a secret is typed.
//!
//! A terminal shows each key as it is typed, which is its echo. A secret is
//! typed with it off, so that nobody beside the person, and no recording of
//! the screen, reads it. The echo is the terminal's and not the process's:
//! it stays as it was set until it is set back, so [`Hidden`] sets it back
//! when it is dropped, whatever the read came to.

use std::io;

/// The terminal a program's questions are answered at: its standard input,
/// where that is one.
#[derive(Clone, Copy)]
pub(crate) struct Terminal(platform::Handle);

impl Terminal {
    /// The standard input, which the caller has found is a terminal.
    pub(crate) fn standard() -> Self {
        Self(platform::standard())
    }

    /// Its echo, turned off until what is answered is dropped.
    ///
    /// # Errors
    ///
    /// What the terminal answered where it could not be read or set, and
    /// [`io::ErrorKind::Unsupported`] on a platform with no echo to set.
    pub(crate) fn hide(self) -> io::Result<Hidden> {
        platform::hide(self.0).map(Hidden)
    }
}

/// A terminal with its echo off, which is set back as it was when this is
/// dropped.
pub(crate) struct Hidden(platform::Was);

impl Drop for Hidden {
    fn drop(&mut self) {
        // Nothing is left to do where the terminal refuses to be set back:
        // it is gone, or another program took it over.
        let _restored = platform::restore(&self.0);
    }
}

#[cfg(unix)]
mod platform {
    use std::io;
    use std::os::fd::BorrowedFd;

    use rustix::termios::{LocalModes, OptionalActions, Termios, tcgetattr, tcsetattr};

    /// The terminal's descriptor, which lives as long as the process does.
    pub(super) type Handle = BorrowedFd<'static>;

    /// A terminal, and how it was set before its echo was turned off.
    pub(super) struct Was {
        handle: Handle,
        set: Termios,
    }

    pub(super) fn standard() -> Handle {
        rustix::stdio::stdin()
    }

    /// Turns the echo off, and the newline's echo with it: what the person
    /// types shows nothing at all, and the caller ends the line itself.
    pub(super) fn hide(handle: Handle) -> io::Result<Was> {
        let set = tcgetattr(handle)?;
        let mut quiet = set.clone();
        quiet
            .local_modes
            .remove(LocalModes::ECHO | LocalModes::ECHONL);
        tcsetattr(handle, OptionalActions::Now, &quiet)?;
        Ok(Was { handle, set })
    }

    pub(super) fn restore(was: &Was) -> io::Result<()> {
        Ok(tcsetattr(was.handle, OptionalActions::Now, &was.set)?)
    }
}

#[cfg(windows)]
mod platform {
    use std::io;

    use winapi_util::HandleRef;
    use winapi_util::console::{mode, set_mode};

    /// The console's flag that shows each key as it is typed, as
    /// `consoleapi.h` numbers it.
    const ENABLE_ECHO_INPUT: u32 = 0x0004;

    /// The console's input.
    pub(super) type Handle = Input;

    /// The console's input, by its handle, which the standard library holds
    /// for as long as the process runs.
    #[derive(Clone, Copy)]
    pub(super) struct Input;

    /// A console, and the mode it was in before its echo was turned off.
    pub(super) struct Was {
        mode: u32,
    }

    pub(super) fn standard() -> Handle {
        Input
    }

    pub(super) fn hide(_handle: Handle) -> io::Result<Was> {
        let was = mode(HandleRef::stdin())?;
        set_mode(HandleRef::stdin(), was & !ENABLE_ECHO_INPUT)?;
        Ok(Was { mode: was })
    }

    pub(super) fn restore(was: &Was) -> io::Result<()> {
        set_mode(HandleRef::stdin(), was.mode)
    }
}

#[cfg(not(any(unix, windows)))]
mod platform {
    use std::io;

    /// Nothing: a platform with no terminal of its own has no echo to set.
    #[derive(Clone, Copy)]
    pub(super) struct Handle;

    /// Never made, as no echo is turned off.
    pub(super) type Was = std::convert::Infallible;

    pub(super) fn standard() -> Handle {
        Handle
    }

    pub(super) fn hide(_handle: Handle) -> io::Result<Was> {
        Err(io::ErrorKind::Unsupported.into())
    }

    pub(super) fn restore(was: &Was) -> io::Result<()> {
        match *was {}
    }
}

#[cfg(test)]
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(crate) mod tests;
