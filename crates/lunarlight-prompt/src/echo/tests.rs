use std::io::{self, Read};
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};

use rustix::fs::{Mode, OFlags, open};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{LocalModes, tcgetattr};

use super::*;

/// A terminal of a test's own: the side a test types at, and the terminal
/// a program reads, which is kept for as long as the tests run, as a
/// program's standard input is.
pub(crate) fn pty() -> (OwnedFd, BorrowedFd<'static>) {
    let typed = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
    grantpt(&typed).unwrap();
    unlockpt(&typed).unwrap();
    let name = ptsname(&typed, Vec::new()).unwrap();
    let read = open(
        name.as_c_str(),
        OFlags::RDWR | OFlags::NOCTTY,
        Mode::empty(),
    )
    .unwrap();
    let read: &'static OwnedFd = Box::leak(Box::new(read));
    (typed, read.as_fd())
}

/// The terminal `handle` is, as a prompt reads it.
pub(crate) const fn terminal(handle: BorrowedFd<'static>) -> Terminal {
    Terminal(handle)
}

/// Whether `terminal` shows what is typed at it.
pub(crate) fn echoes(terminal: BorrowedFd<'_>) -> bool {
    let set = tcgetattr(terminal).unwrap();
    set.local_modes.contains(LocalModes::ECHO)
}

/// What a program reads of a terminal.
pub(crate) struct Typed(pub(crate) BorrowedFd<'static>);

impl Read for Typed {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        Ok(rustix::io::read(self.0, into)?)
    }
}

#[test]
fn a_terminal_shows_nothing_while_hidden_and_is_set_back_as_it_was() {
    let (_typed, read) = pty();
    let before = tcgetattr(read).unwrap().local_modes;
    assert!(echoes(read));
    let hidden = terminal(read).hide().unwrap();
    // Nothing but the echo is changed: a line is still read whole.
    let quiet = tcgetattr(read).unwrap().local_modes;
    assert_eq!(
        quiet,
        before.difference(LocalModes::ECHO | LocalModes::ECHONL)
    );
    drop(hidden);
    assert_eq!(tcgetattr(read).unwrap().local_modes, before);
}

#[test]
fn what_is_no_terminal_has_no_echo_to_turn_off() {
    let file = open("/dev/null", OFlags::RDONLY, Mode::empty()).unwrap();
    let file: &'static OwnedFd = Box::leak(Box::new(file));
    assert!(terminal(file.as_fd()).hide().is_err());
}

#[test]
fn a_console_is_quieted_by_its_echo_alone() {
    // Its echo, line and processed input, as a console starts.
    assert_eq!(quiet(0x0007), 0x0003);
    // One already quiet is left as it is.
    assert_eq!(quiet(0x0003), 0x0003);
    assert_eq!(quiet(0x0004), 0);
}
